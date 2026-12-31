use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

use fight_core::{FighterName, FighterState, StrikeKind, Weapon};
use glam::{Quat, Vec3, vec3};

use crate::body::{FighterBody, PoseOptions, Region};
use crate::choreography::{Airborne, Moment, PLANTED_SHARE, Stride, compose_pose, join_hands};
use crate::cloth::{ClothMotion, ClothStrip, strips_worn_by};
use crate::error::MotionError;
use crate::filters::{Pursuit, SoftPose, TakeoverSmoother, approach_share, smooth};
use crate::footwork::{Footwork, Ground};
use crate::held_weapon::{HeldWeapon, TrailSample, WeaponMoment, WeaponTransform};
use crate::joints::{JOINT_COUNT, Joint, Pose, Side};
use crate::limb_reach::lower_body;
use crate::moves::{Clip, MoveLibrary, StrikingLimb};
use crate::ragdoll::{Ragdoll, push_from_hit};
use crate::settling::{MotionLimits, Settling};
use crate::skeleton::Skeleton;
use crate::strike_motion::{FIST_RADIUS, FOOT_THICKNESS, StrikeMoment, is_mirrored_for, shown_clip_seconds};
use crate::personality::{JumpStyle, Personality, ThrowStyle, emote_pose};
use crate::throwing::{CATCH_SECONDS, CAUGHT_SECONDS, FOLLOW_THROUGH_STARTS, HOLD_SECONDS, HeldMoment, ThrowMoment, ThrowStage, VictimPlace};
use crate::view::FighterView;
use crate::weapon_style::{Carry, swing_direction, uses_whole_body_clip};

const TICKS_PER_SECOND: f32 = 60.0;
const LONGEST_FRAME_SECONDS: f32 = 0.25;
const SNAP_DISTANCE: f32 = 0.8;
const CORRECTION_RATE: f32 = 50.0;
const HEADING_RATE: f32 = 26.0;
const SOFTNESS_RATE: f32 = 84.0;
const DUCK_RATE: f32 = 43.0;
const PARRY_RATE: f32 = 80.0;
const PARRY_FLOURISH_SECONDS: f32 = 0.28;
const RUSH_STRIDE_METRES: f32 = 1.9;
const WIND_STRENGTH: f32 = 5.0;
const SMALLEST_BLOW: f32 = 0.5;
const BLOW_MEMORY_SECONDS: f32 = 0.25;
const SHOWN_SWING_SECONDS: f32 = 0.17;
const JUMP_SPEED: f32 = 4.7;
const FLIP_SPEED: f32 = 1.0;
const FLIP_ENDS_EARLY: f32 = 1.12;
const FLIP_RATE: f32 = 60.0;
const STRIKING_FLIP_RATE: f32 = 26.0;
const HIDDEN_PITCH: f32 = 0.35;
const LANDING_STIFFNESS: f32 = 200.0;
const LANDING_DAMPING: f32 = 23.0;
const HEAVY_LANDING: f32 = 1.7;
// While a new action takes over.
const TAKEOVER_ACCELERATION: f32 = 80.0;
const TAKEOVER_TRUNK_ACCELERATION: f32 = 85.0;
const CALM_LIMITS: MotionLimits = MotionLimits { acceleration: 105.0, speed: 9.0, pelvis_acceleration: 63.0, trunk_acceleration: 110.0, trunk_speed: 16.0, swivel_speed: 14.0 };
const LIVELY_LIMITS: MotionLimits = MotionLimits { acceleration: 700.0, speed: 26.0, pelvis_acceleration: 420.0, trunk_acceleration: 500.0, trunk_speed: 32.0, swivel_speed: 28.0 };
// A held body goes where the hands of its thrower are.
const CARRIED_LIMITS: MotionLimits = MotionLimits { acceleration: 6000.0, speed: 60.0, pelvis_acceleration: 6000.0, trunk_acceleration: 6000.0, trunk_speed: 90.0, swivel_speed: 28.0 };
const NEW_ACTION_SECONDS: f32 = 0.055;
const FIST_FROM_BODY: f32 = 0.08;
const THROWN_FROM_TOP_SECONDS: f32 = 0.42;
const THROWN_FROM_TOP_GAP: f32 = 0.15;
const FLINCH_STIFFNESS: f32 = 170.0;
const FLINCH_DAMPING: f32 = 13.0;
const SPRING_STEP_SECONDS: f32 = 1.0 / 240.0;
const HIPS_PULL_IN_AIR: f32 = 7.0;
const HIPS_PULL_ON_GROUND: f32 = 22.0;
const LARGEST_HAND_CORRECTION: f32 = 0.08;
const HIGHEST_RAISE: f32 = 0.4;
const LARGEST_LOOSE_GRIP: f32 = 0.018;
const GRIP_PASSES: usize = 6;
const GRIP_SLIDE_RATE: f32 = 40.0;
const FASTEST_STRIKE_CORRECTION: f32 = 8.0;
const LONGEST_THROWING_REACH: f32 = 0.36;
const FASTEST_BLADE_AIM: f32 = 16.0;
const LONGEST_LUNGE: f32 = 0.28;
const GETTING_UP_HEADING_RATE: f32 = 9.0;
const HAND_WIDTH_ON_HANDLE: f32 = 0.09;
const ARM_STRETCH: f32 = 0.95;

const BLOCK_DIRECTION: Vec3 = vec3(0.5, 0.8, 0.3);
const PARRY_DIRECTION: Vec3 = vec3(-0.55, 0.8, 0.2);
const THROWING_DIRECTION: Vec3 = vec3(-0.92, 0.3, -0.24);

