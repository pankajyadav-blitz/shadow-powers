use fight_core::HitZone;
use glam::{Quat, Vec3};

use crate::body_shapes::{Face, NEUTRAL, Proportions, RESTS, Rest};
use crate::falling::{FallGuide, Guidance, front_when_lying};
use crate::filters::smooth;
use crate::joints::Joint::{self, *};
use crate::joints::{JOINT_COUNT, Pose, Side};

const STEP_SECONDS: f32 = 1.0 / 120.0;
const GRAVITY: f32 = 9.81;
const DRAG_PER_STEP: f32 = 0.997;
const SOLVER_PASSES: usize = 10;
const GROUND_SLIP_KEPT: f32 = 0.66;
const GROUND_BOUNCE: f32 = 0.12;
const SMALL_JOINT_RADIUS: f32 = 0.035;
const LONGEST_STEPPED_SECONDS: f32 = 0.1;
const FASTEST_JOINT: f32 = 11.0;
const LYING_WITHIN: f32 = 0.06;
const PUSH_STEPS: u32 = 8;
const LENGTHS_EVEN_OUT_SECONDS: f32 = 0.3;
// A fully guided joint closes a gap as a critically damped spring with this rate.
const GUIDING_RATE: f32 = 18.0;
const HARDEST_GUIDING: f32 = 95.0;
// From loose on the floor to the resting place of each joint.
const RESTING_RATE: f32 = 11.0;
const RESTING_STARTS_SECONDS: f32 = 0.3;
// The share of its speed that a resting joint loses, so that its weight does not pull it away again.
const CALMED_PER_STEP: f32 = 0.15;
const LIMITS_END_SECONDS: f32 = 0.12;
const LONGEST_WAIT_FOR_THE_FLOOR: f32 = 0.12;
const QUIET_AFTER_SECONDS: f32 = 1.5;
// Front of a lying body: 1 looks up, -1 down.
const LIES_ON_A_SIDE_WITHIN: f32 = 0.35;

// Parts of a direction seen from the trunk, as far as a body bends.
const FARTHEST_LEG_BACKWARD: f32 = -0.32;
const WIDEST_LEG: f32 = 0.72;
const MOST_CROSSED_LEG: f32 = -0.3;
const FARTHEST_ARM_BACKWARD: f32 = -0.62;
const MOST_CROSSED_ARM: f32 = -0.6;
const STRAIGHTEST_NECK_LOSS: f32 = 0.74;

const LINKS: [(Joint, Joint); 27] = [
    (Hips, Neck), (Neck, Head), (Neck, LeftShoulder), (Neck, RightShoulder), (LeftShoulder, RightShoulder),
    (LeftShoulder, LeftElbow), (LeftElbow, LeftWrist), (LeftWrist, LeftHand), (RightShoulder, RightElbow),
    (RightElbow, RightWrist), (RightWrist, RightHand), (Hips, LeftHip), (Hips, RightHip), (LeftHip, RightHip),
    (LeftHip, LeftKnee), (LeftKnee, LeftAnkle), (LeftAnkle, LeftToe), (RightHip, RightKnee), (RightKnee, RightAnkle),
    (RightAnkle, RightToe), (LeftShoulder, LeftHip), (RightShoulder, RightHip), (LeftShoulder, RightHip),
    (RightShoulder, LeftHip), (LeftKnee, LeftToe), (RightKnee, RightToe), (Neck, LeftHip),
];

const MINIMUM_DISTANCES: [(Joint, Joint, f32); 12] = [
    (LeftAnkle, LeftHip, 0.42), (RightAnkle, RightHip, 0.42), (LeftKnee, Neck, 0.38), (RightKnee, Neck, 0.38), (LeftKnee, RightKnee, 0.16),
    (LeftAnkle, RightAnkle, 0.14), (LeftWrist, LeftShoulder, 0.2), (RightWrist, RightShoulder, 0.2), (LeftElbow, Hips, 0.24), (RightElbow, Hips, 0.24),
    (LeftWrist, Hips, 0.2), (RightWrist, Hips, 0.2),
];

