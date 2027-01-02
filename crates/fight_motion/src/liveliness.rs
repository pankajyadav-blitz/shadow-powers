use std::f32::consts::PI;

use fight_core::FighterState;
use glam::{Quat, Vec3, vec3};

use crate::choreography::Moment;
use crate::filters::{Key, curve_through, smooth};
use crate::gait::Gait;
use crate::joints::{Joint, Pose, Side};
use crate::limb_reach::{lean_body, lower_body, move_ankle, twist_upper_body};
use crate::moves::{Clip, MoveLibrary, StrikingLimb};
use crate::personality::shift_above_feet;
use crate::strike_motion::StrikeMoment;
use crate::weapon_style::uses_whole_body_clip;

const BREATH_METRES: f32 = 0.007;
const BREATH_SPEED: f32 = 2.1;
const PANTING_METRES: f32 = 0.016;
const PANTING_SPEED: f32 = 5.2;
const WEIGHT_SHIFT_METRES: f32 = 0.014;
const WEIGHT_SHIFT_SPEED: f32 = 0.83;
const HIPS_SWAY: f32 = 0.06;
const EXHAUSTED_LEAN: f32 = 0.09;
const EXHAUSTED_DIP: f32 = 0.03;
const HANGING_HANDS: f32 = 0.07;
const WEIGHT_INTO_STEP: f32 = 0.12;
const KNEES_GIVE: f32 = 0.25;
const SPARED_LEG_SHIFT: f32 = 0.045;
// How much of full exhaustion a fighter with no health left shows.
const WEARY_SHARE: f32 = 0.75;
const NEW_GRIP_EVERY_SECONDS: f32 = 3.7;
const NEW_GRIP_SECONDS: f32 = 0.6;
const NEW_GRIP_DIP: f32 = 0.03;
const LIGHT_BLOW: f32 = 0.7;
const HEAVY_BLOW: f32 = 1.15;
const HEAVY_DIP: f32 = 0.13;
const HEAVY_LEAN: f32 = 0.16;
const SETTLING_RATE: f32 = 7.5;
const SETTLING_SPEED: f32 = 13.0;
const SETTLES_BEFORE_END: f32 = 0.16;
// The blade is still on its target until then.
const SETTLING_STARTS_AFTER_IMPACT: f32 = 0.1;

// Seconds from the impact, then how far the hips have turned into the blow, how far the chest has, and metres forward.
const HIPS_LEAD_SHOULDERS: &[Key<3>] = &[
    (-0.36, [0.0, 0.0, 0.0]), (-0.17, [-0.3, -0.1, -0.035]), (-0.05, [0.3, -0.06, 0.025]), (0.04, [0.38, 0.08, 0.03]), (0.16, [0.22, 0.15, 0.02]), (0.36, [0.0, 0.0, 0.0]),
];

// The same for a weapon, which the whole body winds up and follows through.
const BODY_SWINGS_WEAPON: &[Key<3>] = &[
    (-0.4, [0.0, 0.0, 0.0]), (-0.19, [-0.35, -0.3, -0.045]), (-0.06, [0.34, -0.12, 0.025]), (0.03, [0.42, 0.1, 0.035]), (0.15, [0.34, 0.38, 0.03]), (0.42, [0.0, 0.0, 0.0]),
];
// Metres forward for each metre above the hips.
const BODY_CHOPS: &[Key<1>] = &[(-0.4, [0.0]), (-0.19, [-0.13]), (0.0, [0.03]), (0.14, [0.17]), (0.42, [0.0])];

// What a fighter's body does besides the move itself.
pub fn enliven(pose: &mut Pose, moves: &MoveLibrary, moment: &Moment) {
    if moment.airborne.is_some() {
        return;
    }
    match &moment.strike {
        Some(strike) => throw_weight_into_blow(pose, moves, strike),
        None if moment.state == FighterState::Stand => {
            breathe_and_sway(pose, &moment.gait, moment.weariness, moment.guard_seconds);
            take_new_grip(pose, moment);
        }
        None => {}
    }
}

