use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use fight_core::fighter::ARENA_RADIUS_UM;
use fight_core::{FighterName, FighterState, HitZone, StrikeKind, Weapon};
use glam::{Quat, Vec3, vec3};

use crate::body::{FighterBody, Forearm, Ground, PoseOptions, Region};
use crate::casts::pose_keyed_cast;
use crate::choreography::{Airborne, Moment, compose_pose, join_hands};
use crate::cloth::{ClothMotion, ClothStrip, strips_worn_by};
use crate::error::MotionError;
use crate::evasion::{Evasion, trunk_turn};
use crate::falling::{FallGuide, FallPlan, STAYS_LYING, knockdown_plan};
use crate::filters::{Pursuit, SoftPose, TakeoverSmoother, shortest_angle, smooth, spring_steps};
use crate::finishing::finish_of;
use crate::flinch::Flinch;
use crate::footwork::{CLEAR_OF_GROUND, Footing, Footwork};
use crate::gait::{Gait, Movement};
use crate::gestures::tossing_side;
use crate::held_weapon::{HeldWeapon, TrailSample, WeaponMoment, WeaponTransform};
use crate::joints::{JOINT_COUNT, Joint, Pose, Side};
use crate::limb_pace::Pace;
use crate::liveliness::enliven;
use crate::moves::{Clip, MoveLibrary, StrikingLimb};
use crate::ragdoll::{Blow, Ragdoll, push_from_hit};
use crate::settling::{MotionLimits, Settling};
use crate::skeleton::Skeleton;
use crate::strike_motion::{FIST_RADIUS, FOOT_THICKNESS, StrikeMoment, is_mirrored_for, shown_clip_seconds};
use crate::personality::{JumpStyle, Personality, ThrowStyle, emote_pose};
use crate::throwing::{CATCH_SECONDS, CAUGHT_SECONDS, FOLLOW_THROUGH_STARTS, HOLD_SECONDS, HeldMoment, ThrowMoment, ThrowStage, Thrower, VictimPlace};
use crate::view::FighterView;
use crate::weapon_style::{Carry, swing_direction, uses_whole_body_clip};

const LEVEL: Vec3 = vec3(1.0, 0.0, 1.0);
const TICKS_PER_SECOND: f32 = 60.0;
const LONGEST_FRAME_SECONDS: f32 = 0.25;
const SNAP_DISTANCE: f32 = 0.8;
const CORRECTION_RATE: f32 = 50.0;
// A body that starts or stops at once in the fight is shown to get going and to brake.
const GATHERING_SPEED_RATE: f32 = 18.0;
const FARTHEST_BEHIND_THE_FIGHT: f32 = 0.15;
const HEADING_RATE: f32 = 26.0;
const SOFTNESS_RATE: f32 = 84.0;
const DUCK_RATE: f32 = 43.0;
const PARRY_RATE: f32 = 80.0;
const PARRY_FLOURISH_SECONDS: f32 = 0.28;
const RUSH_STRIDE_METRES: f32 = 1.9;
const WIND_STRENGTH: f32 = 5.0;
const BLOCKED_PUSH: f32 = 0.9;
const LIGHTEST_PUSH: f32 = 1.3;
const PUSH_PER_DAMAGE: f32 = 0.32;
const HARDEST_PUSH: f32 = 6.8;
const SMALLEST_BLOW: f32 = 0.5;
const BLOW_MEMORY_SECONDS: f32 = 0.25;
const SHOWN_SWING_SECONDS: f32 = 0.17;
const JUMP_SPEED: f32 = 4.7;
const SLOWEST_EVASION: f32 = 1.5;
const FLIP_SPEED: f32 = 1.0;
const FLIP_ENDS_EARLY: f32 = 1.12;
const FLIP_RATE: f32 = 60.0;
const STRIKING_FLIP_RATE: f32 = 26.0;
const FASTEST_RISE: f32 = 4.0;
const LOWERING_SPEED: f32 = 1.6;
const RISE_ACCELERATION: f32 = 80.0;
const DEEPEST_IN_GROUND: f32 = 0.049;
const RISES_AHEAD_SECONDS: f32 = 0.015;
const HIGHEST_STANDING_ROOT: f32 = 0.002;
const HIDDEN_TIP: f32 = 0.35;
const LANDING_STIFFNESS: f32 = 200.0;
const LANDING_DAMPING: f32 = 23.0;
const HEAVY_LANDING: f32 = 1.7;
// While a new action takes over.
const TAKEOVER_ACCELERATION: f32 = 50.0;
const TAKEOVER_TRUNK_ACCELERATION: f32 = 55.0;
// The recorded rolls and flips are smooth but fast; lagging behind them would bend them out of shape.
const DODGE_FADE_RATE: f32 = 60.0;
const DODGE_TAKEOVER_ACCELERATION: f32 = 105.0;
// The second hand hurries back to the handle.
const HANDLE_FADE_RATE: f32 = 80.0;
const CALM_LIMITS: MotionLimits = MotionLimits { fade_rate: 20.0, acceleration: 105.0, speed: 9.0, pelvis_acceleration: 63.0, trunk_acceleration: 110.0, trunk_speed: 16.0, swivel_speed: 14.0 };
const LIVELY_LIMITS: MotionLimits = MotionLimits { fade_rate: 20.0, acceleration: 700.0, speed: 26.0, pelvis_acceleration: 420.0, trunk_acceleration: 500.0, trunk_speed: 32.0, swivel_speed: 28.0 };
// A weapon goes from behind the back to the target in 50 ms.
const STRIKING_LIMITS: MotionLimits = MotionLimits { fade_rate: 26.0, acceleration: 900.0, speed: 26.0, ..LIVELY_LIMITS };
// A held body goes where the hands of its thrower are.
const CARRIED_LIMITS: MotionLimits = MotionLimits { fade_rate: 20.0, acceleration: 6000.0, speed: 60.0, pelvis_acceleration: 6000.0, trunk_acceleration: 6000.0, trunk_speed: 90.0, swivel_speed: 28.0 };
const FOLDS_UP_WITH: f32 = 72.0;
const FOLDS_IN_A_THROW_WITH: f32 = 2000.0;
const TAKEOVER_CHANGE_EACH_FRAME: f32 = 1.9;
const FASTEST_CALM_LIMB: f32 = 11.5;
const LOWEST_EMPTY_HAND: f32 = 0.05;
// A weapon that touches the ground moves this far in the hand.
const SLIDES_THROUGH_HAND: f32 = 0.015;
const RAISING_PASSES: usize = 3;
const AFTER_ROLL_TAKEOVER_RATE: f32 = 20.0;
const NEW_ACTION_SECONDS: f32 = 0.055;
const FIST_FROM_BODY: f32 = 0.08;
const THROWN_FROM_TOP_SECONDS: f32 = 0.42;
const THROWN_FROM_TOP_GAP: f32 = 0.15;
const WEARY_BELOW_HEALTH: f32 = 45.0;
// A health of 25 and of about 11.
const LIMPS_ABOVE_WEARINESS: f32 = 0.42;
const LIMPS_FULLY_AT_WEARINESS: f32 = 0.85;
const WEARY_LIMP: f32 = 0.6;
const GAZE_RATE: f32 = 18.0;
// How far the head turns aside and nods, for each metre ahead.
const WIDEST_GAZE: f32 = 2.1;
const STEEPEST_GAZE: f32 = 0.75;
// Hips below this lie already, such as after a throw.
const LYING_HIPS: f32 = 0.5;
// While friends of the beaten fighter still stand, the finish hurries.
// Metres the fight itself still moves a beaten fighter.
const PUSHED_FURTHER: f32 = 0.45;
const LETS_GO_BELOW: f32 = 0.42;
const EARLIEST_LETTING_GO: f32 = 0.45;
const LATEST_LETTING_GO: f32 = 1.6;
const HURRIED_FINISH: f32 = 1.3;
const HIGHEST_RAISE: f32 = 0.4;
const REACHES_FOR_THE_HANDLE: f32 = 0.5;
const LARGEST_LOOSE_GRIP: f32 = 0.018;
const GRIP_PASSES: usize = 12;
const GRIP_SLIDE_RATE: f32 = 70.0;
const FASTEST_STRIKE_CORRECTION: f32 = 8.0;
const LONGEST_THROWING_REACH: f32 = 0.68;
// A hand closer to its shoulder than this has no room for its elbow.
const CLOSEST_THROWING_REACH: f32 = 0.3;
const FARTHEST_GRIP_SHIFT: f32 = 0.33;
const FASTEST_BLADE_AIM: f32 = 16.0;
const LONGEST_LUNGE: f32 = 0.34;
// An arm with a weapon stretches this far when the lunge is not enough.
const LONGEST_STRETCH_TO_THE_TARGET: f32 = 0.12;
const WIDEST_AIM: f32 = 0.9;
const GETTING_UP_HEADING_RATE: f32 = 9.0;
const STAYS_DOWN_SECONDS: f32 = 0.3;
const HAND_WIDTH_ON_HANDLE: f32 = 0.09;
const ARM_STRETCH: f32 = 0.95;
const CASTING_ARM_SHARE: f32 = 0.6;

