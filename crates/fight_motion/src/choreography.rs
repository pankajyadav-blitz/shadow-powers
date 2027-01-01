use std::f32::consts::PI;

use fight_core::{FighterState, PowerKind};
use glam::{Quat, Vec3, vec3};

use crate::casts::pose_cast;
use crate::evasion::{Evasion, pose_evasion};
use crate::filters::smooth;
use crate::gait::{Gait, pose_steps};
use crate::gestures::{Gesture, pose_gesture};
use crate::joints::{COMMON_POSE_SCALE, Joint, Pose, Side};
use crate::limb_reach::{lower_body, move_ankle, move_wrist, shift_ankle, twist_upper_body};
use crate::moves::{Clip, MoveLibrary, StrikingLimb};
use crate::personality::{Personality, emote_pose, guard_with_hands, take_stance, turn_body};
use crate::strike_motion::{StrikeMoment, pose_strike};
use crate::throwing::{HeldMoment, ThrowMoment, pose_held, pose_throw};
use crate::weapon_style::{Carry, PairGuard, WeaponStyle};

pub const GET_UP_PLAYBACK_SPEED: f32 = 1.35;
const GUARD_PLAYBACK_SPEED: f32 = 0.85;
const RUSH_SECONDS: f32 = 0.48;
const POUNCE_CROUCH_HEIGHT: f32 = 0.64;
const POUNCE_RISE: f32 = 0.44;
const POUNCE_LANDS_AFTER: f32 = 0.28;
const RUSH_PLANTED_SHARE: f32 = 0.35;
const PAIR_SWAY: f32 = 0.014;
const PAIR_SWAY_SPEED: f32 = 2.6;
const DUCK_DEPTH: f32 = 0.42;
const DUCK_LEAN: f32 = 0.2;
const DEEPEST_LANDING: f32 = 0.34;

pub struct Airborne {
    pub height: f32,
    // 1 while taking off, 0 at the top, -1 just before landing.
    pub climb: f32,
}

pub struct Moment<'a> {
    pub state: FighterState,
    pub state_seconds: f32,
    pub lies_on_front: bool,
    pub guard_seconds: f32,
    // Grows to 1 as the last of the health goes.
    pub weariness: f32,
    pub power: PowerKind,
    pub style: &'a WeaponStyle,
    pub personality: &'a Personality,
    pub strike: Option<StrikeMoment>,
    pub gait: Gait,
    pub block: f32,
    pub parry: f32,
    pub duck: f32,
    pub victory: f32,
    pub landing_depth: f32,
    pub airborne: Option<Airborne>,
    pub flips: bool,
    // How far a flip has turned the body.
    pub flip_turn: Quat,
    pub rush_phase: f32,
    pub evasion: Option<Evasion>,
    pub gesture: Option<Gesture>,
    pub throw: Option<ThrowMoment>,
    pub held: Option<HeldMoment>,
}

pub fn compose_pose(moves: &MoveLibrary, moment: &Moment) -> Pose {
    let mut pose = if moment.state == FighterState::GettingUp {
        pose_getting_up(moves, moment)
    } else {
        pose_guard(moves, moment)
    };
    if let Some(strike) = &moment.strike {
        pose_strike(&mut pose, moves, strike);
    }
    pose_steps(&mut pose, moves, &moment.gait);
    pose_weapon_in_run(&mut pose, moment);
    pose_block(&mut pose, moment);
    pose_parry(&mut pose, moment);
    if moment.duck > 0.005 {
        lower_body(&mut pose, DUCK_DEPTH * moment.duck, DUCK_LEAN * moment.duck);
    }
    if let Some(throw) = &moment.throw {
        pose_throw(&mut pose, throw);
    }
    if let Some(gesture) = &moment.gesture {
        pose_gesture(&mut pose, gesture);
    }
    match moment.state {
        FighterState::Cast | FighterState::Super => pose_cast(&mut pose, moment.power, moment.state_seconds),
        FighterState::Charging if moment.power == PowerKind::TigerPounce => pose_pounce(&mut pose, moment.state_seconds),
        FighterState::Charging => pose_rush(&mut pose, moment),
        FighterState::Lifted => pose_tumble(&mut pose, moment.state_seconds),
        _ => {}
    }
    if moment.victory > 0.01 {
        pose.blend_toward(&emote_pose(&moment.personality.victory, moment.guard_seconds), smooth(moment.victory));
    }
    if moment.landing_depth > 0.002 {
        lower_body(&mut pose, moment.landing_depth.min(DEEPEST_LANDING), moment.landing_depth * 0.9);
    }
    if let Some(airborne) = &moment.airborne {
        pose_airborne(&mut pose, moment, airborne);
    }
    turn_body(&mut pose, moment.flip_turn);
    if let Some(evasion) = &moment.evasion {
        pose_evasion(&mut pose, moves, evasion);
    }
    if let Some(held) = &moment.held {
        pose_held(&mut pose, held);
    }
    pose
}

