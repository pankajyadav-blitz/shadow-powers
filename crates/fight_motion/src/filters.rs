use std::f32::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

use glam::{Quat, Vec3};

use crate::joints::{JOINT_COUNT, Pose};

pub fn approach_share(rate: f32, seconds: f32) -> f32 {
    1.0 - (-rate * seconds).exp()
}

pub fn smooth(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

// Seconds and what is wanted then.
pub type Key<const COUNT: usize> = (f32, [f32; COUNT]);

// A smooth curve through the keys that keeps its speed at the last one, so a throw arrives with force.
pub fn curve_through<const COUNT: usize>(keys: &[Key<COUNT>], at: f32) -> [f32; COUNT] {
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

// The turn from one heading to another the short way around.
pub fn shortest_angle(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

// Critically damped pursuit of a target that moves in a straight line during the frame: same path at any frame rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pursuit<T> {
    pub position: T,
    pub velocity: T,
    target_before: T,
}

impl<T> Pursuit<T>
where
    T: Copy + Default + Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>,
{
    pub fn resting_at(position: T) -> Self {
        Self {
            position,
            velocity: T::default(),
            target_before: position,
        }
    }

    pub fn returning_from(offset: T) -> Self {
        Self {
            position: offset,
            ..Self::default()
        }
    }

    pub fn follow(&mut self, target: T, rate: f32, seconds: f32) -> T {
        if seconds > 1e-6 {
            let target_velocity = (target - self.target_before) * (1.0 / seconds);
            let lag = target_velocity * (2.0 / rate);
            let gap = self.position - self.target_before + lag;
            let momentum = self.velocity - target_velocity + gap * rate;
            let fade = (-rate * seconds).exp();
            let gap_after = (gap + momentum * seconds) * fade;
            self.position = target + gap_after - lag;
            self.velocity = target_velocity + (momentum - (gap + momentum * seconds) * rate) * fade;
        }
        self.target_before = target;
        self.position
    }

    pub fn shift(&mut self, offset: T) {
        self.position = self.position + offset;
        self.target_before = self.target_before + offset;
    }
}

const FASTEST_FOLLOWED_SPIN: f32 = 34.0;

// The same pursuit for a rotation. A target that flips over is approached at a believable speed.
#[derive(Clone, Copy)]
pub struct TurnPursuit {
    pub position: Quat,
    spin: Vec3,
    target_before: Quat,
}

impl TurnPursuit {
    pub fn resting_at(position: Quat) -> Self {
        Self { position, spin: Vec3::ZERO, target_before: position }
    }

    pub fn follow(&mut self, target: Quat, rate: f32, largest_gap: f32, seconds: f32) -> Quat {
        if seconds > 1e-6 {
            let target_spin = (shortest_turn(self.target_before, target) / seconds).clamp_length_max(FASTEST_FOLLOWED_SPIN);
            let lag = target_spin * (2.0 / rate);
            let target_start = Quat::from_scaled_axis(-target_spin * seconds) * target;
            let whole_gap = shortest_turn(target_start, self.position) + lag;
            let gap = whole_gap.clamp_length_max(largest_gap);
            let momentum = self.spin - target_spin + gap * rate;
            let fade = (-rate * seconds).exp();
            let gap_after = (gap + momentum * seconds) * fade;
            self.position = (Quat::from_scaled_axis(gap_after + whole_gap - gap - lag) * target).normalize();
            self.spin = target_spin + (momentum - (gap + momentum * seconds) * rate) * fade;
        }
        self.target_before = target;
        self.position
    }
}

pub fn shortest_turn(from: Quat, to: Quat) -> Vec3 {
    let turn = to * from.inverse();
    if turn.w < 0.0 { -turn } else { turn }.to_scaled_axis()
}

pub struct SoftPose {
    joints: Option<[Pursuit<Vec3>; JOINT_COUNT]>,
}

impl SoftPose {
    pub fn new() -> Self {
        Self { joints: None }
    }

    pub fn follow(&mut self, pose: &mut Pose, rate: f32, seconds: f32) {
        let joints = self.joints.get_or_insert_with(|| pose.0.map(Pursuit::resting_at));
        for (joint, pursuit) in pose.0.iter_mut().zip(joints) {
            *joint = pursuit.follow(*joint, rate, seconds);
        }
    }

    pub fn turn(&mut self, turn: Quat) {
        for pursuit in self.joints.iter_mut().flatten() {
            pursuit.position = turn * pursuit.position;
            pursuit.target_before = turn * pursuit.target_before;
            pursuit.velocity = turn * pursuit.velocity;
        }
    }

    pub fn shift(&mut self, offset: Vec3) {
        for pursuit in self.joints.iter_mut().flatten() {
            pursuit.shift(offset);
        }
    }

    // Moves with a body that is carried, so that only its own movement is softened.
    pub fn carry(&mut self, from: Vec3, to: Vec3, pitch: f32) {
        let turn = Quat::from_rotation_x(pitch);
        for pursuit in self.joints.iter_mut().flatten() {
            pursuit.position = to + turn * (pursuit.position - from);
            pursuit.target_before = to + turn * (pursuit.target_before - from);
            pursuit.velocity = turn * pursuit.velocity;
        }
    }
}

const FASTEST_CARRIED_SPEED: f32 = 14.0;

#[derive(Clone, Copy, PartialEq)]
enum Takeover {
    Settled,
    Starting,
    MeasuringNewMove,
}

// Lets a new move take over while the body keeps its momentum: the difference to the new move fades out critically damped.
pub struct TakeoverSmoother {
    offset: Pose,
    speed: Pose,
    last: Option<Pose>,
    before_last: Pose,
    last_move: Pose,
    last_seconds: f32,
    rate: f32,
    takeover: Takeover,
}

impl TakeoverSmoother {
    pub fn new() -> Self {
        Self {
            offset: Pose::ZERO,
            speed: Pose::ZERO,
            last: None,
            before_last: Pose::ZERO,
            last_move: Pose::ZERO,
            last_seconds: 1.0 / 60.0,
            rate: 14.0,
            takeover: Takeover::Settled,
        }
    }

    pub fn start(&mut self, rate: f32) {
        self.rate = rate;
        if self.last.is_some() {
            self.takeover = Takeover::Starting;
        }
    }

    pub fn shift(&mut self, offset: Vec3) {
        if let Some(last) = &mut self.last {
            last.shift(offset);
            self.before_last.shift(offset);
        }
    }

    pub fn turn(&mut self, turn: Quat) {
        if let Some(last) = &mut self.last {
            last.turn(turn);
            self.before_last.turn(turn);
        }
    }

    pub fn observe(&mut self, pose: &Pose, seconds: f32) {
        self.before_last = self.last.unwrap_or(*pose);
        self.last = Some(*pose);
        self.last_seconds = seconds.max(1e-3);
        self.offset = Pose::ZERO;
        self.speed = Pose::ZERO;
    }

    pub fn apply(&mut self, pose: &mut Pose, seconds: f32) {
        let raw_move = *pose;
        let last = self.last.unwrap_or(*pose);
        if self.last.is_none() {
            self.before_last = *pose;
        }
        let fade = (-self.rate * seconds).exp();
        for index in 0..JOINT_COUNT {
            let (offset, speed) = (&mut self.offset.0[index], &mut self.speed.0[index]);
            match self.takeover {
                Takeover::Starting => {
                    *offset = last.0[index] - pose.0[index];
                    *speed = ((last.0[index] - self.before_last.0[index]) / self.last_seconds)
                        .clamp_length_max(FASTEST_CARRIED_SPEED);
                }
                Takeover::MeasuringNewMove if seconds > 1e-4 => {
                    *speed -= ((raw_move.0[index] - self.last_move.0[index]) / seconds)
                        .clamp_length_max(FASTEST_CARRIED_SPEED);
                }
                _ => {}
            }
            let momentum = *speed + *offset * self.rate;
            *offset = (*offset + momentum * seconds) * fade;
            *speed = (*speed - momentum * (self.rate * seconds)) * fade;
            pose.0[index] += *offset;
        }
        self.takeover = match self.takeover {
            Takeover::Starting => Takeover::MeasuringNewMove,
            Takeover::MeasuringNewMove if seconds <= 1e-4 => Takeover::MeasuringNewMove,
            _ => Takeover::Settled,
        };
        self.before_last = last;
        self.last = Some(*pose);
        self.last_move = raw_move;
        self.last_seconds = seconds.max(1e-3);
    }
}

// Springs are worked out in steps this short, whatever the frame rate.
pub const SPRING_STEP_SECONDS: f32 = 1.0 / 240.0;

pub fn spring_steps(seconds: f32) -> (usize, f32) {
    let steps = (seconds / SPRING_STEP_SECONDS).ceil().max(1.0);
    (steps as usize, seconds / steps)
}