pub const JOINT_RADII: [f32; JOINT_COUNT] = {
    let mut radii = [SMALL_JOINT_RADIUS; JOINT_COUNT];
    radii[Hips as usize] = 0.12;
    radii[Neck as usize] = 0.1;
    radii[Head as usize] = 0.09;
    radii[LeftShoulder as usize] = 0.08;
    radii[RightShoulder as usize] = 0.08;
    radii[LeftHip as usize] = 0.1;
    radii[RightHip as usize] = 0.1;
    radii[LeftKnee as usize] = 0.06;
    radii[RightKnee as usize] = 0.06;
    radii
};

// The part that was hit goes first; the rest of the body is pulled along.
pub fn push_from_hit(pose: &Pose, push: Vec3, zone: HitZone) -> [Vec3; JOINT_COUNT] {
    let (struck, share) = match zone {
        HitZone::Head => (Head, 1.0),
        HitZone::Body => (Hips, 0.9),
        HitZone::Legs => (LeftKnee, 1.1),
    };
    let hit_height = pose[struck].y;
    pose.0.map(|joint| push * (0.5 + (1.0 - (joint.y - hit_height).abs() / 0.6).max(0.0) * share))
}

struct Resting {
    pose: Pose,
    lengths: [f32; LINKS.len()],
    seconds: f32,
}

// Verlet ragdoll in pose space: joints are point masses, bones are distances solved step by step.
pub struct Ragdoll {
    joints: Pose,
    previous: Pose,
    shown_before: Pose,
    first_lengths: [f32; LINKS.len()],
    even_lengths: [f32; LINKS.len()],
    lengths: [f32; LINKS.len()],
    proportions: Proportions,
    guide: FallGuide,
    metres_per_unit: f32,
    resting: Option<Resting>,
    remainder: f32,
    push: [Vec3; JOINT_COUNT],
    push_steps_left: u32,
    chance: f32,
    seconds: f32,
}

pub struct Blow {
    pub velocities: [Vec3; JOINT_COUNT],
    pub push: [Vec3; JOINT_COUNT],
    // 0 to 1; picks one of several good ways to lie.
    pub chance: f32,
}

fn link_lengths(pose: &Pose) -> [f32; LINKS.len()] {
    LINKS.map(|(from, to)| pose[from].distance(pose[to]))
}

impl Ragdoll {
    pub fn new(pose: &Pose, blow: Blow, guide: FallGuide, metres_per_unit: f32) -> Self {
        let mut previous = *pose;
        for (joint, velocity) in previous.0.iter_mut().zip(&blow.velocities) {
            *joint -= velocity.clamp_length_max(FASTEST_JOINT) * STEP_SECONDS;
        }
        let proportions = Proportions::of(pose);
        let first_lengths = link_lengths(pose);
        Self {
            joints: *pose,
            previous,
            shown_before: *pose,
            first_lengths,
            even_lengths: link_lengths(&NEUTRAL.build(&proportions)),
            lengths: first_lengths,
            proportions,
            push: blow.push.map(|push| push * guide.plan.thrown),
            guide,
            metres_per_unit,
            resting: None,
            remainder: 0.0,
            push_steps_left: PUSH_STEPS,
            chance: blow.chance,
            seconds: 0.0,
        }
    }

    // Another way down takes over from wherever the body is now.
    pub fn follow_guide(&mut self, guide: FallGuide) {
        self.guide = guide;
        self.resting = None;
    }

    pub fn joints(&self) -> &Pose {
        &self.joints
    }

    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    pub fn shift(&mut self, offset: Vec3) {
        self.joints.shift(offset);
        self.previous.shift(offset);
        self.shown_before.shift(offset);
        self.guide.shift(offset);
    }

    // The fight moved the fighter. A falling body stays where it is in the world, a lying one slides along.
    pub fn stay_behind(&mut self, moved: Vec3) {
        let slides_along = self.resting.as_ref().map_or(0.0, |resting| smooth(resting.seconds / RESTING_STARTS_SECONDS));
        self.shift(-moved * (1.0 - slides_along));
    }