// Both recordings take the same time, because the fight decides how long it takes.
fn pose_getting_up(moves: &MoveLibrary, moment: &Moment) -> Pose {
    let clip = if moment.lies_on_front { Clip::GetUpFromFront } else { Clip::GetUp };
    let share = moment.state_seconds * GET_UP_PLAYBACK_SPEED / moves.duration_seconds(Clip::GetUp);
    moves.sample(clip, share * moves.duration_seconds(clip))
}

fn pose_guard(moves: &MoveLibrary, moment: &Moment) -> Pose {
    let stance = &moment.personality.stance;
    let mut pose = moves.sample_looping(Clip::Guard, moment.guard_seconds * GUARD_PLAYBACK_SPEED);
    take_stance(&mut pose, stance, moment.guard_seconds);
    match moment.style.guard_wrist {
        None => match &moment.style.pair_guard {
            None => guard_with_hands(&mut pose, stance, &Side::BOTH),
            Some(pair_guard) => pose_pair_guard(&mut pose, pair_guard, moment.guard_seconds),
        },
        Some(guard_wrist) => {
            if moment.style.second_grip_below().is_none() {
                guard_with_hands(&mut pose, stance, &[Side::Left]);
            }
            pose_weapon_hold(&mut pose, moment, guard_wrist);
        }
    }
    pose
}

fn pose_pair_guard(pose: &mut Pose, guard: &PairGuard, guard_seconds: f32) {
    lower_body(pose, guard.depth, guard.lean);
    for (side, from_neck) in Side::BOTH.into_iter().zip(guard.wrists) {
        let (rise, drift) = (guard_seconds * PAIR_SWAY_SPEED + side.index() as f32 * PI * 0.6).sin_cos();
        let target = pose[Joint::Neck] + from_neck + vec3(0.0, rise, drift) * PAIR_SWAY;
        move_wrist(pose, side, target, 1.0, guard.elbows_out);
    }
}

pub fn join_hands(pose: &mut Pose, style: &WeaponStyle, weapon_direction: Vec3, pose_scale: f32, weight: f32) {
    if let Some(second_grip_below) = style.second_grip_below() {
        let handle = pose[Joint::RightWrist] - weapon_direction * (second_grip_below / pose_scale);
        move_wrist(pose, Side::Left, handle, weight, 0.6);
    }
}

fn pose_weapon_hold(pose: &mut Pose, moment: &Moment, guard_wrist: Vec3) {
    let has_chain = moment.style.carry == Carry::Chained;
    let (sway, sway_speed) = if has_chain { (0.05, 6.5) } else { (0.008, 1.8) };
    let (rise, drift) = (moment.guard_seconds * sway_speed).sin_cos();
    let raised = vec3(0.04, 0.2, 0.05) * moment.block + vec3(0.0, rise, drift) * sway;
    let target = pose[Joint::Neck] + guard_wrist + raised;
    move_wrist(pose, Side::Right, target, 1.0, 0.55);
}

