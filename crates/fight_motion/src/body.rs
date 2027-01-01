use std::f32::consts::PI;
use std::sync::Arc;

use glam::{Mat3, Quat, Vec3};

use crate::error::MotionError;
use crate::filters::smooth;
use crate::joints::{Joint, Pose, Side};
use crate::limb_pace::{Haste, LARGEST_ASKED_CHANGE, LARGEST_INTENDED_CHANGE, LimbPace, LimbRoom, UNSEEN_CHANGE};
use crate::limb_reach::{LEG_LENGTH, bend_limb, softly_reached};
use crate::settling::{LimbTurn, MotionLimits};
use crate::skeleton::Skeleton;

const PALM_THICKNESS: f32 = 0.03;
const KNUCKLE_SHARE: f32 = 0.85;
const HEAD_TURN_SHARE: f32 = 0.8;
const FINGER_CURL: [f32; 3] = [1.15, 2.5, 3.3];
const THUMB_CURL_SHARE: f32 = 0.32;
const STRAIGHT_LIMB_HINGE: f32 = 0.22;
const ANKLE_TARGET_HEIGHT: f32 = 0.1;
const TOE_TARGET_HEIGHT: f32 = 0.03;
const GUARD_BOUNCE: f32 = 0.08;
const WIDEST_KNEE_TURN: f32 = 1.4;
const ARM_STRETCH: f32 = 0.95;
const LOWEST_GRIP: f32 = 0.1;
const FOLDED_ARM: f32 = 0.24;
const CLOSEST_GRIP: f32 = 0.28;
const LED_AROUND_WITHIN: f32 = 0.38;
const LED_AROUND_BY: f32 = 0.3;
const LONGEST_SHOWN_STRETCH: f32 = 0.995;
const CLOSEST_ANKLE: f32 = 0.36;
const SWIVEL_RATE: f32 = 28.0;
const SWIVEL_ACCELERATION: f32 = 280.0;
const FASTEST_KNEE_RETURN: f32 = 30.0;
const OPPOSITE_SIDE: f32 = 2.2;
const CERTAIN_BEND_METRES: f32 = 0.03;
// Sines of the angles. A leg that points further sideways has no front for its knee.
const WIDEST_LEG: f32 = 0.65;
const MOST_BACKWARD_KNEE: f32 = 0.02;
const FOOT_THICKNESS: f32 = 0.025;
const BODY_THICKNESS: f32 = 0.05;
const ELBOW_GUIDE: f32 = 0.15;
const FOOT_SOLE_BELOW_TOE: f32 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Region {
    Pelvis,
    Middle,
    Chest,
    Head,
    LeftUpperArm,
    LeftForearm,
    LeftThigh,
    LeftCalf,
    LeftFoot,
    RightUpperArm,
    RightForearm,
    RightThigh,
    RightCalf,
    RightFoot,
}

const REGION_COUNT: usize = 14;
const TRUNK: [Region; 4] = [Region::Pelvis, Region::Middle, Region::Chest, Region::Head];

// What the rest of the body follows from.
// How a frame may ask limbs for a jump.
#[derive(Clone, Copy, PartialEq)]
pub enum Suddenness {
    // A fist or a foot is as fast as the blow wants.
    Striking,
    // The same for the hands that throw, hold or protect.
    Handling,
    // The hand may jump, but an elbow that has flipped holds it back.
    Tossing,
    Rolling,
    Unexpected,
    NewAction,
    Interrupted,
}

#[derive(Clone, Copy)]
pub struct BodyShape {
    pub pelvis: Vec3,
    pub trunk: [Quat; 4],
    pub grips: [Vec3; 2],
    pub toes: [Vec3; 2],
    pub feet: [Vec3; 2],
}

impl Region {
    fn upper_arm(side: Side) -> Self {
        [Self::LeftUpperArm, Self::RightUpperArm][side.index()]
    }

    pub fn forearm(side: Side) -> Self {
        [Self::LeftForearm, Self::RightForearm][side.index()]
    }

    fn thigh(side: Side) -> Self {
        [Self::LeftThigh, Self::RightThigh][side.index()]
    }

    fn calf(side: Side) -> Self {
        [Self::LeftCalf, Self::RightCalf][side.index()]
    }

    fn foot(side: Side) -> Self {
        [Self::LeftFoot, Self::RightFoot][side.index()]
    }
}

#[derive(Clone, Copy)]
enum BoneDriver {
    Region(Region),
    Finger { side: Side, is_thumb: bool, segment: usize },
    Parent,
}

// Which way a forearm points and the axis its elbow bends around.
#[derive(Clone, Copy)]
pub struct Forearm {
    pub along: Vec3,
    pub hinge: Vec3,
}

struct LimbRest {
    upper_direction: Vec3,
    hinge: Vec3,
    upper_inverse: Quat,
    lower_inverse: Quat,
}

struct SideBones {
    upper_arm: usize,
    forearm: usize,
    thigh: usize,
    calf: usize,
    foot: usize,
    toe: usize,
}

pub struct PoseOptions {
    pub look_at: Vec3,
    pub look_weight: f32,
    // 1: the lowest foot stands where the pose says. 0: the hips hang exactly where the pose says.
    pub grounded_weight: f32,
    // 1: the lowest foot touches the ground even if the pose floats a little.
    pub planted_weight: f32,
}

pub struct FighterBody {
    skeleton: Arc<Skeleton>,
    drivers: Vec<BoneDriver>,
    root_turn: Quat,
    root_offset: Vec3,
    pub pelvis: usize,
    head: usize,
    neck: usize,
    sides: [SideBones; 2],
    pelvis_inverse: Quat,
    chest_inverse: Quat,
    arms: [LimbRest; 2],
    legs: [LimbRest; 2],
    foot_inverse: [Quat; 2],
    hip_offsets: [Vec3; 2],
    toe_from_ankle: [Vec3; 2],
    grip_from_elbow: [Vec3; 2],
    grip_inverse: [Quat; 2],
    thigh_length: f32,
    calf_length: f32,
    upper_arm_length: f32,
    foot_length: f32,
    pub ankle_height: f32,
    pub toe_height: f32,
    pub pose_scale: f32,
    regions: [Quat; REGION_COUNT],
    bends: [LimbBend; 4],
    // Both arms, then both legs.
    limb_lines: [Option<LimbLine>; 4],
    paces: [LimbPace; 4],
    pub pelvis_position: Vec3,
    pub bone_positions: Vec<Vec3>,
    pub bone_turns: Vec<Quat>,
}

