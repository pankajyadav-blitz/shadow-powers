use fight_core::HitZone;
use glam::{Quat, Vec3};

use crate::filters::spring_steps;
use crate::joints::{Joint, Pose, Side};
use crate::limb_reach::{lean_body, lower_body, move_ankle, twist_upper_body};

const STIFFNESS: f32 = 170.0;
const DAMPING: f32 = 13.0;
const LARGEST_OFFSET: f32 = 0.42;
// Radians for each metre of the head.
const SIDEWAYS_TIP: f32 = 1.3;
const HIPS_DRIVEN_AWAY: f32 = 0.6;
// Radians for each metre of the body.
const CHEST_FOLDS: f32 = 1.5;
const TURN_BY_PUSH: f32 = 0.9;
const FELT_FOR_SECONDS: f32 = 0.2;

const HEAD_SHARES: [(Joint, f32); 10] = [
    (Joint::Head, 1.45), (Joint::Neck, 0.6), (Joint::LeftShoulder, 0.5), (Joint::RightShoulder, 0.5), (Joint::LeftElbow, 0.35), (Joint::RightElbow, 0.35),
    (Joint::LeftWrist, 0.25), (Joint::RightWrist, 0.25), (Joint::LeftHand, 0.25), (Joint::RightHand, 0.25),
];

#[derive(Clone, Copy, Default)]
struct Swing {
    offset: Vec3,
    speed: Vec3,
}

impl Swing {
    fn settle(&mut self, step_seconds: f32) {
        self.speed = (self.speed - self.offset * (STIFFNESS * step_seconds)) * (-DAMPING * step_seconds).exp();
        self.offset = (self.offset + self.speed * step_seconds).clamp_length_max(LARGEST_OFFSET);
    }
}

#[derive(Clone, Copy)]
struct FeltHit {
    zone: HitZone,
    // Level, in the world, the way the blow travels.
    direction: Vec3,
    seconds: f32,
}

// How a blow runs through a body that stays on its feet. Directions are seen from the fighter.
#[derive(Default)]
pub struct Flinch {
    head: Swing,
    body: Swing,
    legs: Swing,
    // To the left, in radians.
    turn: Swing,
    felt: Option<FeltHit>,
}

impl Flinch {
    pub fn expect(&mut self, zone: HitZone, direction: Vec3) {
        self.felt = Some(FeltHit { zone, direction: direction.with_y(0.0).normalize_or_zero(), seconds: 0.0 });
    }

    pub fn pass_time(&mut self, seconds: f32) {
        self.felt = self.felt.map(|felt| FeltHit { seconds: felt.seconds + seconds, ..felt }).filter(|felt| felt.seconds < FELT_FOR_SECONDS);
    }

    // The part of the body that was hit and the way the blow went, when the fight told.
    pub fn take_felt(&mut self) -> Option<(HitZone, Vec3)> {
        self.felt.take().map(|felt| (felt.zone, felt.direction))
    }

    pub fn strike(&mut self, zone: HitZone, away: Vec3, push: f32) {
        let (head, body, legs) = match zone {
            HitZone::Head => (1.25, 0.25, 0.1),
            HitZone::Body => (0.2, 1.0, 0.15),
            HitZone::Legs => (0.15, 0.3, 1.1),
        };
        self.head.speed += away * (push * head);
        self.body.speed += away * (push * body);
        self.legs.speed += away * (push * legs);
        // Even a straight blow lands a little beside the middle.
        let to_the_left = if away.x < 0.0 { -1.0 } else { 1.0 };
        let turning = match zone {
            HitZone::Head => 1.0,
            HitZone::Body => 0.7,
            HitZone::Legs => 0.25,
        };
        self.turn.speed.y += to_the_left * turning * push * TURN_BY_PUSH;
    }

    pub fn settle(&mut self, seconds: f32) {
        let (steps, step_seconds) = spring_steps(seconds);
        for _ in 0..steps {
            for swing in [&mut self.head, &mut self.body, &mut self.legs, &mut self.turn] {
                swing.settle(step_seconds);
            }
        }
    }

    pub fn bend(&self, pose: &mut Pose, stands_on_feet: bool) {
        let [head, body, legs] = [self.head, self.body, self.legs].map(|swing| swing.offset);
        if head.length_squared() + body.length_squared() + legs.length_squared() < 1e-8 {
            return;
        }
        if stands_on_feet {
            self.buckle(pose, legs);
            // The hips are driven away and the chest folds over the blow.
            let ankles = Side::BOTH.map(|side| pose[side.ankle()]);
            pose.shift(body * HIPS_DRIVEN_AWAY);
            for side in Side::BOTH {
                move_ankle(pose, side, ankles[side.index()], 1.0);
            }
            lower_body(pose, (head.length() + body.length()) * 0.16, 0.0);
        }
        lean_body(pose, body * -CHEST_FOLDS);
        twist_upper_body(pose, self.turn.offset.y);
        // Shoulders tip over sideways, they do not slide.
        let (hips, tip) = (pose[Joint::Hips], Quat::from_rotation_z(-head.x * SIDEWAYS_TIP));
        for joint in &mut pose.upper_body_mut()[1..] {
            *joint = hips + tip * (*joint - hips);
        }
        for (joint, share) in HEAD_SHARES {
            pose[joint] += head * share;
        }
        // Head and arms are late.
        pose[Joint::Head] += body * -0.35;
        for wrist in [Joint::LeftWrist, Joint::RightWrist, Joint::LeftHand, Joint::RightHand] {
            pose[wrist] += body * -0.2;
        }
    }

    fn buckle(&self, pose: &mut Pose, legs: Vec3) {
        let depth = legs.length();
        if depth < 1e-3 {
            return;
        }
        let nearness = |side: Side| -(pose[side.ankle()] - pose[Joint::Hips]).dot(legs);
        let struck = if nearness(Side::Left) > nearness(Side::Right) { Side::Left } else { Side::Right };
        lower_body(pose, depth * 0.5, depth * 0.3);
        lean_body(pose, Vec3::X * (struck.outward() * depth * 0.5));
        let ankle = pose[struck.ankle()];
        move_ankle(pose, struck, ankle + legs * 0.6 + Vec3::Y * (depth * 0.25), 1.0);
    }
}