// The weapon swings a little with the shoulders of the runner.
fn pose_weapon_in_run(pose: &mut Pose, moment: &Moment) {
    let share = moment.gait.arms_run_share();
    if share < 0.005 || !moment.style.is_held() {
        return;
    }
    let from_shoulder = pose[Joint::RightWrist] - pose[Joint::RightShoulder];
    let swing = vec3(0.0, 0.2, 0.35) * from_shoulder.z.clamp(-0.4, 0.4);
    let target = pose[Joint::Neck] + moment.style.run_carry.wrist + swing;
    move_wrist(pose, Side::Right, target, share, 0.8);
}

fn pose_block(pose: &mut Pose, moment: &Moment) {
    if moment.block < 0.01 {
        return;
    }
    lower_body(pose, 0.07 * moment.block, 0.06 * moment.block);
    if moment.style.guard_wrist.is_some() {
        return;
    }
    for side in Side::BOTH {
        let target = pose[Joint::Head] + vec3(0.075 * side.outward(), 0.06, 0.24);
        move_wrist(pose, side, target, moment.block, 0.25);
    }
}

fn pose_parry(pose: &mut Pose, moment: &Moment) {
    if moment.parry < 0.01 {
        return;
    }
    let head = pose[Joint::Head];
    if moment.style.guard_wrist.is_some() {
        return move_wrist(pose, Side::Right, head + vec3(-0.2, 0.08, 0.36), moment.parry, 0.7);
    }
    for side in Side::BOTH {
        move_wrist(pose, side, head + vec3(0.27 * side.outward(), 0.16, 0.26), moment.parry, 0.8);
    }
}

fn pose_airborne(pose: &mut Pose, moment: &Moment, airborne: &Airborne) {
    let Airborne { height, climb } = *airborne;
    let pushing_off = smooth((climb - 0.62) / 0.3);
    let reaching_down = smooth((-climb - 0.55) / 0.35);
    let size = if moment.strike.is_some() { 0.35 } else if moment.flips { 1.25 } else { 1.0 };
    let tuck = (1.0 - pushing_off.max(reaching_down)) * size * (height * 4.0).min(1.0);
    let kicking_limb = moment.strike.as_ref().map(StrikeMoment::limb);
    let hips = pose[Joint::Hips];
    for side in Side::BOTH {
        if kicking_limb == Some(StrikingLimb::Foot(side)) {
            continue;
        }
        let ankle = pose[side.ankle()];
        let is_front = ankle.z > hips.z;
        let rise = tuck * if is_front { 0.36 } else { 0.24 } - pushing_off * (height / COMMON_POSE_SCALE).min(0.13);
        let under_hips = hips.z + if is_front { 0.2 } else { -0.2 };
        let forward = (under_hips - ankle.z) * tuck * 0.6 - pushing_off * 0.05 + reaching_down * 0.05;
        shift_ankle(pose, side, vec3(0.0, rise, forward));
        pose[side.toe()].y -= (pushing_off + tuck * 0.6) * 0.08;
    }
    if moment.strike.is_none() {
        pose_arms_in_air(pose, moment.style, pushing_off, tuck);
    }
    if !moment.flips {
        lower_body(pose, 0.0, 0.2 * tuck - 0.05 * pushing_off);
    }
}

fn pose_arms_in_air(pose: &mut Pose, style: &WeaponStyle, pushing_off: f32, tuck: f32) {
    let free_hands: &[Side] = match style.guard_wrist {
        None => &Side::BOTH,
        Some(_) if style.second_grip_below().is_none() => &[Side::Left],
        Some(_) => &[],
    };
    for &side in free_hands {
        let raised = vec3(side.outward() * 0.1 * tuck, 0.16 * pushing_off - 0.12 * tuck, 0.06 * pushing_off);
        move_wrist(pose, side, pose[side.wrist()] + raised, 1.0, 0.9);
    }
}

