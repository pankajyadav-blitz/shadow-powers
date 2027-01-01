use glam::{Quat, Vec2, Vec3, vec3};

use crate::joints::{Joint, Pose, Side};

const SHOULDER_RISE: f32 = 0.05;
const LOWEST_JOINT: f32 = 0.035;
const HAND_LENGTH_SHOWN: f32 = 0.08;
// An arm or leg that falls to the floor keeps at least this share of its length along the floor.
const STEEPEST_DROP: f32 = 0.95;

// How long the parts of a body are, so that every shape can be given to every fighter.
#[derive(Clone, Copy)]
pub struct Proportions {
    trunk: f32,
    neck: f32,
    half_shoulders: f32,
    half_hips: f32,
    hip_drop: f32,
    arm: [f32; 2],
    hand: f32,
    leg: [f32; 2],
    foot: f32,
}

impl Proportions {
    pub fn of(pose: &Pose) -> Self {
        let length = |from: Joint, to: Joint| pose[from].distance(pose[to]);
        let of_both = |from: fn(Side) -> Joint, to: fn(Side) -> Joint| Side::BOTH.iter().map(|&side| length(from(side), to(side))).sum::<f32>() * 0.5;
        let half_hips = length(Joint::LeftHip, Joint::RightHip) * 0.5;
        let hip_reach = Side::BOTH.iter().map(|side| length(Joint::Hips, side.hip())).sum::<f32>() * 0.5;
        Self {
            trunk: length(Joint::Hips, Joint::Neck),
            neck: length(Joint::Neck, Joint::Head),
            half_shoulders: length(Joint::LeftShoulder, Joint::RightShoulder) * 0.5,
            half_hips,
            hip_drop: (hip_reach * hip_reach - half_hips * half_hips).max(0.0016).sqrt(),
            arm: [of_both(Side::shoulder, Side::elbow), of_both(Side::elbow, Side::wrist)],
            hand: of_both(Side::wrist, Side::hand).min(HAND_LENGTH_SHOWN),
            leg: [of_both(Side::hip, Side::knee), of_both(Side::knee, Side::ankle)],
            foot: of_both(Side::ankle, Side::toe),
        }
    }
}

// Outward (for the trunk: to the left), up and forward, seen from the body itself. Upper part first, then the lower one.
type Way = [f32; 3];
type Limb = [Way; 2];

// A body that is carried, thrown or held up, with its hips at the origin.
pub struct Shape {
    trunk: Way,
    head: Way,
    arms: [Limb; 2],
    legs: [Limb; 2],
}

impl Shape {
    pub fn build(&self, lengths: &Proportions) -> Pose {
        let way = |numbers: Way| Vec3::from(numbers).normalize_or(Vec3::Y);
        let trunk = way(self.trunk);
        let mut pose = Pose::ZERO;
        pose[Joint::Neck] = trunk * lengths.trunk;
        pose[Joint::Head] = pose[Joint::Neck] + way(self.head) * lengths.neck;
        let leaning = Quat::from_rotation_arc(Vec3::Y, trunk);
        for side in Side::BOTH {
            let index = side.index();
            let sided = |numbers: Way| way(numbers) * vec3(side.outward(), 1.0, 1.0);
            let [upper_arm, forearm] = self.arms[index].map(sided);
            let [thigh, shin] = self.legs[index].map(sided);
            pose[side.shoulder()] = pose[Joint::Neck] + leaning * vec3(side.outward() * lengths.half_shoulders, SHOULDER_RISE, 0.0);
            pose[side.elbow()] = pose[side.shoulder()] + upper_arm * lengths.arm[0];
            pose[side.wrist()] = pose[side.elbow()] + forearm * lengths.arm[1];
            pose[side.hand()] = pose[side.wrist()] + forearm * lengths.hand;
            pose[side.hip()] = vec3(side.outward() * lengths.half_hips, -lengths.hip_drop, 0.0);
            pose[side.knee()] = pose[side.hip()] + thigh * lengths.leg[0];
            pose[side.ankle()] = pose[side.knee()] + shin * lengths.leg[1];
            let front_of_shin = (Vec3::Z - shin * shin.z).normalize_or(Vec3::Y);
            pose[side.toe()] = pose[side.ankle()] + (front_of_shin * 0.8 + shin * 0.6) * lengths.foot;
        }
        pose
    }
}

