use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use crate::filters::{Pursuit, approach_share, smooth};
use crate::joints::{FIRST_LEG_JOINT, Joint, Pose, Side};
use crate::limb_reach::{lean_body, lower_body, move_ankle, shift_ankle, twist_upper_body};
use crate::moves::{CLIP_FRAMES_PER_SECOND, Clip, MoveLibrary, RunCycle};
use crate::personality::{Walk, shift_above_feet};

const WALK_PLANTED_SHARE: f32 = 0.55;
const SIDE_STEP_STRIDE_SHARE: f32 = 0.82;
const FULL_STEPS_ABOVE_SPEED: f32 = 0.55;
const RUN_STARTS_AT_SPEED: f32 = 2.5;
const FULL_RUN_AT_SPEED: f32 = 4.4;
const WALKING_PACE: f32 = 2.0;
const SHORTEST_STRIDE_SHARE: f32 = 0.55;
const RUN_STRIDE_AT_FULL_SPEED: f32 = 2.95;
const FULL_RUN_SPEED: f32 = 5.2;
// The fighters are built more upright than the recorded runner.
const RUN_LEAN_KEPT: f32 = 0.55;
const HEEL_RISE: f32 = 0.09;
const HEEL_RISES_AFTER: f32 = 0.72;
const HIPS_TURN_IN_WALK: f32 = 0.5;
const HIPS_TURN_IN_RUN: f32 = 0.68;
const HIPS_TURN_RATE: f32 = 11.0;
const WALKS_BACKWARD_BELOW: f32 = -0.3;
const WALKS_FORWARD_ABOVE: f32 = -0.15;
const DIRECTION_RATE: f32 = 14.0;
const WEIGHT_RATE: f32 = 12.0;
const MOMENTUM_RATE: f32 = 5.0;
const LEAN_PER_SPEED_GAINED: f32 = 0.05;
const LARGEST_LEAN: f32 = 0.24;
const LIMP_DIP: f32 = 0.075;
const LIMP_TILT: f32 = 0.13;
// The hurt left leg carries the body for a smaller share of the step, the right leg for a larger one.
const LIMP_STANCE_SHARE: f32 = 0.08;
const LIMP_EARLY_STEP: f32 = 0.06;
const EXHAUSTION_RATE: f32 = 7.0;
const DRAGGED_FEET: f32 = 0.5;
const WEIGHT_OVER_FOOT: f32 = 0.028;
const CHEST_AGAINST_HIPS: f32 = 0.035;
const HEAVY_STEP_BOB: f32 = 0.014;

// How the fighter is walking or running, whichever way that is seen from the front of the body.
#[derive(Clone, Copy, Default)]
pub struct Gait {
    pub weight: f32,
    // 0 walks, 1 runs.
    pub running: f32,
    pub phase: f32,
    // Level and at most 1 long; shorter while the direction changes.
    pub direction: Vec3,
    // Half the way a foot of a healthy leg moves while it stands, in the pose space.
    pub reach: f32,
    pub walk: Walk,
    // How much of the recorded run is shown. Nobody runs backward like that.
    run_share: f32,
    planted_share: f32,
    hips_turn: Pursuit<f32>,
    is_backing_away: bool,
    momentum: Vec3,
    // Into the first step, and back again when the fighter stops.
    pub lean: Pursuit<Vec3>,
    pub limp: f32,
    // 1 while something slows the fighter down: heavy feet and a hanging guard.
    pub exhaustion: f32,
}

// One rendered frame of the fighter's movement, seen from the fighter.
pub struct Movement {
    pub velocity: Vec3,
    pub travelled: Vec3,
    pub is_stepping: bool,
    pub limp: f32,
    pub is_slowed: bool,
    pub pose_scale: f32,
    pub run: RunCycle,
}