const FLINCH_SHARES: [(Joint, f32); 10] = [
    (Joint::Neck, 0.75), (Joint::LeftShoulder, 0.7), (Joint::RightShoulder, 0.7), (Joint::LeftElbow, 0.5), (Joint::RightElbow, 0.5),
    (Joint::LeftWrist, 0.35), (Joint::RightWrist, 0.35), (Joint::LeftHand, 0.35), (Joint::RightHand, 0.35), (Joint::Head, 1.25),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyPoints {
    pub head: Vec3,
    pub chest: Vec3,
    pub hips: Vec3,
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpponentPoints {
    pub head: Vec3,
    pub chest: Vec3,
}

impl BodyPoints {
    pub fn as_opponent(&self) -> OpponentPoints {
        OpponentPoints { head: self.head, chest: self.chest }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PuppetFrame {
    pub root_position: Vec3,
    pub root_heading: f32,
    pub bone_rotations: Vec<Quat>,
    pub pelvis_bone: usize,
    pub pelvis_translation: Vec3,
    pub weapons: [Option<WeaponTransform>; 2],
    pub chain: Option<[Vec3; 2]>,
    pub trail: Vec<TrailSample>,
    pub cloth: Vec<ClothStrip>,
    pub points: BodyPoints,
}

#[derive(Clone, Copy, PartialEq)]
struct Action {
    state: FighterState,
    strike: Option<StrikeKind>,
    is_holding_opponent: bool,
}

impl Action {
    fn of(view: &FighterView) -> Self {
        Self {
            state: view.state,
            strike: view.strike.map(|strike| strike.kind),
            is_holding_opponent: view.is_holding_opponent,
        }
    }

    fn takeover_rate(self) -> f32 {
        match self.state {
            FighterState::Strike => 20.0,
            FighterState::Stunned => 22.0,
            FighterState::Throwing | FighterState::Held => 18.0,
            FighterState::GettingUp | FighterState::Victory => 6.0,
            FighterState::Cast => 13.0,
            FighterState::Charging => 16.0,
            FighterState::Lifted => 9.0,
            _ => 10.0,
        }
    }

    fn is_loose(self) -> bool {
        matches!(self.state, FighterState::Fallen | FighterState::Lifted | FighterState::Held)
    }
}

#[derive(Default)]
struct Flinch {
    offset: Vec3,
    speed: Vec3,
    health_after_blow: f32,
    seconds_since_blow: f32,
}

#[derive(Default)]
struct Landing {
    depth: f32,
    speed: f32,
}

struct Encounter<'a> {
    opponent: &'a FighterView,
    points: OpponentPoints,
}

#[derive(Clone, Copy)]
struct Timing {
    seconds: f32,
    fight_seconds: f32,
}

pub struct Puppet {
    fighter: FighterName,
    pub(crate) body: FighterBody,
    moves: Arc<MoveLibrary>,
    pub(crate) weapon: HeldWeapon,
    cloth: Vec<ClothMotion>,
    frame: PuppetFrame,
    view_before: Option<FighterView>,
    root: Vec3,
    correction: Pursuit<Vec3>,
    heading: Pursuit<f32>,
    fight_rate: f32,
    guard_seconds: f32,
    takeover: TakeoverSmoother,
    pub(crate) pose: Pose,
    joint_velocities: [Vec3; JOINT_COUNT],
    flinch: Flinch,
    ragdoll: Option<Ragdoll>,
    footwork: Footwork,
    stride: Stride,
    rush_phase: f32,
    block: Pursuit<f32>,
    parry: Pursuit<f32>,
    duck: Pursuit<f32>,
    victory: Pursuit<f32>,
    grounded: Pursuit<f32>,
    planted: Pursuit<f32>,
    looking: Pursuit<f32>,
    both_hands: Pursuit<f32>,
    right_hand_shift: Pursuit<Vec3>,
    pub(crate) holds_with_second_hand: bool,
    parry_flourish_seconds: f32,
    since_parrying_seconds: f32,
    has_thrown: bool,
    soft: SoftPose,
    settling: Settling,
    since_new_action: f32,
    motion_limits: MotionLimits,
    strike_correction: Vec3,
    settled_direction: Vec3,
    blade_aim: f32,
    blade_target: Vec3,
    above_fight: f32,
    landing: Landing,
    // Turned so far by a flip; whole turns are taken off on the ground.
    flip: Pursuit<f32>,
    pub(crate) pitch: f32,
    held_place: Option<VictimPlace>,
    held_before: Option<HeldMoment>,
    thrower: (f32, f32),
    is_presenting: bool,
    pub(crate) grasp_lock: Pursuit<f32>,
    left_grip_below: Option<Pursuit<f32>>,
    swing_seed: u32,
}

impl Puppet {
    pub fn new(skeleton: Arc<Skeleton>, fighter: FighterName, weapon: Weapon, moves: Arc<MoveLibrary>) -> Result<Self, MotionError> {
        let body = FighterBody::new(skeleton)?;
        let mut puppet = Self {
            fighter,
            frame: PuppetFrame { pelvis_bone: body.pelvis, ..PuppetFrame::default() },
            body,
            moves,
            weapon: HeldWeapon::new(weapon),
            cloth: Vec::new(),
            view_before: None,
            root: Vec3::ZERO,
            correction: Pursuit::default(),
            heading: Pursuit::default(),
            fight_rate: 1.0,
            guard_seconds: 0.0,
            takeover: TakeoverSmoother::new(),
            pose: Pose::ZERO,
            joint_velocities: [Vec3::ZERO; JOINT_COUNT],
            flinch: Flinch::default(),
            ragdoll: None,
            footwork: Footwork::default(),
            stride: Stride::default(),
            rush_phase: 0.0,
            block: Pursuit::default(),
            parry: Pursuit::default(),
            duck: Pursuit::default(),
            victory: Pursuit::default(),
            grounded: Pursuit::default(),
            planted: Pursuit::default(),
            looking: Pursuit::default(),
            both_hands: Pursuit::default(),
            right_hand_shift: Pursuit::default(),
            holds_with_second_hand: false,
            parry_flourish_seconds: 0.0,
            since_parrying_seconds: 0.0,
            has_thrown: false,
            soft: SoftPose::new(),
            settling: Settling::default(),
            since_new_action: 1.0,
            motion_limits: CALM_LIMITS,
            strike_correction: Vec3::ZERO,
            settled_direction: Vec3::Y,
            blade_aim: 0.0,
            blade_target: Vec3::ZERO,
            above_fight: 0.0,
            landing: Landing::default(),
            flip: Pursuit::default(),
            pitch: 0.0,
            held_place: None,
            held_before: None,
            thrower: (0.0, 1.0),
            is_presenting: false,
            grasp_lock: Pursuit::default(),
            left_grip_below: None,
            swing_seed: 0,
        };
        puppet.forget_the_past();
        puppet.show_idle(0.0, Vec3::ZERO, 0.0);
        puppet.forget_the_past();
        Ok(puppet)
    }

    #[cfg(test)]
    pub(crate) fn is_acrobat(&self) -> bool {
        self.personality().jump == JumpStyle::Flip
    }

    fn personality(&self) -> &Personality {
        self.moves.personality(self.fighter)
    }

    fn forget_the_past(&mut self) {
        self.view_before = None;
        self.correction = Pursuit::default();
        self.fight_rate = 1.0;
        self.guard_seconds = self.fighter as usize as f32 * 0.37;
        self.takeover = TakeoverSmoother::new();
        self.soft = SoftPose::new();
        self.settling.forget();
        self.since_new_action = 1.0;
        self.landing = Landing::default();
        self.flip = Pursuit::default();
        self.pitch = 0.0;
        self.held_place = None;
        self.held_before = None;
        self.is_presenting = false;
        self.joint_velocities = [Vec3::ZERO; JOINT_COUNT];
        self.flinch = Flinch::default();
        self.ragdoll = None;
        self.footwork.release();
        self.body.forget_turning();
        self.stride = Stride::default();
        self.rush_phase = 0.0;
        for weight in [&mut self.block, &mut self.parry, &mut self.duck, &mut self.victory, &mut self.grasp_lock] {
            *weight = Pursuit::default();
        }
        for weight in [&mut self.grounded, &mut self.planted, &mut self.looking, &mut self.both_hands] {
            *weight = Pursuit::resting_at(1.0);
        }
        self.parry_flourish_seconds = 0.0;
        self.since_parrying_seconds = f32::INFINITY;
        self.has_thrown = false;
        self.left_grip_below = None;
        self.right_hand_shift = Pursuit::default();
        self.swing_seed = 0x9e37 ^ (self.fighter as u32 + 1).wrapping_mul(0x85eb_ca6b);
        self.cloth = strips_worn_by(self.fighter);
    }

    pub fn choose_weapon(&mut self, weapon: Weapon) {
        self.weapon = HeldWeapon::new(weapon);
        self.left_grip_below = None;
        self.frame.chain = None;
        self.frame.weapons = [None; 2];
    }

    pub fn reset(&mut self, view: &FighterView) {
        self.forget_the_past();
        self.root = vec3(view.x, view.height, 0.0);
        self.heading = Pursuit::resting_at(view.facing * FRAC_PI_2);
        self.view_before = Some(*view);
        self.weapon.rest_in_guard();
        self.animate(Timing { seconds: 0.0, fight_seconds: 0.0 }, view, None);
    }

    pub fn show_idle(&mut self, seconds: f32, position: Vec3, heading: f32) {
        let seconds = usable_seconds(seconds);
        if self.root.distance(position) > 0.02 {
            self.footwork.release();
        }
        self.root = position;
        self.heading = Pursuit::resting_at(heading);
        self.view_before = None;
        self.is_presenting = true;
        self.animate(Timing { seconds, fight_seconds: seconds }, &FighterView::standing(), None);
    }

    pub fn frame(&self) -> &PuppetFrame {
        &self.frame
    }

    pub fn points(&self) -> &BodyPoints {
        &self.frame.points
    }

    pub fn update(&mut self, seconds: f32, view: &FighterView, opponent: &FighterView, opponent_points: OpponentPoints) {
        let Some(before) = self.view_before else {
            return self.reset(view);
        };
        let seconds = usable_seconds(seconds);
        self.fight_rate = view.fight_rate.unwrap_or(self.fight_rate);
        let timing = Timing { seconds, fight_seconds: seconds * self.fight_rate };
        self.notice_blow(&before, view, opponent, timing);
        self.notice_parry(view, opponent, timing);
        self.notice_new_action(&before, view, timing);
        self.move_root(&before, view, opponent, timing);
        self.view_before = Some(*view);
        self.animate(timing, view, Some(Encounter { opponent, points: opponent_points }));
    }

    fn move_root(&mut self, before: &FighterView, view: &FighterView, opponent: &FighterView, timing: Timing) {
        let corrected_by = rollback_correction(before, view, timing.seconds);
        if corrected_by.length() < SNAP_DISTANCE {
            self.correction.position += corrected_by;
        }
        let is_ragdoll = view.state == FighterState::Fallen;
        let is_carried_by_pose = has_height_in_pose(view.state);
        let height = if is_carried_by_pose { 0.0 } else { view.height };
        let fight_position = vec3(view.x, height, 0.0);
        let is_snapping = (fight_position.x + self.correction.position.x - self.root.x).abs() > SNAP_DISTANCE;
        if is_snapping {
            self.correction = Pursuit::default();
            self.footwork.release();
        }
        if is_carried_by_pose {
            self.correction.position.y = 0.0;
        }
        self.correction.follow(Vec3::ZERO, CORRECTION_RATE, timing.seconds);
        let root_before = self.root;
        self.root = fight_position + self.correction.position;
        self.root.y = self.root.y.max(0.0);

        let was_ragdoll = before.state == FighterState::Fallen;
        if is_carried_by_pose != has_height_in_pose(before.state) {
            let rebased = Vec3::Y * ((root_before.y - self.root.y) / self.body.pose_scale);
            self.pose.shift(rebased);
            self.takeover.shift(rebased);
            self.soft.shift(rebased);
        }
        if is_ragdoll && !was_ragdoll {
            self.start_ragdoll(before, view);
        } else if !is_ragdoll {
            self.ragdoll = None;
        }
        let moved = if is_snapping { Vec3::ZERO } else { self.root - root_before };
        if let Some(ragdoll) = &mut self.ragdoll {
            ragdoll.stay_behind(Quat::from_rotation_y(-self.heading.position) * (moved * vec3(1.0, 0.0, 1.0)) / self.body.pose_scale);
        }
        self.advance_strides(view, moved.x, timing.seconds);
        self.advance_jump(before, view, timing);
        let to_opponent = opponent.x - view.x;
        let looks_at = if view.state == FighterState::Strike && to_opponent.abs() > 0.1 { to_opponent.signum() } else { view.facing };
        let wanted_heading = if is_ragdoll { self.heading.position } else { looks_at * FRAC_PI_2 };
        let heading_rate = if view.state == FighterState::GettingUp { GETTING_UP_HEADING_RATE } else { HEADING_RATE };
        self.heading.follow(wanted_heading, heading_rate, timing.seconds);
    }

    fn advance_strides(&mut self, view: &FighterView, moved_x: f32, seconds: f32) {
        let forward_speed = view.speed * view.facing;
        let keeps_stance = view.strike.is_some_and(|strike| !uses_whole_body_clip(strike.spec, Clip::of_strike(strike.spec)));
        let is_stepping = view.is_grounded && (matches!(view.state, FighterState::Stand | FighterState::Stunned) || keeps_stance);
        let wanted = if is_stepping { (forward_speed.abs() / 1.7).min(1.0) } else { 0.0 };
        let walk = self.personality().walk;
        self.stride.weight += (wanted - self.stride.weight) * approach_share(12.0, seconds);
        self.stride.phase = (self.stride.phase + moved_x * view.facing / walk.stride).rem_euclid(1.0);
        self.stride.forward += (forward_speed.clamp(-0.3, 0.3) / 0.3 - self.stride.forward) * approach_share(14.0, seconds);
        self.stride.reach = walk.stride * PLANTED_SHARE / 2.0 / self.body.pose_scale;
        self.stride.walk = walk;
        self.rush_phase = (self.rush_phase + moved_x * view.facing / RUSH_STRIDE_METRES).rem_euclid(1.0);
    }

    // The flip follows from height and lift speed alone, so a corrected fight never turns it twice.
    fn advance_jump(&mut self, before: &FighterView, view: &FighterView, timing: Timing) {
        let has_landed = before.height > 0.0 && view.height <= 0.0 && !has_height_in_pose(before.state) && !has_height_in_pose(view.state);
        let is_heavy = self.personality().jump == JumpStyle::Heavy;
        if has_landed {
            self.landing.speed += before.lift_speed.min(0.0).abs() * if is_heavy { HEAVY_LANDING } else { 1.0 };
        }
        let steps = (timing.fight_seconds / SPRING_STEP_SECONDS).ceil().max(1.0);
        let step_seconds = timing.fight_seconds / steps;
        let Landing { depth, speed } = &mut self.landing;
        for _ in 0..steps as usize {
            *speed -= (*depth * LANDING_STIFFNESS + *speed * LANDING_DAMPING) * step_seconds;
            *depth = (*depth + *speed * step_seconds).max(0.0);
        }

        let mut rate = FLIP_RATE;
        let wanted_turn = if self.is_flipping(view) {
            let progress = (1.0 - view.lift_speed / JUMP_SPEED) * 0.5 * FLIP_ENDS_EARLY;
            let turned = if view.strike.is_some() {
                rate = STRIKING_FLIP_RATE;
                progress.round().clamp(0.0, 1.0)
            } else {
                smooth(progress)
            };
            turned * TAU * (view.speed * view.facing).signum()
        } else {
            0.0
        };
        let whole_turns = ((self.flip.position - wanted_turn) / TAU).round() * TAU;
        self.flip.shift(-whole_turns);
        self.flip.follow(wanted_turn, rate, timing.fight_seconds);
    }

    fn is_flipping(&self, view: &FighterView) -> bool {
        self.personality().jump == JumpStyle::Flip
            && !view.is_grounded
            && view.speed.abs() > FLIP_SPEED
            && matches!(view.state, FighterState::Stand | FighterState::Strike)
    }

    fn start_ragdoll(&mut self, before: &FighterView, view: &FighterView) {
        let scale = self.body.pose_scale;
        let sideways = (self.random_share() - 0.5) * 0.7;
        let fall = Quat::from_rotation_y(-self.heading.position) * vec3(view.speed, 0.0, 0.0) + vec3(sideways, view.lift_speed, 0.0);
        let hit_height = view.path.from[1].max(0.0) + 1.3;
        let push = match before.state {
            FighterState::Held => [Vec3::ZERO; JOINT_COUNT],
            _ => push_from_hit(&self.pose, fall / scale, hit_height),
        };
        self.ragdoll = Some(Ragdoll::new(&self.pose, &self.joint_velocities, push));
    }

    fn random_share(&mut self) -> f32 {
        self.swing_seed ^= self.swing_seed << 13;
        self.swing_seed ^= self.swing_seed >> 17;
        self.swing_seed ^= self.swing_seed << 5;
        (self.swing_seed % 1000) as f32 / 1000.0
    }

    fn notice_blow(&mut self, before: &FighterView, view: &FighterView, opponent: &FighterView, timing: Timing) {
        self.flinch.seconds_since_blow += timing.seconds;
        if self.flinch.seconds_since_blow > BLOW_MEMORY_SECONDS {
            self.flinch.health_after_blow = before.health;
        }
        let damage = self.flinch.health_after_blow.min(before.health) - view.health;
        if damage < SMALLEST_BLOW {
            return;
        }
        self.flinch.health_after_blow = view.health;
        self.flinch.seconds_since_blow = 0.0;
        if view.is_blocking {
            self.flinch.speed.z -= 0.7;
            return;
        }
        let is_pushed_back = (view.x - opponent.x) * view.facing <= 0.0;
        let push = (1.6 + damage * 0.26).min(5.5) * if is_pushed_back { 1.0 } else { -1.0 };
        let sideways = (self.random_share() - 0.5) * 2.4;
        self.flinch.speed += vec3(sideways, -damage.min(20.0) * 0.05, -push);
    }

    fn notice_parry(&mut self, view: &FighterView, opponent: &FighterView, timing: Timing) {
        self.parry_flourish_seconds = (self.parry_flourish_seconds - timing.fight_seconds).max(0.0);
        self.since_parrying_seconds = if view.is_parrying { 0.0 } else { self.since_parrying_seconds + timing.fight_seconds };
        let has_staggered_opponent = opponent.state == FighterState::Stunned && opponent.state_seconds < 0.02;
        if has_staggered_opponent && self.since_parrying_seconds < 0.03 && view.is_blocking {
            self.parry_flourish_seconds = PARRY_FLOURISH_SECONDS;
        }
    }

    fn notice_new_action(&mut self, before: &FighterView, view: &FighterView, timing: Timing) {
        let action = Action::of(view);
        if view.state != FighterState::Throwing {
            self.has_thrown = false;
        } else if view.is_holding_opponent {
            self.has_thrown = true;
        }
        let expected_seconds = before.state_seconds + timing.fight_seconds;
        let has_time_jumped = (view.state_seconds - expected_seconds).abs() > 0.045 && view.state != FighterState::Stand;
        if action != Action::of(before) || has_time_jumped {
            self.takeover.start(action.takeover_rate());
            self.since_new_action = 0.0;
        }
    }

    fn animate(&mut self, timing: Timing, view: &FighterView, encounter: Option<Encounter>) {
        let action = Action::of(view);
        if !view.is_frozen {
            self.guard_seconds += timing.seconds;
        }
        self.follow_weights(timing, view, action);
        let root_turn = Quat::from_rotation_y(self.heading.position);
        let scale = self.body.pose_scale;
        let to_pose = |point: Vec3, root: Vec3| root_turn.inverse() * (point - root) / scale;

        let strike = view.strike.map(|strike| self.strike_moment(view, &strike, encounter.as_ref()));
        let grips_world = encounter.as_ref().and_then(|encounter| self.follow_throw(view, encounter, timing));
        let flip_turn = self.flip.position - (self.flip.position / TAU).round() * TAU;
        self.pitch = self.held_place.map_or(flip_turn, |place| place.pitch);
        let mut pose = if let Some(ragdoll) = &mut self.ragdoll {
            let full_pull = if ragdoll.has_landed { HIPS_PULL_ON_GROUND } else { HIPS_PULL_IN_AIR };
            let pull = full_pull * smooth(ragdoll.seconds / 0.25);
            let pose = ragdoll.update(timing.fight_seconds, pull);
            self.takeover.observe(&pose, timing.fight_seconds);
            pose
        } else {
            let grips = grips_world.map(|grips| grips.map(|grip| to_pose(grip, self.root)));
            let held = self.held_moment(view);
            let moment = Moment {
                state: view.state,
                state_seconds: view.state_seconds,
                guard_seconds: self.guard_seconds,
                power: view.power,
                style: self.weapon.style,
                personality: self.moves.personality(self.fighter),
                strike,
                stride: self.stride,
                block: self.block.position,
                parry: self.parry.position,
                duck: self.duck.position,
                victory: self.victory.position,
                landing_depth: self.landing.depth,
                airborne: (self.root.y > 0.0 && view.state != FighterState::Lifted)
                    .then(|| Airborne { height: self.root.y, climb: (view.lift_speed / JUMP_SPEED).clamp(-1.0, 1.0) }),
                flips: self.is_flipping(view),
                flip_turn,
                rush_phase: self.rush_phase,
                throw: (view.state == FighterState::Throwing).then(|| self.throw_moment(view, grips)),
                held,
            };
            let mut pose = if self.is_presenting {
                emote_pose(&self.personality().emote.moment(self.guard_seconds), self.guard_seconds)
            } else {
                compose_pose(&self.moves, &moment)
            };
            self.takeover.apply(&mut pose, timing.fight_seconds);
            pose
        };
        self.apply_flinch(&mut pose, action, timing.fight_seconds);
        self.aim_weapon(view, strike.as_ref(), &pose, timing.seconds);
        join_hands(&mut pose, self.weapon.style, self.weapon.local_direction(), self.body.pose_scale, self.both_hands.position);
        self.soft.follow(&mut pose, SOFTNESS_RATE, timing.seconds);

        let look_at = if self.is_presenting {
            self.personality().emote.moment(self.guard_seconds).look_point(&pose)
        } else {
            encounter.as_ref().map_or(vec3(0.0, 1.4, 3.0), |encounter| to_pose(encounter.points.head, self.root))
        };
        let flip_looseness = (flip_turn.abs() / TAU * 8.0).min(1.0);
        self.body.apply_pose(
            &pose,
            &PoseOptions {
                look_at: look_at.with_z(look_at.z.max(0.5)),
                look_weight: self.looking.position,
                grounded_weight: self.grounded.position * (1.0 - flip_looseness),
                planted_weight: self.planted.position,
            },
        );
        if let Some(strike) = &strike {
            self.lunge_toward_target(strike);
        }
        if let Some(grips) = grips_world {
            self.bend_toward_grips(grips, root_turn);
        }
        if view.state == FighterState::Held {
            self.hang_in_the_grip(&mut pose, view);
        }
        if action.is_loose() || view.state == FighterState::GettingUp {
            self.body.rise_from_ground(self.root.y);
        }
        let ground = Ground {
            root: self.root,
            root_turn,
            stride: self.stride,
            can_plant: stands_on_feet(view),
        };
        self.footwork.update(&mut self.body, &ground, timing.seconds);
        if let Some(grips) = grips_world {
            self.hold_opponent(grips, root_turn);
        }
        self.follow_blade_target(strike.as_ref(), root_turn, timing.seconds);
        self.settle_body(view, root_turn, timing.seconds);
        self.strike_target(strike.as_ref(), root_turn, timing.seconds);
        self.footwork.keep_planted_feet(&mut self.body, &ground, timing.seconds);
        self.point_blade_at_target(root_turn);
        self.hold_above_ground(root_turn);
        self.keep_second_hand_on_handle(root_turn);
        if let Some(grips) = grips_world {
            self.hold_opponent(grips, root_turn);
        }
        let placed = |point: Vec3| root_turn * point + Vec3::Y * self.above_fight;
        self.settling.notice_feet(Side::BOTH.map(|side| placed(self.body.toe_position(side))));
        if grips_world.is_some() {
            self.settling.notice_grips(Side::BOTH.map(|side| placed(self.body.grip_position(side))));
        }
        self.body.keep_knees_forward();
        self.measure_velocities(&pose, timing.fight_seconds);
        self.pose = pose;
        self.carry_weapon(strike.as_ref(), root_turn, timing.seconds);
        self.write_frame(root_turn, timing.seconds);
    }

    fn follow_weights(&mut self, timing: Timing, view: &FighterView, action: Action) {
        let seconds = timing.seconds;
        let weight = |is_wanted: bool| if is_wanted { 1.0 } else { 0.0 };
        let is_down = matches!(view.state, FighterState::Fallen | FighterState::GettingUp);
        self.block.follow(weight(view.is_blocking), 36.0, seconds);
        let parry = if self.parry_flourish_seconds > 0.0 { 1.0 } else { 0.55 * weight(view.is_parrying) };
        self.parry.follow(parry, if parry > self.parry.position { PARRY_RATE } else { 22.0 }, seconds);
        self.duck.follow(weight(view.is_ducking), DUCK_RATE, seconds);
        self.victory.follow(weight(view.state == FighterState::Victory), 10.0, seconds);
        let grounding_rate = if view.state == FighterState::GettingUp { 6.0 } else { 18.0 };
        self.grounded.follow(weight(!action.is_loose()), grounding_rate, seconds);
        self.planted.follow(weight(stands_on_feet(view)), 18.0, seconds);
        let sees = !is_down && !action.is_loose() && self.pitch.abs() < HIDDEN_PITCH;
        self.looking.follow(weight(sees), if self.pitch == 0.0 { 12.0 } else { 40.0 }, seconds);
        let holds_with_both = !self.is_presenting && matches!(view.state, FighterState::Stand | FighterState::Stunned | FighterState::Strike);
        self.both_hands.follow(weight(holds_with_both), 32.0, seconds);
    }

    fn strike_moment(&self, view: &FighterView, strike: &crate::view::StrikeView, encounter: Option<&Encounter>) -> StrikeMoment {
        let clip = Clip::of_strike(strike.spec);
        let inverse_turn = Quat::from_rotation_y(-self.heading.position);
        let (targets, gap) = encounter.map_or(([Vec3::Z; 3], f32::INFINITY), |encounter| {
            let OpponentPoints { head, chest } = encounter.points;
            let targets = [head, chest.lerp(head, 0.45), chest].map(|point| inverse_turn * (point - self.root) / self.body.pose_scale);
            (targets, (encounter.opponent.x - view.x).abs())
        });
        StrikeMoment {
            clip,
            spec: strike.spec,
            seconds: shown_clip_seconds(strike, &self.moves),
            is_mirrored: is_mirrored_for(self.weapon.style, clip),
            targets,
            gap,
            is_grounded: view.is_grounded,
        }
    }

    fn throw_moment(&self, view: &FighterView, grips: Option<[Vec3; 2]>) -> ThrowMoment {
        let (stage, held_seconds) = if view.is_holding_opponent {
            (ThrowStage::Holding, view.state_seconds)
        } else if self.has_thrown {
            (ThrowStage::FollowingThrough, view.state_seconds - FOLLOW_THROUGH_STARTS + HOLD_SECONDS)
        } else {
            (ThrowStage::Reaching, view.state_seconds - CATCH_SECONDS)
        };
        ThrowMoment { style: self.personality().throw, stage, held_seconds, grips }
    }

    // Both fighters work out where the held body is from the same fight states, so hands and body meet without waiting a frame.
    fn follow_throw(&mut self, view: &FighterView, encounter: &Encounter, timing: Timing) -> Option<[Vec3; 2]> {
        let opponent = encounter.opponent;
        let is_holding = view.is_holding_opponent && opponent.state == FighterState::Held;
        let is_held = view.state == FighterState::Held && opponent.is_holding_opponent;
        let place = |style: ThrowStyle, thrower: &FighterView, held: &FighterView| VictimPlace::at(style, view.state_seconds, grab_gap(thrower, held));
        self.held_place = is_held.then(|| place(self.moves.personality(opponent.name).throw, opponent, view));
        self.thrower = (opponent.x, opponent.facing);
        if !is_held {
            self.held_before = None;
        }
        let wanted_lock = if is_holding { 1.0 } else { 0.0 };
        self.grasp_lock.follow(wanted_lock, 30.0, timing.seconds);
        if !is_holding {
            return None;
        }
        self.grasp_lock.position = self.grasp_lock.position.max(smooth(view.state_seconds / CAUGHT_SECONDS));
        Some(place(self.personality().throw, view, opponent).grips(vec3(view.x, 0.0, 0.0), view.facing))
    }

    // The hips of a held body follow the thrower's path; the shown pose is carried along instead of trailing behind it.
    fn held_moment(&mut self, view: &FighterView) -> Option<HeldMoment> {
        let place = self.held_place.filter(|_| view.state == FighterState::Held)?;
        let hips = self.held_hips(&place) / self.body.pose_scale;
        let moment = HeldMoment { seconds: view.state_seconds, hips, pitch: place.pitch };
        if let Some(before) = self.held_before.replace(moment) {
            let turned = (moment.pitch - before.pitch + PI).rem_euclid(TAU) - PI;
            self.soft.carry(before.hips, hips, turned);
        }
        Some(moment)
    }

    fn held_hips(&self, place: &VictimPlace) -> Vec3 {
        let (thrower_x, thrower_facing) = self.thrower;
        let world = vec3(thrower_x + thrower_facing * place.distance, place.height, 0.0);
        Quat::from_rotation_y(-self.heading.position) * (world - self.root)
    }

    fn hang_in_the_grip(&mut self, pose: &mut Pose, view: &FighterView) {
        let Some(place) = self.held_place else {
            return;
        };
        let shift = (self.held_hips(&place) - self.body.pelvis_position) * smooth(view.state_seconds / CAUGHT_SECONDS);
        self.body.pelvis_position += shift;
        self.body.place_bones();
        pose.shift(shift / self.body.pose_scale);
    }

    // The thrower goes down with the body when the arms are too short to hold on.
    fn bend_toward_grips(&mut self, grips: [Vec3; 2], root_turn: Quat) {
        let missing = Side::BOTH.map(|side| {
            let shoulder = self.body.shoulder_position(side);
            let away = root_turn.inverse() * (grips[side.index()] - self.root) - shoulder;
            away - away.clamp_length_max(self.body.arm_reach(side) * ARM_STRETCH)
        });
        let farthest = if missing[0].length_squared() > missing[1].length_squared() { missing[0] } else { missing[1] };
        self.body.pelvis_position += (farthest * vec3(0.0, 1.0, 1.0)).clamp_length_max(LONGEST_THROWING_REACH) * self.grasp_lock.position;
        self.body.place_bones();
    }

    fn hold_opponent(&mut self, grips: [Vec3; 2], root_turn: Quat) {
        for (side, grip) in Side::BOTH.into_iter().zip(grips) {
            let held_point = root_turn.inverse() * (grip - self.root);
            let toward_shoulder = (self.body.shoulder_position(side) - held_point).normalize_or_zero();
            let fist = held_point + toward_shoulder * FIST_FROM_BODY;
            let reached = self.body.grip_position(side).lerp(fist, self.grasp_lock.position);
            self.body.move_hand(side, reached);
        }
    }

    fn apply_flinch(&mut self, pose: &mut Pose, action: Action, fight_seconds: f32) {
        let Flinch { offset, speed, .. } = &mut self.flinch;
        let steps = (fight_seconds / SPRING_STEP_SECONDS).ceil().max(1.0);
        let step_seconds = fight_seconds / steps;
        for _ in 0..steps as usize {
            *speed = (*speed - *offset * (FLINCH_STIFFNESS * step_seconds)) * (-FLINCH_DAMPING * step_seconds).exp();
            *offset = (*offset + *speed * step_seconds).clamp_length_max(0.42);
        }
        if offset.length_squared() < 1e-8 || action.state == FighterState::Fallen {
            return;
        }
        if action.state != FighterState::GettingUp && !action.is_loose() {
            lower_body(pose, offset.length() * 0.22, 0.0);
        }
        for (joint, share) in FLINCH_SHARES {
            pose[joint] += *offset * share;
        }
    }

    // Leans the hips toward the opponent when the striking limb would fall short.
    fn lunge_toward_target(&mut self, strike: &StrikeMoment) {
        let aim = strike.aim_weight(&self.moves);
        if aim < 0.005 {
            return;
        }
        let target = strike.target() * self.body.pose_scale;
        let (from, reach) = match (strike.spec.uses_weapon, strike.limb()) {
            (true, _) => (self.body.grip_position(Side::Right), self.weapon.style.edge[1]),
            (false, StrikingLimb::Hand(side)) => (self.body.shoulder_position(side), self.body.arm_reach(side) + FIST_RADIUS),
            (false, StrikingLimb::Foot(side)) => (self.body.hip_position(side), self.body.leg_length() + FIST_RADIUS),
        };
        let level = (target - from) * vec3(1.0, 0.0, 1.0);
        let rise = target.y - from.y;
        let missing = level.length() - (reach * reach - rise * rise).max(0.0).sqrt();
        self.body.pelvis_position += level.normalize_or_zero() * (missing.clamp(0.0, LONGEST_LUNGE) * aim);
        self.body.place_bones();
    }

    fn follow_blade_target(&mut self, strike: Option<&StrikeMoment>, root_turn: Quat, seconds: f32) {
        let strike = strike.filter(|strike| strike.spec.uses_weapon);
        let aim = strike.map_or(0.0, |strike| strike.aim_weight(&self.moves));
        self.blade_aim += (aim - self.blade_aim).clamp(-FASTEST_BLADE_AIM * seconds, FASTEST_BLADE_AIM * seconds);
        if let Some(strike) = strike {
            let grip = self.body.grip_position(Side::Right);
            let target = strike.nearest_target(grip / self.body.pose_scale) * self.body.pose_scale;
            self.blade_target = self.root + root_turn * target;
        }
    }

    // The blade meets the body when the blow takes the health.
    fn point_blade_at_target(&mut self, root_turn: Quat) {
        if !self.weapon.style.is_held() {
            return;
        }
        let toward_target = (self.blade_target - self.world_grips(root_turn)[1]).normalize_or(self.settled_direction);
        self.weapon.world_direction = self.settled_direction.lerp(toward_target, self.blade_aim).normalize_or(self.settled_direction);
    }

    // Whatever the smoothing before it did, a blow meets the body when it takes the health.
    fn strike_target(&mut self, strike: Option<&StrikeMoment>, root_turn: Quat, seconds: f32) {
        let Some(strike) = strike.filter(|strike| !strike.spec.uses_weapon) else {
            self.strike_correction = Vec3::ZERO;
            return;
        };
        let aim = strike.aim_weight(&self.moves);
        let limb = strike.limb();
        let (end, thickness) = match limb {
            StrikingLimb::Hand(side) => (self.body.grip_position(side), FIST_RADIUS),
            StrikingLimb::Foot(side) => (self.body.toe_position(side), FOOT_THICKNESS),
        };
        let target = strike.nearest_target(end / self.body.pose_scale) * self.body.pose_scale;
        let missing = target - end;
        let wanted = missing.normalize_or_zero() * ((missing.length() - thickness) * aim);
        self.strike_correction += (wanted - self.strike_correction).clamp_length_max(FASTEST_STRIKE_CORRECTION * seconds);
        if self.strike_correction.length() < 1e-4 {
            return;
        }
        let end = match limb {
            StrikingLimb::Hand(side) => {
                self.body.move_hand(side, end + self.strike_correction);
                self.body.grip_position(side)
            }
            StrikingLimb::Foot(side) => {
                self.body.move_foot(side, self.body.ankle_position(side) + self.strike_correction);
                self.body.toe_position(side)
            }
        };
        self.settling.notice_strike(limb, root_turn * end + Vec3::Y * self.above_fight, seconds);
    }

    fn aim_weapon(&mut self, view: &FighterView, strike: Option<&StrikeMoment>, pose: &Pose, seconds: f32) {
        if !self.weapon.style.is_held() {
            return;
        }
        if self.is_presenting {
            let direction = self.personality().emote.moment(self.guard_seconds).weapon_direction();
            return self.weapon.turn_toward(direction, 24.0, seconds);
        }
        let swing = strike.filter(|strike| strike.spec.uses_weapon);
        let (wanted, rate) = if let Some(strike) = swing {
            let direction = swing_direction(strike.clip, strike.seconds - self.moves.impact_seconds(strike.clip));
            let mirror = if strike.is_mirrored { vec3(-1.0, 1.0, 1.0) } else { Vec3::ONE };
            let toward_target = (strike.target() - pose[Joint::RightWrist]).normalize_or(Vec3::Z);
            ((direction * mirror).lerp(toward_target, strike.aim_weight(&self.moves)), 90.0)
        } else {
            match view.state {
                FighterState::Fallen => ((pose[Joint::RightWrist] - pose[Joint::RightElbow]).normalize_or(Vec3::Z), 16.0),
                FighterState::Victory => (self.personality().victory.weapon_direction(), 26.0),
                FighterState::Throwing => (THROWING_DIRECTION.normalize(), 26.0),
                _ => {
                    let guarded = self.weapon.style.guard_direction.lerp(BLOCK_DIRECTION.normalize(), self.block.position);
                    (guarded.lerp(PARRY_DIRECTION.normalize(), self.parry.position), 26.0 + 40.0 * self.parry.position)
                }
            }
        };
        self.weapon.turn_toward(wanted, rate, seconds);
    }

    fn settle_body(&mut self, view: &FighterView, root_turn: Quat, seconds: f32) {
        use FighterState::*;
        let is_lively = matches!(view.state, Strike | Fallen | Lifted | Throwing | Held | Stunned) || !view.is_grounded;
        let mut limits = if is_lively { LIVELY_LIMITS } else { CALM_LIMITS };
        self.since_new_action += seconds;
        if self.since_new_action < NEW_ACTION_SECONDS {
            limits.acceleration = TAKEOVER_ACCELERATION;
            limits.pelvis_acceleration = TAKEOVER_ACCELERATION;
            limits.trunk_acceleration = TAKEOVER_TRUNK_ACCELERATION;
        }
        let height_in_fight = if view.state == Held { 0.0 } else { view.height };
        let above_fight = self.root.y - height_in_fight;
        self.above_fight = above_fight;
        if view.state == Held && view.state_seconds > CAUGHT_SECONDS {
            limits = CARRIED_LIMITS;
        }
        self.motion_limits = limits;
        let shape = self.settling.follow_body(&self.body.shape(root_turn, above_fight), &limits, seconds);
        self.body.take_shape(&shape, root_turn, above_fight);
        if Action::of(view).is_loose() || view.state == GettingUp {
            self.body.rise_from_ground(self.root.y);
        }
        self.hold_weapon(root_turn, seconds);
        let lifted = Vec3::Y * above_fight;
        let left = self.settling.follow_left_grip(root_turn * self.body.grip_position(Side::Left) + lifted, &limits, seconds);
        self.body.move_hand(Side::Left, root_turn.inverse() * (left - lifted));
        let wanted = self.body.settled_limbs(&limits, root_turn, self.root.y, seconds);
        self.body.take_limb_turns(&wanted, root_turn);
    }

    fn measure_velocities(&mut self, pose: &Pose, fight_seconds: f32) {
        if fight_seconds < 1e-3 {
            return;
        }
        for (velocity, (now, before)) in self.joint_velocities.iter_mut().zip(pose.0.iter().zip(&self.pose.0)) {
            *velocity = (*now - *before) / fight_seconds;
        }
    }

    fn world_grips(&self, root_turn: Quat) -> [Vec3; 2] {
        Side::BOTH.map(|side| self.root + root_turn * self.body.grip_position(side))
    }

    fn hold_weapon(&mut self, root_turn: Quat, seconds: f32) {
        if !self.weapon.style.is_held() {
            return;
        }
        let wanted = self.weapon.clear_direction(self.weapon.wanted_direction(root_turn, self.pitch), self.world_grips(root_turn), root_turn);
        self.settled_direction = self.settling.follow_weapon(wanted, &self.motion_limits, seconds);
        self.point_blade_at_target(root_turn);
        self.hold_above_ground(root_turn);
        self.join_hands_on_handle(root_turn, seconds);
    }

    // After an abrupt change the second hand lets go of the handle until its arm has caught up.
    fn keep_second_hand_on_handle(&mut self, root_turn: Quat) {
        self.holds_with_second_hand = false;
        let Some(below) = self.left_grip_below.filter(|_| self.both_hands.position > 0.005).map(|slide| slide.position) else {
            return;
        };
        let handle_down = root_turn.inverse() * -self.weapon.world_direction;
        let left = self.body.grip_position(Side::Left);
        let gap = self.body.grip_position(Side::Right) + handle_down * below - left;
        let nearness = 1.0 - smooth(gap.length() / LARGEST_HAND_CORRECTION);
        let correction = gap * (nearness * self.both_hands.position);
        self.body.move_hand(Side::Left, left + correction);
        let still_missing = (left + gap).distance(self.body.grip_position(Side::Left));
        self.holds_with_second_hand = self.both_hands.position > 0.98 && still_missing < LARGEST_LOOSE_GRIP;
    }

    fn hold_above_ground(&mut self, root_turn: Quat) {
        self.weapon.world_direction = self.weapon.clear_direction(self.weapon.world_direction, self.world_grips(root_turn), root_turn);
        let holding: &[Side] = if self.weapon.style.carry == Carry::Pair { &Side::BOTH } else { &[Side::Right] };
        for &side in holding {
            let missing = self.weapon.missing_height(self.world_grips(root_turn)[side.index()], root_turn);
            if missing > 0.0 {
                let raised = self.body.grip_position(side) + Vec3::Y * missing.min(HIGHEST_RAISE);
                self.body.move_hand(side, raised);
            }
        }
    }

    fn join_hands_on_handle(&mut self, root_turn: Quat, seconds: f32) {
        if let Some(second_grip_below) = self.weapon.style.second_grip_below()
            && self.both_hands.position > 0.005
        {
            self.grip_with_both_hands(root_turn.inverse() * -self.weapon.world_direction, second_grip_below, seconds);
        }
    }

    fn carry_weapon(&mut self, strike: Option<&StrikeMoment>, root_turn: Quat, seconds: f32) {
        let is_swinging = strike.is_some_and(|strike| {
            strike.spec.uses_weapon && (strike.seconds - self.moves.impact_seconds(strike.clip)).abs() < SHOWN_SWING_SECONDS
        });
        let moment = WeaponMoment {
            grips: self.world_grips(root_turn),
            root_turn,
            is_swinging,
            strikes_with_left: strike.is_some_and(|strike| strike.limb() == StrikingLimb::Hand(Side::Left)),
        };
        self.weapon.update(seconds, &moment);
    }

    // The left hand slides along the handle when its arm is too short; if that is not enough both hands move toward it.
    fn grip_with_both_hands(&mut self, handle_down: Vec3, usual_below: f32, seconds: f32) {
        let weight = self.both_hands.position;
        let shoulder = self.body.shoulder_position(Side::Left);
        let reach = self.body.arm_reach(Side::Left) * ARM_STRETCH;
        let right = self.body.grip_position(Side::Right);
        let wanted_below = reachable_grip(right, handle_down, shoulder, reach, usual_below);
        let slide = self.left_grip_below.get_or_insert(Pursuit::resting_at(wanted_below));
        let below = slide.follow(wanted_below, GRIP_SLIDE_RATE, seconds).clamp(HAND_WIDTH_ON_HANDLE, usual_below);
        let mut held_right = right;
        for _ in 0..GRIP_PASSES {
            let left = held_right + handle_down * below;
            held_right += self.body.within_reach(Side::Left, left) - left;
            held_right = self.body.within_reach(Side::Right, held_right);
        }
        let right = right + self.right_hand_shift.follow((held_right - right) * weight, GRIP_SLIDE_RATE, seconds);
        self.body.move_hand(Side::Right, right);
        let left = self.body.grip_position(Side::Left).lerp(right + handle_down * below, weight);
        self.body.move_hand(Side::Left, left);
    }

    fn write_frame(&mut self, root_turn: Quat, seconds: f32) {
        let root = self.root;
        let to_world = |point: Vec3| root + root_turn * point;
        let wind_x = -self.heading.position.sin() * WIND_STRENGTH;
        self.frame.cloth.clear();
        for cloth in &mut self.cloth {
            let tied_to = match cloth.tied_at.region {
                Region::Head => self.body.head_position(),
                _ => self.body.pelvis_position,
            };
            let anchor = tied_to + self.body.region(cloth.tied_at.region) * cloth.tied_at.offset;
            cloth.update(to_world(anchor), seconds, wind_x);
            self.frame.cloth.push(cloth.strip());
        }
        self.body.write_local_rotations(&mut self.frame.bone_rotations);
        self.frame.root_position = root;
        self.frame.root_heading = self.heading.position;
        self.frame.pelvis_translation = self.body.pelvis_translation();
        self.frame.weapons = self.weapon.transforms;
        self.frame.chain = self.weapon.chain;
        self.frame.trail.clear();
        self.frame.trail.extend(&self.weapon.trail);
        let head = self.body.head_position() + self.body.region(Region::Head) * vec3(0.0, 0.06, 0.02);
        self.frame.points = BodyPoints {
            head: to_world(head),
            chest: to_world(self.body.chest_position()),
            hips: to_world(self.body.pelvis_position),
            hands: Side::BOTH.map(|side| to_world(self.body.grip_position(side))),
            feet: Side::BOTH.map(|side| to_world(self.body.toe_position(side))),
        };
    }
}

fn usable_seconds(seconds: f32) -> f32 {
    if seconds.is_finite() { seconds.clamp(0.0, LONGEST_FRAME_SECONDS) } else { 0.0 }
}

// A lying or held body carries its height in the pose, so the root stays on the ground.
fn has_height_in_pose(state: FighterState) -> bool {
    matches!(state, FighterState::Fallen | FighterState::Held)
}

// The fight moves the held body in a straight line from the distance at the grab, so that distance can be read back.
fn grab_gap(thrower: &FighterView, held: &FighterView) -> f32 {
    let moved = (held.state_seconds / THROWN_FROM_TOP_SECONDS).clamp(0.0, 0.8);
    let gap = (held.x - thrower.x).abs();
    ((gap - THROWN_FROM_TOP_GAP * moved) / (1.0 - moved)).clamp(0.4, 1.0)
}

fn stands_on_feet(view: &FighterView) -> bool {
    use FighterState::*;
    view.is_grounded && matches!(view.state, Stand | Strike | Stunned | Cast | Super | Victory | Throwing)
}

// How far the fight moved its own past: the shown position keeps this offset and lets it fade.
fn rollback_correction(before: &FighterView, view: &FighterView, seconds: f32) -> Vec3 {
    let (old, new) = (before.path, view.path);
    if old.is_teleport && old.to == new.from {
        return vec3(old.from[0] - old.to[0], old.from[1] - old.to[1], 0.0);
    }
    if old.from == new.from && old.to == new.to || old.to == new.from {
        return Vec3::ZERO;
    }
    let ticks_passed = (seconds * TICKS_PER_SECOND + old.share - new.share).round();
    let correction = |axis: usize| {
        let tick_step = old.to[axis] - old.from[axis];
        if ticks_passed < 1.0 {
            return old.from[axis] + tick_step * new.share - (new.from[axis] + (new.to[axis] - new.from[axis]) * new.share);
        }
        let skipped_ticks = ticks_passed - 1.0;
        let missing = old.to[axis] + tick_step * skipped_ticks - new.from[axis];
        let unsure = (0.03 + tick_step.abs()) * skipped_ticks;
        missing.signum() * (missing.abs() - unsure).max(0.0)
    };
    vec3(correction(0), correction(1), 0.0)
}

// The other hand slides along the handle when the arm is too short for its usual place.
fn reachable_grip(right: Vec3, handle_down: Vec3, shoulder: Vec3, reach: f32, wanted_below: f32) -> f32 {
    let nearest = (shoulder - right).dot(handle_down);
    let distance = (right + handle_down * nearest).distance(shoulder);
    let half_span = (reach * reach - distance * distance).max(0.0).sqrt();
    let (closest_below, farthest_below) = (nearest - half_span, nearest + half_span);
    wanted_below.clamp(closest_below, farthest_below).clamp(HAND_WIDTH_ON_HANDLE, wanted_below)
}