fn limb_frame(primary: Vec3, hinge: Vec3) -> Quat {
    let along = primary.normalize_or(Vec3::X);
    let across = (hinge - along * hinge.dot(along))
        .try_normalize()
        .unwrap_or_else(|| along.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(along, across.cross(along), across))
}

fn driver_of(name: &str) -> BoneDriver {
    let central = match name {
        "Bip01" | "Bip01_Pelvis" | "Bip01_Spine" => Some(Region::Pelvis),
        "Bip01_Spine1" => Some(Region::Middle),
        "Bip01_Spine2" | "Bip01_L_Clavicle" | "Bip01_R_Clavicle" => Some(Region::Chest),
        "Bip01_Head" => Some(Region::Head),
        _ => None,
    };
    if let Some(region) = central {
        return BoneDriver::Region(region);
    }
    let (side, part) = if let Some(part) = name.strip_prefix("Bip01_L_") {
        (Side::Left, part)
    } else if let Some(part) = name.strip_prefix("Bip01_R_") {
        (Side::Right, part)
    } else {
        return BoneDriver::Parent;
    };
    match part {
        "UpperArm" => BoneDriver::Region(Region::upper_arm(side)),
        "Forearm" | "Hand" => BoneDriver::Region(Region::forearm(side)),
        "Thigh" => BoneDriver::Region(Region::thigh(side)),
        "Calf" => BoneDriver::Region(Region::calf(side)),
        "Foot" | "Toe0" => BoneDriver::Region(Region::foot(side)),
        _ => {
            let digits: Vec<usize> = part
                .strip_prefix("Finger")
                .map(|digits| digits.chars().filter_map(|digit| digit.to_digit(10)).map(|digit| digit as usize).collect())
                .unwrap_or_default();
            match digits[..] {
                [finger] => BoneDriver::Finger { side, is_thumb: finger == 0, segment: 0 },
                [finger, segment @ 1..=2] => BoneDriver::Finger { side, is_thumb: finger == 0, segment },
                _ => BoneDriver::Parent,
            }
        }
    }
}

impl FighterBody {
    pub fn new(skeleton: Arc<Skeleton>) -> Result<Self, MotionError> {
        let bones = skeleton.bones();
        let expect = |name: &str| skeleton.expect_bone(&format!("Bip01_{name}"));
        let at = |name: &str| expect(name).map(|index| bones[index].world_translation);
        let pelvis = expect("Pelvis")?;
        let up = at("Neck")? - at("Pelvis")?;
        let mut sides = Vec::new();
        let mut arms = Vec::new();
        let mut legs = Vec::new();
        let mut foot_inverse = [Quat::IDENTITY; 2];
        let mut hip_offsets = [Vec3::ZERO; 2];
        let mut toe_from_ankle = [Vec3::ZERO; 2];
        let mut grip_from_elbow = [Vec3::ZERO; 2];
        let mut grip_inverse = [Quat::IDENTITY; 2];
        for (side, letter) in Side::BOTH.into_iter().zip(["L", "R"]) {
            let on_side = |part: &str| expect(&format!("{letter}_{part}"));
            let side_bones = SideBones {
                upper_arm: on_side("UpperArm")?,
                forearm: on_side("Forearm")?,
                thigh: on_side("Thigh")?,
                calf: on_side("Calf")?,
                foot: on_side("Foot")?,
                toe: on_side("Toe0")?,
            };
            let position = |bone: usize| bones[bone].world_translation;
            let (hand, knuckle) = (position(on_side("Hand")?), position(on_side("Finger2")?));
            let arm = LimbRest::measure(position(side_bones.upper_arm), position(side_bones.forearm), hand, Vec3::Z);
            let leg = LimbRest::measure(position(side_bones.thigh), position(side_bones.calf), position(side_bones.foot), Vec3::NEG_Z);
            let index = side.index();
            toe_from_ankle[index] = position(side_bones.toe) - position(side_bones.foot);
            foot_inverse[index] = limb_frame(toe_from_ankle[index], leg.hinge).inverse();
            hip_offsets[index] = position(side_bones.thigh) - at("Pelvis")?;
            grip_from_elbow[index] = hand.lerp(knuckle, KNUCKLE_SHARE) - Vec3::Y * PALM_THICKNESS - position(side_bones.forearm);
            grip_inverse[index] = limb_frame(grip_from_elbow[index], arm.hinge).inverse();
            sides.push(side_bones);
            arms.push(arm);
            legs.push(leg);
        }
        let (left_thigh, left_calf, left_foot) = (at("L_Thigh")?, at("L_Calf")?, at("L_Foot")?);
        let thigh_length = left_thigh.distance(left_calf);
        let calf_length = left_calf.distance(left_foot);
        let pelvis_bone = &bones[pelvis];
        let root_turn = pelvis_bone.parent.map_or(Quat::IDENTITY, |parent| bones[parent].world_rotation);
        let root_offset = pelvis_bone.parent.map_or(Vec3::ZERO, |parent| bones[parent].world_translation);
        let incomplete = |_| MotionError::BrokenModel("a side of the body is missing");
        Ok(Self {
            drivers: bones.iter().map(|bone| driver_of(&bone.name)).collect(),
            root_turn,
            root_offset,
            pelvis,
            head: expect("Head")?,
            neck: expect("Neck")?,
            pelvis_inverse: limb_frame(at("L_Thigh")? - at("R_Thigh")?, up).inverse(),
            chest_inverse: limb_frame(at("L_UpperArm")? - at("R_UpperArm")?, up).inverse(),
            foot_inverse,
            hip_offsets,
            toe_from_ankle,
            grip_from_elbow,
            grip_inverse,
            thigh_length,
            calf_length,
            upper_arm_length: at("L_UpperArm")?.distance(at("L_Forearm")?),
            foot_length: toe_from_ankle[0].length(),
            ankle_height: left_foot.y,
            toe_height: at("L_Toe0")?.y,
            pose_scale: (thigh_length + calf_length) / LEG_LENGTH,
            regions: [Quat::IDENTITY; REGION_COUNT],
            bends: [LimbBend::default(); 4],
            limb_lines: [None; 4],
            paces: [LimbPace::default(); 4],
            pelvis_position: pelvis_bone.world_translation,
            bone_positions: bones.iter().map(|bone| bone.world_translation).collect(),
            bone_turns: bones.iter().map(|bone| bone.world_rotation).collect(),
            sides: sides.try_into().map_err(incomplete)?,
            arms: arms.try_into().map_err(|_| MotionError::BrokenModel("an arm is missing"))?,
            legs: legs.try_into().map_err(|_| MotionError::BrokenModel("a leg is missing"))?,
            skeleton,
        })
    }

