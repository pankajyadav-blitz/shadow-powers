use glam::Vec3;

use crate::joints::{Joint, Pose, Side};

const UPPER_ARM: f32 = 0.3;
const FOREARM: f32 = 0.27;
const THIGH: f32 = 0.43;
const SHIN: f32 = 0.43;
const HAND_PAST_WRIST: f32 = 0.09;
const LONGEST_STRETCH: f32 = 0.995;
pub const LEG_LENGTH: f32 = THIGH + SHIN;

pub struct BentLimb {
    pub middle: Vec3,
    pub end: Vec3,
}

pub fn bend_limb(start: Vec3, end: Vec3, upper_length: f32, lower_length: f32, pole: Vec3) -> BentLimb {
    let reach = end - start;
    let wanted_distance = reach.length().max(0.001);
    let shortest = (upper_length - lower_length).abs() + 0.001;
    let distance = wanted_distance.min((upper_length + lower_length) * LONGEST_STRETCH).max(shortest);
    let direction = if reach.length() > 0.001 { reach / wanted_distance } else { Vec3::NEG_Y };
    let along = (upper_length * upper_length - lower_length * lower_length + distance * distance) / (2.0 * distance);
    let bend = (pole - direction * pole.dot(direction))
        .try_normalize()
        .unwrap_or_else(|| direction.any_orthonormal_vector());
    BentLimb {
        middle: start + direction * along + bend * (upper_length * upper_length - along * along).max(0.0).sqrt(),
        end: start + direction * distance,
    }
}

pub fn move_wrist(pose: &mut Pose, side: Side, target: Vec3, weight: f32, elbow_out: f32) {
    if weight <= 0.001 {
        return;
    }
    let pole = Vec3::new(elbow_out * side.outward(), -1.0, -0.25);
    let wrist = pose[side.wrist()].lerp(target, weight);
    let arm = bend_limb(pose[side.shoulder()], wrist, UPPER_ARM, FOREARM, pole);
    let elbow = pose[side.elbow()].lerp(arm.middle, weight);
    pose[side.wrist()] = arm.end;
    pose[side.elbow()] = elbow;
    pose[side.hand()] = arm.end + (arm.end - elbow).normalize_or_zero() * HAND_PAST_WRIST;
}

pub fn move_ankle(pose: &mut Pose, side: Side, target: Vec3, weight: f32) {
    if weight <= 0.001 {
        return;
    }
    let (hip, knee, ankle) = (pose[side.hip()], pose[side.knee()], pose[side.ankle()]);
    let toe_offset = pose[side.toe()] - ankle;
    let pole = knee - (ankle + hip) * 0.5 + Vec3::Z * 0.04;
    let leg = bend_limb(hip, ankle.lerp(target, weight), THIGH, SHIN, pole);
    pose[side.ankle()] = leg.end;
    pose[side.knee()] = knee.lerp(leg.middle, weight);
    pose[side.toe()] = leg.end + toe_offset;
}

pub fn shift_ankle(pose: &mut Pose, side: Side, offset: Vec3) {
    move_ankle(pose, side, pose[side.ankle()] + offset, 1.0);
}

pub fn lower_body(pose: &mut Pose, depth: f32, lean: f32) {
    if depth.abs() < 0.001 && lean.abs() < 0.001 {
        return;
    }
    let ankles = Side::BOTH.map(|side| pose[side.ankle()]);
    let hips_height = pose[Joint::Hips].y;
    for joint in pose.upper_body_mut() {
        let above_hips = joint.y - hips_height;
        joint.z += above_hips * lean;
        joint.y -= depth + lean.abs() * above_hips.max(0.0) * 0.25;
    }
    for side in Side::BOTH {
        pose[side.hip()].y -= depth;
        move_ankle(pose, side, ankles[side.index()], 1.0);
    }
}

pub fn twist_upper_body(pose: &mut Pose, angle: f32) {
    if angle.abs() < 0.001 {
        return;
    }
    let hips = pose[Joint::Hips];
    let turn = glam::Quat::from_rotation_y(angle);
    for joint in &mut pose.upper_body_mut()[1..] {
        *joint = hips + turn * (*joint - hips);
    }
}

// Slows down toward the longest reach, because the elbow or knee of a limb that stretches at full speed would snap.
pub fn softly_reached(distance: f32, length: f32, starts_at: f32, ends_at: f32) -> f32 {
    let (start, room) = (length * starts_at, length * (ends_at - starts_at));
    if distance <= start { distance } else { start + room * (1.0 - ((start - distance) / room).exp()) }
}

// Leans everything above the hips, by metres sideways for each metre of height.
pub fn lean_body(pose: &mut Pose, lean: Vec3) {
    let steepness = lean.length();
    if steepness < 0.001 {
        return;
    }
    let hips_height = pose[Joint::Hips].y;
    for joint in &mut pose.upper_body_mut()[1..] {
        let above_hips = joint.y - hips_height;
        *joint += lean * above_hips;
        joint.y -= steepness * above_hips.max(0.0) * 0.25;
    }
}
