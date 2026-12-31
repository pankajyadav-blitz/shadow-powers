use glam::Vec3;

use crate::filters::smooth;
use crate::joints::Joint::{self, *};
use crate::joints::{JOINT_COUNT, Pose, Side};

const STEP_SECONDS: f32 = 1.0 / 120.0;
const GRAVITY: f32 = 9.81;
const DRAG_PER_STEP: f32 = 0.997;
const SOLVER_PASSES: usize = 14;
const GROUND_SLIP_KEPT: f32 = 0.66;
const GROUND_BOUNCE: f32 = 0.12;
const SMALL_JOINT_RADIUS: f32 = 0.035;
const LONGEST_STEPPED_SECONDS: f32 = 0.1;
const FASTEST_JOINT: f32 = 11.0;
// A falling body may balance on its feet or head; it goes limp instead.
const SINKING_RATE: f32 = 9.0;
const SINKS_AFTER_SECONDS: f32 = 0.45;
const SINKING_STARTS_SECONDS: f32 = 0.3;
const SLIDES_ALONG_AFTER_SECONDS: f32 = 0.25;
const LYING_WITHIN: f32 = 0.05;
const PUSH_STEPS: u32 = 8;

const LINKS: [(Joint, Joint); 30] = [
    (Hips, Neck), (Neck, Head), (Neck, LeftShoulder), (Neck, RightShoulder), (LeftShoulder, RightShoulder),
    (LeftShoulder, LeftElbow), (LeftElbow, LeftWrist), (LeftWrist, LeftHand), (RightShoulder, RightElbow),
    (RightElbow, RightWrist), (RightWrist, RightHand), (Hips, LeftHip), (Hips, RightHip), (LeftHip, RightHip),
    (LeftHip, LeftKnee), (LeftKnee, LeftAnkle), (LeftAnkle, LeftToe), (RightHip, RightKnee), (RightKnee, RightAnkle),
    (RightAnkle, RightToe), (LeftShoulder, LeftHip), (RightShoulder, RightHip), (LeftShoulder, RightHip),
    (RightShoulder, LeftHip), (Head, LeftShoulder), (Head, RightShoulder), (LeftKnee, LeftToe), (RightKnee, RightToe),
    (Neck, LeftHip), (Neck, RightHip),
];

const MINIMUM_DISTANCES: [(Joint, Joint, f32); 11] = [
    (Head, Hips, 0.52), (LeftAnkle, LeftHip, 0.42), (RightAnkle, RightHip, 0.42), (LeftKnee, Neck, 0.42), (RightKnee, Neck, 0.42),
    (LeftKnee, RightKnee, 0.16), (LeftAnkle, RightAnkle, 0.14), (LeftWrist, LeftShoulder, 0.2), (RightWrist, RightShoulder, 0.2),
    (LeftElbow, Hips, 0.26), (RightElbow, Hips, 0.26),
];

