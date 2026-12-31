use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec3};

use crate::filters::{shortest_angle, smooth};
use crate::joints::{Joint, Pose, Side};
use crate::limb_reach::{lean_body, lower_body, move_ankle};
use crate::moves::{CLIP_FRAMES_PER_SECOND, Clip, MoveLibrary};
use crate::personality::{JumpStyle, turn_body};

pub const EVASION_SECONDS: f32 = 0.43;
const TAKES_OVER_IN_SECONDS: f32 = 0.06;
const ENDS_AFTER_SECONDS: f32 = 0.27;
const ENDS_IN_SECONDS: f32 = 0.17;
const TURNS_BACK_AFTER_SECONDS: f32 = 0.25;
const TURNS_BACK_IN_SECONDS: f32 = 0.16;
// Cosine of the widest angle that still counts as forward or backward.
const MOSTLY_ALONG: f32 = 0.6;
const LANDS_AFTER_SECONDS: f32 = 0.24;
const LONGEST_REACH: f32 = 0.44;
const FEET_APART: f32 = 0.13;

// Seconds since the dodge began and the frame of the recording shown then.
type FrameKey = (f32, f32);
const DIVE: &[FrameKey] = &[(0.0, 6.0), (0.05, 12.0), (0.1, 23.0), (0.18, 41.0), (0.28, 60.0), (0.38, 82.0)];
const BACK_FLIP: &[FrameKey] = &[(0.0, 5.0), (0.07, 10.0), (0.28, 26.0), (0.4, 40.0)];
const SIDE_FLIP: &[FrameKey] = &[(0.0, 5.0), (0.1, 14.0), (0.3, 31.0), (EVASION_SECONDS, 41.0)];

#[derive(Clone, Copy)]
pub struct Evasion {
    kind: EvasionKind,
    // Level, seen from the fighter.
    direction: Vec3,
    pub seconds: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum EvasionKind {
    Dive,
    BackFlip,
    SideFlip,
    SlipAside,
    HopBack,
}

impl Evasion {
    pub fn toward(direction: Vec3, jump: JumpStyle, seconds: f32) -> Self {
        let kind = match (direction.z, jump) {
            (ahead, _) if ahead > MOSTLY_ALONG => EvasionKind::Dive,
            (ahead, JumpStyle::Flip) if ahead < -MOSTLY_ALONG => EvasionKind::BackFlip,
            (ahead, _) if ahead < -MOSTLY_ALONG => EvasionKind::HopBack,
            (_, JumpStyle::Flip) => EvasionKind::SideFlip,
            (_, JumpStyle::Tuck) => EvasionKind::Dive,
            (_, JumpStyle::Heavy) => EvasionKind::SlipAside,
        };
        Self { kind, direction, seconds }
    }

