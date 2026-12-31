use glam::{Vec3, vec3};

use crate::filters::smooth;
use crate::joints::{COMMON_POSE_SCALE, Joint, Pose, Side};
use crate::limb_reach::{lower_body, move_ankle, move_wrist, twist_upper_body};
use crate::personality::{ThrowStyle, pitch_body};

pub const CATCH_SECONDS: f32 = 0.13;
pub const HOLD_SECONDS: f32 = 0.62;
pub const FOLLOW_THROUGH_STARTS: f32 = 0.14;
pub const CAUGHT_SECONDS: f32 = 0.1;
const STANDING_HIPS: f32 = 1.03;
// The body reaches the floor on the frame that takes the health.
const PATH_LEAD: f32 = 1.05;
const GRIP_FROM_HIPS: f32 = 0.2;

type Key<const COUNT: usize> = (f32, [f32; COUNT]);

// Seconds since the grab, then the victim's hips: distance in front of the thrower, height, and how far the body has tipped over.
const SLAM_VICTIM: &[Key<3>] = &[(0.16, [0.5, 0.96, 0.12]), (0.3, [0.2, 1.42, -0.85]), (0.4, [-0.16, 1.84, -1.5]), (0.46, [-0.16, 1.86, -1.66]), (HOLD_SECONDS, [0.66, 0.16, -1.57])];
const WHEEL_VICTIM: &[Key<3>] = &[(0.16, [0.5, 0.98, 0.3]), (0.3, [0.4, 1.22, 1.35]), (0.42, [0.5, 1.42, 2.75]), (0.53, [0.7, 0.98, 4.0]), (HOLD_SECONDS, [0.8, 0.16, 4.71])];

// Seconds since the grab, then the thrower's body depth, lean, twist and forward shift.
const SLAM_THROWER: &[Key<4>] = &[
    (-0.13, [0.0; 4]), (0.0, [0.08, 0.2, 0.0, 0.12]), (0.16, [0.24, 0.2, 0.0, 0.1]), (0.4, [0.0, -0.1, 0.0, 0.0]), (0.46, [0.0, -0.16, 0.0, -0.03]),
    (0.62, [0.32, 0.62, 0.1, 0.12]), (0.76, [0.34, 0.6, 0.1, 0.12]), (1.04, [0.0; 4]),
];
const WHEEL_THROWER: &[Key<4>] = &[
    (-0.13, [0.0; 4]), (0.0, [0.08, 0.2, -0.1, 0.12]), (0.16, [0.18, 0.1, -0.4, 0.08]), (0.3, [0.2, 0.08, -0.5, 0.04]), (0.42, [0.2, 0.12, 0.0, 0.04]),
    (0.62, [0.32, 0.5, 0.55, 0.1]), (0.76, [0.33, 0.46, 0.55, 0.1]), (1.04, [0.0; 4]),
];
const MISSED: &[Key<4>] = &[(-0.13, [0.0; 4]), (0.0, [0.1, 0.26, 0.0, 0.16]), (0.1, [0.12, 0.3, 0.1, 0.18]), (0.37, [0.0; 4])];

#[derive(Clone, Copy, PartialEq)]
pub enum ThrowStage {
    Reaching,
    Holding,
    FollowingThrough,
}

#[derive(Clone, Copy)]
pub struct ThrowMoment {
    pub style: ThrowStyle,
    pub stage: ThrowStage,
    pub held_seconds: f32,
    // Where the fists hold on, in the thrower's pose space.
    pub grips: Option<[Vec3; 2]>,
}

// The held body: hips in its own pose space, and how far it has tipped over.
#[derive(Clone, Copy)]
pub struct HeldMoment {
    pub seconds: f32,
    pub hips: Vec3,
    pub pitch: f32,
}

#[derive(Clone, Copy)]
pub struct VictimPlace {
    pub distance: f32,
    pub height: f32,
    pub pitch: f32,
}

impl VictimPlace {
    pub fn at(style: ThrowStyle, held_seconds: f32, grab_gap: f32) -> Self {
        let path = match style {
            ThrowStyle::Slam => SLAM_VICTIM,
            ThrowStyle::Wheel => WHEEL_VICTIM,
        };
        let mut keys = [(0.0, [grab_gap / COMMON_POSE_SCALE, STANDING_HIPS, 0.0]); 6];
        keys[1..].copy_from_slice(path);
        let [distance, height, pitch] = follow(&keys, (held_seconds * PATH_LEAD).min(HOLD_SECONDS));
        Self { distance: distance * COMMON_POSE_SCALE, height: height * COMMON_POSE_SCALE, pitch }
    }