    #[cfg(test)]
    pub fn skeleton(&self) -> &Skeleton {
        &self.skeleton
    }

    pub fn region(&self, region: Region) -> Quat {
        self.regions[region as usize]
    }

    pub fn head_position(&self) -> Vec3 {
        self.bone_positions[self.head]
    }

    pub fn chest_position(&self) -> Vec3 {
        self.pelvis_position.lerp(self.bone_positions[self.neck], 0.6)
    }

    pub fn toe_position(&self, side: Side) -> Vec3 {
        self.bone_positions[self.sides[side.index()].toe]
    }

    pub fn hip_position(&self, side: Side) -> Vec3 {
        self.bone_positions[self.sides[side.index()].thigh]
    }

    pub fn ankle_position(&self, side: Side) -> Vec3 {
        self.bone_positions[self.sides[side.index()].foot]
    }

    pub fn leg_length(&self) -> f32 {
        self.thigh_length + self.calf_length
    }

    pub fn ankle_for_toe(&self, side: Side, toe: Vec3) -> Vec3 {
        toe - self.region(Region::foot(side)) * self.toe_from_ankle[side.index()]
    }

    pub fn grip_position(&self, side: Side) -> Vec3 {
        let forearm = self.bone_positions[self.sides[side.index()].forearm];
        forearm + self.region(Region::forearm(side)) * self.grip_from_elbow[side.index()]
    }

    pub fn forearm(&self, side: Side) -> Forearm {
        let frame = self.region(Region::forearm(side)) * self.arms[side.index()].lower_inverse.inverse();
        Forearm { along: frame * Vec3::X, hinge: frame * Vec3::Z }
    }

    pub fn shoulder_position(&self, side: Side) -> Vec3 {
        self.bone_positions[self.sides[side.index()].upper_arm]
    }

    pub fn arm_reach(&self, side: Side) -> f32 {
        self.upper_arm_length + self.grip_from_elbow[side.index()].length()
    }

    pub fn apply_pose(&mut self, pose: &Pose, options: &PoseOptions) {
        let up = pose[Joint::Neck] - pose[Joint::Hips];
        let pelvis = limb_frame(pose[Joint::LeftHip] - pose[Joint::RightHip], up) * self.pelvis_inverse;
        let chest = limb_frame(pose[Joint::LeftShoulder] - pose[Joint::RightShoulder], up) * self.chest_inverse;
        self.regions[Region::Pelvis as usize] = pelvis;
        self.regions[Region::Chest as usize] = chest;
        self.regions[Region::Middle as usize] = pelvis.slerp(chest, 0.5);
        self.regions[Region::Head as usize] = head_turn(pose, chest, options);

        let hips_height = pose[Joint::Hips].y * self.pose_scale;
        let (mut lowest_foot, mut lowest_target) = (f32::INFINITY, f32::INFINITY);
        for side in Side::BOTH {
            let index = side.index();
            let (upper_arm, forearm, _) = self.arms[index].turns(pose[side.shoulder()], pose[side.elbow()], pose[side.wrist()], chest);
            self.regions[Region::upper_arm(side) as usize] = upper_arm;
            self.regions[Region::forearm(side) as usize] = forearm;
            let (hip, knee, ankle) = (pose[side.hip()], pose[side.knee()], pose[side.ankle()]);
            let (thigh, calf, hinge) = self.legs[index].turns(hip, knee, ankle, pelvis);
            self.regions[Region::thigh(side) as usize] = thigh;
            self.regions[Region::calf(side) as usize] = calf;
            let foot = (pose[side.toe()] - ankle).normalize_or(Vec3::Z);
            self.regions[Region::foot(side) as usize] = limb_frame(foot, hinge) * self.foot_inverse[index];
            let ankle_height = hips_height
                + (pelvis * self.hip_offsets[index]).y
                + (knee - hip).normalize_or_zero().y * self.thigh_length
                + (ankle - knee).normalize_or_zero().y * self.calf_length;
            lowest_foot = lowest_foot
                .min(ankle_height - self.ankle_height)
                .min(ankle_height + foot.y * self.foot_length - FOOT_SOLE_BELOW_TOE);
            lowest_target = lowest_target
                .min((ankle.y - ANKLE_TARGET_HEIGHT) * self.pose_scale)
                .min((pose[side.toe()].y - TOE_TARGET_HEIGHT) * self.pose_scale);
        }
        let floating = lowest_target.max(0.0);
        let floating = floating - floating.min(GUARD_BOUNCE) * options.planted_weight;
        let lift = (floating - lowest_foot) * options.grounded_weight;
        self.pelvis_position = pose[Joint::Hips] * self.pose_scale + Vec3::Y * lift;
        self.place_bones();
    }