const BLOCK_DIRECTION: Vec3 = vec3(0.5, 0.8, 0.3);
const PARRY_DIRECTION: Vec3 = vec3(-0.55, 0.8, 0.2);
const THROWING_DIRECTION: Vec3 = vec3(-0.92, 0.3, -0.24);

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
    pub hips: Vec3,
}

impl BodyPoints {
    pub fn as_opponent(&self) -> OpponentPoints {
        OpponentPoints { head: self.head, chest: self.chest, hips: self.hips }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PuppetFrame {
    // Which of `points.hands` throws the tools: 0 left, 1 right.
    pub tossing_hand: usize,
    pub root_position: Vec3,
    pub root_heading: f32,
    pub bone_rotations: Vec<Quat>,
    pub pelvis_bone: usize,
    pub pelvis_translation: Vec3,
    pub weapons: [Option<WeaponTransform>; 2],
    pub chain: Option<[Vec3; 2]>,
    // A whip or a chain from the end of its handle to its tip.
    pub lash: Vec<Vec3>,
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
            FighterState::Dodging => 26.0,
            FighterState::Tossing | FighterState::Protecting => 20.0,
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

// Who struck the last blow. The last defeat of a round has all the time it needs.
#[derive(Clone, Copy, PartialEq)]
pub struct Defeat {
    pub winner: FighterName,
    pub ends_the_round: bool,
}

impl Defeat {
    pub fn playback_speed(self) -> f32 {
        if self.ends_the_round { 1.0 } else { HURRIED_FINISH }
    }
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
    trailing: Pursuit<Vec3>,
    fight_velocity: Vec3,
    heading: Pursuit<f32>,
    fight_rate: f32,
    guard_seconds: f32,
    takeover: TakeoverSmoother,
    pub(crate) pose: Pose,
    joint_velocities: [Vec3; JOINT_COUNT],
    flinch: Flinch,
    health_after_blow: f32,
    since_blow_seconds: f32,
    ragdoll: Option<Ragdoll>,
    last_zone: HitZone,
    defeat: Option<Defeat>,
    follows_finish: bool,
    closes_the_round: bool,
    closing_seconds: f32,
    footwork: Footwork,
    gait: Gait,
    rush_phase: f32,
    block: Pursuit<f32>,
    parry: Pursuit<f32>,
    duck: Pursuit<f32>,
    victory: Pursuit<f32>,
    weariness: Pursuit<f32>,
    gaze: Pursuit<Vec3>,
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
    settled_direction: Vec3,
    blade_aim: f32,
    blade_target: Vec3,
    striking_side: Side,
    above_fight: f32,
    raised: f32,
    lifted_joints: f32,
    holding_before: Option<VictimPlace>,
    rising: f32,
    missing_before: f32,
    landing: Landing,
    // Turned so far by a flip; whole turns are taken off on the ground.
    flip: Pursuit<f32>,
    flip_axis: Vec3,
    // How far the whole body is turned away from standing upright.
    tipped: Quat,
    evading: Vec3,
    lies_on_front: bool,
    held_place: Option<VictimPlace>,
    held_before: Option<HeldMoment>,
    thrower: Thrower,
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
            trailing: Pursuit::default(),
            fight_velocity: Vec3::ZERO,
            heading: Pursuit::default(),
            fight_rate: 1.0,
            guard_seconds: 0.0,
            takeover: TakeoverSmoother::new(),
            pose: Pose::ZERO,
            joint_velocities: [Vec3::ZERO; JOINT_COUNT],
            flinch: Flinch::default(),
            health_after_blow: 0.0,
            since_blow_seconds: 0.0,
            ragdoll: None,
            last_zone: HitZone::Body,
            defeat: None,
            follows_finish: false,
            closes_the_round: false,
            closing_seconds: 0.0,
            footwork: Footwork::default(),
            gait: Gait::default(),
            rush_phase: 0.0,
            block: Pursuit::default(),
            parry: Pursuit::default(),
            duck: Pursuit::default(),
            victory: Pursuit::default(),
            weariness: Pursuit::default(),
            gaze: Pursuit::default(),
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
            settled_direction: Vec3::Y,
            blade_aim: 0.0,
            blade_target: Vec3::ZERO,
            striking_side: Side::Right,
            above_fight: 0.0,
            raised: 0.0,
            lifted_joints: 0.0,
            holding_before: None,
            rising: 0.0,
            missing_before: 0.0,
            landing: Landing::default(),
            flip: Pursuit::default(),
            flip_axis: Vec3::X,
            tipped: Quat::IDENTITY,
            evading: Vec3::NEG_Z,
            lies_on_front: false,
            held_place: None,
            held_before: None,
            thrower: Thrower { spot: Vec3::ZERO, forward: Vec3::Z },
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
        self.trailing = Pursuit::default();
        self.fight_velocity = Vec3::ZERO;
        self.fight_rate = 1.0;
        self.guard_seconds = self.fighter as usize as f32 * 0.37;
        self.takeover = TakeoverSmoother::new();
        self.soft = SoftPose::new();
        self.settling.forget();
        self.since_new_action = 1.0;
        self.landing = Landing::default();
        self.raised = 0.0;
        self.lifted_joints = 0.0;
        self.rising = 0.0;
        self.missing_before = 0.0;
        self.flip = Pursuit::default();
        self.tipped = Quat::IDENTITY;
        self.held_place = None;
        self.held_before = None;
        self.is_presenting = false;
        self.joint_velocities = [Vec3::ZERO; JOINT_COUNT];
        self.flinch = Flinch::default();
        self.health_after_blow = f32::INFINITY;
        self.ragdoll = None;
        self.defeat = None;
        self.follows_finish = false;
        self.closes_the_round = false;
        self.closing_seconds = 0.0;
        self.footwork.release();
        self.body.forget_turning();
        self.gait = Gait::default();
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
        self.root = view.spot + Vec3::Y * view.height;
        self.heading = Pursuit::resting_at(view.facing);
        self.view_before = Some(*view);
        self.weapon.rest_in_guard();
        self.animate(Timing { seconds: 0.0, fight_seconds: 0.0 }, view, None);
    }

    pub fn show_idle(&mut self, seconds: f32, position: Vec3, heading: f32) {
        let seconds = usable_seconds(seconds);
        let has_just_left_a_fight = self.view_before.is_some();
        if has_just_left_a_fight {
            self.forget_the_past();
            self.weapon.rest_in_guard();
        }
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

    // Tells the puppet where the blow landed that is about to take health, and which way it went in the world.
    pub fn feel_hit(&mut self, zone: HitZone, direction: Vec3) {
        self.flinch.expect(zone, direction);
    }

    pub fn remember_struck_part(&mut self, zone: HitZone) {
        self.last_zone = zone;
    }

    // May come a little after the fall has begun, when friends play over the network.
    pub fn learn_defeat(&mut self, defeat: Defeat) {
        self.defeat = Some(defeat);
    }

    // The one who won the round shows its own closing move as soon as it is free.
    pub fn close_the_round(&mut self) {
        self.closes_the_round = true;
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
        let fight_position = view.spot + Vec3::Y * height;
        let is_snapping = ((fight_position + self.correction.position - self.root) * LEVEL).length() > SNAP_DISTANCE;
        if is_snapping {
            self.correction = Pursuit::default();
            self.trailing = Pursuit::default();
            self.footwork.release();
        }
        if is_snapping && view.path.is_teleport {
            self.settling.forget();
            self.body.forget_turning();
            self.heading = Pursuit::resting_at(view.facing);
        }
        if is_carried_by_pose {
            self.correction.position.y = 0.0;
        }
        self.correction.follow(Vec3::ZERO, CORRECTION_RATE, timing.seconds);
        self.trail_behind(view, if is_snapping { Vec3::ZERO } else { view.spot - before.spot + corrected_by }, timing);
        let root_before = self.root;
        self.root = fight_position + self.correction.position + self.trailing.position;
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
        } else if is_ragdoll {
            self.take_up_finish(view);
        } else {
            self.ragdoll = None;
        }
        let moved = if is_snapping { Vec3::ZERO } else { self.root - root_before };
        if let Some(ragdoll) = &mut self.ragdoll {
            ragdoll.stay_behind(Quat::from_rotation_y(-self.heading.position) * (moved * LEVEL) / self.body.pose_scale);
        }
        self.advance_gait(view, moved, timing.seconds);
        self.advance_jump(before, view, timing);
        if view.state == FighterState::GettingUp && was_ragdoll {
            self.turn_root_along_lying_body();
        }
        let is_lying = is_ragdoll || (view.state == FighterState::GettingUp && view.state_seconds < STAYS_DOWN_SECONDS);
        let looks_at = if view.state == FighterState::Strike { aimed_heading(view, opponent) } else { view.facing };
        let wanted_heading = if is_lying { self.heading.position } else { self.heading.position + shortest_angle(self.heading.position, looks_at) };
        let heading_rate = if view.state == FighterState::GettingUp { GETTING_UP_HEADING_RATE } else { HEADING_RATE };
        self.heading.follow(wanted_heading, heading_rate, timing.seconds);
    }

    fn trail_behind(&mut self, view: &FighterView, moved: Vec3, timing: Timing) {
        if timing.fight_seconds < 1e-3 {
            return;
        }
        let velocity = moved * LEVEL / timing.fight_seconds;
        let gained = velocity - std::mem::replace(&mut self.fight_velocity, velocity);
        if gathers_speed(view.state) {
            self.trailing.velocity -= gained;
        }
        self.trailing.follow(Vec3::ZERO, GATHERING_SPEED_RATE, timing.fight_seconds);
        self.trailing.position = self.trailing.position.clamp_length_max(FARTHEST_BEHIND_THE_FIGHT);
    }

    fn advance_gait(&mut self, view: &FighterView, moved: Vec3, seconds: f32) {
        let keeps_stance = view.strike.is_some_and(|strike| !uses_whole_body_clip(strike.spec, Clip::of_strike(strike.spec)));
        let is_stepping = view.is_grounded && (matches!(view.state, FighterState::Stand | FighterState::Stunned | FighterState::Tossing) || keeps_stance);
        let from_world = Quat::from_rotation_y(-self.heading.position);
        let weary_limp = WEARY_LIMP * smooth((self.weariness.position - LIMPS_ABOVE_WEARINESS) / (LIMPS_FULLY_AT_WEARINESS - LIMPS_ABOVE_WEARINESS));
        let movement = Movement {
            velocity: from_world * view.velocity,
            travelled: from_world * (moved * LEVEL),
            is_stepping,
            limp: if view.is_limping { 1.0 } else { weary_limp },
            is_slowed: view.is_slowed,
            pose_scale: self.body.pose_scale,
            run: self.moves.run,
        };
        self.gait.advance(&movement, self.personality().walk, seconds);
        self.rush_phase = (self.rush_phase + movement.travelled.z / RUSH_STRIDE_METRES).rem_euclid(1.0);
    }

    // The flip follows from height and lift speed alone, so a corrected fight never turns it twice.
    fn advance_jump(&mut self, before: &FighterView, view: &FighterView, timing: Timing) {
        let has_landed = before.height > 0.0 && view.height <= 0.0 && !has_height_in_pose(before.state) && !has_height_in_pose(view.state);
        let is_heavy = self.personality().jump == JumpStyle::Heavy;
        if has_landed {
            self.landing.speed += before.lift_speed.min(0.0).abs() * if is_heavy { HEAVY_LANDING } else { 1.0 };
        }
        let (steps, step_seconds) = spring_steps(timing.fight_seconds);
        let Landing { depth, speed } = &mut self.landing;
        for _ in 0..steps {
            *speed -= (*depth * LANDING_STIFFNESS + *speed * LANDING_DAMPING) * step_seconds;
            *depth = (*depth + *speed * step_seconds).max(0.0);
        }

        let mut rate = FLIP_RATE;
        let wanted_turn = if self.is_flipping(view) {
            let travel = Quat::from_rotation_y(-self.heading.position) * view.velocity;
            self.flip_axis = Vec3::Y.cross(travel).normalize_or(Vec3::X);
            let progress = (1.0 - view.lift_speed / JUMP_SPEED) * 0.5 * FLIP_ENDS_EARLY;
            let turned = if view.strike.is_some() {
                rate = STRIKING_FLIP_RATE;
                progress.round().clamp(0.0, 1.0)
            } else {
                smooth(progress)
            };
            turned * TAU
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
            && view.velocity.length() > FLIP_SPEED
            && matches!(view.state, FighterState::Stand | FighterState::Strike)
    }

    fn start_ragdoll(&mut self, before: &FighterView, view: &FighterView) {
        let scale = self.body.pose_scale;
        let sideways = (self.random_share() - 0.5) * 0.3;
        let fall = Quat::from_rotation_y(-self.heading.position) * view.velocity;
        let blow = Quat::from_rotation_y(sideways) * fall;
        let push = match before.state {
            FighterState::Held => [Vec3::ZERO; JOINT_COUNT],
            _ => push_from_hit(&self.pose, (fall + Vec3::Y * view.lift_speed) / scale, self.last_zone),
        };
        self.follows_finish = false;
        let pose = self.pose;
        let guide = self.guide_down(&pose, blow, view, 0.0);
        let chance = self.random_share();
        self.ragdoll = Some(Ragdoll::new(&pose, Blow { velocities: self.joint_velocities, push, chance }, guide, scale));
    }

    fn guide_down(&mut self, pose: &Pose, blow: Vec3, view: &FighterView, started_after: f32) -> FallGuide {
        let finish = self.defeat.filter(|_| view.health <= 0.0);
        self.follows_finish = finish.is_some();
        let front = (pose[Joint::LeftHip] - pose[Joint::RightHip]).cross(Vec3::Y).normalize_or(Vec3::Z);
        let plan: &'static FallPlan = match finish {
            _ if pose[Joint::Hips].y < LYING_HIPS && started_after <= 0.0 => &STAYS_LYING,
            Some(defeat) => &finish_of(defeat.winner).fall,
            None => knockdown_plan(self.last_zone, front.dot(blow.normalize_or_zero()), view.lift_speed),
        };
        let playback_speed = finish.map_or(1.0, Defeat::playback_speed);
        let guide = FallGuide::new(plan, pose, blow, playback_speed, started_after, room_behind(view));
        if finish.is_some_and(|defeat| defeat.ends_the_round) && !std::ptr::eq(plan, &STAYS_LYING) { guide.onto_the_knees() } else { guide }
    }

    // News of who won can be late; the body then goes over to the winner's finish from where it is.
    fn take_up_finish(&mut self, view: &FighterView) {
        if self.follows_finish || self.defeat.is_none() || view.health > 0.0 {
            return;
        }
        let Some((pose, seconds)) = self.ragdoll.as_ref().map(|ragdoll| (*ragdoll.joints(), ragdoll.seconds())) else {
            return;
        };
        let blow = Quat::from_rotation_y(-self.heading.position) * view.velocity;
        let guide = self.guide_down(&pose, blow, view, seconds);
        if let Some(ragdoll) = &mut self.ragdoll {
            ragdoll.follow_guide(guide);
        }
    }

    // The dodge keeps its way while the fight slows it down.
    fn follow_evasion(&mut self, view: &FighterView) -> Evasion {
        let speed = view.velocity.length();
        if speed > SLOWEST_EVASION {
            self.evading = Quat::from_rotation_y(-view.facing) * view.velocity / speed;
        }
        Evasion::toward(self.evading, self.personality().jump, view.state_seconds)
    }

    // A body gets up from the way it lies: the root turns with it, so nothing moves in the world.
    fn turn_root_along_lying_body(&mut self) {
        let front = (self.pose[Joint::LeftShoulder] - self.pose[Joint::RightShoulder]).cross(self.pose[Joint::Neck] - self.pose[Joint::Hips]);
        self.lies_on_front = front.y < 0.0;
        let recorded = self.moves.sample(if self.lies_on_front { Clip::GetUpFromFront } else { Clip::GetUp }, 0.0);
        // From the feet to the head: a recording that starts sitting says nothing about it with its trunk.
        let heading_of = |pose: &Pose| {
            let along = pose[Joint::Neck] - (pose[Joint::LeftAnkle] + pose[Joint::RightAnkle]) * 0.5;
            along.x.atan2(along.z)
        };
        let turn = shortest_angle(heading_of(&recorded), heading_of(&self.pose));
        self.heading = Pursuit::resting_at(self.heading.position + turn);
        let turned_back = Quat::from_rotation_y(-turn);
        self.pose.turn(turned_back);
        self.takeover.turn(turned_back);
        self.soft.turn(turned_back);
    }

    fn random_share(&mut self) -> f32 {
        self.swing_seed ^= self.swing_seed << 13;
        self.swing_seed ^= self.swing_seed >> 17;
        self.swing_seed ^= self.swing_seed << 5;
        (self.swing_seed % 1000) as f32 / 1000.0
    }

    fn notice_blow(&mut self, before: &FighterView, view: &FighterView, opponent: &FighterView, timing: Timing) {
        self.flinch.pass_time(timing.seconds);
        self.since_blow_seconds += timing.seconds;
        if self.since_blow_seconds > BLOW_MEMORY_SECONDS {
            self.health_after_blow = before.health;
        }
        let damage = self.health_after_blow.min(before.health) - view.health;
        if damage < SMALLEST_BLOW {
            return;
        }
        self.health_after_blow = view.health;
        self.since_blow_seconds = 0.0;
        let (zone, direction) = self.flinch.take_felt().unwrap_or((HitZone::Body, view.spot - opponent.spot));
        let away = Quat::from_rotation_y(-self.heading.position) * direction.normalize_or(-view.forward());
        self.last_zone = zone;
        if view.is_blocking {
            return self.flinch.strike(zone, away, BLOCKED_PUSH);
        }
        let sideways = (self.random_share() - 0.5) * 0.3;
        self.flinch.strike(zone, Quat::from_rotation_y(sideways) * away, (LIGHTEST_PUSH + damage * PUSH_PER_DAMAGE).min(HARDEST_PUSH));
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
            let is_out_of_a_roll = before.state == FighterState::Dodging;
            self.takeover.start(action.takeover_rate().max(if is_out_of_a_roll { AFTER_ROLL_TAKEOVER_RATE } else { 0.0 }));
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
        let flip_turn = Quat::from_axis_angle(self.flip_axis, flip_turn);
        self.tipped = self.held_place.map_or(flip_turn, |place| Quat::from_rotation_x(place.pitch));
        let evasion = (view.state == FighterState::Dodging).then(|| self.follow_evasion(view));
        let mut pose = if let Some(ragdoll) = &mut self.ragdoll {
            let pose = ragdoll.update(timing.fight_seconds, view.height);
            self.takeover.observe(&pose, timing.fight_seconds);
            pose
        } else {
            let grips = grips_world.map(|grips| grips.map(|grip| to_pose(grip, self.root)));
            let held = self.held_moment(view);
            let moment = Moment {
                state: view.state,
                state_seconds: view.state_seconds,
                guard_seconds: self.guard_seconds,
                weariness: self.weariness.position,
                power: view.power,
                style: self.weapon.style,
                personality: self.moves.personality(self.fighter),
                strike,
                gait: self.gait,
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
                lies_on_front: self.lies_on_front,
                evasion,
                gesture: view.gesture,
                throw: (view.state == FighterState::Throwing).then(|| self.throw_moment(view, grips)),
                held,
            };
            let mut pose = if self.is_presenting {
                emote_pose(&self.personality().emote.moment(self.guard_seconds), self.guard_seconds)
            } else {
                let mut pose = compose_pose(&self.moves, &moment);
                enliven(&mut pose, &self.moves, &moment);
                if self.is_closing(view) {
                    let keys = finish_of(self.fighter).closing;
                    pose_keyed_cast(&mut pose, keys, self.closing_seconds, keys[keys.len() - 1].0);
                }
                pose
            };
            self.takeover.apply(&mut pose, timing.fight_seconds);
            pose
        };
        if evasion.is_some_and(|evasion| evasion.turns_over()) {
            self.tipped = Quat::IDENTITY.slerp(trunk_turn(&pose), smooth(view.state_seconds / 0.1));
        }
        self.apply_flinch(&mut pose, action, timing.fight_seconds);
        self.aim_weapon(view, strike.as_ref(), &pose, timing.seconds);
        join_hands(&mut pose, self.weapon.style, self.weapon.local_direction(), self.body.pose_scale, self.both_hands.position);
        self.soft.follow(&mut pose, SOFTNESS_RATE, timing.seconds);

        let look_at = if self.is_presenting {
            let look_at = self.personality().emote.moment(self.guard_seconds).look_point(&pose);
            look_at.with_z(look_at.z.max(0.5))
        } else {
            let opponent_head = encounter.as_ref().map_or(vec3(0.0, 1.4, 3.0), |encounter| to_pose(encounter.points.head, self.root));
            let head = pose[Joint::Head];
            head + self.gaze.follow(natural_gaze(opponent_head - head), GAZE_RATE, timing.seconds)
        };
        let flip_looseness = (tip_angle(flip_turn) / TAU * 8.0).min(1.0);
        self.body.apply_pose(
            &pose,
            &PoseOptions {
                look_at,
                look_weight: self.looking.position,
                grounded_weight: self.grounded.position * (1.0 - flip_looseness),
                planted_weight: self.planted.position * (1.0 - self.gait.run_share()),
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
        if rests_on_the_ground(view.state) {
            self.body.raise(self.body.missing_height(self.root.y, !is_in_a_throw(view.state)).max(0.0));
        }
        let footing = Footing {
            root: self.root,
            root_turn,
            gait: self.gait,
            can_plant: stands_on_feet(view) && self.root.y < HIGHEST_STANDING_ROOT,
        };
        self.footwork.update(&mut self.body, &footing, timing.seconds);
        if let Some(grips) = grips_world {
            self.hold_opponent(grips, root_turn);
        }
        self.follow_blade_target(strike.as_ref(), root_turn, timing.seconds);
        self.settle_body(view, root_turn, timing.seconds);
        self.strike_target(strike.as_ref(), root_turn, timing.seconds);
        self.footwork.keep_planted_feet(&mut self.body, &footing, timing.seconds);
        self.point_blade_at_target(root_turn);
        self.hold_above_ground(root_turn);
        if let Some(grips) = grips_world {
            self.hold_opponent(grips, root_turn);
        }
        self.body.keep_knees_forward();
        self.pace_body(view, root_turn, timing.seconds);
        self.body.notice_limb_lines(root_turn, timing.seconds);
        self.holds_with_second_hand = self.both_hands.position > REACHES_FOR_THE_HANDLE && self.second_hand_gap(root_turn).is_some_and(|gap| gap.length() < LARGEST_LOOSE_GRIP);
        self.keep_joints_above_ground(timing.seconds);
        let placed = |point: Vec3| root_turn * point + Vec3::Y * self.above_fight;
        self.footwork.notice_shown(&self.body, &footing, timing.seconds);
        self.settling.notice_feet(Side::BOTH.map(|side| placed(self.body.toe_position(side))), self.footwork.planted_feet(), timing.seconds);
        if grips_world.is_some() {
            self.settling.notice_grips(Side::BOTH.map(|side| placed(self.body.grip_position(side))));
        }
        self.measure_velocities(&pose, timing.fight_seconds);
        self.pose = pose;
        self.carry_weapon(strike.as_ref(), root_turn, timing.seconds);
        self.write_frame(root_turn, timing.seconds);
        self.close_hands(root_turn, timing.seconds);
    }

    fn follow_weights(&mut self, timing: Timing, view: &FighterView, action: Action) {
        let seconds = timing.seconds;
        let weight = |is_wanted: bool| if is_wanted { 1.0 } else { 0.0 };
        let is_down = matches!(view.state, FighterState::Fallen | FighterState::GettingUp);
        self.block.follow(weight(view.is_blocking), 36.0, seconds);
        let parry = if self.parry_flourish_seconds > 0.0 { 1.0 } else { 0.55 * weight(view.is_parrying) };
        self.parry.follow(parry, if parry > self.parry.position { PARRY_RATE } else { 22.0 }, seconds);
        self.duck.follow(weight(view.is_ducking), DUCK_RATE, seconds);
        let is_closing = self.is_closing(view);
        if is_closing {
            self.closing_seconds += timing.fight_seconds;
        }
        self.weariness.follow(1.0 - smooth(view.health / WEARY_BELOW_HEALTH), 3.0, seconds);
        self.victory.follow(weight(view.state == FighterState::Victory && !is_closing), 10.0, seconds);
        let grounding_rate = if view.state == FighterState::GettingUp { 6.0 } else { 18.0 };
        self.grounded.follow(weight(!action.is_loose() && view.state != FighterState::Dodging), grounding_rate, seconds);
        self.planted.follow(weight(stands_on_feet(view)), 18.0, seconds);
        let sees = !is_down && !is_closing && view.state != FighterState::Held && !action.is_loose() && tip_angle(self.tipped) < HIDDEN_TIP;
        self.looking.follow(weight(sees), if tip_angle(self.tipped) < 0.001 { 12.0 } else { 40.0 }, seconds);
        let holds_with_both = !self.is_presenting && !is_closing && matches!(view.state, FighterState::Stand | FighterState::Stunned | FighterState::Strike);
        self.both_hands.follow(weight(holds_with_both) * (1.0 - smooth(self.gait.arms_run_share() * 2.5)), 32.0, seconds);
    }

    fn is_closing(&self, view: &FighterView) -> bool {
        let keys = finish_of(self.fighter).closing;
        self.closes_the_round && view.is_grounded && matches!(view.state, FighterState::Stand | FighterState::Victory) && self.closing_seconds < keys[keys.len() - 1].0
    }

    fn strike_moment(&self, view: &FighterView, strike: &crate::view::StrikeView, encounter: Option<&Encounter>) -> StrikeMoment {
        let clip = Clip::of_strike(strike.spec);
        let inverse_turn = Quat::from_rotation_y(-self.heading.position);
        let (targets, gap) = encounter.map_or(([Vec3::Z; 3], f32::INFINITY), |encounter| {
            let OpponentPoints { head, chest, .. } = encounter.points;
            let targets = [head, chest.lerp(head, 0.45), chest].map(|point| inverse_turn * (point - self.root) / self.body.pose_scale);
            (targets, encounter.opponent.spot.distance(view.spot))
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

    // The shown body is known from the last frame; the same fight states tell both fighters how it has moved on since then.
    fn follow_throw(&mut self, view: &FighterView, encounter: &Encounter, timing: Timing) -> Option<[Vec3; 2]> {
        let opponent = encounter.opponent;
        let is_holding = view.is_holding_opponent && opponent.state == FighterState::Held;
        let is_held = view.state == FighterState::Held && opponent.is_holding_opponent;
        let place = |style: ThrowStyle, thrower: &FighterView, held: &FighterView| VictimPlace::at(style, view.state_seconds, grab_gap(thrower, held));
        self.held_place = is_held.then(|| place(self.moves.personality(opponent.name).throw, opponent, view));
        self.thrower = thrower_at(opponent);
        if !is_held {
            self.held_before = None;
        }
        let wanted_lock = if is_holding { 1.0 } else { 0.0 };
        self.grasp_lock.follow(wanted_lock, 30.0, timing.seconds);
        if !is_holding {
            self.holding_before = None;
            return None;
        }
        self.grasp_lock.position = self.grasp_lock.position.max(smooth(view.state_seconds / CAUGHT_SECONDS));
        let place = place(self.personality().throw, view, opponent);
        let before = self.holding_before.replace(place).unwrap_or(place);
        Some(place.grips_on_body(&before, &thrower_at(view), [encounter.points.hips, encounter.points.chest]))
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
        Quat::from_rotation_y(-self.heading.position) * (place.hips(&self.thrower) - self.root)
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

    // The thrower goes down with the body when the arms are too short to hold on, and leans away when there is no room for them.
    fn bend_toward_grips(&mut self, grips: [Vec3; 2], root_turn: Quat) {
        let grips = self.grips_with_room(grips, root_turn);
        let missing = Side::BOTH.map(|side| {
            let away = grips[side.index()] - self.body.shoulder_position(side);
            away - away.clamp_length(CLOSEST_THROWING_REACH, self.body.arm_reach(side) * ARM_STRETCH)
        });
        let farthest = if missing[0].length_squared() > missing[1].length_squared() { missing[0] } else { missing[1] };
        self.body.pelvis_position += (farthest * vec3(0.0, 1.0, 1.0)).clamp_length_max(LONGEST_THROWING_REACH) * self.grasp_lock.position;
        self.body.place_bones();
    }

    // A hand whose shoulder is right above its grip takes hold farther along the body, toward the other hand.
    fn grips_with_room(&self, grips: [Vec3; 2], root_turn: Quat) -> [Vec3; 2] {
        let grips = grips.map(|grip| root_turn.inverse() * (grip - self.root));
        let along = (grips[0] - grips[1]).normalize_or(Vec3::Y);
        [(Side::Left, -along), (Side::Right, along)].map(|(side, toward_other_hand)| {
            let grip = grips[side.index()];
            let from_shoulder = grip - self.body.shoulder_position(side);
            let missing = (CLOSEST_THROWING_REACH.powi(2) - from_shoulder.length_squared()).max(0.0);
            let behind = from_shoulder.dot(toward_other_hand);
            grip + toward_other_hand * ((behind * behind + missing).sqrt() - behind.abs()).min(FARTHEST_GRIP_SHIFT)
        })
    }

    fn hold_opponent(&mut self, grips: [Vec3; 2], root_turn: Quat) {
        for (side, held_point) in Side::BOTH.into_iter().zip(self.grips_with_room(grips, root_turn)) {
            let toward_shoulder = (self.body.shoulder_position(side) - held_point).normalize_or_zero();
            let fist = held_point + toward_shoulder * FIST_FROM_BODY;
            let reached = self.body.grip_position(side).lerp(fist, self.grasp_lock.position);
            self.body.move_hand(side, reached);
        }
    }

    fn apply_flinch(&mut self, pose: &mut Pose, action: Action, fight_seconds: f32) {
        self.flinch.settle(fight_seconds);
        if action.state != FighterState::Fallen {
            self.flinch.bend(pose, action.state != FighterState::GettingUp && !action.is_loose());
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
        let (toward_target, missing) = (level.normalize_or_zero(), missing.max(0.0));
        self.body.pelvis_position += toward_target * (missing.min(LONGEST_LUNGE) * aim);
        self.body.place_bones();
        let still_missing = missing - LONGEST_LUNGE;
        if strike.spec.uses_weapon && still_missing > 0.0 {
            let side = if self.weapon.style.carry == Carry::Pair { self.striking_side } else { Side::Right };
            let stretch = toward_target * (still_missing.min(LONGEST_STRETCH_TO_THE_TARGET) * aim);
            self.body.move_hand(side, self.body.grip_position(side) + stretch);
            self.body.place_bones();
        }
    }

    fn follow_blade_target(&mut self, strike: Option<&StrikeMoment>, root_turn: Quat, seconds: f32) {
        let strike = strike.filter(|strike| strike.spec.uses_weapon);
        let aim = strike.map_or(0.0, |strike| strike.aim_weight(&self.moves));
        self.blade_aim += (aim - self.blade_aim).clamp(-FASTEST_BLADE_AIM * seconds, FASTEST_BLADE_AIM * seconds);
        if let Some(strike) = strike {
            self.striking_side = match strike.limb() {
                StrikingLimb::Hand(side) if self.weapon.style.carry == Carry::Pair => side,
                _ => Side::Right,
            };
            let grip = self.body.grip_position(if self.weapon.style.sits_on_forearm { self.striking_side } else { Side::Right });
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
        let correction = missing.normalize_or_zero() * ((missing.length() - thickness) * aim).clamp(-FASTEST_STRIKE_CORRECTION * seconds, FASTEST_STRIKE_CORRECTION * seconds);
        if correction.length() < 1e-4 {
            return;
        }
        let end = match limb {
            StrikingLimb::Hand(side) => {
                self.body.move_hand(side, end + correction);
                self.body.grip_position(side)
            }
            StrikingLimb::Foot(side) => {
                self.body.move_foot(side, self.body.ankle_position(side) + correction);
                self.body.toe_position(side)
            }
        };
        self.settling.notice_strike(limb, root_turn * end + Vec3::Y * self.above_fight);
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
                // A weapon in a casting hand goes along with the arm.
                FighterState::Cast | FighterState::Super => {
                    let along_the_arm = (pose[Joint::RightWrist] - pose[Joint::RightElbow]).normalize_or(Vec3::Z);
                    (self.weapon.style.guard_direction.normalize().lerp(along_the_arm, CASTING_ARM_SHARE).normalize_or(Vec3::Y), 26.0)
                }
                FighterState::Throwing => (THROWING_DIRECTION.normalize(), 26.0),
                _ => {
                    let style = self.weapon.style;
                    let carried = turned_share(style.guard_direction, style.run_carry.direction, self.gait.arms_run_share());
                    let guarded = carried.lerp(BLOCK_DIRECTION.normalize(), self.block.position);
                    (guarded.lerp(PARRY_DIRECTION.normalize(), self.parry.position), 26.0 + 40.0 * self.parry.position)
                }
            }
        };
        self.weapon.turn_toward(wanted, rate, seconds);
    }

    fn settle_body(&mut self, view: &FighterView, root_turn: Quat, seconds: f32) {
        use FighterState::*;
        let is_lively = matches!(view.state, Strike | Fallen | Lifted | Throwing | Held | Stunned | Dodging | Tossing | Protecting) || !view.is_grounded || self.gait.running > 0.2;
        let mut limits = match view.state {
            Strike => STRIKING_LIMITS,
            _ if is_lively => LIVELY_LIMITS,
            _ => CALM_LIMITS,
        };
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
        if view.state == Dodging {
            limits.fade_rate = DODGE_FADE_RATE;
            limits.acceleration = limits.acceleration.max(DODGE_TAKEOVER_ACCELERATION);
            limits.pelvis_acceleration = limits.pelvis_acceleration.max(DODGE_TAKEOVER_ACCELERATION);
            limits.trunk_acceleration = limits.trunk_acceleration.max(DODGE_TAKEOVER_ACCELERATION);
        }
        self.motion_limits = limits;
        let holds_handle = self.weapon.style.second_grip_below().is_some() && self.both_hands.position > 0.005;
        self.keep_hands_outside(view, root_turn, holds_handle);
        let shape = self.settling.follow_body(&self.body.shape(root_turn, above_fight), holds_handle, &limits, seconds);
        self.body.take_shape(&shape, root_turn, above_fight, &limits, seconds);
        self.hold_weapon(root_turn, seconds);
        if holds_handle {
            let lifted = Vec3::Y * above_fight;
            let limits = MotionLimits { fade_rate: limits.fade_rate.max(HANDLE_FADE_RATE), ..limits };
            let left = self.settling.follow_left_grip(root_turn * self.body.grip_position(Side::Left) + lifted, &limits, seconds);
            self.body.move_hand(Side::Left, root_turn.inverse() * (left - lifted));
        }
        self.body.settle_limbs(&limits, root_turn, self.root.y, seconds);
        self.rise_from_ground(view, seconds);
    }

    // Whoever holds, is held or lies on the ground touches bodies on purpose.
    fn keep_hands_outside(&mut self, view: &FighterView, root_turn: Quat, holds_handle: bool) {
        use FighterState::*;
        if !matches!(view.state, Stand | Strike | Stunned | Victory | Tossing | Protecting | GettingUp) {
            return;
        }
        for side in Side::BOTH {
            self.body.keep_hands_outside(side);
        }
        let style = self.weapon.style;
        let has_free_hand = !holds_handle && style.is_held() && style.carry != Carry::Pair && !self.weapon.is_dropped();
        if has_free_hand && view.state == Stand {
            let (grip, direction) = (self.body.grip_position(Side::Right), root_turn.inverse() * self.weapon.world_direction);
            self.body.keep_free_hand_from_weapon(Side::Left, [grip - direction * 0.15, grip + direction * style.edge[1]]);
        }
    }

    // Lifts the whole body when a part of it would be in the ground, quickly but not at once. Whoever kneels also comes down to it.
    fn rise_from_ground(&mut self, view: &FighterView, seconds: f32) {
        let counts_feet = !is_in_a_throw(view.state) && !stands_on_feet(view);
        let missing = self.body.missing_height(self.root.y, counts_feet);
        let kneeling_share = self.ragdoll.as_ref().map_or(0.0, Ragdoll::kneeling_share);
        let missing = missing.max(missing * kneeling_share);
        let sinking = (missing - std::mem::replace(&mut self.missing_before, missing)) / seconds.max(1e-3);
        let ahead = if missing > 0.0 && !is_in_a_throw(view.state) { sinking.clamp(0.0, FASTEST_RISE) * RISES_AHEAD_SECONDS } else { 0.0 };
        let gap = missing + ahead - self.raised;
        let wanted_speed = gap.signum() * (gap.abs() / seconds.max(1e-3)).min((gap.abs() * RISE_ACCELERATION).sqrt()).min(FASTEST_RISE);
        let speed_change = RISE_ACCELERATION * seconds;
        self.rising += (wanted_speed - self.rising).clamp(-speed_change, speed_change);
        self.raised = (self.raised + self.rising * seconds).max(missing - DEEPEST_IN_GROUND);
        self.body.raise(self.raised);
    }

    // Later corrections may still have turned a knee into the ground.
    fn keep_joints_above_ground(&mut self, seconds: f32) {
        self.lifted_joints = self.body.sunken_depth(self.root.y).max(self.lifted_joints - LOWERING_SPEED * seconds).max(0.0);
        self.body.raise(self.lifted_joints);
    }

    fn measure_velocities(&mut self, pose: &Pose, fight_seconds: f32) {
        if fight_seconds < 1e-3 {
            return;
        }
        for (velocity, (now, before)) in self.joint_velocities.iter_mut().zip(pose.0.iter().zip(&self.pose.0)) {
            *velocity = (*now - *before) / fight_seconds;
        }
    }

    // The last word on how knees, feet, elbows and hands move. The weapon follows its hand, and the second hand follows the weapon.
    fn pace_body(&mut self, view: &FighterView, root_turn: Quat, seconds: f32) {
        let pace = self.limb_pace(view, seconds);
        let ground = Ground { root_turn, above_fight: self.above_fight, floor: self.above_fight - self.root.y };
        let clearance = if stands_on_feet(view) { CLEAR_OF_GROUND } else { 0.0 };
        self.body.pace_legs(&ground, self.footwork.planted_feet(), clearance, pace, seconds);
        let lowest_grip = |puppet: &Self, side: Side| {
            let forearm = puppet.world_forearms(root_turn)[side.index()];
            if puppet.weapon.is_in_hand(side) { puppet.weapon.missing_height(Vec3::ZERO, forearm, side, root_turn) } else { LOWEST_EMPTY_HAND }
        };
        self.body.pace_arm(Side::Right, &ground, lowest_grip(self, Side::Right), pace, seconds);
        self.point_blade_at_target(root_turn);
        if self.weapon.style.is_held() {
            self.weapon.world_direction = self.weapon.clear_direction(self.weapon.world_direction, self.world_grips(root_turn), self.blade_aim, root_turn);
        }
        self.bring_second_hand_to_handle(root_turn);
        self.body.pace_arm(Side::Left, &ground, lowest_grip(self, Side::Left), pace, seconds);
        if self.weapon.style.is_held() && !self.weapon.is_dropped() {
            self.raise_weapon_hands(root_turn, SLIDES_THROUGH_HAND);
        }
    }

    fn limb_pace(&self, view: &FighterView, seconds: f32) -> Pace {
        use FighterState::*;
        let (acceleration, speed) = match view.state {
            Strike => (900.0, 26.0),
            Tossing => (600.0, 30.0),
            Throwing | Held => (6000.0, 60.0),
            Protecting => (700.0, 17.0),
            Dodging => (700.0, 16.0),
            Fallen | Lifted => (400.0, 20.0),
            _ => (300.0, FASTEST_CALM_LIMB),
        };
        let takeover = (TAKEOVER_CHANGE_EACH_FRAME / seconds.max(1e-3)).min(acceleration);
        Pace { acceleration: if self.since_new_action < NEW_ACTION_SECONDS { takeover } else { acceleration }, speed, folding: if is_in_a_throw(view.state) { FOLDS_IN_A_THROW_WITH } else { FOLDS_UP_WITH } }
    }

    fn world_grips(&self, root_turn: Quat) -> [Vec3; 2] {
        Side::BOTH.map(|side| self.root + root_turn * self.body.grip_position(side))
    }

    // The weapon on a striking forearm turns with the blow toward the body it hits.
    fn world_forearms(&self, root_turn: Quat) -> [Forearm; 2] {
        Side::BOTH.map(|side| {
            let forearm = self.body.forearm(side);
            let along = root_turn * forearm.along;
            let aim = if side == self.striking_side { self.blade_aim } else { 0.0 };
            let toward_target = (self.blade_target - self.world_grips(root_turn)[side.index()]).normalize_or(along);
            Forearm { along: along.lerp(toward_target, aim).normalize_or(along), hinge: root_turn * forearm.hinge }
        })
    }

    fn hold_weapon(&mut self, root_turn: Quat, seconds: f32) {
        if !self.weapon.style.is_held() {
            return;
        }
        let wanted = self.weapon.clear_direction(self.weapon.wanted_direction(root_turn, self.tipped), self.world_grips(root_turn), self.blade_aim, root_turn);
        self.settled_direction = self.settling.follow_weapon(wanted, &self.motion_limits, seconds);
        self.point_blade_at_target(root_turn);
        self.hold_above_ground(root_turn);
        self.join_hands_on_handle(root_turn, seconds);
    }

    fn bring_second_hand_to_handle(&mut self, root_turn: Quat) {
        if let Some(gap) = self.second_hand_gap(root_turn) {
            let left = self.body.grip_position(Side::Left);
            self.body.move_hand(Side::Left, left + gap * self.both_hands.position);
        }
    }

    // From the left hand to its place on the handle.
    fn second_hand_gap(&self, root_turn: Quat) -> Option<Vec3> {
        let below = self.left_grip_below.filter(|_| self.both_hands.position > 0.005)?.position;
        let handle_down = root_turn.inverse() * -self.weapon.world_direction;
        Some(self.body.grip_position(Side::Right) + handle_down * below - self.body.grip_position(Side::Left))
    }

    fn hold_above_ground(&mut self, root_turn: Quat) {
        self.weapon.world_direction = self.weapon.clear_direction(self.weapon.world_direction, self.world_grips(root_turn), self.blade_aim, root_turn);
        self.raise_weapon_hands(root_turn, 0.0);
    }

    fn raise_weapon_hands(&mut self, root_turn: Quat, tolerated_depth: f32) {
        let holding: &[Side] = if self.weapon.style.carry == Carry::Pair { &Side::BOTH } else { &[Side::Right] };
        for &side in holding {
            // A raised forearm lies at another slant, and so does a weapon that sits on it.
            for _ in 0..RAISING_PASSES {
                let missing = self.weapon.missing_height(self.world_grips(root_turn)[side.index()], self.world_forearms(root_turn)[side.index()], side, root_turn);
                if missing <= tolerated_depth {
                    break;
                }
                self.body.raise_hand(side, (missing - tolerated_depth).min(HIGHEST_RAISE));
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
            forearms: self.world_forearms(root_turn),
            root_turn,
            is_swinging,
            strikes_with_left: strike.is_some_and(|strike| strike.limb() == StrikingLimb::Hand(Side::Left)),
            crack: strike.filter(|strike| strike.spec.uses_weapon).map_or(0.0, |strike| crack_weight(strike.seconds - self.moves.impact_seconds(strike.clip))),
            is_let_go: self.lets_weapon_go(),
        };
        self.weapon.update(seconds, &moment);
    }

    fn close_hands(&mut self, root_turn: Quat, seconds: f32) {
        let style = self.weapon.style;
        let is_holding = style.is_held() && !self.weapon.is_dropped();
        let handle = root_turn.inverse() * self.weapon.world_direction;
        let holds_left = is_holding && (style.carry == Carry::Pair || self.holds_with_second_hand);
        let handles = [holds_left, is_holding].map(|holds| (holds && !style.sits_on_forearm).then_some(handle));
        let makes_fists = [!style.is_held() || (holds_left && style.sits_on_forearm), !style.is_held() || (is_holding && style.sits_on_forearm)];
        self.body.close_hands(handles, makes_fists, seconds);
    }

    fn lets_weapon_go(&self) -> bool {
        let Some(ragdoll) = self.ragdoll.as_ref().filter(|_| self.follows_finish && !self.weapon.style.sits_on_forearm) else {
            return false;
        };
        let hand_is_low = self.root.y + self.body.grip_position(Side::Right).y < LETS_GO_BELOW;
        self.weapon.is_dropped() || (ragdoll.seconds() > EARLIEST_LETTING_GO && hand_is_low) || ragdoll.seconds() > LATEST_LETTING_GO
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
        let wind = root_turn * Vec3::NEG_Z * WIND_STRENGTH;
        self.frame.cloth.clear();
        for cloth in &mut self.cloth {
            let tied_to = match cloth.tied_at.region {
                Region::Head => self.body.head_position(),
                _ => self.body.pelvis_position,
            };
            let anchor = tied_to + self.body.region(cloth.tied_at.region) * cloth.tied_at.offset;
            cloth.update(to_world(anchor), seconds, wind);
            self.frame.cloth.push(cloth.strip());
        }
        self.body.let_cloth_hang(root, root_turn, wind, seconds);
        self.body.write_local_rotations(&mut self.frame.bone_rotations);
        self.frame.tossing_hand = tossing_side(self.weapon.weapon).index();
        self.frame.root_position = root;
        self.frame.root_heading = self.heading.position;
        self.frame.pelvis_translation = self.body.pelvis_translation();
        self.frame.weapons = self.weapon.transforms;
        self.frame.chain = self.weapon.chain;
        self.frame.lash.clear();
        self.frame.lash.extend(self.weapon.lash.iter().flat_map(|lash| lash.points));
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

// Metres from a beaten fighter to the edge of the arena, the way the last blow went.
fn room_behind(view: &FighterView) -> f32 {
    let way = view.velocity.with_y(0.0).normalize_or(-view.forward());
    let (across, radius) = (view.spot.dot(way), ARENA_RADIUS_UM as f32 * 1e-6);
    (radius * radius - view.spot.length_squared() + across * across).max(0.0).sqrt() - across - PUSHED_FURTHER
}

fn is_in_a_throw(state: FighterState) -> bool {
    matches!(state, FighterState::Throwing | FighterState::Held)
}

fn crack_weight(since_impact: f32) -> f32 {
    let (from, full, until, hanging) = (-0.14, -0.015, 0.06, 0.2);
    smooth((since_impact - from) / (full - from)).min(1.0 - smooth((since_impact - until) / (hanging - until)))
}

fn usable_seconds(seconds: f32) -> f32 {
    if seconds.is_finite() { seconds.clamp(0.0, LONGEST_FRAME_SECONDS) } else { 0.0 }
}

// A lying or held body carries its height in the pose, so the root stays on the ground.
fn has_height_in_pose(state: FighterState) -> bool {
    matches!(state, FighterState::Fallen | FighterState::Held)
}

// Part of the way around from one direction to the other, passing in front of the body on the right.
fn turned_share(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    let between = Vec3::new(-1.0, 0.0, 0.2) * (share * (1.0 - share) * 2.0 * from.normalize().distance(to.normalize()) / 2.0);
    from.normalize().lerp(to.normalize(), share) + between
}

fn tip_angle(turn: Quat) -> f32 {
    turn.angle_between(Quat::IDENTITY)
}

fn thrower_at(view: &FighterView) -> Thrower {
    Thrower { spot: view.spot, forward: view.forward() }
}

// A blow looks for the opponent even when the fight has stopped turning the fighter.
fn aimed_heading(view: &FighterView, opponent: &FighterView) -> f32 {
    let to_opponent = opponent.spot - view.spot;
    if to_opponent.length() < 0.1 {
        return view.facing;
    }
    view.facing + shortest_angle(view.facing, to_opponent.x.atan2(to_opponent.z)).clamp(-WIDEST_AIM, WIDEST_AIM)
}

// The fight moves the held body in a straight line from the distance at the grab, so that distance can be read back.
fn grab_gap(thrower: &FighterView, held: &FighterView) -> f32 {
    let moved = (held.state_seconds / THROWN_FROM_TOP_SECONDS).clamp(0.0, 0.8);
    let gap = held.spot.distance(thrower.spot);
    ((gap - THROWN_FROM_TOP_GAP * moved) / (1.0 - moved)).clamp(0.4, 1.0)
}

// Any part of the body may touch the ground.
fn rests_on_the_ground(state: FighterState) -> bool {
    use FighterState::*;
    matches!(state, Fallen | Lifted | Held | GettingUp | Dodging)
}

// The way to look, no farther aside, up or down than a neck turns.
fn natural_gaze(toward: Vec3) -> Vec3 {
    let ahead = toward.z.max(0.5);
    let level = vec3(toward.x.clamp(-WIDEST_GAZE * ahead, WIDEST_GAZE * ahead), 0.0, ahead);
    let steepest = STEEPEST_GAZE * level.length();
    level.with_y(toward.y.clamp(-steepest, steepest)).normalize()
}

fn gathers_speed(state: FighterState) -> bool {
    use FighterState::*;
    matches!(state, Stand | Strike | Stunned | Cast | Charging | Super | Victory | Tossing | Protecting | Dodging)
}

fn stands_on_feet(view: &FighterView) -> bool {
    use FighterState::*;
    view.is_grounded && matches!(view.state, Stand | Strike | Stunned | Cast | Super | Victory | Throwing | Tossing | Protecting)
}

// How far the fight moved its own past: the shown position keeps this offset and lets it fade.
fn rollback_correction(before: &FighterView, view: &FighterView, seconds: f32) -> Vec3 {
    let (old, new) = (before.path, view.path);
    if old.is_teleport && old.to == new.from {
        return old.from - old.to;
    }
    if old.from == new.from && old.to == new.to || old.to == new.from {
        return Vec3::ZERO;
    }
    let ticks_passed = (seconds * TICKS_PER_SECOND + old.share - new.share).round();
    let tick_step = old.to - old.from;
    if ticks_passed < 1.0 {
        return old.from + tick_step * new.share - new.from.lerp(new.to, new.share);
    }
    let skipped_ticks = ticks_passed - 1.0;
    let missing = old.to + tick_step * skipped_ticks - new.from;
    let unsure = |step: Vec3| (0.03 + step.length()) * skipped_ticks;
    let certain = |missing: Vec3, step: Vec3| missing.normalize_or_zero() * (missing.length() - unsure(step)).max(0.0);
    certain(missing * LEVEL, tick_step * LEVEL) + certain(missing * Vec3::Y, tick_step * Vec3::Y)
}

// The other hand slides along the handle when the arm is too short for its usual place.
fn reachable_grip(right: Vec3, handle_down: Vec3, shoulder: Vec3, reach: f32, wanted_below: f32) -> f32 {
    let nearest = (shoulder - right).dot(handle_down);
    let distance = (right + handle_down * nearest).distance(shoulder);
    let half_span = (reach * reach - distance * distance).max(0.0).sqrt();
    let (closest_below, farthest_below) = (nearest - half_span, nearest + half_span);
    wanted_below.clamp(closest_below, farthest_below).clamp(HAND_WIDTH_ON_HANDLE, wanted_below)
}
