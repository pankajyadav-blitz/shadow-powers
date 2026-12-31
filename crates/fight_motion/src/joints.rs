use std::ops::{Index, IndexMut};

use glam::{Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Joint {
    Hips,
    Neck,
    Head,
    LeftShoulder,
    LeftElbow,
    LeftWrist,
    LeftHand,
    RightShoulder,
    RightElbow,
    RightWrist,
    RightHand,
    LeftHip,
    LeftKnee,
    LeftAnkle,
    LeftToe,
    RightHip,
    RightKnee,
    RightAnkle,
    RightToe,
}

pub const JOINT_COUNT: usize = 19;
// Metres per pose unit where fighters of different sizes have to agree.
pub const COMMON_POSE_SCALE: f32 = 0.923;
pub const FIRST_LEG_JOINT: usize = 11;
pub const JOINT_NAMES: [&str; JOINT_COUNT] = [
    "hips", "neck", "head", "leftShoulder", "leftElbow", "leftWrist", "leftHand", "rightShoulder",
    "rightElbow", "rightWrist", "rightHand", "leftHip", "leftKnee", "leftAnkle", "leftToe",
    "rightHip", "rightKnee", "rightAnkle", "rightToe",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn outward(self) -> f32 {
        match self {
            Self::Left => 1.0,
            Self::Right => -1.0,
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    fn pick(self, left: Joint, right: Joint) -> Joint {
        match self {
            Self::Left => left,
            Self::Right => right,
        }
    }

    pub fn shoulder(self) -> Joint {
        self.pick(Joint::LeftShoulder, Joint::RightShoulder)
    }

    pub fn elbow(self) -> Joint {
        self.pick(Joint::LeftElbow, Joint::RightElbow)
    }

    pub fn wrist(self) -> Joint {
        self.pick(Joint::LeftWrist, Joint::RightWrist)
    }

    pub fn hand(self) -> Joint {
        self.pick(Joint::LeftHand, Joint::RightHand)
    }

    pub fn hip(self) -> Joint {
        self.pick(Joint::LeftHip, Joint::RightHip)
    }

    pub fn knee(self) -> Joint {
        self.pick(Joint::LeftKnee, Joint::RightKnee)
    }

    pub fn ankle(self) -> Joint {
        self.pick(Joint::LeftAnkle, Joint::RightAnkle)
    }

    pub fn toe(self) -> Joint {
        self.pick(Joint::LeftToe, Joint::RightToe)
    }
}

// Pose space: +Z is the fighter's front, +X the fighter's left, the ground is y = 0.
#[derive(Clone, Copy, Debug)]
pub struct Pose(pub [Vec3; JOINT_COUNT]);

impl Pose {
    pub const ZERO: Self = Self([Vec3::ZERO; JOINT_COUNT]);

    pub fn blend_toward(&mut self, other: &Self, weight: f32) {
        for (joint, target) in self.0.iter_mut().zip(&other.0) {
            *joint = joint.lerp(*target, weight);
        }
    }

    pub fn shift(&mut self, offset: Vec3) {
        for joint in &mut self.0 {
            *joint += offset;
        }
    }

    // Turns everything around the fighter's own place.
    pub fn turn(&mut self, turn: Quat) {
        for joint in &mut self.0 {
            *joint = turn * *joint;
        }
    }

    pub fn upper_body_mut(&mut self) -> &mut [Vec3] {
        &mut self.0[..FIRST_LEG_JOINT]
    }

    pub fn swap_sides(&mut self) {
        for joint in &mut self.0 {
            joint.x = -joint.x;
        }
        for side_joint in [Side::shoulder, Side::elbow, Side::wrist, Side::hand, Side::hip, Side::knee, Side::ankle, Side::toe] {
            self.0.swap(side_joint(Side::Left) as usize, side_joint(Side::Right) as usize);
        }
    }
}

impl Index<Joint> for Pose {
    type Output = Vec3;

    fn index(&self, joint: Joint) -> &Vec3 {
        &self.0[joint as usize]
    }
}

impl IndexMut<Joint> for Pose {
    fn index_mut(&mut self, joint: Joint) -> &mut Vec3 {
        &mut self.0[joint as usize]
    }
}
