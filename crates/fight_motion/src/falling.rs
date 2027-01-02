use fight_core::HitZone;
use glam::{Quat, Vec3, vec3};

use crate::body_shapes::{ARCHED, CATCHING, DOUBLED, FALLING_BACK, FLATTENED, KNEELING, KNEELING_BOWED, LIMP, Proportions, SPREAD, SWEPT_LEGS, Shape};
use crate::filters::{Key, curve_through, smooth};
use crate::joints::{Joint, Pose, Side};

const TREMBLING_SPEED: f32 = 88.0;
const START_FORGOTTEN_SECONDS: f32 = 0.5;
const STRUCK_FROM_BEHIND: f32 = 0.45;
const TWIST_SHARE: f32 = 0.85;
const TWISTS_WITHIN: f32 = 0.7;
const THROWN_HIGH: f32 = 3.2;
// A beaten fighter who still has the hips this high and leans no further can sink to the knees.
const LOWEST_HIPS_BEFORE_KNEELING: f32 = 0.5;
const FARTHEST_LEAN_BEFORE_KNEELING: f32 = 30.0;
const SINKING_SECONDS: f32 = 0.6;
// The next round starts four seconds after the last blow.
const LATEST_SINKING_SECONDS: f32 = 2.3;
const BOWING_STARTS_SECONDS: f32 = 0.4;
const BOWING_SECONDS: f32 = 0.8;
const COMES_TO_REST_SECONDS: f32 = 0.4;
const KNEELING_KNEE_HEIGHT: f32 = 0.07;
const KNEELING_GRIP: f32 = 1.0;

// Seconds of the fight since the last blow, then: how far the body has followed the fight's own spot (0 to 1), metres past it,
// height of the hips, degrees the head has gone over, degrees turned around, how tightly the body keeps to all this (0 to 1),
// and how far it trembles.
pub type FallKey = Key<7>;

#[derive(Clone, Copy, PartialEq)]
pub enum GoesOver {
    // The head falls the way the last blow went.
    WithTheBlow,
    Backward,
    // To its own left.
    Sideways,
}

// How a beaten body goes down before it lies loose on the floor.
pub struct FallPlan {
    pub path: &'static [FallKey],
    pub shapes: &'static [(f32, &'static Shape)],
    pub goes_over: GoesOver,
    // How much of the blow's own push still throws the body.
    pub thrown: f32,
    // Follows the height the fight throws it to.
    pub rides_flight: bool,
}

impl FallPlan {
    pub fn lands_after(&self) -> f32 {
        self.path[self.path.len() - 1].0
    }

    // The last moment of this plan from which the body can still go down on its knees.
    fn sinks_after(&self) -> f32 {
        let is_upright = |(_, [_, _, height, over, ..]): &&FallKey| *height >= LOWEST_HIPS_BEFORE_KNEELING && over.abs() <= FARTHEST_LEAN_BEFORE_KNEELING;
        self.path.iter().take_while(is_upright).last().map_or(0.0, |(seconds, _)| seconds.min(LATEST_SINKING_SECONDS))
    }

    // Metres between the fight's own spot and where the body comes to rest.
    fn carries_past(&self) -> f32 {
        let [_, past, ..] = self.path[self.path.len() - 1].1;
        past
    }
}

