use glam::{Quat, Vec3};

use crate::body::FighterBody;
use crate::filters::{Pursuit, smooth};
use crate::gait::Gait;
use crate::joints::Side;

const LANDS_BELOW: f32 = 0.04;
const LIFTS_ABOVE: f32 = 0.075;
const PEELS_OFF_ABOVE: f32 = 0.012;
const LONGEST_DRIFT: f32 = 0.11;
const URGENT_DRIFT: f32 = 0.3;
const STEP_SECONDS: f32 = 0.17;
const STEP_LIFT: f32 = 0.055;
const RELEASE_RATE: f32 = 26.0;
const GROUNDING_RATE: f32 = 45.0;
const DEEPEST_REACH: f32 = 0.3;
const DEEPEST_REACH_IN_RUN: f32 = 0.03;
const LEG_STRETCH: f32 = 0.99;
const LONGEST_STRETCH: f32 = 0.995;
const DEEPEST_CORRECTION: f32 = 0.02;
const LOCKED_BELOW: f32 = 0.004;
const LOCKED_WITHIN: f32 = 0.05;
// Metres per second squared that a foot can lose at once when it is set down.
const SUDDEN_STOP: f32 = 128.0;
pub const CLEAR_OF_GROUND: f32 = 0.008;
const LIFT_BY_DISTANCE: f32 = 0.25;
const HIGHEST_LIFT: f32 = 0.03;
const FASTEST_FOOT_LIFT: f32 = 1.5;
const SWING_CLEARANCE_SHARE: f32 = 0.6;

#[derive(Default)]
struct Foot {
    planted_at: Option<Vec3>,
    // Added to where the pose wants the ball of the foot.
    offset: Pursuit<Vec3>,
    grounding: Pursuit<f32>,
    step: Option<Step>,
    shown_clearance: f32,
    // Where the ball of a foot on the ground belongs, and whether the shown foot has arrived there.
    wanted_ball: Option<Vec3>,
    // Where the ball of the foot was in the last frame, and its speed.
    shown_ball: Option<Vec3>,
    shown_speed: f32,
    is_locked: bool,
}

struct Step {
    seconds: f32,
    from_offset: Vec3,
}

#[derive(Default)]
pub struct Footwork {
    feet: [Foot; 2],
    lowered_hips: f32,
}

pub struct Footing {
    pub root: Vec3,
    pub root_turn: Quat,
    pub gait: Gait,
    pub can_plant: bool,
}

impl Footwork {
    pub fn release(&mut self) {
        *self = Self::default();
    }

    pub fn planted_feet(&self) -> [bool; 2] {
        [0, 1].map(|index: usize| self.feet[index].is_locked)
    }

    pub fn update(&mut self, body: &mut FighterBody, footing: &Footing, seconds: f32) {
        let is_other_stepping = Side::BOTH.map(|side| self.feet[side.other().index()].step.is_some());
        let mut is_moved = false;
        let toes = Side::BOTH.map(|side| {
            let wanted = footing.root + footing.root_turn * body.toe_position(side);
            let foot = &mut self.feet[side.index()];
            let ball = foot.update(wanted, body.toe_height, footing, side, is_other_stepping[side.index()], seconds);
            is_moved |= ball.distance_squared(wanted) > 1e-9;
            footing.root_turn.inverse() * (ball - footing.root)
        });
        if !is_moved {
            return;
        }
        let ankles = Side::BOTH.map(|side| body.ankle_for_toe(side, toes[side.index()]));
        let deepest = DEEPEST_REACH + (DEEPEST_REACH_IN_RUN - DEEPEST_REACH) * footing.gait.run_share();
        let lowered = missing_reach(body, ankles.map(Some)).clamp(0.0, deepest);
        lower_hips(body, lowered);
        for side in Side::BOTH {
            body.reach_with_leg(side, ankles[side.index()]);
        }
        body.place_bones();
    }
}

impl Footwork {
    // Has to know where the feet are shown at last.
    pub fn notice_shown(&mut self, body: &FighterBody, footing: &Footing, seconds: f32) {
        for side in Side::BOTH {
            let foot = &mut self.feet[side.index()];
            let ball = footing.root + footing.root_turn * body.toe_position(side);
            foot.shown_speed = foot.shown_ball.map_or(0.0, |before| ball.distance(before) / seconds.max(1e-3));
            foot.shown_ball = Some(ball);
        }
    }