fn pose_rush(pose: &mut Pose, moment: &Moment) {
    let stop = smooth((moment.state_seconds - RUSH_SECONDS) / 0.15);
    let running = 1.0 - stop;
    lower_body(pose, 0.2 - 0.06 * stop, 0.52 - 0.3 * stop);
    twist_upper_body(pose, 0.65 * running);
    for side in Side::BOTH {
        let chest = pose[Joint::Neck] + vec3(0.12 * side.outward(), -0.24, 0.2);
        move_wrist(pose, side, chest, 0.9, 0.9);
        let cycle = (moment.rush_phase + if side == Side::Left { 0.0 } else { 0.5 }).rem_euclid(1.0);
        let (forward, lift) = if cycle < RUSH_PLANTED_SHARE {
            (1.0 - cycle / RUSH_PLANTED_SHARE * 2.0, 0.0)
        } else {
            let progress = (cycle - RUSH_PLANTED_SHARE) / (1.0 - RUSH_PLANTED_SHARE);
            (-(progress * PI).cos(), (progress * PI).sin() * 0.24)
        };
        let under_hips = vec3(0.1 * side.outward(), 0.1 + lift, 0.06 + forward * 0.36);
        move_ankle(pose, side, under_hips, running);
    }
}

// A flat leap with both arms ahead and the legs trailing, landing low on both feet.
fn pose_pounce(pose: &mut Pose, seconds: f32) {
    let flight = (seconds / RUSH_SECONDS * PI).sin().max(0.0) * smooth(seconds / 0.08);
    let landing = smooth((seconds - POUNCE_LANDS_AFTER) / (RUSH_SECONDS - POUNCE_LANDS_AFTER));
    let recovered = smooth((seconds - RUSH_SECONDS) / 0.15);
    let hips_height = POUNCE_CROUCH_HEIGHT + POUNCE_RISE * flight;
    lower_body(pose, (pose[Joint::Hips].y - hips_height) * (1.0 - recovered), (0.7 - 0.45 * landing) * (1.0 - recovered));
    let hips = pose[Joint::Hips];
    for side in Side::BOTH {
        let out = side.outward();
        let reaching = vec3(out * 0.15, -0.04, 0.64).lerp(vec3(out * 0.1, -0.34, 0.42), landing);
        move_wrist(pose, side, pose[Joint::Neck] + reaching, 1.0 - 0.6 * recovered, 0.5);
        let trailing = hips + vec3(out * 0.13, -0.34, if side == Side::Left { -0.66 } else { -0.5 });
        let landed = vec3(out * 0.2, 0.1, hips.z + if side == Side::Left { 0.3 } else { -0.22 });
        move_ankle(pose, side, trailing.lerp(landed, landing), 1.0 - recovered);
        pose[side.toe()].y -= 0.09 * (1.0 - landing);
    }
}

fn pose_tumble(pose: &mut Pose, seconds: f32) {
    let looseness = smooth(seconds / 0.3);
    let sway = |speed: f32, start: f32| (seconds * speed + start).sin();
    let hips = pose[Joint::Hips];
    lower_body(pose, 0.0, -0.22 * looseness);
    for side in Side::BOTH {
        let (out, start) = (side.outward(), side.index() as f32 * 2.1);
        let hand = hips + vec3(out * (0.52 + 0.1 * sway(5.0, start)), 0.42 + 0.2 * sway(4.1, start + 1.0), -0.12 + 0.24 * sway(4.7, start));
        move_wrist(pose, side, hand, looseness, 0.6);
        let foot = hips + vec3(out * 0.18, -0.66 + 0.1 * sway(4.4, start), -0.1 + 0.26 * sway(5.3, start * 1.6));
        move_ankle(pose, side, foot, looseness);
    }
    let turning_seconds = seconds * seconds / (seconds + 0.35);
    let turn = Quat::from_rotation_y(0.5 * sway(2.2, 0.0) * looseness) * Quat::from_rotation_x(-3.4 * turning_seconds);
    for joint in &mut pose.0 {
        *joint = hips + turn * (*joint - hips);
    }
}