    pub fn shape(&self, root_turn: Quat, above_fight: f32) -> BodyShape {
        let placed = |point: Vec3| root_turn * point + Vec3::Y * above_fight;
        BodyShape {
            pelvis: placed(self.pelvis_position),
            trunk: TRUNK.map(|region| root_turn * self.region(region)),
            grips: Side::BOTH.map(|side| {
                let grip = placed(self.around_shoulder(side, self.grip_position(side)));
                grip.with_y(grip.y.max(LOWEST_GRIP))
            }),
            toes: Side::BOTH.map(|side| {
                let ankle = self.bone_positions[self.sides[side.index()].foot];
                placed(self.toe_position(side) + self.around_hip(side, ankle) - ankle)
            }),
            feet: Side::BOTH.map(|side| root_turn * self.region(Region::foot(side)) * self.toe_from_ankle[side.index()]),
        }
    }

    pub fn take_shape(&mut self, shape: &BodyShape, root_turn: Quat, above_fight: f32, limits: &MotionLimits, seconds: f32) {
        let turned_back = root_turn.inverse();
        let local = |point: Vec3| turned_back * (point - Vec3::Y * above_fight);
        for (region, turn) in TRUNK.into_iter().zip(shape.trunk) {
            self.regions[region as usize] = (turned_back * turn).normalize();
        }
        self.pelvis_position = local(shape.pelvis);
        self.place_bones();
        for side in Side::BOTH {
            let index = side.index();
            let foot = (turned_back * shape.feet[index]).normalize_or(Vec3::Z);
            let turned = Quat::from_rotation_arc((self.region(Region::foot(side)) * self.toe_from_ankle[index]).normalize(), foot);
            self.regions[Region::foot(side) as usize] = (turned * self.region(Region::foot(side))).normalize();
            let (hip, shoulder) = (self.hip_position(side), self.shoulder_position(side));
            let ankle = local(shape.toes[index]) - foot * self.foot_length;
            let leg = ankle - hip;
            let stretched = softly_reached(leg.length(), self.leg_length(), 0.95, 0.99);
            let leg = leg.clamp_length_max(stretched);
            let leg = kept_away(Vec3::ZERO, less_sideways(leg, self.region(Region::Pelvis)), CLOSEST_ANKLE);
            let arm = self.clear_of_shoulder(side, local(shape.grips[index])) - shoulder;
            let arm = arm.clamp_length_max(softly_reached(arm.length(), self.arm_reach(side), 0.88, 0.985));
            let in_front = root_turn * self.region(Region::Pelvis) * Vec3::new(side.outward() * 0.2, -0.7, 1.0);
            let led_around = |limb: usize, wanted: Vec3| {
                turned_back * self.limb_lines[limb].map_or(root_turn * wanted, |line| line.led_to(root_turn * wanted, in_front, limits, seconds))
            };
            let (ankle, grip) = (hip + led_around(2 + index, leg), shoulder + led_around(index, arm));
            self.reach_with_leg(side, ankle);
            self.reach_with_grip(side, grip);
        }
        self.place_bones();
    }

    // Hands and feet stay where they are. Elbows and knees swing around them only at a believable speed, and both bones of a
    // limb are rolled so that the joint always bends the way it is built.
    pub fn settle_limbs(&mut self, limits: &MotionLimits, root_turn: Quat, root_height: f32, seconds: f32) {
        let placed = |point: Vec3| root_turn * point;
        let mut limbs = [LimbTurn { upper: Quat::IDENTITY, bent: 0.0 }; 4];
        let mut feet = [Quat::IDENTITY; 2];
        let floor = BODY_THICKNESS - root_height;
        for side in Side::BOTH {
            let index = side.index();
            let bones = &self.sides[index];
            let at = |bone: usize| placed(self.bone_positions[bone]);
            let arm = [at(bones.upper_arm), at(bones.forearm), placed(self.grip_position(side))];
            let leg = [at(bones.thigh), at(bones.calf), at(bones.foot)];
            let foot_direction = (at(bones.toe) - at(bones.foot)).normalize_or(Vec3::Z);
            let leftward = root_turn * self.region(Region::Pelvis) * Vec3::X;
            limbs[index] = self.bends[index].settle(arm, None, floor, limits, seconds);
            limbs[2 + index] = self.bends[2 + index].settle(leg, Some(leftward), floor, limits, seconds);
            feet[index] = (limb_frame(foot_direction, limbs[2 + index].upper * Vec3::Z) * self.foot_inverse[index]).normalize();
        }
        for side in Side::BOTH {
            self.regions[Region::foot(side) as usize] = (root_turn.inverse() * feet[side.index()]).normalize();
        }
        self.take_limb_turns(&limbs, root_turn);
    }

    fn take_limb_turns(&mut self, limbs: &[LimbTurn; 4], root_turn: Quat) {
        let turned_back = root_turn.inverse();
        for side in Side::BOTH {
            let index = side.index();
            let [arm, leg] = [limbs[index], limbs[2 + index]];
            let lower = |limb: LimbTurn| limb.upper * Quat::from_rotation_z(limb.bent);
            let regions = [
                (Region::upper_arm(side), arm.upper * self.arms[index].upper_inverse),
                (Region::forearm(side), lower(arm) * self.grip_inverse[index]),
                (Region::thigh(side), leg.upper * self.legs[index].upper_inverse),
                (Region::calf(side), lower(leg) * self.legs[index].lower_inverse),
            ];
            for (region, turn) in regions {
                self.regions[region as usize] = (turned_back * turn).normalize();
            }
        }
        self.place_bones();
    }

    // Moves a settled hand a little without letting the elbow swing to another side. Needs no place_bones afterwards.
    pub fn move_hand(&mut self, side: Side, grip: Vec3) {
        let index = side.index();
        let bones = &self.sides[index];
        let (shoulder, elbow) = (self.bone_positions[bones.upper_arm], self.bone_positions[bones.forearm]);
        let lengths = [self.upper_arm_length, self.grip_from_elbow[index].length()];
        let grip = kept_away(shoulder, grip, FOLDED_ARM);
        let grip = shoulder + (grip - shoulder).clamp_length_max(self.arm_reach(side) * ARM_STRETCH);
        let [upper, lower] = turned_limb([shoulder, elbow, self.grip_position(side)], grip, lengths);
        self.regions[Region::upper_arm(side) as usize] = (upper * self.arms[index].upper_inverse).normalize();
        self.regions[Region::forearm(side) as usize] = (lower * self.grip_inverse[index]).normalize();
        self.place_bones();
    }

