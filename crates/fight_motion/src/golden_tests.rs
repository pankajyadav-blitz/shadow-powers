use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;
use std::sync::Arc;

use fight_core::{FighterName, FighterState, PowerKind, StrikeKind, Weapon};
use glam::{Quat, Vec3};
use serde::Deserialize;

use crate::body::{FighterBody, PoseOptions};
use crate::choreography::{Airborne, Moment, compose_pose, join_hands};
use crate::gait::Gait;
use crate::joints::{JOINT_NAMES, Side};
use crate::moves::{Clip, MoveLibrary};
use crate::personality::emote_pose;
use crate::skeleton::Skeleton;
use crate::strike_motion::StrikeMoment;
use crate::throwing::{CATCH_SECONDS, HeldMoment, ThrowMoment, ThrowStage};
use crate::weapon_style::{style_of, swing_direction};

const BROWSER_POSE_SCALE: f32 = 0.923;
const BROWSER_SWING_AHEAD_SECONDS: f32 = 0.03;
const MOST_DISTANCE: f32 = 0.002;
const MOST_DEGREES: f32 = 0.5;
const MOST_DISTANCE_TO_THE_PALM: f32 = 0.05;

#[derive(Deserialize)]
struct Fixture {
    opponent: HashMap<String, Vec<f32>>,
    poses: Vec<BrowserPose>,
}

#[derive(Deserialize)]
struct BrowserPose {
    model: String,
    weapon: String,
    state: String,
    state_seconds: f32,
    clock: f32,
    element: String,
    clip: Option<String>,
    step: Option<u8>,
    strike_seconds: f32,
    stride: f32,
    block: f32,
    victory: f32,
    height: f32,
    joined: f32,
    lift_speed: f32,
    duck: f32,
    presenting: bool,
    pitch: f32,
    looseness: f32,
    place_height: Option<f32>,
    joints: Vec<[f32; 3]>,
    bones: HashMap<String, [f32; 4]>,
    pelvis: [f32; 3],
    grips: [[f32; 3]; 2],
    direction: [f32; 3],
}

pub fn asset_file(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../shadow_powers/assets").join(path)
}

pub fn load_moves() -> Arc<MoveLibrary> {
    let text = |name: &str| std::fs::read_to_string(asset_file(&format!("motion/{name}.json"))).unwrap();
    Arc::new(MoveLibrary::from_json(&text("moves"), &text("personalities")).unwrap())
}

pub fn load_skeleton(model: &str) -> Arc<Skeleton> {
    let bytes = std::fs::read(asset_file(&format!("warriors/{model}.glb"))).unwrap();
    Arc::new(Skeleton::from_glb(&bytes).unwrap())
}

fn strike_kind(pose: &BrowserPose) -> Option<StrikeKind> {
    let clip = pose.clip.as_deref()?;
    Some(match (pose.step, clip) {
        (Some(3), _) | (None, "heavyPunch") => StrikeKind::HeavyAttack,
        (Some(step), _) => StrikeKind::Attack { step },
        (None, "jab") => StrikeKind::Attack { step: 0 },
        (None, "cross") => StrikeKind::Attack { step: 1 },
        (None, "hook") => StrikeKind::Attack { step: 2 },
        (None, "lowKick") => StrikeKind::Kick { step: 0 },
        (None, "roundhouse") => StrikeKind::Kick { step: 1 },
        _ => StrikeKind::FrontKick,
    })
}

