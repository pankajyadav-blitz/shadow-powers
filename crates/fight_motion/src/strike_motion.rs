use fight_core::StrikeSpec;
use glam::Vec3;

use crate::filters::smooth;
use crate::joints::{FIRST_LEG_JOINT, Joint, Pose, Side};
use crate::limb_reach::{lower_body, move_ankle, move_wrist, shift_ankle};
use crate::moves::{CLIP_FRAMES_PER_SECOND, Clip, MoveLibrary, StrikingLimb};
use crate::view::StrikeView;
use crate::weapon_style::{Carry, WeaponStyle, uses_whole_body_clip};

const HIT_OPENS_BEFORE_IMPACT_SECONDS: f32 = 2.1 / CLIP_FRAMES_PER_SECOND;
const SOFTENING_LAG_SECONDS: f32 = 0.024;
const BLEND_OUT_SECONDS: f32 = 0.22;
const AIM_WINDOW_SECONDS: f32 = 0.15;
const AIM_FADES_OVER_METRES: f32 = 0.15;
const STRUCK_BODY_MOVES_AWAY: f32 = 0.12;
const AIM_STARTS_BEFORE_IMPACT: f32 = 0.12;
const AIM_ENDS_AFTER_IMPACT: f32 = 0.17;
const AIM_FADE_SECONDS: f32 = 0.09;
const LUNGE_METRES: f32 = 0.13;
pub const FIST_RADIUS: f32 = 0.17;
pub const FOOT_THICKNESS: f32 = 0.12;

#[derive(Clone, Copy)]
pub struct StrikeMoment {
    pub clip: Clip,
    pub spec: &'static StrikeSpec,
    pub seconds: f32,
    pub is_mirrored: bool,
    // Opponent's head, neck and chest in the fighter's pose space.
    pub targets: [Vec3; 3],
    pub gap: f32,
    pub is_grounded: bool,
}

impl StrikeMoment {
    pub fn limb(&self) -> StrikingLimb {
        match self.clip.striking_limb() {
            StrikingLimb::Hand(side) if self.is_mirrored => StrikingLimb::Hand(side.other()),
            limb => limb,
        }
    }

    pub fn target(&self) -> Vec3 {
        let [head, neck, chest] = self.targets;
        match self.clip {
            Clip::LowKick | Clip::FrontKick => chest,
            Clip::HeavyPunch => neck,
            _ if self.spec.uses_weapon => chest,
            _ => head,
        }
    }

    // On the line from the hips to the neck, which is as far below the chest as the head is above it.
    pub fn nearest_target(&self, from: Vec3) -> Vec3 {
        let [head, neck, chest] = self.targets;
        let hips = chest * 2.0 - head;
        let line = neck - hips;
        hips + line * ((from - hips).dot(line) / line.length_squared().max(1e-6)).clamp(0.0, 1.0)
    }

    // 1 from just before the hit window opens until the blow is through.
    pub fn aim_weight(&self, moves: &MoveLibrary) -> f32 {
        let from_impact = self.seconds - moves.impact_seconds(self.clip);
        let in_reach = 1.0 - smooth((self.gap - self.spec.reach_um as f32 * 1e-6 - STRUCK_BODY_MOVES_AWAY) / AIM_FADES_OVER_METRES);
        let rising = smooth((from_impact + AIM_STARTS_BEFORE_IMPACT) / AIM_FADE_SECONDS);
        rising * smooth((AIM_ENDS_AFTER_IMPACT - from_impact) / AIM_FADE_SECONDS) * in_reach
    }
}

// The motion runs slightly ahead of the fight so that, after softening, the blow arrives when the hit window opens.
pub fn shown_clip_seconds(strike: &StrikeView, moves: &MoveLibrary) -> f32 {
    let clip = Clip::of_strike(strike.spec);
    let (impact, end) = (moves.impact_seconds(clip), moves.duration_seconds(clip));
    let playback_speed = strike.spec.speed_percent as f32 / 100.0;
    let opens = impact - HIT_OPENS_BEFORE_IMPACT_SECONDS;
    let longest_lead = HIT_OPENS_BEFORE_IMPACT_SECONDS + SOFTENING_LAG_SECONDS * playback_speed;
    let settled = smooth((strike.clip_seconds - impact) / (end - impact));
    strike.clip_seconds + longest_lead * smooth(strike.clip_seconds / opens) * (1.0 - settled)
}

pub fn is_mirrored_for(style: &WeaponStyle, clip: Clip) -> bool {
    let holds_with_right_hand = matches!(style.carry, Carry::TwoHanded { .. } | Carry::OneHanded | Carry::Chained);
    holds_with_right_hand && matches!(clip, Clip::Cross | Clip::Hook)
}

pub fn pose_strike(pose: &mut Pose, moves: &MoveLibrary, strike: &StrikeMoment) {
    let (duration, impact) = (moves.duration_seconds(strike.clip), moves.impact_seconds(strike.clip));
    let mut struck = moves.sample(strike.clip, strike.seconds);
    if strike.is_mirrored {
        struck.swap_sides();
    }
    if !uses_whole_body_clip(strike.spec, strike.clip) {
        put_on_stance(&mut struck, pose);
        let recovery = (duration - strike.seconds) / (duration - impact);
        lunge(&mut struck, smooth(strike.seconds / impact) * smooth(recovery));
    }
    pose.blend_toward(&struck, smooth((duration - strike.seconds) / BLEND_OUT_SECONDS));
    if strike.spec.uses_weapon || !strike.is_grounded {
        return;
    }
    let reach = strike.spec.reach_um as f32 * 1e-6;
    let in_reach = 1.0 - smooth((strike.gap - reach) / AIM_FADES_OVER_METRES);
    let aim_weight = smooth(1.0 - (strike.seconds - impact).abs() / AIM_WINDOW_SECONDS) * 0.85 * in_reach;
    let [head, neck, chest] = strike.targets;
    let target = match strike.clip {
        Clip::LowKick | Clip::FrontKick => chest,
        Clip::HeavyPunch => neck,
        _ => head,
    };
    match strike.limb() {
        StrikingLimb::Hand(side) => move_wrist(pose, side, target - Vec3::Z * FIST_RADIUS, aim_weight, 0.9),
        StrikingLimb::Foot(side) => move_ankle(pose, side, target - Vec3::Z * FOOT_THICKNESS, aim_weight * 0.6),
    }
}

fn put_on_stance(struck: &mut Pose, stance: &Pose) {
    let shift = stance[Joint::Hips] - struck[Joint::Hips];
    for joint in struck.upper_body_mut() {
        *joint += shift;
    }
    struck.0[FIRST_LEG_JOINT..].copy_from_slice(&stance.0[FIRST_LEG_JOINT..]);
}

fn lunge(pose: &mut Pose, weight: f32) {
    let is_left_in_front = pose[Joint::LeftAnkle].z > pose[Joint::RightAnkle].z;
    let front = if is_left_in_front { Side::Left } else { Side::Right };
    lower_body(pose, 0.07 * weight, 0.05 * weight);
    shift_ankle(pose, front, Vec3::Z * LUNGE_METRES * weight);
    shift_ankle(pose, front.other(), Vec3::NEG_Z * LUNGE_METRES * weight);
}