    pub fn kneeling_share(&self) -> f32 {
        self.guide.kneeling_share(self.seconds)
    }

    pub fn update(&mut self, seconds: f32, flight_height: f32) -> Pose {
        self.remainder += seconds.min(LONGEST_STEPPED_SECONDS);
        while self.remainder >= STEP_SECONDS {
            self.remainder -= STEP_SECONDS;
            self.shown_before = self.joints;
            self.step(flight_height);
        }
        let mut shown = self.shown_before;
        shown.blend_toward(&self.joints, self.remainder / STEP_SECONDS);
        shown
    }

    fn step(&mut self, flight_height: f32) {
        self.seconds += STEP_SECONDS;
        if let Some(resting) = &mut self.resting {
            resting.seconds += STEP_SECONDS;
            if resting.seconds > QUIET_AFTER_SECONDS {
                self.joints = resting.pose;
                self.previous = resting.pose;
                return;
            }
        }
        if self.push_steps_left > 0 {
            self.push_steps_left -= 1;
            for (previous, push) in self.previous.0.iter_mut().zip(self.push) {
                *previous -= push * (STEP_SECONDS / PUSH_STEPS as f32);
            }
        }
        let evened = smooth(self.seconds / LENGTHS_EVEN_OUT_SECONDS);
        self.lengths = std::array::from_fn(|index| self.first_lengths[index] + (self.even_lengths[index] - self.first_lengths[index]) * evened);
        if let Some(resting) = &self.resting {
            let given_way = smooth(resting.seconds / RESTING_STARTS_SECONDS);
            for (length, lying) in self.lengths.iter_mut().zip(resting.lengths) {
                *length += (lying - *length) * given_way;
            }
        }
        // A resting place and the kneeling pose are good ones already; the limits would only push the body away from it.
        let is_loose = self.resting.as_ref().is_none_or(|resting| resting.seconds < LIMITS_END_SECONDS) && self.kneeling_share() < 1.0;
        let guidance = self.resting.is_none().then(|| self.guide.at(self.seconds, &self.proportions, flight_height, self.metres_per_unit));
        let guidance = guidance.filter(|guidance| guidance.grip > 0.001 && !self.guide.has_ended(self.seconds));
        let before = self.joints;
        self.fly(guidance.as_ref());
        self.settle_down();
        for pass in 0..SOLVER_PASSES {
            for ((from, to), length) in LINKS.into_iter().zip(self.lengths) {
                self.set_distance(from, to, length);
            }
            for (from, to, minimum) in MINIMUM_DISTANCES {
                if is_loose && self.joints[from].distance_squared(self.joints[to]) < minimum * minimum {
                    self.set_distance(from, to, minimum);
                }
            }
            if is_loose && pass % 2 == 0 {
                self.keep_within_limits();
            }
            if is_loose {
                for side in Side::BOTH {
                    self.keep_knee_bending_forward(side);
                }
            }
            for (joint, radius) in self.joints.0.iter_mut().zip(JOINT_RADII) {
                joint.y = joint.y.max(radius);
            }
        }
        self.rub_on_the_floor();
        self.joints.blend_toward(&before, self.guide.stillness(self.seconds));
        self.look_for_rest();
    }

    fn fly(&mut self, guidance: Option<&Guidance>) {
        let grip = guidance.map_or(0.0, |guidance| guidance.grip);
        let rate = grip * GUIDING_RATE;
        let weight = GRAVITY * (1.0 - grip);
        for index in 0..JOINT_COUNT {
            let (position, previous) = (&mut self.joints.0[index], &mut self.previous.0[index]);
            let before = *position;
            let velocity = (before - *previous) / STEP_SECONDS;
            let guided = guidance.map_or(Vec3::ZERO, |guidance| {
                ((guidance.pose.0[index] - before) * (rate * rate) - velocity * (2.0 * rate)).clamp_length_max(HARDEST_GUIDING)
            });
            *position += (before - *previous) * DRAG_PER_STEP + (guided - Vec3::Y * weight) * (STEP_SECONDS * STEP_SECONDS);
            *previous = before;
        }
    }