const fn both(limb: Limb) -> [Limb; 2] {
    [limb, limb]
}

const STANDING_LEG: Limb = [[0.1, -1.0, 0.22], [0.05, -1.0, -0.28]];
const DANGLING_LEG: Limb = [[0.14, -1.0, 0.22], [0.05, -1.0, -0.4]];
const KNEELING_LEG: Limb = [[0.16, -1.0, 0.1], [0.04, -0.22, -1.0]];

pub static NEUTRAL: Shape = Shape { trunk: [0.0, 1.0, 0.05], head: [0.0, 1.0, 0.1], arms: both([[0.2, -1.0, 0.0], [0.1, -1.0, 0.2]]), legs: both(STANDING_LEG) };
pub static LIMP: Shape = Shape { trunk: [0.0, 1.0, 0.2], head: [0.0, 0.8, 0.6], arms: both([[0.18, -1.0, 0.1], [0.05, -1.0, 0.25]]), legs: both([[0.1, -1.0, 0.4], [0.05, -1.0, -0.5]]) };
pub static ARCHED: Shape = Shape { trunk: [0.0, 1.0, -0.3], head: [0.0, 0.8, -0.55], arms: [[[0.85, -0.25, -0.35], [0.6, 0.35, 0.4]], [[0.75, -0.5, -0.4], [0.7, -0.1, 0.5]]], legs: both([[0.12, -1.0, 0.0], [0.05, -1.0, -0.3]]) };
pub static DOUBLED: Shape = Shape { trunk: [0.0, 0.7, 0.75], head: [0.0, 0.45, 1.0], arms: both([[0.3, -0.75, 0.55], [-0.5, -0.15, 0.75]]), legs: both([[0.12, -0.9, 0.5], [0.05, -1.0, -0.25]]) };
pub static STIFF: Shape = Shape { trunk: [0.0, 1.0, 0.0], head: [0.0, 1.0, 0.0], arms: [[[0.5, -0.8, 0.3], [0.2, 0.2, 1.0]], [[0.45, -0.9, 0.1], [0.4, -0.6, 0.7]]], legs: both([[0.14, -1.0, 0.04], [0.06, -1.0, -0.04]]) };
// Legs close together, so that a body toppling sideways does not stand on the lower foot.
pub static BOARD: Shape = Shape { trunk: [0.0, 1.0, 0.0], head: [0.0, 1.0, 0.0], arms: [[[0.2, -1.0, 0.1], [0.1, -0.6, 0.8]], [[0.25, -1.0, 0.1], [0.1, -0.9, 0.4]]], legs: both([[0.0, -1.0, 0.03], [0.0, -1.0, -0.03]]) };
pub static KNEELING: Shape = Shape { trunk: [0.05, 1.0, 0.1], head: [0.1, 0.75, 0.6], arms: both([[0.2, -1.0, 0.12], [0.08, -1.0, 0.3]]), legs: both(KNEELING_LEG) };
pub static KNEELING_BOWED: Shape = Shape { trunk: [0.0, 0.6, 0.8], head: [0.0, 0.25, 1.0], arms: both([[0.3, -0.85, 0.45], [0.15, -0.9, 0.35]]), legs: both([[0.18, -0.85, 0.5], [0.04, -0.15, -1.0]]) };
pub static KNEELING_CHAINED: Shape = Shape { trunk: [0.0, 1.0, 0.25], head: [0.0, 0.7, 0.7], arms: both([[0.85, -0.45, -0.25], [0.8, -0.6, -0.05]]), legs: both(KNEELING_LEG) };
pub static KNEELING_SPREAD: Shape = Shape { trunk: [0.0, 1.0, -0.25], head: [0.0, 0.7, -0.6], arms: both([[0.9, 0.1, -0.2], [0.85, 0.5, 0.1]]), legs: both(KNEELING_LEG) };
pub static SPREAD: Shape = Shape { trunk: [0.0, 1.0, -0.12], head: [0.0, 0.85, -0.4], arms: both([[0.95, 0.3, -0.05], [0.85, 0.5, 0.15]]), legs: [[[0.45, -0.9, 0.2], [0.3, -1.0, -0.3]], [[0.4, -0.9, -0.1], [0.3, -0.8, -0.6]]] };
pub static HANGING: Shape = Shape { trunk: [0.0, 1.0, -0.4], head: [0.0, 0.6, -0.75], arms: both([[0.4, -0.9, -0.4], [0.2, -1.0, -0.1]]), legs: both(DANGLING_LEG) };
pub static HUNG_BY_SHOULDERS: Shape = Shape { trunk: [0.0, 1.0, 0.12], head: [0.15, 0.7, 0.65], arms: both([[0.9, 0.35, 0.0], [0.35, -0.9, 0.2]]), legs: [[[0.14, -1.0, 0.3], [0.05, -1.0, -0.5]], [[0.14, -1.0, 0.05], [0.05, -1.0, -0.35]]] };
pub static CURLED: Shape = Shape { trunk: [0.0, 0.85, 0.5], head: [0.0, 0.6, 0.8], arms: both([[0.3, -0.5, 0.8], [-0.4, -0.55, 0.6]]), legs: both([[0.18, 0.2, 0.95], [0.05, -1.0, -0.35]]) };
pub static CLUTCHING: Shape = Shape { trunk: [0.1, 1.0, 0.25], head: [0.15, 0.9, 0.3], arms: both([[0.4, -0.8, 0.5], [-0.65, 0.65, 0.45]]), legs: both([[0.16, -1.0, 0.45], [0.05, -1.0, -0.5]]) };
pub static KNEELING_CLUTCHING: Shape = Shape { trunk: [-0.1, 1.0, 0.3], head: [-0.25, 0.8, 0.5], arms: both([[0.4, -0.8, 0.5], [-0.65, 0.6, 0.5]]), legs: both(KNEELING_LEG) };
pub static SITTING: Shape = Shape { trunk: [0.0, 1.0, -0.1], head: [0.0, 0.8, 0.5], arms: both([[0.45, -0.85, -0.45], [0.2, -0.95, -0.1]]), legs: [[[0.28, 0.3, 1.0], [0.05, -0.8, 0.7]], [[0.3, 0.1, 1.0], [0.1, -0.35, 1.0]]] };
pub static FALLING_BACK: Shape = Shape { trunk: [0.0, 1.0, 0.15], head: [0.0, 0.8, 0.6], arms: both([[0.65, -0.6, -0.5], [0.35, -0.9, -0.2]]), legs: [[[0.16, -0.75, 0.65], [0.05, -0.95, 0.1]], [[0.18, -0.9, 0.4], [0.05, -1.0, -0.15]]] };
pub static CATCHING: Shape = Shape { trunk: [0.0, 1.0, 0.0], head: [0.0, 0.9, -0.4], arms: both([[0.4, 0.05, 0.9], [0.1, 0.4, 0.9]]), legs: both([[0.13, -1.0, 0.12], [0.05, -1.0, -0.3]]) };
pub static SWEPT_LEGS: Shape = Shape { trunk: [0.0, 1.0, 0.15], head: [0.0, 0.9, 0.2], arms: both([[0.7, 0.1, 0.6], [0.3, 0.3, 0.9]]), legs: [[[0.15, -0.85, 0.5], [0.05, -0.9, -0.3]], [[0.2, -1.0, 0.05], [0.05, -0.8, -0.6]]] };
pub static FLOATING: Shape = Shape { trunk: [0.0, 1.0, -0.22], head: [0.0, 0.75, -0.6], arms: [[[0.75, 0.3, 0.55], [0.5, 0.4, 0.75]], [[0.7, 0.55, 0.35], [0.5, 0.6, 0.55]]], legs: [[[0.12, -0.9, 0.4], [0.05, -1.0, 0.0]], [[0.12, -1.0, 0.12], [0.05, -1.0, -0.25]]] };
pub static REACHING_UP: Shape = Shape { trunk: [0.0, 1.0, -0.1], head: [0.0, 0.9, -0.35], arms: [[[0.3, 0.9, 0.35], [0.0, 1.0, 0.25]], [[0.3, -0.95, 0.1], [0.1, -1.0, 0.3]]], legs: both(KNEELING_LEG) };
pub static FLATTENED: Shape = Shape { trunk: [0.0, 1.0, 0.0], head: [0.3, 0.95, 0.1], arms: both([[0.95, 0.1, 0.05], [0.5, 0.9, 0.0]]), legs: both([[0.3, -1.0, 0.0], [0.2, -1.0, -0.05]]) };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    Up,
    Down,
    // Lies on its left side; mirrored on its right one.
    Aside,
}