impl Gait {
    pub fn advance(&mut self, movement: &Movement, walk: Walk, seconds: f32) {
        let speed = if movement.is_stepping { movement.velocity.length() } else { 0.0 };
        let approach = |value: &mut f32, wanted: f32, rate: f32| *value += (wanted - *value) * approach_share(rate, seconds);
        let heading = movement.velocity.normalize_or(self.direction);
        if self.weight < 0.05 {
            self.direction = heading;
            self.begin_with_leading_foot(heading);
        }
        approach(&mut self.weight, smooth(speed / FULL_STEPS_ABOVE_SPEED), WEIGHT_RATE);
        approach(&mut self.running, smooth((speed - RUN_STARTS_AT_SPEED) / (FULL_RUN_AT_SPEED - RUN_STARTS_AT_SPEED)), WEIGHT_RATE);
        approach(&mut self.limp, movement.limp, WEIGHT_RATE);
        approach(&mut self.exhaustion, if movement.is_slowed { 1.0 } else { 0.0 }, EXHAUSTION_RATE);
        if speed > 0.2 {
            self.direction += (heading - self.direction) * approach_share(DIRECTION_RATE, seconds);
        }
        self.walk = Walk { lift: walk.lift * (1.0 - DRAGGED_FEET * self.exhaustion), bob: walk.bob + HEAVY_STEP_BOB * self.exhaustion, twist: walk.twist * (1.0 + 0.5 * self.exhaustion), ..walk };
        self.run_share = self.running * smooth((self.direction.z + 0.55) / 0.5);

        let pace = SHORTEST_STRIDE_SHARE + (1.0 - SHORTEST_STRIDE_SHARE) * (speed / WALKING_PACE).min(1.25);
        let side_step = SIDE_STEP_STRIDE_SHARE + (1.0 - SIDE_STEP_STRIDE_SHARE) * self.direction.z.abs().min(1.0);
        let walking_stride = walk.stride * pace * side_step;
        let running_stride = RUN_STRIDE_AT_FULL_SPEED * (0.4 + 0.6 * speed / FULL_RUN_SPEED).clamp(0.7, 1.1);
        let stride = walking_stride + (running_stride - walking_stride) * self.run_share;
        let run_planted_share = movement.run.planted_share * movement.run.stride * movement.pose_scale / running_stride;
        self.planted_share = WALK_PLANTED_SHARE + (run_planted_share - WALK_PLANTED_SHARE) * self.run_share;
        self.phase = (self.phase + movement.travelled.dot(self.direction).max(0.0) / stride).rem_euclid(1.0);
        self.reach = stride * self.planted_share / 2.0 / movement.pose_scale;
        self.turn_hips(seconds);

        self.momentum += (movement.velocity - self.momentum) * approach_share(MOMENTUM_RATE, seconds);
        let speed_gained = if movement.is_stepping || self.weight > 0.05 { movement.velocity - self.momentum } else { Vec3::ZERO };
        self.lean.follow((speed_gained * LEAN_PER_SPEED_GAINED).clamp_length_max(LARGEST_LEAN), 16.0, seconds);
    }

    fn begin_with_leading_foot(&mut self, heading: Vec3) {
        let is_left_leading = heading.x + heading.z * 0.3 > 0.0;
        self.phase = if is_left_leading { WALK_PLANTED_SHARE } else { (WALK_PLANTED_SHARE + 0.5).fract() };
    }

    // Hips turn partly toward the way of travel, and away from it when walking backward.
    fn turn_hips(&mut self, seconds: f32) {
        self.is_backing_away = self.direction.z < if self.is_backing_away { WALKS_FORWARD_ABOVE } else { WALKS_BACKWARD_BELOW };
        let facing_travel = if self.is_backing_away { -self.direction } else { self.direction };
        let share = HIPS_TURN_IN_WALK + (HIPS_TURN_IN_RUN - HIPS_TURN_IN_WALK) * self.running;
        let wanted = facing_travel.x.atan2(facing_travel.z.max(0.0)) * share * self.weight * self.direction.length();
        self.hips_turn.follow(wanted, HIPS_TURN_RATE, seconds);
    }

    pub fn is_swinging(&self, side: Side) -> bool {
        self.weight > 0.25 && self.cycle(side) >= self.planted(side)
    }

    pub fn lift(&self, side: Side) -> f32 {
        let swing_progress = ((self.cycle(side) - self.planted(side)) / (1.0 - self.planted(side))).max(0.0);
        (swing_progress * PI).sin() * self.walk.lift * self.weight
    }

    // How much the arms and the weapon belong to the run instead of the guard.
    pub fn arms_run_share(&self) -> f32 {
        self.run_share * self.weight * (0.35 + 0.65 * smooth(self.direction.z / 0.8))
    }

    pub fn run_share(&self) -> f32 {
        self.run_share * self.weight
    }

    fn cycle(&self, side: Side) -> f32 {
        (self.phase + if side == Side::Left { 0.0 } else { 0.5 + LIMP_EARLY_STEP * self.walking_limp() }).rem_euclid(1.0)
    }

    fn planted(&self, side: Side) -> f32 {
        self.planted_share - side.outward() * LIMP_STANCE_SHARE * self.walking_limp()
    }

    fn walking_limp(&self) -> f32 {
        self.limp * (1.0 - self.run_share)
    }
}