    // Every joint creeps to its own resting place, so the body ends as a person lies and not as a heap.
    fn settle_down(&mut self) {
        let Some(resting) = &self.resting else {
            return;
        };
        let share = 1.0 - (-RESTING_RATE * smooth(resting.seconds / RESTING_STARTS_SECONDS) * STEP_SECONDS).exp();
        let calmed = CALMED_PER_STEP * smooth(resting.seconds / RESTING_STARTS_SECONDS);
        for ((position, previous), place) in self.joints.0.iter_mut().zip(&mut self.previous.0).zip(&resting.pose.0) {
            let crept = (*place - *position) * share;
            *position += crept;
            *previous += crept + (*position - crept - *previous) * calmed;
        }
    }

    fn rub_on_the_floor(&mut self) {
        for index in 0..JOINT_COUNT {
            let (position, previous) = (self.joints.0[index], &mut self.previous.0[index]);
            if position.y > JOINT_RADII[index] + 0.004 {
                continue;
            }
            previous.x = position.x - (position.x - previous.x) * GROUND_SLIP_KEPT;
            previous.z = position.z - (position.z - previous.z) * GROUND_SLIP_KEPT;
            previous.y = position.y + (position.y - previous.y) * GROUND_BOUNCE;
        }
    }

    fn look_for_rest(&mut self) {
        if self.resting.is_some() || !self.guide.has_ended(self.seconds) {
            return;
        }
        let is_down = [Hips, Neck].into_iter().all(|joint| self.joints[joint].y < JOINT_RADII[joint as usize] + LYING_WITHIN);
        if is_down || self.guide.has_ended(self.seconds - LONGEST_WAIT_FOR_THE_FLOOR) {
            let pose = self.nearest_rest();
            self.resting = Some(Resting { lengths: link_lengths(&pose), pose, seconds: 0.0 });
        }
    }

    // Of all good ways to lie on this side of the body, one of those that need the least movement.
    fn nearest_rest(&self) -> Pose {
        let (left, front_rise) = front_when_lying(&self.joints, self.guide.way_over());
        let face = if front_rise.abs() < LIES_ON_A_SIDE_WITHIN {
            Face::Aside
        } else if front_rise > 0.0 {
            Face::Up
        } else {
            Face::Down
        };
        let lies_on_right = left.y > 0.0;
        let mut ways: Vec<(f32, Pose)> = RESTS
            .iter()
            .filter(|rest| rest.face() == face)
            .flat_map(|rest| [false, true].map(|is_mirrored| (rest, is_mirrored)))
            .filter(|(_, is_mirrored)| face != Face::Aside || *is_mirrored == lies_on_right)
            .map(|(rest, is_mirrored)| self.fitted(rest, is_mirrored))
            .collect();
        ways.sort_by(|one, other| one.0.total_cmp(&other.0));
        let chosen = if self.chance > 0.6 && ways.len() > 1 { 1 } else { 0 };
        ways[chosen].1
    }

    // Turned and moved to where the body already is, and how far its joints are from there on average.
    fn fitted(&self, rest: &Rest, is_mirrored: bool) -> (f32, Pose) {
        let mut pose = rest.build(&self.proportions, &JOINT_RADII, is_mirrored);
        let middle = |pose: &Pose| (pose.0.iter().sum::<Vec3>() / JOINT_COUNT as f32).with_y(0.0);
        let (own_middle, rest_middle) = (middle(&self.joints), middle(&pose));
        let (mut across, mut along) = (0.0, 0.0);
        for (own, place) in self.joints.0.iter().zip(&pose.0) {
            let (own, place) = (*own - own_middle, *place - rest_middle);
            across += place.z * own.x - place.x * own.z;
            along += place.x * own.x + place.z * own.z;
        }
        pose.shift(-rest_middle);
        pose.turn(Quat::from_rotation_y(across.atan2(along)));
        pose.shift(own_middle);
        // The fight knows where the body lies.
        let place = self.guide.resting_place(self.metres_per_unit);
        pose.shift((place - pose[Hips]).with_y(0.0));
        let distance = self.joints.0.iter().zip(&pose.0).map(|(own, place)| own.distance(*place)).sum::<f32>() / JOINT_COUNT as f32;
        (distance, pose)
    }

