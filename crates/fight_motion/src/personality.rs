use std::collections::HashMap;

use fight_core::FighterName;
use glam::{Quat, Vec3, vec3};
use serde::Deserialize;

use crate::error::MotionError;
use crate::filters::smooth;
use crate::joints::{Joint, Pose, Side};
use crate::limb_reach::{lower_body, move_ankle, move_wrist, twist_upper_body};

const ANKLE_HEIGHT: f32 = 0.1;
const BREATH_METRES: f32 = 0.006;

const STANDING: Pose = Pose([
    vec3(0.0, 1.03, 0.0), vec3(0.0, 1.31, 0.01), vec3(0.0, 1.5, 0.03), vec3(0.2, 1.36, 0.0), vec3(0.27, 1.07, -0.02), vec3(0.29, 0.81, 0.05),
    vec3(0.29, 0.73, 0.08), vec3(-0.2, 1.36, 0.0), vec3(-0.27, 1.07, -0.02), vec3(-0.29, 0.81, 0.05), vec3(-0.29, 0.73, 0.08), vec3(0.09, 0.93, 0.0),
    vec3(0.11, 0.52, 0.05), vec3(0.12, 0.1, 0.0), vec3(0.15, 0.03, 0.13), vec3(-0.09, 0.93, 0.0), vec3(-0.11, 0.52, 0.05), vec3(-0.12, 0.1, 0.0),
    vec3(-0.15, 0.03, 0.13),
]);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum JumpStyle {
    Tuck,
    Flip,
    Heavy,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ThrowStyle {
    Slam,
    Wheel,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Stance {
    depth: f32,
    lean: f32,
    stretch: f32,
    wide: f32,
    turn: f32,
    // Speed, then height or width.
    bounce: [f32; 2],
    sway: [f32; 2],
    left: Vec3Numbers,
    right: Vec3Numbers,
}

type Vec3Numbers = [f32; 3];

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Walk {
    pub stride: f32,
    pub lift: f32,
    pub bob: f32,
    pub twist: f32,
    pub lean: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmoteKey {
    at: f32,
    depth: f32,
    lean: f32,
    twist: f32,
    shift: [f32; 2],
    look: [f32; 2],
    point: Vec3Numbers,
    elbows: f32,
    left_foot: Vec3Numbers,
    right_foot: Vec3Numbers,
    left: Vec3Numbers,
    right: Vec3Numbers,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Emote {
    seconds: f32,
    keys: Vec<EmoteKey>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Personality {
    pub stance: Stance,
    pub walk: Walk,
    pub jump: JumpStyle,
    pub throw: ThrowStyle,
    pub emote: Emote,
    pub victory: EmoteKey,
}

fn key_of(fighter: FighterName) -> String {
    match fighter {
        FighterName::Kenji => "ronin".to_owned(),
        _ => format!("{fighter:?}").to_lowercase(),
    }
}

pub fn personalities_from_json(text: &str) -> Result<Vec<Personality>, MotionError> {
    let mut by_key: HashMap<String, Personality> = serde_json::from_str(text)?;
    FighterName::ALL
        .into_iter()
        .map(|fighter| {
            let personality = by_key.remove(&key_of(fighter)).ok_or(MotionError::BrokenModel("a fighter has no personality"))?;
            let keys = &personality.emote.keys;
            let is_complete = keys.len() > 1 && keys[0].at <= 0.0 && keys[keys.len() - 1].at >= personality.emote.seconds && personality.emote.seconds > 0.0;
            if is_complete && personality.walk.stride > 0.0 { Ok(personality) } else { Err(MotionError::BrokenModel("a personality is incomplete")) }
        })
        .collect()
}

fn mixed<const COUNT: usize>(from: [f32; COUNT], to: [f32; COUNT], share: f32) -> [f32; COUNT] {
    std::array::from_fn(|index| from[index] + (to[index] - from[index]) * share)
}

impl EmoteKey {
    fn toward(&self, next: &Self, share: f32) -> Self {
        let [depth, lean, twist, elbows] = mixed([self.depth, self.lean, self.twist, self.elbows], [next.depth, next.lean, next.twist, next.elbows], share);
        Self {
            at: self.at,
            depth,
            lean,
            twist,
            elbows,
            shift: mixed(self.shift, next.shift, share),
            look: mixed(self.look, next.look, share),
            point: mixed(self.point, next.point, share),
            left_foot: mixed(self.left_foot, next.left_foot, share),
            right_foot: mixed(self.right_foot, next.right_foot, share),
            left: mixed(self.left, next.left, share),
            right: mixed(self.right, next.right, share),
        }
    }

    pub fn weapon_direction(&self) -> Vec3 {
        Vec3::from(self.point).normalize_or(Vec3::Y)
    }

    // A point three metres away in the direction of the gaze.
    pub fn look_point(&self, pose: &Pose) -> Vec3 {
        let [turn, nod] = self.look;
        pose[Joint::Head] + vec3(turn.sin(), -nod.sin(), turn.cos() * nod.cos()) * 3.0
    }
}

impl Emote {
    pub fn moment(&self, clock: f32) -> EmoteKey {
        let now = clock.rem_euclid(self.seconds);
        let next = self.keys.partition_point(|key| key.at <= now).clamp(1, self.keys.len() - 1);
        let (from, to) = (&self.keys[next - 1], &self.keys[next]);
        from.toward(to, smooth((now - from.at) / (to.at - from.at)))
    }
}

fn shift_above_feet(pose: &mut Pose, offset: Vec3) {
    for joint in pose.upper_body_mut() {
        *joint += offset;
    }
    for side in Side::BOTH {
        pose[side.hip()] += offset;
    }
}

pub fn take_stance(pose: &mut Pose, stance: &Stance, seconds: f32) {
    let ([bounce_speed, bounce_height], [sway_speed, sway_width]) = (stance.bounce, stance.sway);
    let middle = (pose[Joint::LeftAnkle].z + pose[Joint::RightAnkle].z) / 2.0;
    let dip = stance.depth + bounce_height * (1.0 - (seconds * bounce_speed * 2.0).cos());
    let across = (seconds * sway_speed * 2.0).sin() * sway_width;
    shift_above_feet(pose, vec3(across, 0.0, across * 0.5));
    lower_body(pose, dip, stance.lean + across * 0.4);
    for side in Side::BOTH {
        let ankle = pose[side.ankle()];
        move_ankle(pose, side, vec3(ankle.x * stance.wide, ankle.y, middle + (ankle.z - middle) * stance.stretch), 1.0);
    }
    twist_upper_body(pose, stance.turn);
}

pub fn guard_with_hands(pose: &mut Pose, stance: &Stance, sides: &[Side]) {
    for &side in sides {
        let from_neck = Vec3::from([stance.left, stance.right][side.index()]);
        move_wrist(pose, side, pose[Joint::Neck] + from_neck, 1.0, 0.6);
    }
}

pub fn emote_pose(moment: &EmoteKey, clock: f32) -> Pose {
    let mut pose = STANDING;
    let breath = (clock * 1.9).sin() * BREATH_METRES;
    let [across, forward] = moment.shift;
    shift_above_feet(&mut pose, vec3(across, 0.0, forward));
    for (side, [x, y, z]) in Side::BOTH.into_iter().zip([moment.left_foot, moment.right_foot]) {
        move_ankle(&mut pose, side, vec3(x, ANKLE_HEIGHT + y, z), 1.0);
        if y > 0.05 {
            pose[side.toe()].y -= 0.05;
        }
    }
    lower_body(&mut pose, 0.02 + moment.depth, moment.lean);
    for joint in [Joint::Neck, Joint::Head, Joint::LeftShoulder, Joint::RightShoulder] {
        pose[joint].y += breath;
    }
    twist_upper_body(&mut pose, moment.twist);
    for (side, from_neck) in Side::BOTH.into_iter().zip([moment.left, moment.right]) {
        let wrist = pose[Joint::Neck] + Vec3::from(from_neck) + Vec3::Y * breath;
        move_wrist(&mut pose, side, wrist, 1.0, moment.elbows);
    }
    pose
}

// Tips the whole body around the hips: positive falls forward.
pub fn pitch_body(pose: &mut Pose, angle: f32) {
    let hips = pose[Joint::Hips];
    let turn = Quat::from_rotation_x(angle);
    for joint in &mut pose.0 {
        *joint = hips + turn * (*joint - hips);
    }
}