const fn knockdown(path: &'static [FallKey], shapes: &'static [(f32, &'static Shape)], goes_over: GoesOver) -> FallPlan {
    FallPlan { path, shapes, goes_over, thrown: 1.0, rides_flight: true }
}

static HEAD_FIRST: FallPlan = knockdown(
    &[(0.0, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), (0.12, [0.5, 0.0, 0.94, 16.0, 6.0, 0.69, 0.0]), (0.3, [1.0, 0.0, 0.66, 50.0, 14.0, 0.84, 0.0]), (0.5, [1.0, 0.0, 0.2, 84.0, 18.0, 0.74, 0.0])],
    &[(0.0, &ARCHED), (0.14, &ARCHED), (0.34, &FALLING_BACK)],
    GoesOver::WithTheBlow,
);
static HIPS_FIRST: FallPlan = knockdown(
    &[(0.0, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), (0.12, [0.6, 0.0, 0.92, -8.0, -4.0, 0.74, 0.0]), (0.32, [1.0, 0.0, 0.5, 26.0, -10.0, 0.84, 0.0]), (0.56, [1.0, 0.0, 0.16, 78.0, -14.0, 0.74, 0.0])],
    &[(0.0, &DOUBLED), (0.18, &DOUBLED), (0.4, &FALLING_BACK)],
    GoesOver::WithTheBlow,
);
// The legs are taken away, so the head comes down where the blow came from.
static LEGS_FIRST: FallPlan = knockdown(
    &[(0.0, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), (0.12, [0.7, 0.0, 0.86, -18.0, 8.0, 0.74, 0.0]), (0.3, [1.0, 0.0, 0.56, -58.0, 16.0, 0.84, 0.0]), (0.48, [1.0, 0.0, 0.18, -84.0, 20.0, 0.74, 0.0])],
    &[(0.0, &SWEPT_LEGS), (0.2, &SWEPT_LEGS), (0.34, &CATCHING)],
    GoesOver::WithTheBlow,
);
static ONTO_THE_HANDS: FallPlan = knockdown(
    &[(0.0, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), (0.12, [0.5, 0.0, 0.94, 14.0, -5.0, 0.69, 0.0]), (0.32, [1.0, 0.0, 0.64, 52.0, -10.0, 0.84, 0.0]), (0.52, [1.0, 0.0, 0.18, 86.0, -12.0, 0.79, 0.0])],
    &[(0.0, &ARCHED), (0.16, &LIMP), (0.3, &CATCHING)],
    GoesOver::WithTheBlow,
);
static THROWN_THROUGH_THE_AIR: FallPlan = knockdown(
    &[(0.0, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]), (0.16, [0.7, 0.0, 0.98, 30.0, 10.0, 0.74, 0.0]), (0.5, [1.0, 0.0, 0.5, 78.0, 30.0, 0.79, 0.0]), (0.8, [1.0, 0.0, 0.18, 92.0, 40.0, 0.64, 0.0])],
    &[(0.0, &DOUBLED), (0.2, &SPREAD), (0.6, &FALLING_BACK)],
    GoesOver::WithTheBlow,
);
// Already on the floor, such as after a throw.
pub static STAYS_LYING: FallPlan = FallPlan {
    path: &[(0.0, [1.0, 0.0, 0.2, 90.0, 0.0, 0.0, 0.0]), (0.22, [1.0, 0.0, 0.2, 90.0, 0.0, 0.0, 0.0])],
    shapes: &[(0.0, &FLATTENED)],
    goes_over: GoesOver::WithTheBlow,
    thrown: 0.35,
    rides_flight: false,
};

// `along_front` is 1 for a blow from behind and -1 for one from the front.
pub fn knockdown_plan(zone: HitZone, along_front: f32, lift_speed: f32) -> &'static FallPlan {
    if lift_speed > THROWN_HIGH {
        return &THROWN_THROUGH_THE_AIR;
    }
    match zone {
        HitZone::Legs => &LEGS_FIRST,
        _ if along_front > STRUCK_FROM_BEHIND => &ONTO_THE_HANDS,
        HitZone::Head => &HEAD_FIRST,
        HitZone::Body => &HIPS_FIRST,
    }
}

// Leads the joints of a falling body along its plan. Everything is seen from the fighter's root.
pub struct FallGuide {
    pub plan: &'static FallPlan,
    pub playback_speed: f32,
    // Level, the way the head goes.
    way_over: Vec3,
    blow: Vec3,
    first_turn: f32,
    // A body struck from a side turns on the way, so it comes down on its back or its front.
    twist: f32,
    // Where the hips were at the blow; stays in its place in the world.
    start: Vec3,
    started_after: f32,
    // Less than 1 when the edge of the arena is near.
    past_share: f32,
    // The loser of a round stays on the knees instead of lying down.
    sinks_after: Option<f32>,
}

pub struct Guidance {
    pub pose: Pose,
    pub grip: f32,
}

impl FallGuide {
    pub fn new(plan: &'static FallPlan, pose: &Pose, blow: Vec3, playback_speed: f32, started_after: f32, room: f32) -> Self {
        let left = (pose[Joint::LeftHip] - pose[Joint::RightHip]).with_y(0.0).normalize_or(Vec3::X);
        let front = left.cross(Vec3::Y);
        let blow = blow.with_y(0.0).normalize_or(-front);
        let way_over = match plan.goes_over {
            GoesOver::WithTheBlow => blow,
            GoesOver::Backward => -front,
            GoesOver::Sideways => left,
        };
        let [.., over, _, _, _] = plan.path[plan.path.len() - 1].1;
        let head_comes_down = way_over * over.to_radians().sin().signum();
        let front_down = if front.dot(head_comes_down) > 0.0 { head_comes_down } else { -head_comes_down };
        let twist = match plan.goes_over {
            GoesOver::Sideways => 0.0,
            _ => front.cross(front_down).y.atan2(front.dot(front_down)) * TWIST_SHARE,
        };
        let past_share = (room / plan.carries_past().max(0.01)).clamp(0.0, 1.0);
        Self { plan, playback_speed, way_over, blow, first_turn: front.x.atan2(front.z), twist, start: pose[Joint::Hips].with_y(0.0), started_after, past_share, sinks_after: None }
    }

    pub fn onto_the_knees(self) -> Self {
        Self { sinks_after: Some(self.plan.sinks_after()), twist: 0.0, ..self }
    }

    pub fn shift(&mut self, offset: Vec3) {
        self.start += offset.with_y(0.0);
    }

    fn clock(&self, seconds: f32) -> f32 {
        (seconds - self.started_after) * self.playback_speed
    }

    pub fn has_ended(&self, seconds: f32) -> bool {
        self.sinks_after.is_none() && self.clock(seconds) >= self.plan.lands_after()
    }

    // 1 once the loser of a round is down on the knees.
    // Whoever has sunk to the knees and bowed comes to rest there.
    pub fn stillness(&self, seconds: f32) -> f32 {
        self.sinks_after.map_or(0.0, |sinks_after| smooth((self.clock(seconds) - sinks_after - BOWING_STARTS_SECONDS - BOWING_SECONDS) / COMES_TO_REST_SECONDS))
    }