const JOINT_RADII: [f32; JOINT_COUNT] = {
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

pub fn push_from_hit(pose: &Pose, push: Vec3, hit_height: f32) -> [Vec3; JOINT_COUNT] {
    pose.0.map(|joint| push * (0.55 + (1.0 - (joint.y - hit_height).abs() / 0.7).max(0.0) * 0.75))
}

// Verlet ragdoll in pose space: joints are point masses, bones are distances solved step by step.
pub struct Ragdoll {
    joints: Pose,
    previous: Pose,
    shown_before: Pose,
    lengths: [f32; LINKS.len()],
    remainder: f32,
    push: [Vec3; JOINT_COUNT],
    push_steps_left: u32,
    pub has_landed: bool,
    lying_seconds: f32,
    pub seconds: f32,
}

impl Ragdoll {
    pub fn new(pose: &Pose, velocities: &[Vec3; JOINT_COUNT], push: [Vec3; JOINT_COUNT]) -> Self {
        let mut previous = *pose;
        for (joint, velocity) in previous.0.iter_mut().zip(velocities) {
            *joint -= velocity.clamp_length_max(FASTEST_JOINT) * STEP_SECONDS;
        }
        Self {
            joints: *pose,
            previous,
            shown_before: *pose,
            lengths: LINKS.map(|(from, to)| pose[from].distance(pose[to])),
            remainder: 0.0,
            push,
            push_steps_left: PUSH_STEPS,
            has_landed: false,
            lying_seconds: 0.0,
            seconds: 0.0,
        }
    }

    pub fn shift(&mut self, offset: Vec3) {
        self.joints.shift(offset);
        self.previous.shift(offset);
        self.shown_before.shift(offset);
    }

    // The fight moved the fighter. A falling body stays where it is in the world, a lying one slides along.
    pub fn stay_behind(&mut self, moved: Vec3) {
        self.shift(-moved * (1.0 - smooth(self.lying_seconds / SLIDES_ALONG_AFTER_SECONDS)));
    }

    pub fn update(&mut self, seconds: f32, hips_pull_rate: f32) -> Pose {
        self.remainder += seconds.min(LONGEST_STEPPED_SECONDS);
        while self.remainder >= STEP_SECONDS {
            self.remainder -= STEP_SECONDS;
            self.shown_before = self.joints;
            self.step();
            let pull = -self.joints[Hips] * Vec3::new(1.0, 0.0, 1.0) * (hips_pull_rate * STEP_SECONDS);
            self.shift(pull);
        }
        let mut shown = self.shown_before;
        shown.blend_toward(&self.joints, self.remainder / STEP_SECONDS);
        shown
    }

    fn step(&mut self) {
        self.seconds += STEP_SECONDS;
        if self.has_landed {
            self.lying_seconds += STEP_SECONDS;
        }
        if self.push_steps_left > 0 {
            self.push_steps_left -= 1;
            for (previous, push) in self.previous.0.iter_mut().zip(self.push) {
                *previous -= push * (STEP_SECONDS / PUSH_STEPS as f32);
            }
        }
        for (position, previous) in self.joints.0.iter_mut().zip(&mut self.previous.0) {
            let before = *position;
            *position += (before - *previous) * DRAG_PER_STEP - Vec3::Y * (GRAVITY * STEP_SECONDS * STEP_SECONDS);
            *previous = before;
        }
        let sinking = SINKING_RATE * smooth((self.seconds - SINKS_AFTER_SECONDS) / SINKING_STARTS_SECONDS) * STEP_SECONDS;
        for ((position, previous), radius) in self.joints.0.iter_mut().zip(&mut self.previous.0).zip(JOINT_RADII) {
            let sunk = (position.y - radius).max(0.0) * sinking;
            position.y -= sunk;
            previous.y -= sunk;
        }
        for _ in 0..SOLVER_PASSES {
            for ((from, to), length) in LINKS.into_iter().zip(self.lengths) {
                self.set_distance(from, to, length);
            }
            for (from, to, minimum) in MINIMUM_DISTANCES {
                if self.joints[from].distance_squared(self.joints[to]) < minimum * minimum {
                    self.set_distance(from, to, minimum);
                }
            }
            for side in Side::BOTH {
                self.keep_knee_bending_forward(side);
            }
            for (joint, radius) in self.joints.0.iter_mut().zip(JOINT_RADII) {
                joint.y = joint.y.max(radius);
            }
        }
        for index in 0..JOINT_COUNT {
            let (position, previous) = (self.joints.0[index], &mut self.previous.0[index]);
            if position.y > JOINT_RADII[index] + 0.004 {
                continue;
            }
            previous.x = position.x - (position.x - previous.x) * GROUND_SLIP_KEPT;
            previous.z = position.z - (position.z - previous.z) * GROUND_SLIP_KEPT;
            previous.y = position.y + (position.y - previous.y) * GROUND_BOUNCE;
        }
        self.has_landed |= [Hips, Neck].into_iter().any(|joint| self.joints[joint].y < JOINT_RADII[joint as usize] + LYING_WITHIN);
    }

    fn set_distance(&mut self, from: Joint, to: Joint, length: f32) {
        let reach = self.joints[to] - self.joints[from];
        let distance = reach.length().max(0.0001);
        let correction = reach * ((distance - length) / distance * 0.5);
        self.joints[from] += correction;
        self.joints[to] -= correction;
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