    // World points on the chest and the hips of the held body, which faces the thrower.
    pub fn grips(&self, thrower: Vec3, thrower_facing: f32) -> [Vec3; 2] {
        let hips = thrower + vec3(thrower_facing * self.distance, self.height, 0.0);
        let up = vec3(-thrower_facing * self.pitch.sin(), self.pitch.cos(), 0.0);
        [hips + up * (GRIP_FROM_HIPS * COMMON_POSE_SCALE), hips]
    }
}

// A smooth curve through the keys that keeps its speed at the last one, so a throw arrives with force.
fn follow<const COUNT: usize>(keys: &[Key<COUNT>], at: f32) -> [f32; COUNT] {
    let next = keys.partition_point(|(seconds, _)| *seconds <= at).clamp(1, keys.len() - 1);
    let ((from_seconds, from), (to_seconds, to)) = (keys[next - 1], keys[next]);
    let (before, after) = (next.checked_sub(2).map(|index| keys[index]), keys.get(next + 1));
    let length = to_seconds - from_seconds;
    let progress = ((at - from_seconds) / length).clamp(0.0, 1.0);
    let (squared, cubed) = (progress.powi(2), progress.powi(3));
    std::array::from_fn(|column| {
        let start_slope = before.map_or(0.0, |(seconds, values)| (to[column] - values[column]) / (to_seconds - seconds));
        let end_slope = after.map_or((to[column] - from[column]) / length * 1.5, |(seconds, values)| (values[column] - from[column]) / (seconds - from_seconds));
        (2.0 * cubed - 3.0 * squared + 1.0) * from[column]
            + (cubed - 2.0 * squared + progress) * length * start_slope
            + (3.0 * squared - 2.0 * cubed) * to[column]
            + (cubed - squared) * length * end_slope
    })
}

fn ramp(from: f32, to: f32, at: f32) -> f32 {
    smooth((at - from) / (to - from))
}

pub fn pose_throw(pose: &mut Pose, throw: &ThrowMoment) {
    let seconds = throw.held_seconds;
    let is_missed = throw.stage == ThrowStage::Reaching && seconds > 0.0;
    let keys = match throw.style {
        _ if is_missed => MISSED,
        ThrowStyle::Slam => SLAM_THROWER,
        ThrowStyle::Wheel => WHEEL_THROWER,
    };
    let [depth, lean, twist, forward] = follow(keys, seconds);
    let ankles = Side::BOTH.map(|side| pose[side.ankle()]);
    pose.shift(Vec3::Z * forward);
    for side in Side::BOTH {
        let ankle = ankles[side.index()];
        let is_front = ankle.z >= ankles[side.other().index()].z;
        move_ankle(pose, side, ankle + Vec3::Z * if is_front { forward * 1.2 } else { 0.0 }, 1.0);
    }
    lower_body(pose, depth, lean);
    twist_upper_body(pose, twist);
    let ending = if is_missed { ramp(0.12, 0.34, seconds) } else { ramp(0.72, 1.0, seconds) };
    let weight = ramp(-CATCH_SECONDS, 0.0, seconds) * (1.0 - ending);
    for side in Side::BOTH {
        let neck = pose[Joint::Neck];
        let reaching = vec3(side.outward() * 0.13, neck.y - 0.12 - depth * 0.7, neck.z + 0.44);
        let fist = throw.grips.map_or(reaching, |grips| grips[side.index()]);
        move_wrist(pose, side, fist, weight, 0.7);
    }
}

pub fn pose_held(pose: &mut Pose, held: &HeldMoment) {
    let seconds = held.seconds;
    let caught = ramp(0.0, CAUGHT_SECONDS, seconds);
    let lifted = ramp(0.18, 0.36, seconds);
    let bracing = ramp(0.48, HOLD_SECONDS, seconds);
    for side in Side::BOTH {
        let out = side.outward();
        let kick = (seconds * 15.0 + if side == Side::Left { 0.0 } else { 1.9 }).sin() * 0.14;
        let (neck, hips) = (pose[Joint::Neck], pose[Joint::Hips]);
        move_wrist(pose, side, vec3(out * 0.14, neck.y - 0.1, neck.z + 0.36), caught * (1.0 - lifted), 0.7);
        move_wrist(pose, side, vec3(out * (0.44 + bracing * 0.08), neck.y + 0.12 - kick * 0.6, neck.z + 0.16 - bracing * 0.14), lifted, 0.8);
        move_ankle(pose, side, vec3(out * 0.14, hips.y - 0.68 + bracing * 0.16, 0.16 + kick + bracing * 0.24), lifted);
    }
    pitch_body(pose, held.pitch);
    pose.shift((held.hips - pose[Joint::Hips]) * caught);
}