// A body at rest. Each bone of an arm or a leg lies on the floor and points so many degrees away from the head:
// outward when it lies on the back or the front, forward when it lies on a side.
pub struct Rest {
    face: Face,
    arms: [[f32; 2]; 2],
    legs: [[f32; 2]; 2],
    raised_knees: [f32; 2],
    // Degrees to the left or, on a side, forward.
    head: f32,
}

const fn rest(face: Face, arms: [[f32; 2]; 2], legs: [[f32; 2]; 2], raised_knees: [f32; 2], head: f32) -> Rest {
    Rest { face, arms, legs, raised_knees, head }
}

pub static RESTS: [Rest; 11] = [
    rest(Face::Up, [[118.0, 78.0], [146.0, 128.0]], [[168.0, 176.0], [158.0, 166.0]], [0.0, 0.0], 18.0),
    rest(Face::Up, [[58.0, 14.0], [150.0, 166.0]], [[170.0, 176.0], [150.0, 196.0]], [0.0, 0.3], -22.0),
    rest(Face::Up, [[96.0, 84.0], [88.0, 52.0]], [[156.0, 160.0], [164.0, 172.0]], [0.0, 0.0], 8.0),
    rest(Face::Up, [[160.0, 172.0], [156.0, 168.0]], [[174.0, 177.0], [170.0, 175.0]], [0.0, 0.0], 12.0),
    rest(Face::Up, [[132.0, 100.0], [70.0, 30.0]], [[146.0, 200.0], [168.0, 174.0]], [0.16, 0.0], 24.0),
    rest(Face::Down, [[72.0, 16.0], [104.0, 44.0]], [[170.0, 176.0], [162.0, 170.0]], [0.0, 0.0], 14.0),
    rest(Face::Down, [[24.0, 8.0], [160.0, 172.0]], [[172.0, 177.0], [152.0, 168.0]], [0.0, 0.0], -16.0),
    rest(Face::Down, [[150.0, 160.0], [96.0, 24.0]], [[166.0, 172.0], [170.0, 176.0]], [0.0, 0.0], 12.0),
    rest(Face::Aside, [[68.0, 36.0], [112.0, 72.0]], [[128.0, 192.0], [112.0, 196.0]], [0.0, 0.0], 14.0),
    rest(Face::Aside, [[20.0, 8.0], [136.0, 96.0]], [[162.0, 188.0], [136.0, 192.0]], [0.0, 0.0], 4.0),
    rest(Face::Aside, [[96.0, 60.0], [150.0, 128.0]], [[150.0, 186.0], [164.0, 190.0]], [0.0, 0.0], 8.0),
];