pub fn pose_steps(pose: &mut Pose, moves: &MoveLibrary, gait: &Gait) {
    let Gait { weight, direction, reach, walk, .. } = *gait;
    lean_body(pose, gait.lean.position);
    turn_lower_body(pose, gait.hips_turn.position);
    if weight < 0.005 {
        return;
    }
    let angle = gait.phase * TAU;
    let middle = (pose[Joint::LeftAnkle] + pose[Joint::RightAnkle]) / 2.0;
    let carried_share = |side: Side| gait.cycle(side) / gait.planted(side);
    let limping_leg = smooth(1.0 - (carried_share(Side::Left) - 0.5).abs() * 2.0) * gait.limp;
    let dip = LIMP_DIP * limping_leg + 0.02 + reach * 0.12 + (angle * 2.0 + 0.5).cos() * walk.bob;
    lower_body(pose, dip * weight, 0.0);
    lean_body(pose, (Vec3::Z * walk.lean + direction * 0.05 + Vec3::X * (LIMP_TILT * limping_leg)) * weight);
    // The hips pass over the foot that carries the weight, and the chest leans against them.
    let over_left = (carried_share(Side::Left).min(1.0) * PI).sin() - (carried_share(Side::Right).min(1.0) * PI).sin();
    let carried = over_left * (1.0 - gait.run_share() * 0.6) * weight;
    shift_above_feet(pose, Vec3::X * (WEIGHT_OVER_FOOT * carried));
    lean_body(pose, Vec3::NEG_X * (CHEST_AGAINST_HIPS * carried));
    for side in Side::BOTH {
        let (cycle, planted) = (gait.cycle(side), gait.planted(side));
        let swung = ((cycle - planted) / (1.0 - planted)).max(0.0);
        let is_planted = cycle < planted;
        // A shorter stance covers less ground, so the foot stays where it stands.
        let reach = reach * planted / gait.planted_share;
        let along = if is_planted { 1.0 - cycle / planted * 2.0 } else { -(swung * PI).cos() };
        let heel_share = if is_planted { (cycle / planted - HEEL_RISES_AFTER) / (1.0 - HEEL_RISES_AFTER) } else { 1.0 - swung * 1.7 };
        let heel_rise = heel_share.max(0.0) * HEEL_RISE * weight;
        let gathered = direction * ((middle - pose[side.ankle()]).dot(direction) * 0.8);
        let offset = (direction * (along * reach) + gathered) * weight;
        shift_ankle(pose, side, offset + Vec3::Y * (heel_rise + gait.lift(side)));
        pose[side.toe()].y -= heel_rise * 0.9;
    }
    twist_upper_body(pose, -(angle + 1.3).sin() * walk.twist * weight);
    let run_share = gait.run_share();
    if run_share > 0.005 {
        let run = pose_run(moves, gait);
        let arms_share = gait.arms_run_share() / run_share;
        let guard = *pose;
        pose.blend_toward(&run, run_share);
        for joint in Joint::LeftElbow as usize..FIRST_LEG_JOINT {
            let shoulder = if joint < Joint::RightShoulder as usize { Joint::LeftShoulder } else { Joint::RightShoulder };
            if joint != Joint::RightShoulder as usize {
                let guarded = pose[shoulder] + guard.0[joint] - guard[shoulder];
                pose.0[joint] = guarded.lerp(pose.0[joint], arms_share);
            }
        }
    }
}

// The recorded stride with its feet led along the way of travel, while hips and chest keep their own turn.
fn pose_run(moves: &MoveLibrary, gait: &Gait) -> Pose {
    let seconds = moves.duration_seconds(Clip::Run) + 1.0 / CLIP_FRAMES_PER_SECOND;
    let recorded_share = |side: Side| {
        let (cycle, planted) = (gait.cycle(side), gait.planted(side));
        if cycle < planted {
            cycle / planted * moves.run.planted_share
        } else {
            moves.run.planted_share + (cycle - planted) / (1.0 - planted) * (1.0 - moves.run.planted_share)
        }
    };
    let [left, right] = [recorded_share(Side::Left), recorded_share(Side::Right) + 0.5].map(|share| moves.sample_looping(Clip::Run, share * seconds));
    let travel = gait.direction.normalize_or(Vec3::Z);
    let hips_turn = Quat::from_rotation_y(gait.hips_turn.position);
    let feet_turn = Quat::from_rotation_y(gait.hips_turn.position * 0.5 + travel.x.atan2(travel.z) * 0.5);
    let stretch = gait.reach * 2.0 / (moves.run.stride * moves.run.planted_share);

    let mut pose = left;
    pose.blend_toward(&right, 0.5);
    let hips = pose[Joint::Hips];
    let from_hips = pose[Joint::Neck] - hips;
    let steepness = from_hips.z / from_hips.y;
    let kept = steepness * RUN_LEAN_KEPT;
    for joint in &mut pose.upper_body_mut()[1..] {
        let above_hips = joint.y - hips.y;
        *joint += (travel * kept - Vec3::Z * steepness) * above_hips;
    }
    for side in Side::BOTH {
        let recorded = [&left, &right][side.index()];
        let placed = |joint: Joint| recorded[joint] - recorded[Joint::Hips];
        let ankle = placed(side.ankle());
        pose[side.hip()] = hips + hips_turn * placed(side.hip());
        pose[side.knee()] = hips + feet_turn * placed(side.knee());
        pose[side.ankle()] = hips + feet_turn * ankle;
        pose[side.toe()] = hips + feet_turn * placed(side.toe());
        let led = hips + Vec3::Y * ankle.y + travel * (ankle.z * stretch) + hips_turn * Vec3::X * ankle.x;
        move_ankle(&mut pose, side, led, 1.0);
    }
    pose
}

fn turn_lower_body(pose: &mut Pose, angle: f32) {
    if angle.abs() < 0.001 {
        return;
    }
    let hips = pose[Joint::Hips];
    let turn = Quat::from_rotation_y(angle);
    for joint in &mut pose.0[FIRST_LEG_JOINT..] {
        *joint = hips + turn * (*joint - hips);
    }
}