    // A hand that would rise into its own shoulder passes beside it.
    pub fn raise_hand(&mut self, side: Side, height: f32) {
        let shoulder = self.shoulder_position(side);
        let raised = self.grip_position(side) + Vec3::Y * height - shoulder;
        let level = raised.with_y(0.0);
        let nearest_level = (FOLDED_ARM * FOLDED_ARM - raised.y * raised.y).max(0.0).sqrt();
        let passing = level.normalize_or(Vec3::X * side.outward()) * level.length().max(nearest_level);
        self.move_hand(side, shoulder + passing.with_y(raised.y));
    }

    // The same for a foot, which keeps its own direction.
    pub fn move_foot(&mut self, side: Side, ankle: Vec3) {
        let index = side.index();
        let bones = &self.sides[index];
        let leg = [bones.thigh, bones.calf, bones.foot].map(|bone| self.bone_positions[bone]);
        let [upper, lower] = turned_limb(leg, ankle, [self.thigh_length, self.calf_length]);
        self.regions[Region::thigh(side) as usize] = (upper * self.legs[index].upper_inverse).normalize();
        self.regions[Region::calf(side) as usize] = (lower * self.legs[index].lower_inverse).normalize();
        self.place_bones();
    }

    // Turns a leg around the line from hip to ankle, just far enough that its knee does not bend backwards.
    pub fn keep_knees_forward(&mut self) {
        let leftward = self.region(Region::Pelvis) * Vec3::X;
        let mut is_turned = false;
        for side in Side::BOTH {
            let bones = &self.sides[side.index()];
            let [hip, knee, ankle] = [bones.thigh, bones.calf, bones.foot].map(|bone| self.bone_positions[bone]);
            let Some(turn) = forward_turn([hip, knee, ankle], leftward) else {
                continue;
            };
            for region in [Region::thigh(side), Region::calf(side)] {
                self.regions[region as usize] = (turn * self.region(region)).normalize();
            }
            is_turned = true;
        }
        if is_turned {
            self.place_bones();
        }
    }

    // Keeps elbows, hands, knees and feet from changing their speed at once. A planted foot stays where it is.
    // Tells whether an arm is shown elsewhere than asked.
    pub fn pace_limbs(&mut self, root_turn: Quat, above_fight: f32, floor: f32, planted: [bool; 2], suddenness: Suddenness, seconds: f32) -> bool {
        let mut has_moved_an_arm = false;
        let placed = |point: Vec3| root_turn * point + Vec3::Y * above_fight;
        let leftward = root_turn * self.region(Region::Pelvis) * Vec3::X;
        for side in Side::BOTH {
            let index = side.index();
            let bones = &self.sides[index];
            let [shoulder, elbow, hip, knee, ankle] = [bones.upper_arm, bones.forearm, bones.thigh, bones.calf, bones.foot].map(|bone| placed(self.bone_positions[bone]));
            let arm = [elbow, placed(self.grip_position(side))];
            let leg = [knee, ankle];
            let (haste, allowed_change) = match suddenness {
                Suddenness::Interrupted => (Haste::Surprised, 0.0),
                Suddenness::NewAction => (Haste::Surprised, UNSEEN_CHANGE),
                Suddenness::Unexpected => (Haste::Calm, LARGEST_ASKED_CHANGE),
                Suddenness::Tossing => (Haste::Throwing, LARGEST_INTENDED_CHANGE),
                Suddenness::Striking | Suddenness::Handling | Suddenness::Rolling => (Haste::Hurried, LARGEST_INTENDED_CHANGE),
            };
            let arrives_as_asked = matches!(suddenness, Suddenness::Striking | Suddenness::Handling);
            let may_hand_jump = arrives_as_asked || suddenness == Suddenness::Tossing;
            let may_foot_jump = suddenness == Suddenness::Striking;
            for (limb, asked, may_end_jump) in [(index, arm, may_hand_jump), (2 + index, leg, may_foot_jump)] {
                let pace = &self.paces[limb];
                if (haste == Haste::Calm && pace.has_to_rush(asked, seconds)) || pace.has_to_jump(asked, allowed_change, may_end_jump, seconds) {
                    self.paces[limb].start_catching_up();
                }
            }
            let ankle_on_ground = floor + self.toe_height + ankle.y - placed(self.toe_position(side)).y;
            let arm_room = LimbRoom { upper: self.upper_arm_length, lower: self.grip_from_elbow[index].length(), shortest: FOLDED_ARM, longest: self.arm_reach(side) * LONGEST_SHOWN_STRETCH, floor: (floor + BODY_THICKNESS).min(placed(self.grip_position(side)).y) };
            let leg_room = LimbRoom { upper: self.thigh_length, lower: self.calf_length, shortest: CLOSEST_ANKLE, longest: self.leg_length() * LONGEST_SHOWN_STRETCH, floor: self.paces[2 + index].lifted_floor(ankle_on_ground.min(ankle.y), ankle, seconds) };
            let forward = |joints: [Vec3; 3]| joints[0] + forward_turn(joints, leftward).unwrap_or(Quat::IDENTITY) * (joints[1] - joints[0]);
            let shown_arm = self.paces[index].follow(shoulder, arm, &arm_room, haste, arrives_as_asked, false, |joints| joints[1], seconds);
            let shown_leg = self.paces[2 + index].follow(hip, leg, &leg_room, haste, may_foot_jump, planted[index], forward, seconds);
            let turned_back = root_turn.inverse();
            let frames = |start: Vec3, asked: [Vec3; 2], [middle, end]: [Vec3; 2]| {
                let hinge_of = |middle: Vec3, end: Vec3| (middle - start).cross(end - middle);
                let hinge = hinge_of(middle, end).try_normalize().unwrap_or_else(|| hinge_of(asked[0], asked[1]));
                [limb_frame(middle - start, hinge), limb_frame(end - middle, hinge)].map(|frame| turned_back * frame)
            };
            has_moved_an_arm |= shown_arm.is_some();
            if let Some(shown) = shown_arm {
                let [upper, lower] = frames(shoulder, arm, shown);
                self.regions[Region::upper_arm(side) as usize] = (upper * self.arms[index].upper_inverse).normalize();
                self.regions[Region::forearm(side) as usize] = (lower * self.grip_inverse[index]).normalize();
            }
            if let Some(shown) = shown_leg {
                let [upper, lower] = frames(hip, leg, shown);
                self.regions[Region::thigh(side) as usize] = (upper * self.legs[index].upper_inverse).normalize();
                self.regions[Region::calf(side) as usize] = (lower * self.legs[index].lower_inverse).normalize();
            }
        }
        self.place_bones();
        has_moved_an_arm
    }