#[test]
fn poses_match_the_browser_version() {
    let fixture: Fixture = serde_json::from_str(include_str!("../tests/golden/browser_poses.json")).unwrap();
    let moves = load_moves();
    let mut bodies: HashMap<String, FighterBody> = HashMap::new();
    let (mut worst_distance, mut worst_degrees) = (0.0_f32, 0.0_f32);
    let mut failures = Vec::new();
    let root_turn = Quat::from_rotation_y(FRAC_PI_2);
    // The browser version only knew steps along a line; they are done differently now.
    for (index, expected) in fixture.poses.iter().enumerate().filter(|(_, pose)| pose.stride == 0.0) {
        let body = bodies
            .entry(expected.model.clone())
            .or_insert_with(|| FighterBody::new(load_skeleton(&expected.model)).unwrap());
        body.pose_scale = BROWSER_POSE_SCALE;
        let root = Vec3::Y * expected.height;
        let seen = |point: &str| root_turn.inverse() * (Vec3::from_slice(&fixture.opponent[point]) - root) / BROWSER_POSE_SCALE;
        let weapon = Weapon::ALL.into_iter().find(|weapon| format!("{weapon:?}") == expected.weapon).unwrap();
        let style = style_of(weapon);
        let strike = strike_kind(expected).map(|kind| {
            let spec = kind.spec(weapon);
            StrikeMoment {
                clip: Clip::of_strike(spec),
                spec,
                seconds: expected.strike_seconds,
                is_mirrored: false,
                targets: [seen("head"), seen("neck"), seen("chest")],
                gap: 0.9,
                is_grounded: true,
            }
        });
        let state = match expected.state.as_str() {
            "stand" => FighterState::Stand,
            "strike" => FighterState::Strike,
            "cast" => FighterState::Cast,
            "gettingUp" => FighterState::GettingUp,
            "throwing" => FighterState::Throwing,
            "held" => FighterState::Held,
            _ => FighterState::Victory,
        };
        let fighter = match expected.model.as_str() {
            "kai" => FighterName::Kai,
            "brutus" => FighterName::Brutus,
            _ => FighterName::Kenji,
        };
        let personality = moves.personality(fighter);
        let expected_hips = Vec3::from(expected.joints[0]);
        let mut pose = compose_pose(
            &moves,
            &Moment {
                state,
                state_seconds: expected.state_seconds,
                guard_seconds: expected.clock,
                weariness: 0.0,
                power: match expected.element.as_str() {
                    "fire" => PowerKind::Fireball,
                    "lightning" => PowerKind::LightningStrike,
                    _ => PowerKind::Shockwave,
                },
                style,
                strike,
                gait: Gait::default(),
                block: expected.block,
                parry: 0.0,
                duck: expected.duck,
                landing_depth: 0.0,
                personality,
                victory: expected.victory,
                airborne: (expected.height > 0.0).then(|| Airborne { height: expected.height, climb: (expected.lift_speed / 4.7).clamp(-1.0, 1.0) }),
                flips: false,
                flip_turn: Quat::IDENTITY,
                lies_on_front: false,
                evasion: None,
                gesture: None,
                rush_phase: 0.0,
                throw: (state == FighterState::Throwing).then(|| ThrowMoment {
                    style: personality.throw,
                    stage: ThrowStage::Reaching,
                    held_seconds: expected.state_seconds - CATCH_SECONDS,
                    grips: None,
                }),
                held: expected.place_height.map(|height| HeldMoment {
                    seconds: expected.state_seconds,
                    hips: expected_hips.with_y(height),
                    pitch: expected.pitch,
                }),
            },
        );
        let emote = personality.emote.moment(expected.clock);
        if expected.presenting {
            pose = emote_pose(&emote, expected.clock);
        }
        let direction = Vec3::from(expected.direction);
        if let Some(strike) = strike.filter(|strike| strike.spec.uses_weapon) {
            let ahead = strike.seconds - moves.impact_seconds(strike.clip) + BROWSER_SWING_AHEAD_SECONDS;
            worst_degrees = worst_degrees.max(swing_direction(strike.clip, ahead).angle_between(direction).to_degrees());
        }
        if !expected.presenting {
            join_hands(&mut pose, style, direction, BROWSER_POSE_SCALE, expected.joined);
        }
        let look_at = if expected.presenting { emote.look_point(&pose) } else { seen("head") };
        body.apply_pose(
            &pose,
            &PoseOptions {
                look_at: if expected.presenting { look_at } else { look_at.with_z(look_at.z.max(0.5)) },
                look_weight: if state == FighterState::GettingUp || expected.pitch.abs() > 0.35 { 0.0 } else { 1.0 },
                grounded_weight: 1.0 - expected.looseness,
                planted_weight: 0.0,
            },
        );
        let mut locals = Vec::new();
        body.write_local_rotations(&mut locals);
        let mut compare = |what: String, distance: f32, degrees: f32| {
            (worst_distance, worst_degrees) = (worst_distance.max(distance), worst_degrees.max(degrees));
            if !(distance <= MOST_DISTANCE && degrees <= MOST_DEGREES) {
                failures.push(format!("#{index} {} {:?} {} {what}: {distance:.4} m {degrees:.2} deg", expected.weapon, expected.clip, expected.state));
            }
        };
        for ((name, joint), wanted) in JOINT_NAMES.iter().zip(pose.0).zip(&expected.joints) {
            compare(name.to_string(), joint.distance(Vec3::from(*wanted)), 0.0);
        }
        compare("pelvis".into(), body.pelvis_translation().distance(Vec3::from(expected.pelvis)), 0.0);
        for side in Side::BOTH {
            // The browser version held weapons at the fingertips, now they lie in the palm.
            let moved_into_the_palm = body.grip_position(side).distance(Vec3::from(expected.grips[side.index()]));
            compare(format!("{side:?} grip"), (moved_into_the_palm - MOST_DISTANCE_TO_THE_PALM).max(0.0), 0.0);
        }
        for (name, wanted) in expected.bones.iter().filter(|(name, _)| !name.contains("Finger")) {
            let bone = load_bone_index(body, name);
            compare(name.clone(), 0.0, locals[bone].angle_between(Quat::from_array(*wanted).normalize()).to_degrees());
        }
    }
    println!("{} poses, worst {:.3} mm and {:.3} degrees", fixture.poses.len(), worst_distance * 1000.0, worst_degrees);
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures[..failures.len().min(40)].join("\n"));
}

fn load_bone_index(body: &FighterBody, name: &str) -> usize {
    body.skeleton().bone_index(name).unwrap()
}