    pub fn turns_over(&self) -> bool {
        !matches!(self.kind, EvasionKind::SlipAside | EvasionKind::HopBack)
    }
}

pub fn pose_evasion(pose: &mut Pose, moves: &MoveLibrary, evasion: &Evasion) {
    let heading = evasion.direction.x.atan2(evasion.direction.z);
    let is_leftward = evasion.direction.x > 0.0;
    let (clip, keys, recorded_heading) = match evasion.kind {
        EvasionKind::Dive => (Clip::DiveRoll, DIVE, 0.0),
        EvasionKind::BackFlip => (Clip::BackFlip, BACK_FLIP, PI),
        EvasionKind::SideFlip => (Clip::SideFlip, SIDE_FLIP, if is_leftward { FRAC_PI_2 } else { -FRAC_PI_2 }),
        EvasionKind::SlipAside => return pose_low_leap(pose, evasion, &Leap { depth: 0.34, lean: 0.75, rise: 0.06, tuck: 0.05 }),
        EvasionKind::HopBack => return pose_low_leap(pose, evasion, &Leap { depth: 0.2, lean: 0.3, rise: 0.22, tuck: 0.2 }),
    };
    let mut recorded = moves.sample(clip, frame_at(keys, evasion.seconds) / CLIP_FRAMES_PER_SECOND);
    if evasion.kind == EvasionKind::SideFlip && !is_leftward {
        recorded.swap_sides();
    }
    let turned_back = smooth((evasion.seconds - TURNS_BACK_AFTER_SECONDS) / TURNS_BACK_IN_SECONDS);
    turn_body(&mut recorded, Quat::from_rotation_y(shortest_angle(recorded_heading, heading) * (1.0 - turned_back)));
    pose.blend_toward(&recorded, smooth(evasion.seconds / TAKES_OVER_IN_SECONDS) * (1.0 - smooth((evasion.seconds - ENDS_AFTER_SECONDS) / ENDS_IN_SECONDS)));
}

fn frame_at(keys: &[FrameKey], seconds: f32) -> f32 {
    let next = keys.partition_point(|(at, _)| *at <= seconds).clamp(1, keys.len() - 1);
    let ((from_seconds, from), (to_seconds, to)) = (keys[next - 1], keys[next]);
    from + (to - from) * ((seconds - from_seconds) / (to_seconds - from_seconds)).clamp(0.0, 1.0)
}

struct Leap {
    depth: f32,
    // Toward the way of travel, and against it on landing.
    lean: f32,
    rise: f32,
    tuck: f32,
}

// One leg pushes off, the other reaches out, lands and lets the body come over it.
fn pose_low_leap(pose: &mut Pose, evasion: &Evasion, leap: &Leap) {
    let Evasion { direction, seconds, .. } = *evasion;
    let along = |side: Side| (pose[side.ankle()] - pose[Joint::Hips]).dot(direction);
    let leading = if along(Side::Left) > along(Side::Right) { Side::Left } else { Side::Right };
    let whole = smooth(seconds / 0.09) * smooth((EVASION_SECONDS + 0.05 - seconds) / 0.14);
    let reaching = smooth(seconds / 0.16);
    let landed = smooth((seconds - LANDS_AFTER_SECONDS) / (EVASION_SECONDS - LANDS_AFTER_SECONDS));
    let gathering = smooth((seconds - 0.14) / 0.24);
    let flight = (seconds / LANDS_AFTER_SECONDS * PI).sin().max(0.0);
    let swing_through = (gathering * PI).sin();

    lower_body(pose, leap.depth * whole - leap.rise * flight, 0.0);
    lean_body(pose, direction * (leap.lean * whole * (1.0 - 1.4 * landed)));
    let hips = pose[Joint::Hips];
    let aside = Vec3::Y.cross(direction);
    for side in Side::BOTH {
        let ankle = pose[side.ankle()];
        let sideways = aside * (FEET_APART * (ankle - hips).dot(aside).signum());
        let (away, height) = if side == leading {
            (LONGEST_REACH * reaching - 0.5 * landed, 0.1 + (0.08 + leap.tuck) * flight)
        } else {
            (-LONGEST_REACH * reaching + 0.7 * gathering, 0.1 + leap.tuck * flight + 0.12 * swing_through)
        };
        let target = hips.with_y(0.0) + direction * away + sideways + Vec3::Y * height;
        move_ankle(pose, side, ankle.lerp(target, whole), 1.0);
    }
}

// How the trunk is turned compared with standing upright and looking ahead.
pub fn trunk_turn(pose: &Pose) -> Quat {
    let up = (pose[Joint::Neck] - pose[Joint::Hips]).normalize_or(Vec3::Y);
    let across = pose[Joint::LeftShoulder] - pose[Joint::RightShoulder] + pose[Joint::LeftHip] - pose[Joint::RightHip];
    let left = (across - up * across.dot(up)).normalize_or(up.any_orthonormal_vector());
    Quat::from_mat3(&glam::Mat3::from_cols(left, up, left.cross(up)))
}