    // Has to know how arms and legs are shown at last.
    pub fn notice_limb_lines(&mut self, root_turn: Quat, seconds: f32) {
        for side in Side::BOTH {
            let index = side.index();
            let arm = self.grip_position(side) - self.shoulder_position(side);
            let leg = self.ankle_position(side) - self.hip_position(side);
            for (limb, line) in [(index, arm), (2 + index, leg)] {
                let line = root_turn * line;
                let turned = self.limb_lines[limb].map_or(0.0, |before| before.line.angle_between(line));
                let spin = if seconds > 1e-4 { turned / seconds } else { 0.0 };
                self.limb_lines[limb] = Some(LimbLine { line, spin });
            }
        }
    }

    pub fn forget_turning(&mut self) {
        self.limb_lines = [None; 4];
        self.paces = [LimbPace::default(); 4];
        self.bends = [LimbBend::default(); 4];
    }

    // How far the body must rise until hips, head, shoulders, elbows and knees rest on the ground instead of in it.
    // During a throw the hands must stay on the body, which a lift for the feet would prevent.
    pub fn missing_height(&self, root_height: f32, counts_feet: bool) -> f32 {
        let [left, right] = &self.sides;
        let thick = [self.pelvis, self.head, left.upper_arm, right.upper_arm, left.forearm, right.forearm, left.calf, right.calf];
        let thin = [left.foot, right.foot];
        let missing = |bones: &[usize], thickness: f32| bones.iter().map(|&bone| thickness - self.bone_positions[bone].y - root_height).fold(0.0, f32::max);
        missing(&thick, BODY_THICKNESS).max(if counts_feet { missing(&thin, FOOT_THICKNESS) } else { 0.0 })
    }

    // How deep the middle of an elbow or knee is in the ground.
    pub fn sunken_depth(&self, root_height: f32) -> f32 {
        let joints = self.sides.iter().flat_map(|side| [side.forearm, side.calf]);
        joints.map(|bone| 0.001 - self.bone_positions[bone].y - root_height).fold(0.0, f32::max)
    }

    pub fn raise(&mut self, height: f32) {
        if height > 0.0 {
            self.pelvis_position.y += height;
            self.place_bones();
        }
    }

    pub fn place_bones(&mut self) {
        let skeleton = self.skeleton.clone();
        let bones = skeleton.bones();
        for &index in skeleton.parents_first() {
            let bone = &bones[index];
            let Some(parent) = bone.parent else {
                self.bone_turns[index] = bone.world_rotation;
                self.bone_positions[index] = bone.world_translation;
                continue;
            };
            let parent_turn = self.bone_turns[parent];
            self.bone_turns[index] = match self.drivers[index] {
                BoneDriver::Region(region) => self.region(region) * bone.world_rotation,
                BoneDriver::Finger { side, is_thumb, segment } => {
                    self.region(Region::forearm(side)) * finger_curl(side, is_thumb, segment) * bone.world_rotation
                }
                BoneDriver::Parent => parent_turn * bone.rotation,
            }
            .normalize();
            self.bone_positions[index] = if index == self.pelvis {
                self.pelvis_position
            } else {
                self.bone_positions[parent] + parent_turn * bone.translation
            };
        }
    }

    pub fn write_local_rotations(&self, rotations: &mut Vec<Quat>) {
        rotations.clear();
        rotations.extend(self.skeleton.bones().iter().zip(&self.bone_turns).map(|(bone, turn)| match bone.parent {
            Some(parent) => (self.bone_turns[parent].inverse() * *turn).normalize(),
            None => bone.rotation,
        }));
    }

    pub fn pelvis_translation(&self) -> Vec3 {
        self.root_turn.inverse() * (self.pelvis_position - self.root_offset)
    }

    // Puts the ankle at the target; the foot keeps its own direction. Needs place_bones afterwards.
    pub fn reach_with_leg(&mut self, side: Side, ankle: Vec3) {
        let bones = &self.sides[side.index()];
        let (hip, knee, old_ankle) = (self.bone_positions[bones.thigh], self.bone_positions[bones.calf], self.bone_positions[bones.foot]);
        let kneecap = (ankle - hip).cross(self.region(Region::Pelvis) * Vec3::X).normalize_or_zero();
        let pole = knee - (hip + old_ankle) * 0.5 + kneecap * 0.04;
        let leg = bend_limb(hip, ankle, self.thigh_length, self.calf_length, pole);
        self.turn_limb([Region::thigh(side), Region::calf(side)], [hip, knee, old_ankle], [leg.middle, leg.end]);
    }

    // A fist on its way through its own shoulder is led around in front of it.
    fn around_shoulder(&self, side: Side, grip: Vec3) -> Vec3 {
        let forward = self.region(Region::Chest) * Vec3::new(side.outward() * 0.3, -0.5, 1.0).normalize();
        led_around(self.shoulder_position(side), forward, grip)
    }

    fn clear_of_shoulder(&self, side: Side, grip: Vec3) -> Vec3 {
        kept_away(self.shoulder_position(side), grip, CLOSEST_GRIP)
    }

    pub fn within_reach(&self, side: Side, grip: Vec3) -> Vec3 {
        let shoulder = self.shoulder_position(side);
        shoulder + (self.clear_of_shoulder(side, grip) - shoulder).clamp_length_max(self.arm_reach(side) * ARM_STRETCH)
    }