    pub fn kneeling_share(&self, seconds: f32) -> f32 {
        self.sinks_after.map_or(0.0, |sinks_after| smooth((self.clock(seconds) - sinks_after) / SINKING_SECONDS))
    }

    pub fn way_over(&self) -> Vec3 {
        self.way_over
    }

    // The place past the fight's spot where this plan leaves the hips.
    pub fn resting_place(&self, metres_per_unit: f32) -> Vec3 {
        self.blow * (self.plan.carries_past() * self.past_share / metres_per_unit)
    }

    pub fn at(&self, seconds: f32, lengths: &Proportions, flight_height: f32, metres_per_unit: f32) -> Guidance {
        let clock = self.clock(seconds);
        let plan_clock = clock.min(self.sinks_after.unwrap_or(self.plan.lands_after()));
        let [mut followed, past, mut height, mut over, turned, mut grip, mut trembling] = curve_through(self.plan.path, plan_clock);
        let mut pose = self.shape_at(plan_clock, lengths);
        if let Some(sinks_after) = self.sinks_after {
            let since_sinking = clock - sinks_after;
            let sunk = self.kneeling_share(seconds);
            pose.blend_toward(&KNEELING.build(lengths), sunk);
            pose.blend_toward(&KNEELING_BOWED.build(lengths), smooth((since_sinking - BOWING_STARTS_SECONDS) / BOWING_SECONDS) * 0.6);
            lay_down_shins(&mut pose, sunk);
            let knees = Side::BOTH.map(|side| pose[side.knee()].y - pose[Joint::Hips].y);
            let kneeling_hips = KNEELING_KNEE_HEIGHT - knees[0].min(knees[1]);
            [followed, height, over, grip, trembling] = [(followed, 1.0), (height, kneeling_hips), (over, 0.0), (grip, KNEELING_GRIP), (trembling, 0.0)].map(|(before, kneeling)| before + (kneeling - before) * sunk);
        }
        let over_axis = Vec3::Y.cross(self.way_over);
        let turn = Quat::from_axis_angle(over_axis, over.to_radians()) * Quat::from_rotation_y(self.first_turn + turned.to_radians() + self.twist * smooth(clock / (self.plan.lands_after() * TWISTS_WITHIN)));
        pose.turn(turn);
        let start = self.start * (1.0 - followed.clamp(0.0, 1.0) * smooth(clock / START_FORGOTTEN_SECONDS));
        let ridden = if self.plan.rides_flight { flight_height / metres_per_unit } else { 0.0 };
        pose.shift(start + self.blow * (past * self.past_share / metres_per_unit) + Vec3::Y * (height.max(0.1) + ridden));
        if trembling > 1e-4 {
            for (index, joint) in pose.0.iter_mut().enumerate() {
                let phase = clock * TREMBLING_SPEED + index as f32 * 2.3;
                *joint += vec3(phase.sin(), (phase * 1.3).cos() * 0.5, (phase * 0.8 + 1.0).sin()) * (trembling / metres_per_unit);
            }
        }
        Guidance { pose, grip: grip.clamp(0.0, 1.0) }
    }

    fn shape_at(&self, clock: f32, lengths: &Proportions) -> Pose {
        let shapes = self.plan.shapes;
        let next = shapes.partition_point(|(seconds, _)| *seconds <= clock).min(shapes.len() - 1);
        let (from_seconds, from) = shapes[next.saturating_sub(1)];
        let (to_seconds, to) = shapes[next];
        let mut pose = from.build(lengths);
        if to_seconds > from_seconds {
            pose.blend_toward(&to.build(lengths), smooth((clock - from_seconds) / (to_seconds - from_seconds)));
        }
        pose
    }
}

// Whoever kneels rests on the shins and the backs of the feet.
fn lay_down_shins(pose: &mut Pose, share: f32) {
    for side in Side::BOTH {
        let [knee, ankle, toe] = [side.knee(), side.ankle(), side.toe()].map(|joint| pose[joint]);
        let backward = (ankle - knee).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let lying_ankle = knee + backward * ankle.distance(knee);
        let lying_toe = lying_ankle + (backward - Vec3::Y * 0.2).normalize() * toe.distance(ankle);
        pose[side.ankle()] = ankle.lerp(lying_ankle, share);
        pose[side.toe()] = toe.lerp(lying_toe, share);
    }
}

// Which way the front of a body points, and where it will point once the body lies.
pub fn front_when_lying(pose: &Pose, way_over: Vec3) -> (Vec3, f32) {
    let along = (pose[Joint::Neck] - pose[Joint::Hips]).normalize_or(Vec3::Y);
    let left = (pose[Joint::LeftShoulder] - pose[Joint::RightShoulder] + pose[Joint::LeftHip] - pose[Joint::RightHip]).normalize_or(Vec3::X);
    let front = left.cross(along).normalize_or(Vec3::Z);
    (left, front.y - front.dot(way_over) * along.y.max(0.0))
}