    // The settled legs may lag behind. A foot that has arrived on the ground stays exactly there until it is lifted.
    pub fn keep_planted_feet(&mut self, body: &mut FighterBody, footing: &Footing, seconds: f32) {
        let highest_change = FASTEST_FOOT_LIFT * seconds;
        let mut ankles = [None; 2];
        for side in Side::BOTH {
            let foot = &mut self.feet[side.index()];
            let shown = footing.root + footing.root_turn * body.toe_position(side);
            if !footing.can_plant {
                foot.is_locked = false;
            } else if foot.is_locked && body.hip_position(side).distance(body.ankle_position(side)) > body.leg_length() * LONGEST_STRETCH {
                (foot.is_locked, foot.planted_at, foot.wanted_ball) = (false, None, None);
            }
            let stands_at = foot.shown_ball.unwrap_or(shown);
            let away = foot.wanted_ball.map(|wanted| stands_at.distance(wanted));
            let can_stop = foot.shown_speed < SUDDEN_STOP * seconds;
            if !foot.is_locked && can_stop && away.is_some_and(|away| away < LOCKED_WITHIN) {
                foot.is_locked = true;
                foot.planted_at = foot.wanted_ball.map(|wanted| stands_at.with_y(wanted.y));
                foot.wanted_ball = foot.planted_at;
            }
            // On its way to another place it stays off the ground.
            let clearance = if footing.can_plant { (away.unwrap_or(0.0) * LIFT_BY_DISTANCE).clamp(CLEAR_OF_GROUND, HIGHEST_LIFT) } else { 0.0 };
            let lowest = body.toe_height * if footing.can_plant { 1.0 } else { 0.5 } + clearance;
            let raised = (!foot.is_locked && shown.y < lowest).then(|| shown.with_y(lowest.min((shown.y + highest_change).max(body.toe_height + CLEAR_OF_GROUND))));
            let locked = foot.wanted_ball.filter(|_| foot.is_locked).map(|ball| ball.with_y(ball.y.max(stands_at.y - highest_change)));
            if let Some(ball) = locked.or(raised) {
                ankles[side.index()] = Some(body.ankle_for_toe(side, footing.root_turn.inverse() * (ball - footing.root)));
            }
        }
        let lowered = missing_reach(body, ankles).clamp(0.0, DEEPEST_CORRECTION);
        self.lowered_hips = lowered.clamp(self.lowered_hips - highest_change, self.lowered_hips + highest_change);
        lower_hips(body, self.lowered_hips);
        for side in Side::BOTH {
            if let Some(ankle) = ankles[side.index()] {
                body.move_foot(side, ankle);
            }
        }
    }
}

fn lower_hips(body: &mut FighterBody, height: f32) {
    body.pelvis_position.y -= height;
    body.place_bones();
}

// How far the hips are too high for the feet.
fn missing_reach(body: &FighterBody, ankles: [Option<Vec3>; 2]) -> f32 {
    let longest = body.leg_length() * LEG_STRETCH;
    let drop = Side::BOTH.map(|side| {
        ankles[side.index()].map_or(0.0, |ankle| {
            let reach = body.hip_position(side) - ankle;
            let level = reach.x * reach.x + reach.z * reach.z;
            reach.y - (longest * longest - level).max(0.0).sqrt()
        })
    });
    drop[0].max(drop[1])
}

impl Foot {
    fn update(&mut self, wanted: Vec3, sole_height: f32, footing: &Footing, side: Side, is_other_stepping: bool, seconds: f32) -> Vec3 {
        let clearance = wanted.y - sole_height;
        let is_walking = footing.gait.weight > 0.25;
        let height_limit = if self.planted_at.is_some() { LIFTS_ABOVE } else { LANDS_BELOW };
        let is_on_ground = footing.can_plant && !footing.gait.is_swinging(side) && clearance < height_limit;
        let mut lift = 0.0;
        let is_peeling_off = footing.can_plant && self.shown_clearance < PEELS_OFF_ABOVE && footing.gait.run_share() < 0.5;
        if !is_on_ground && let Some(planted_at) = self.planted_at.filter(|planted_at| is_peeling_off && planted_at.distance(wanted) < URGENT_DRIFT) {
            self.offset = Pursuit::returning_from((planted_at - wanted) * Vec3::new(1.0, 0.0, 1.0));
        } else if !is_on_ground {
            self.planted_at = None;
            self.step = None;
            self.offset.follow(Vec3::ZERO, RELEASE_RATE, seconds);
        } else if let Some(step) = &mut self.step {
            step.seconds += seconds;
            let progress = (step.seconds / STEP_SECONDS).min(1.0);
            self.offset = Pursuit::returning_from(step.from_offset * (1.0 - smooth(progress)));
            lift = (progress * std::f32::consts::PI).sin() * STEP_LIFT;
            if progress >= 1.0 {
                self.step = None;
            }
        } else {
            let planted_at = *self.planted_at.get_or_insert(wanted + self.offset.position);
            let drift = (planted_at - wanted) * Vec3::new(1.0, 0.0, 1.0);
            self.offset = Pursuit::returning_from(drift);
            let drifted = drift.length();
            if drifted > if is_other_stepping || is_walking { URGENT_DRIFT } else { LONGEST_DRIFT } {
                self.planted_at = None;
                self.step = Some(Step { seconds: 0.0, from_offset: drift });
            }
        }
        let grounding = self.grounding.follow(if is_on_ground { 1.0 } else { 0.0 }, GROUNDING_RATE, seconds);
        let mut ball = wanted + self.offset.position;
        ball.y = (wanted.y + (sole_height - wanted.y) * grounding + lift).max(sole_height.min(wanted.y));
        ball.y = ball.y.max(sole_height + footing.gait.lift(side) * SWING_CLEARANCE_SHARE);
        self.shown_clearance = ball.y - sole_height;
        self.wanted_ball = (self.planted_at.is_some() && self.shown_clearance < LOCKED_BELOW).then_some(ball);
        self.is_locked &= self.wanted_ball.is_some();
        ball
    }
}