    fn around_hip(&self, side: Side, ankle: Vec3) -> Vec3 {
        let forward = self.region(Region::Pelvis) * Vec3::new(side.outward() * 0.2, -0.7, 1.0).normalize();
        led_around(self.hip_position(side), forward, ankle)
    }

    // Puts the closed fist at the target. Needs place_bones afterwards.
    pub fn reach_with_grip(&mut self, side: Side, grip: Vec3) {
        let bones = &self.sides[side.index()];
        let (shoulder, elbow, old_grip) = (self.bone_positions[bones.upper_arm], self.bone_positions[bones.forearm], self.grip_position(side));
        let outward = self.region(Region::Chest) * Vec3::new(side.outward() * 0.5, -1.0, -0.25);
        let pole = elbow - (shoulder + old_grip) * 0.5 + outward * ELBOW_GUIDE;
        let arm = bend_limb(shoulder, grip, self.upper_arm_length, self.grip_from_elbow[side.index()].length(), pole);
        self.turn_limb([Region::upper_arm(side), Region::forearm(side)], [shoulder, elbow, old_grip], [arm.middle, arm.end]);
    }

    fn turn_limb(&mut self, [upper, lower]: [Region; 2], [start, middle, end]: [Vec3; 3], [new_middle, new_end]: [Vec3; 2]) {
        let turn = |from: Vec3, to: Vec3| Quat::from_rotation_arc(from.normalize_or(Vec3::NEG_Y), to.normalize_or(Vec3::NEG_Y));
        let upper_turn = turn(middle - start, new_middle - start);
        let carried_lower = upper_turn * (end - middle);
        let lower_turn = turn(carried_lower, new_end - new_middle) * upper_turn;
        self.regions[upper as usize] = (upper_turn * self.region(upper)).normalize();
        self.regions[lower as usize] = (lower_turn * self.region(lower)).normalize();
    }
}

fn led_around(joint: Vec3, forward: Vec3, point: Vec3) -> Vec3 {
    let nearness = (1.0 - point.distance(joint) / LED_AROUND_WITHIN).max(0.0);
    point + forward * (LED_AROUND_BY * nearness * nearness)
}

fn less_sideways(leg: Vec3, pelvis: Quat) -> Vec3 {
    let (length, leftward) = (leg.length(), pelvis * Vec3::X);
    let sideways = leg.dot(leftward) / length.max(1e-4);
    if sideways.abs() <= WIDEST_LEG {
        return leg;
    }
    let downward = pelvis * Vec3::new(0.0, -1.0, 0.5) * (length * (sideways.abs() - WIDEST_LEG));
    let rest = (leg - leftward * (sideways * length) + downward).normalize_or(pelvis * Vec3::NEG_Y);
    (leftward * (WIDEST_LEG * sideways.signum()) + rest * (1.0 - WIDEST_LEG * WIDEST_LEG).sqrt()) * length
}

fn kept_away(joint: Vec3, point: Vec3, closest: f32) -> Vec3 {
    let away = point - joint;
    let distance = away.length().max(1e-4);
    joint + away * (distance.max(closest) / distance)
}

fn head_turn(pose: &Pose, chest: Quat, options: &PoseOptions) -> Quat {
    let chest_up = chest * Vec3::Y;
    let neck_direction = (pose[Joint::Head] - pose[Joint::Neck])
        .normalize_or(chest_up)
        .lerp(chest_up, 0.45)
        .normalize_or(chest_up);
    let carried = Quat::from_rotation_arc(chest_up, neck_direction) * chest;
    let forward = (options.look_at - pose[Joint::Head]).normalize_or(Vec3::Z);
    let left = Vec3::Y.cross(forward).normalize_or(Vec3::X);
    let looking = Quat::from_mat3(&Mat3::from_cols(left, forward.cross(left), forward));
    carried.slerp(looking, HEAD_TURN_SHARE * options.look_weight)
}

fn finger_curl(side: Side, is_thumb: bool, segment: usize) -> Quat {
    let axis = if is_thumb { Vec3::new(0.2 * side.outward(), 0.9, 1.0) } else { Vec3::new(0.0, 0.1, 1.0) };
    let share = if is_thumb { THUMB_CURL_SHARE } else { 1.0 };
    Quat::from_axis_angle(axis.normalize(), -side.outward() * FINGER_CURL[segment] * share)
}

// From shoulder to fist or from hip to ankle, turned like the world, and how fast it turns in radians per second.
#[derive(Clone, Copy)]
struct LimbLine {
    line: Vec3,
    spin: f32,
}

impl LimbLine {
    // A fist that would cross its own shoulder is on the other side at once. It has to go around instead.
    fn led_to(&self, wanted: Vec3, in_front: Vec3, limits: &MotionLimits, seconds: f32) -> Vec3 {
        let radius = wanted.length().max(1e-3);
        let fastest = (self.spin + limits.acceleration * seconds / radius).min(limits.speed / radius);
        let angle = self.line.angle_between(wanted);
        let allowed = fastest * seconds;
        if angle <= allowed || seconds < 1e-4 {
            return wanted;
        }
        let line = self.line.normalize_or(Vec3::NEG_Y);
        // To the opposite side it passes in front of the body.
        let toward = if angle > OPPOSITE_SIDE { in_front.normalize() } else { wanted / radius };
        let share = (allowed / line.angle_between(toward).max(1e-3)).min(1.0);
        Quat::IDENTITY.slerp(Quat::from_rotation_arc(line, toward), share) * line * radius
    }
}

// Which way an elbow or knee bends, remembered from frame to frame.
#[derive(Clone, Copy, Default)]
struct LimbBend {
    before: Option<BendBefore>,
}

#[derive(Clone, Copy)]
struct BendBefore {
    // From the first to the last joint.
    line: Vec3,
    bend: Vec3,
    // Radians per second around the line.
    spin: f32,
}