fn breathe_and_sway(pose: &mut Pose, gait: &Gait, weariness: f32, clock: f32) {
    let calm = 1.0 - gait.run_share();
    let standing = 1.0 - gait.weight;
    let exhaustion = gait.exhaustion.max(weariness * WEARY_SHARE);
    let aside = (clock * WEIGHT_SHIFT_SPEED).sin() * WEIGHT_SHIFT_METRES - gait.limp * SPARED_LEG_SHIFT;
    shift_above_feet(pose, Vec3::X * (aside * standing) + gait.lean.position * (WEIGHT_INTO_STEP * calm));
    turn_hips_on_feet(pose, (clock * WEIGHT_SHIFT_SPEED * 0.61 + 1.0).sin() * HIPS_SWAY * standing);
    lower_body(pose, (EXHAUSTED_DIP * exhaustion + KNEES_GIVE * gait.lean.position.length()) * calm, EXHAUSTED_LEAN * exhaustion * calm);
    let quiet_breath = (clock * BREATH_SPEED).sin() * BREATH_METRES;
    let panting = (clock * PANTING_SPEED).sin() * PANTING_METRES;
    let breath = (quiet_breath + (panting - quiet_breath) * exhaustion) * calm;
    for joint in [Joint::Neck, Joint::Head, Joint::LeftShoulder, Joint::RightShoulder] {
        pose[joint] += vec3(0.0, breath, breath * 0.4);
    }
    for side in Side::BOTH {
        let shoulder_moves = vec3(0.0, breath, breath * 0.4);
        let hanging = Vec3::NEG_Y * (HANGING_HANDS * exhaustion * calm);
        pose[side.elbow()] += shoulder_moves + hanging * 0.4;
        for joint in [side.wrist(), side.hand()] {
            pose[joint] += shoulder_moves * 0.6 + hanging;
        }
    }
}

// Every few seconds the hands loosen and close again, now one, now the other.
fn take_new_grip(pose: &mut Pose, moment: &Moment) {
    let calm = (1.0 - moment.gait.weight) * (1.0 - moment.block.max(moment.parry)) * (1.0 - moment.victory);
    let holds_with_both = moment.style.second_grip_below().is_some();
    for side in Side::BOTH {
        let clock = 0.5 + moment.guard_seconds / NEW_GRIP_EVERY_SECONDS + side.index() as f32 * if holds_with_both { 0.0 } else { 0.43 };
        let since = clock.fract() * NEW_GRIP_EVERY_SECONDS;
        let loosened = (since / NEW_GRIP_SECONDS * PI).sin() * smooth((NEW_GRIP_SECONDS - since) / 0.1);
        if since < NEW_GRIP_SECONDS {
            let offset = vec3(0.0, -NEW_GRIP_DIP, NEW_GRIP_DIP * 0.5) * (loosened * loosened * calm);
            pose[side.elbow()] += offset * 0.4;
            pose[side.wrist()] += offset;
            pose[side.hand()] += offset;
        }
    }
}

fn throw_weight_into_blow(pose: &mut Pose, moves: &MoveLibrary, strike: &StrikeMoment) {
    if !strike.is_grounded {
        return;
    }
    let (impact, duration) = (moves.impact_seconds(strike.clip), moves.duration_seconds(strike.clip));
    let from_impact = strike.seconds - impact;
    let is_heavy = strike.spec.knocks_down || strike.spec.breaks_block;
    if !uses_whole_body_clip(strike.spec, strike.clip) {
        let [hips, chest, forward] = curve_through(if strike.spec.uses_weapon { BODY_SWINGS_WEAPON } else { HIPS_LEAD_SHOULDERS }, from_impact);
        let size = if is_heavy { HEAVY_BLOW } else { LIGHT_BLOW } * smooth(strike.seconds / 0.1) * smooth((duration - strike.seconds) / SETTLES_BEFORE_END);
        let way = leftward_turn(strike);
        shift_above_feet(pose, Vec3::Z * (forward * size));
        turn_hips_on_feet(pose, hips * size * way);
        twist_upper_body(pose, chest * size * way);
        let leaning = match strike.clip {
            Clip::Chop => 1.0,
            Clip::RisingSlash => -0.6,
            _ => 0.0,
        };
        lean_body(pose, Vec3::Z * (curve_through(BODY_CHOPS, from_impact)[0] * leaning * size));
    }
    let settling_seconds = from_impact - SETTLING_STARTS_AFTER_IMPACT;
    if is_heavy && settling_seconds > 0.0 {
        let swing = (-settling_seconds * SETTLING_RATE).exp() * (settling_seconds * SETTLING_SPEED).sin() * smooth((duration - strike.seconds) / SETTLES_BEFORE_END);
        lower_body(pose, HEAVY_DIP * swing.max(-0.02), 0.0);
        lean_body(pose, Vec3::Z * (HEAVY_LEAN * swing));
    }
}

// A right fist turns the body to the left.
fn leftward_turn(strike: &StrikeMoment) -> f32 {
    let hand = match strike.limb() {
        StrikingLimb::Hand(Side::Left) => -1.0,
        _ => 1.0,
    };
    if strike.clip == Clip::BackSwing { -hand } else { hand }
}

fn turn_hips_on_feet(pose: &mut Pose, angle: f32) {
    let (hips, turn) = (pose[Joint::Hips], Quat::from_rotation_y(angle));
    for side in Side::BOTH {
        let ankle = pose[side.ankle()];
        pose[side.hip()] = hips + turn * (pose[side.hip()] - hips);
        move_ankle(pose, side, ankle, 1.0);
    }
}