    fn set_distance(&mut self, from: Joint, to: Joint, length: f32) {
        let reach = self.joints[to] - self.joints[from];
        let distance = reach.length().max(0.0001);
        let correction = reach * ((distance - length) / distance * 0.5);
        self.joints[from] += correction;
        self.joints[to] -= correction;
    }

    fn keep_within_limits(&mut self) {
        let along = self.joints[Neck] - self.joints[Hips];
        let Some(up) = along.try_normalize() else {
            return;
        };
        for side in Side::BOTH {
            for (from, to, lowest, highest) in [
                (side.hip(), side.knee(), [MOST_CROSSED_LEG, -1.0, FARTHEST_LEG_BACKWARD], [WIDEST_LEG, 0.8, 1.0]),
                (side.shoulder(), side.elbow(), [MOST_CROSSED_ARM, -1.0, FARTHEST_ARM_BACKWARD], [1.0, 1.0, 1.0]),
            ] {
                let pair = if from == side.hip() { [LeftHip, RightHip] } else { [LeftShoulder, RightShoulder] };
                let across = self.joints[pair[0]] - self.joints[pair[1]];
                let Some(left) = (across - up * across.dot(up)).try_normalize() else {
                    continue;
                };
                let axes = [left * side.outward(), up, left.cross(up)];
                self.turn_bone_within(from, to, axes, lowest, highest);
            }
        }
        let across = self.joints[LeftShoulder] - self.joints[RightShoulder];
        if let Some(left) = (across - up * across.dot(up)).try_normalize() {
            self.turn_bone_within(Neck, Head, [left, up, left.cross(up)], [-1.0, STRAIGHTEST_NECK_LOSS, -1.0], [1.0; 3]);
        }
    }

    // Seen along the three axes, each part of the bone's direction stays between its limits.
    fn turn_bone_within(&mut self, from: Joint, to: Joint, axes: [Vec3; 3], lowest: [f32; 3], highest: [f32; 3]) {
        let bone = self.joints[to] - self.joints[from];
        let length = bone.length().max(1e-4);
        let Some(direction) = direction_within(bone / length, axes, lowest, highest) else {
            return;
        };
        let missing = direction * length - bone;
        self.joints[to] += missing * 0.5;
        self.joints[from] -= missing * 0.25;
    }

    fn keep_knee_bending_forward(&mut self, side: Side) {
        let (hip, knee, ankle) = (self.joints[side.hip()], self.joints[side.knee()], self.joints[side.ankle()]);
        let leftward = self.joints[LeftHip] - self.joints[RightHip];
        let Some(kneecap) = (ankle - hip).cross(leftward).try_normalize() else {
            return;
        };
        let bend = (knee - (hip + ankle) * 0.5).dot(kneecap);
        let missing = 0.012 - bend;
        if missing > 0.0 {
            self.joints[side.knee()] += kneecap * (missing * 0.5);
            self.joints[side.hip()] -= kneecap * (missing * 0.25);
            self.joints[side.ankle()] -= kneecap * (missing * 0.25);
        }
    }
}

// The nearest direction whose parts are within the limits; None when it already is.
fn direction_within(direction: Vec3, axes: [Vec3; 3], lowest: [f32; 3], highest: [f32; 3]) -> Option<Vec3> {
    let parts = axes.map(|axis| direction.dot(axis));
    let limited: [f32; 3] = std::array::from_fn(|index| parts[index].clamp(lowest[index], highest[index]));
    if limited == parts {
        return None;
    }
    let mut rest = 0.0;
    let mut kept = 0.0;
    for index in 0..3 {
        if limited[index] == parts[index] { rest += parts[index] * parts[index] } else { kept += limited[index] * limited[index] }
    }
    let stretch = ((1.0 - kept).max(0.0) / rest.max(1e-4)).sqrt();
    let turned = (0..3).map(|index| axes[index] * if limited[index] == parts[index] { limited[index] * stretch } else { limited[index] }).sum::<Vec3>();
    turned.try_normalize()
}