impl LimbBend {
    fn settle(&mut self, [start, middle, end]: [Vec3; 3], leftward: Option<Vec3>, floor: f32, limits: &MotionLimits, seconds: f32) -> LimbTurn {
        let line = (end - start).normalize_or(Vec3::NEG_Y);
        let across = |direction: Vec3| direction - line * direction.dot(line);
        let angle_from = |from: Vec3, to: Vec3| from.cross(to).dot(line).atan2(from.dot(to));
        let offset = across(middle - start);
        let radius = offset.length();
        let front = leftward.map(|leftward| line.cross(leftward));
        let wanted = offset.try_normalize().or(front.and_then(Vec3::try_normalize)).unwrap_or_else(|| line.any_orthonormal_vector());
        let base_height = start.y + line.y * (middle - start).dot(line);
        // An elbow looks for a way out of the ground.
        let wanted = if leftward.is_none() { risen_bend(base_height, wanted * radius, line, floor) * wanted } else { wanted };
        let before = self.before.unwrap_or(BendBefore { line, bend: wanted, spin: 0.0 });

        let turned_along = across(Quat::from_rotation_arc(before.line, line) * before.bend).normalize_or(wanted);
        // The side of a nearly straight limb says little.
        let gap = angle_from(turned_along, wanted) * smooth(radius / CERTAIN_BEND_METRES);
        let wanted_spin = gap.signum() * (gap.abs() * SWIVEL_RATE).min((gap.abs() * SWIVEL_ACCELERATION).sqrt()).min(limits.swivel_speed);
        let most_change = SWIVEL_ACCELERATION * seconds;
        let spin = before.spin + (wanted_spin - before.spin).clamp(-most_change, most_change);
        let mut swivel = spin * seconds;
        if let Some((front, sureness)) = front.and_then(|front| Some((front.try_normalize()?, front.length()))) {
            let away = angle_from(front, turned_along);
            let widest = WIDEST_KNEE_TURN + (PI - WIDEST_KNEE_TURN) * (1.0 - smooth(sureness * 2.5));
            let hurry = FASTEST_KNEE_RETURN * seconds;
            swivel = swivel.clamp((-widest - away).min(0.0), (widest - away).max(0.0));
            swivel += (away.clamp(-widest, widest) - away).clamp(-hurry, hurry);
        }
        let mut bend = Quat::from_axis_angle(line, swivel) * turned_along;
        let limb = [start, start + line * (middle - start).dot(line) + bend * radius, end];
        if let Some(turn) = leftward.and_then(|leftward| forward_turn(limb, leftward)) {
            bend = turn * bend;
        }
        let mut radius = radius;
        if leftward.is_some() && base_height + bend.y * radius < floor && bend.y < 0.0 {
            // A knee that points into the ground straightens the leg.
            radius = ((base_height - floor) / -bend.y).clamp(0.0, radius);
        }
        self.before = Some(BendBefore { line, bend, spin });
        let middle = start + line * (middle - start).dot(line) + bend * radius;
        LimbTurn { upper: limb_frame(middle - start, bend.cross(line)), bent: (middle - start).angle_between(end - middle) }
    }
}

// The smallest turn around the limb that takes its elbow or knee out of the ground.
fn risen_bend(base_height: f32, bend: Vec3, line: Vec3, floor: f32) -> Quat {
    let (upward, across) = (bend.y, line.cross(bend).y);
    let highest = upward.hypot(across);
    let missing = floor - base_height;
    if upward >= missing || highest < 1e-3 {
        return Quat::IDENTITY;
    }
    let top = across.atan2(upward);
    let off_top = (missing / highest).clamp(-1.0, 1.0).acos();
    Quat::from_axis_angle(line, top - off_top * top.signum())
}

// The smallest turn around the line from hip to ankle after which the knee does not bend backwards.
fn forward_turn([hip, knee, ankle]: [Vec3; 3], leftward: Vec3) -> Option<Quat> {
    let hinge = (knee - hip).normalize_or_zero().cross((ankle - knee).normalize_or_zero());
    if hinge.dot(leftward) >= -MOST_BACKWARD_KNEE {
        return None;
    }
    let line = (ankle - hip).normalize_or(Vec3::NEG_Y);
    let level = leftward - line * leftward.dot(line);
    let away = level.cross(hinge).dot(line).atan2(level.dot(hinge));
    let widest = (-MOST_BACKWARD_KNEE / (level.length() * hinge.length())).clamp(-1.0, 1.0).acos();
    Some(Quat::from_axis_angle(line, away.clamp(-widest, widest) - away))
}

// How both bones of a limb lie when its end moves and its bend is carried along.
fn turned_limb([start, middle, end]: [Vec3; 3], new_end: Vec3, [upper_length, lower_length]: [f32; 2]) -> [Quat; 2] {
    let line = (end - start).normalize_or(Vec3::NEG_Y);
    let new_line = (new_end - start).normalize_or(line);
    let bend = Quat::from_rotation_arc(line, new_line) * (middle - start);
    let limb = bend_limb(start, new_end, upper_length, lower_length, bend);
    let hinge = (limb.middle - start).cross(limb.end - limb.middle);
    [limb_frame(limb.middle - start, hinge), limb_frame(limb.end - limb.middle, hinge)]
}

impl LimbRest {
    fn measure(first: Vec3, middle: Vec3, last: Vec3, bend_toward: Vec3) -> Self {
        let (upper, lower) = ((middle - first).normalize(), (last - middle).normalize());
        let hinge = upper.cross(bend_toward).normalize();
        Self {
            upper_direction: upper,
            hinge,
            upper_inverse: limb_frame(upper, hinge).inverse(),
            lower_inverse: limb_frame(lower, hinge).inverse(),
        }
    }

    fn turns(&self, first: Vec3, middle: Vec3, last: Vec3, parent_turn: Quat) -> (Quat, Quat, Vec3) {
        let carried = parent_turn * self.upper_direction;
        let upper = (middle - first).normalize_or(carried);
        let lower = (last - middle).normalize_or(upper);
        let straight_hinge = Quat::from_rotation_arc(carried, upper) * parent_turn * self.hinge;
        let hinge = upper.cross(lower) + straight_hinge * STRAIGHT_LIMB_HINGE;
        (limb_frame(upper, hinge) * self.upper_inverse, limb_frame(lower, hinge) * self.lower_inverse, hinge)
    }
}