impl Rest {
    pub fn face(&self) -> Face {
        self.face
    }

    // Hips above the origin, head toward +Z.
    pub fn build(&self, lengths: &Proportions, radii: &[f32], is_mirrored: bool) -> Pose {
        let radius = |joint: Joint| radii[joint as usize];
        // Where the left and the front of the body point.
        let (left, front) = match self.face {
            Face::Up => (Vec3::NEG_X, Vec3::Y),
            Face::Down => (Vec3::X, Vec3::NEG_Y),
            Face::Aside => (vec3(0.28, -0.96, 0.0), vec3(0.96, 0.28, 0.0)),
        };
        let mut pose = Pose::ZERO;
        let is_aside = self.face == Face::Aside;
        pose[Joint::Hips].y = if is_aside { lengths.half_hips + radius(Joint::LeftHip) } else { radius(Joint::Hips) };
        let neck_height = if is_aside { lengths.half_shoulders + radius(Joint::LeftShoulder) } else { radius(Joint::Neck) };
        let drop = (neck_height - pose[Joint::Hips].y).clamp(-lengths.trunk * 0.6, lengths.trunk * 0.6);
        let trunk = vec3(0.0, drop, (lengths.trunk * lengths.trunk - drop * drop).sqrt());
        pose[Joint::Neck] = pose[Joint::Hips] + trunk;
        let along = trunk.normalize();
        let sidewards = if is_aside { front.with_y(0.0).normalize() } else { left };
        let (sine, cosine) = self.head.to_radians().sin_cos();
        pose[Joint::Head] = reach_floor(pose[Joint::Neck], vec3(0.0, 0.0, cosine) + sidewards * sine, lengths.neck, radius(Joint::Head) + if is_aside { 0.07 } else { 0.0 }, 0.75);
        for side in Side::BOTH {
            let index = side.index();
            let outward = if is_aside { sidewards } else { left * side.outward() };
            let to = |degrees: f32| {
                let (sine, cosine) = degrees.to_radians().sin_cos();
                Vec3::Z * cosine + outward * sine
            };
            let shoulder = pose[Joint::Neck] + left * (side.outward() * lengths.half_shoulders) + along * SHOULDER_RISE;
            pose[side.shoulder()] = shoulder.with_y(shoulder.y.max(radius(side.shoulder())));
            let hip = pose[Joint::Hips] + left * (side.outward() * lengths.half_hips) - along * lengths.hip_drop;
            pose[side.hip()] = hip.with_y(hip.y.max(radius(side.hip())));
            let [upper_arm, forearm] = self.arms[index].map(to);
            pose[side.elbow()] = reach_floor(pose[side.shoulder()], upper_arm, lengths.arm[0], LOWEST_JOINT, STEEPEST_DROP);
            pose[side.wrist()] = reach_floor(pose[side.elbow()], forearm, lengths.arm[1], LOWEST_JOINT, STEEPEST_DROP);
            pose[side.hand()] = reach_floor(pose[side.wrist()], forearm, lengths.hand, LOWEST_JOINT, STEEPEST_DROP);
            let [thigh, shin] = self.legs[index].map(to);
            let knee_height = radius(side.knee()) + self.raised_knees[index];
            pose[side.knee()] = reach_floor(pose[side.hip()], thigh, lengths.leg[0], knee_height, STEEPEST_DROP);
            pose[side.ankle()] = reach_floor(pose[side.knee()], shin, lengths.leg[1], LOWEST_JOINT, STEEPEST_DROP);
            let toe = match self.face {
                Face::Up => Vec3::Y * 0.7 + outward * 0.55 - Vec3::Z * 0.4,
                Face::Down => Vec3::NEG_Z + outward * 0.25,
                Face::Aside => sidewards * 0.7 - Vec3::Z * 0.6,
            };
            let toe = pose[side.ankle()] + toe.normalize() * lengths.foot;
            pose[side.toe()] = toe.with_y(toe.y.max(LOWEST_JOINT));
        }
        if is_mirrored {
            pose.swap_sides();
        }
        pose
    }
}

// The far end of a bone that points along the floor and sinks until it lies at this height.
fn reach_floor(from: Vec3, along_floor: Vec3, length: f32, height: f32, steepest: f32) -> Vec3 {
    let drop = (height - from.y).clamp(-length * steepest, length * steepest);
    let level = Vec2::new(along_floor.x, along_floor.z).normalize_or(Vec2::Y) * (length * length - drop * drop).max(0.0).sqrt();
    from + vec3(level.x, drop, level.y)
}
