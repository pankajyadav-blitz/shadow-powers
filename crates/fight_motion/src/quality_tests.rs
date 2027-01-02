use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use fight_core::{Bot, BotLevel, Buttons, FightEvent, Fighter, FighterChoice, FighterName, FighterState, HitSource, HitZone, Match, MatchPhase, MatchSetup, PlayerInput, Weapon};
use glam::{Quat, Vec3, vec3};

use crate::golden_tests::{load_moves, load_skeleton, asset_file};
use crate::joints::Side;
use crate::moves::{Clip, StrikingLimb};
use crate::puppet::{BodyPoints, OpponentPoints, Puppet};
use crate::strike_motion::is_mirrored_for;
use crate::view::FighterView;
use crate::weapon_style::Carry;

const FASTEST_JOINT: f32 = 12.0;
const LARGEST_SPEED_CHANGE: f32 = 2.5;
// The fastest blow of the version before, which looked right.
const FASTEST_JOINT_IN_A_STRIKE: f32 = 35.0;
const LARGEST_CHANGE_INSIDE_A_STRIKE: f32 = 25.0;
const ON_THE_GROUND: f32 = 0.006;
const COMES_DOWN_WITHIN: f32 = 0.035;
const LONGEST_FOOT_SLIDE: f32 = 0.01;
const FARTHEST_CONTACT: f32 = 0.32;
const LONGEST_LOOSE_SHARE: f32 = 0.2;
const LONGEST_HAND_GAP: f32 = 0.02;
// Between a fist and the surface of the held body.
const LONGEST_GRASP_GAP: f32 = 0.04;
const BODY_RADIUS: f32 = 0.1;
const HIPS_THICKNESS: f32 = 0.11;
const HIGHEST_BACK_AT_THE_SLAM: f32 = 0.06;
// A flip turns the whole body once in 0.65 s, so hands and feet travel faster than in any other calm movement.
const FASTEST_JOINT_IN_A_FLIP: f32 = 17.0;
// A dodge rolls or flips the whole body in 0.43 s.
// The shield is up 60 ms after the hands start to move.
const FASTEST_JOINT_WHILE_PROTECTING: f32 = 18.0;
const FASTEST_JOINT_IN_A_DODGE: f32 = 26.0;
const MOST_BACKWARD_ELBOW_DEGREES: f32 = 2.0;
const MOST_FOLDED_ELBOW_DEGREES: f32 = 160.0;
const LARGEST_LENGTH_ERROR: f32 = 0.0005;
const LARGEST_GETTING_UP_GAP: f32 = 0.05;
const MOST_BACKWARD_KNEE_DEGREES: f32 = 2.0;
// A runner carries even a long weapon in one hand.
const SLOWEST_RUN: f32 = 2.5;
const SECONDS_CALLED_A_BLOW: f32 = 0.2;

const WATCHED_BONES: [&str; 11] = [
    "Bip01_Pelvis", "Bip01_Head", "Bip01_L_Forearm", "Bip01_R_Forearm", "Bip01_L_Hand", "Bip01_R_Hand", "Bip01_L_Calf", "Bip01_R_Calf",
    "Bip01_L_Foot", "Bip01_R_Foot", "Bip01_L_Toe0",
];

pub fn model_of(name: FighterName) -> &'static str {
    let model = match name {
        FighterName::Leo => "leo",
        FighterName::Kai => "kai",
        FighterName::Axel => "axel",
        FighterName::Jonah => "jonah",
        FighterName::Mira => "mira",
        FighterName::Kenji => "ronin",
        FighterName::Tara => "tara",
        FighterName::Brutus => "brutus",
        FighterName::Veer => "veer",
        FighterName::Ishani => "ishani",
        FighterName::Morgan => "morgan",
        FighterName::Kaal => "kaal",
        FighterName::Zara => "zara",
        FighterName::Bagha => "bagha",
        FighterName::Nyra => "nyra",
        FighterName::Otto => "otto",
        FighterName::Hana => "hana",
        FighterName::Vikram => "vikram",
        FighterName::Dhruv => "dhruv",
        FighterName::Rook => "rook",
        FighterName::Raven => "raven",
        FighterName::Tusk => "tusk",
        FighterName::Djinn => "djinn",
        FighterName::Naga => "naga",
        FighterName::Luna => "luna",
        FighterName::Tenzin => "tenzin",
    };
    if asset_file(&format!("warriors/{model}.glb")).exists() { model } else { "leo" }
}

// The joints that carry it, from the trunk outward.
fn chain_to(bone: &str) -> Vec<String> {
    let (body, limbs) = (["Pelvis", "Head"], [["UpperArm", "Forearm", "Hand", ""], ["Thigh", "Calf", "Foot", "Toe0"]]);
    let bone = bone.trim_start_matches("Bip01_");
    if let Some(at) = body.iter().position(|part| *part == bone) {
        return body[..=at].iter().map(|part| part.to_string()).collect();
    }
    let (side, part) = bone.split_once('_').unwrap();
    let limb = limbs.iter().find(|limb| limb.contains(&part)).unwrap();
    let length = limb.iter().position(|joint| *joint == part).unwrap() + 1;
    limb[..length].iter().map(|joint| format!("{side}_{joint}")).collect()
}

pub struct PlacedBones {
    pub positions: Vec<Vec3>,
    turns: Vec<Quat>,
}

pub fn place_bones(puppet: &Puppet) -> PlacedBones {
    let (skeleton, frame) = (puppet.body.skeleton(), puppet.frame());
    let bone_count = skeleton.bones().len();
    let mut placed = PlacedBones { positions: vec![Vec3::ZERO; bone_count], turns: vec![Quat::IDENTITY; bone_count] };
    for &index in skeleton.parents_first() {
        let bone = &skeleton.bones()[index];
        (placed.positions[index], placed.turns[index]) = match bone.parent {
            None => (bone.world_translation, bone.world_rotation),
            Some(parent) => {
                let (position, turn) = (placed.positions[parent], placed.turns[parent]);
                let translation = if index == frame.pelvis_bone { frame.pelvis_translation } else { bone.translation };
                (position + turn * translation, turn * frame.bone_rotations[index])
            }
        };
    }
    placed
}

#[derive(Default)]
struct Findings {
    worst: BTreeMap<String, (f32, String)>,
    broken_rules: Vec<String>,
    too_sudden: [u32; 2],
}

impl Findings {
    fn note(&mut self, measure: &str, amount: f32, context: impl FnOnce() -> String) {
        let entry = self.worst.entry(measure.to_owned()).or_insert((f32::MIN, String::new()));
        if amount > entry.0 || amount.is_nan() {
            *entry = (amount, context());
        }
    }

    fn count_changes(&mut self, change: f32, change_by_the_older_rule: f32) {
        for (count, change) in self.too_sudden.iter_mut().zip([change, change_by_the_older_rule]) {
            *count += u32::from(change > LARGEST_SPEED_CHANGE);
        }
    }

    fn print(&self) {
        println!("TOO SUDDEN {} by the rule, {} by the older one", self.too_sudden[0], self.too_sudden[1]);
        for (measure, (amount, context)) in &self.worst {
            println!("{amount:9.4}  {measure:55} {context}");
        }
    }

    fn assert_below(&mut self, prefix: &str, limit: f32) {
        for (measure, (amount, context)) in &self.worst {
            if measure.starts_with(prefix) && !(*amount <= limit) {
                self.broken_rules.push(format!("{measure}: {amount:.4} is over {limit}, {context}"));
            }
        }
    }

    fn assert_all_rules(mut self) {
        self.assert_below("speed", FASTEST_JOINT);
        self.assert_below("change", LARGEST_SPEED_CHANGE);
        self.assert_below("steady change Strike", LARGEST_CHANGE_INSIDE_A_STRIKE);
        self.assert_below("blow speed Strike", FASTEST_JOINT_IN_A_STRIKE);
        self.assert_below("foot slide", LONGEST_FOOT_SLIDE);
        self.assert_below("contact", FARTHEST_CONTACT);
        self.assert_below("body below ground", 0.0);
        self.assert_below("weapon below ground", 0.0);
        self.assert_below("left hand off the handle", LONGEST_HAND_GAP);
        self.assert_below("share of standing time with a loose second hand", LONGEST_LOOSE_SHARE);
        self.assert_below("weapon away from the hand", LONGEST_HAND_GAP);
        self.assert_below("grasp gap", LONGEST_GRASP_GAP);
        self.assert_below("getting up away", LARGEST_GETTING_UP_GAP);
        self.assert_below("protecting speed", FASTEST_JOINT_WHILE_PROTECTING);
        self.assert_below("dodge speed", FASTEST_JOINT_IN_A_DODGE);
        self.assert_below("flip speed", FASTEST_JOINT_IN_A_FLIP);
        self.assert_below("back above the floor", HIGHEST_BACK_AT_THE_SLAM);
        self.assert_below("elbow backward", MOST_BACKWARD_ELBOW_DEGREES);
        self.assert_below("elbow folded", MOST_FOLDED_ELBOW_DEGREES);
        self.assert_below("limb length error", LARGEST_LENGTH_ERROR);
        self.assert_below("knee backward", MOST_BACKWARD_KNEE_DEGREES);
        assert!(self.broken_rules.is_empty(), "{} broken rules\n{}", self.broken_rules.len(), self.broken_rules.join("\n"));
    }
}

struct Watcher {
    bones: Vec<usize>,
    positions: Option<Vec<Vec3>>,
    velocities: Option<Vec<Vec3>>,
    // All bones in the last frame and in the one before it, seen like the watched ones.
    bones_before: Vec<Vec<Vec3>>,
    chains: Vec<Vec<usize>>,
    root: Option<Vec3>,
    root_velocity: Vec3,
    state: FighterState,
    frames_since_change: usize,
    transition: String,
    since_blow: f32,
    since_dodge: f32,
    since_gesture: f32,
    health: f32,
    planted_at: [Option<Vec3>; 2],
    flips: bool,
    frames_standing: u32,
    frames_with_loose_hand: u32,
}

struct Sight<'a> {
    puppet: &'a Puppet,
    view: &'a FighterView,
    seconds: f32,
    context: &'a dyn Fn() -> String,
}

impl Watcher {
    fn new(puppet: &Puppet) -> Self {
        Self {
            bones: WATCHED_BONES.map(|name| puppet.body.skeleton().bone_index(name).unwrap()).to_vec(),
            positions: None,
            velocities: None,
            bones_before: Vec::new(),
            chains: WATCHED_BONES.map(|name| chain_to(name).iter().map(|bone| puppet.body.skeleton().bone_index(&format!("Bip01_{bone}")).unwrap()).collect()).to_vec(),
            root: None,
            root_velocity: Vec3::ZERO,
            state: FighterState::Stand,
            frames_since_change: 99,
            transition: String::new(),
            since_blow: 9.0,
            since_dodge: 9.0,
            since_gesture: 9.0,
            health: 0.0,
            planted_at: [None; 2],
            flips: puppet.is_acrobat(),
            frames_standing: 0,
            frames_with_loose_hand: 0,
        }
    }

    fn forget(&mut self) {
        (self.positions, self.velocities, self.root, self.planted_at) = (None, None, None, [None; 2]);
        self.bones_before.clear();
    }

    fn look(&mut self, sight: &Sight, findings: &mut Findings) {
        let Sight { puppet, view, seconds, context } = *sight;
        let frame = puppet.frame();
        assert!(is_finite(puppet), "not a number, {}", context());
        // A blink shows the fighter somewhere else at once.
        if view.path.is_teleport {
            self.forget();
        }
        self.since_blow += seconds;
        self.since_gesture = if view.state == FighterState::Protecting { 0.0 } else { self.since_gesture + seconds };
        self.since_dodge = if view.state == FighterState::Dodging { 0.0 } else { self.since_dodge + seconds };
        self.frames_since_change += 1;
        if view.state != self.state {
            self.transition = format!("{:?} to {:?}", self.state, view.state);
            self.state = view.state;
            self.frames_since_change = 0;
        }
        if view.health < self.health - 0.5 {
            self.since_blow = 0.0;
        }
        self.health = view.health;
        if matches!(view.state, FighterState::Strike | FighterState::Tossing | FighterState::Fallen | FighterState::Lifted | FighterState::Throwing | FighterState::Held) {
            self.since_blow = 0.0;
        }
        let bones = place_bones(puppet);
        let turn = Quat::from_rotation_y(frame.root_heading);
        let flown_height = if view.state == FighterState::Held { 0.0 } else { view.height };
        let above_fight = Vec3::Y * (frame.root_position.y - flown_height);
        let shown: Vec<Vec3> = bones.positions.iter().map(|point| turn * *point + above_fight).collect();
        let watched: Vec<Vec3> = self.bones.iter().map(|&bone| shown[bone]).collect();
        self.check_speeds(puppet, &watched, seconds, view, context, findings);
        self.bones_before.insert(0, shown);
        self.bones_before.truncate(2);
        self.check_feet(sight, findings);
        self.check_knees(puppet, &bones.positions, view, context, findings);
        self.check_elbows_and_lengths(puppet, &bones, view, context, findings);
        self.check_weapon(puppet, view, context, findings);
        for bone in ["Pelvis", "Head", "L_UpperArm", "R_UpperArm", "L_Forearm", "R_Forearm", "L_Calf", "R_Calf"] {
            let height = frame.root_position.y + bones.positions[puppet.body.skeleton().bone_index(&format!("Bip01_{bone}")).unwrap()].y;
            findings.note("body below ground", -height, || format!("{bone} {:?} {}", view.state, context()));
        }
        findings.note("root below ground", -frame.root_position.y, context);
    }

    fn check_speeds(&mut self, puppet: &Puppet, watched: &[Vec3], seconds: f32, view: &FighterView, context: &dyn Fn() -> String, findings: &mut Findings) {
        let Some(before) = self.positions.replace(watched.to_vec()) else {
            return;
        };
        let velocities: Vec<Vec3> = watched.iter().zip(&before).map(|(now, before)| (*now - *before) / seconds).collect();
        let root = puppet.frame().root_position * vec3(1.0, 0.0, 1.0);
        let root_velocity = (root - self.root.replace(root).unwrap_or(root)) / seconds;
        let root_velocity_before = std::mem::replace(&mut self.root_velocity, root_velocity);
        let is_calm = self.since_blow > SECONDS_CALLED_A_BLOW;
        let velocities_before = self.velocities.replace(velocities.clone());
        for (index, velocity) in velocities.iter().enumerate() {
            let kind = if self.since_dodge < SECONDS_CALLED_A_BLOW {
                "dodge speed".to_owned()
            } else if is_calm && self.since_gesture < SECONDS_CALLED_A_BLOW {
                "protecting speed".to_owned()
            } else if is_calm && !view.is_grounded && self.flips {
                "flip speed".to_owned()
            } else if is_calm {
                "speed".to_owned()
            } else { format!("blow speed {:?}", view.state) };
            findings.note(&kind, velocity.length(), || format!("{} {:?} {}", WATCHED_BONES[index], view.state, context()));
            let Some(before) = &velocities_before else {
                continue;
            };
            let is_part_of_a_leg = ["Calf", "Foot", "Toe"].iter().any(|part| WATCHED_BONES[index].contains(part));
            let straight_change = velocity.distance(before[index]);
            let world_change = (*velocity + root_velocity).distance(before[index] + root_velocity_before);
            let change_by_the_older_rule = if is_part_of_a_leg { straight_change.min(world_change) } else { straight_change };
            let mut change = straight_change.min(watched[index].distance(self.turned_on(index)) / seconds);
            if is_part_of_a_leg {
                // A foot that stays on the ground has not moved, however suddenly a blow drives the body away from it.
                change = change.min(world_change);
            }
            let side = usize::from(WATCHED_BONES[index].contains("_R_"));
            if is_part_of_a_leg && puppet.points().feet[side].y - puppet.body.toe_height < COMES_DOWN_WITHIN {
                // The ground stops a foot that comes down.
                change = change.min(velocity.distance(before[index].with_y(before[index].y.max(velocity.y))));
            }
            if self.frames_since_change <= 2 {
                findings.note(&format!("older rule, change {}", self.transition), change_by_the_older_rule, || format!("{} {}", WATCHED_BONES[index], context()));
                findings.count_changes(change, change_by_the_older_rule);
                findings.note(&format!("change {}", self.transition), change, || format!("{} {}", WATCHED_BONES[index], context()));
            } else {
                findings.note(&format!("steady change {:?}", view.state), change, || format!("{} {}", WATCHED_BONES[index], context()));
            }
        }
    }

    // Where a part of the body would be if every bone kept turning as it did. Even a steady kick changes the velocity of the
    // foot by speed squared / leg length each second, which alone is 7 m/s in a frame at 60 Hz.
    fn turned_on(&self, watched: usize) -> Vec3 {
        let [last, earlier] = &self.bones_before[..] else {
            return Vec3::INFINITY;
        };
        let chain = &self.chains[watched];
        let mut place = last[chain[0]] * 2.0 - earlier[chain[0]];
        for bones in chain.windows(2) {
            let (bone, bone_earlier) = (last[bones[1]] - last[bones[0]], earlier[bones[1]] - earlier[bones[0]]);
            place += Quat::from_rotation_arc(bone_earlier.normalize(), bone.normalize()) * bone;
        }
        place
    }

    fn check_feet(&mut self, sight: &Sight, findings: &mut Findings) {
        let points = sight.puppet.points();
        for side in Side::BOTH {
            let index = side.index();
            let ball = points.feet[index];
            let is_down = ball.y - sight.puppet.body.toe_height < ON_THE_GROUND;
            let is_standing = sight.view.is_grounded && matches!(sight.view.state, FighterState::Stand | FighterState::Stunned);
            if !is_down || !is_standing {
                self.planted_at[index] = None;
                continue;
            }
            let planted_at = *self.planted_at[index].get_or_insert(ball);
            findings.note("foot slide", ball.with_y(0.0).distance(planted_at.with_y(0.0)), sight.context);
        }
    }

    fn check_knees(&self, puppet: &Puppet, bones: &[Vec3], view: &FighterView, context: &dyn Fn() -> String, findings: &mut Findings) {
        let at = |name: &str| bones[puppet.body.skeleton().bone_index(name).unwrap()];
        let leftward = (at("Bip01_L_Thigh") - at("Bip01_R_Thigh")).normalize();
        for letter in ["L", "R"] {
            let (hip, knee, ankle) = (at(&format!("Bip01_{letter}_Thigh")), at(&format!("Bip01_{letter}_Calf")), at(&format!("Bip01_{letter}_Foot")));
            let backward = -(knee - hip).normalize().cross((ankle - knee).normalize()).dot(leftward);
            findings.note(&format!("knee backward {:?}", view.state), backward.asin().to_degrees(), || format!("{letter} {}", context()));
        }
    }

    fn check_elbows_and_lengths(&self, puppet: &Puppet, bones: &PlacedBones, view: &FighterView, context: &dyn Fn() -> String, findings: &mut Findings) {
        let skeleton = puppet.body.skeleton();
        let limbs = [("L_UpperArm", "L_Forearm", "L_Hand"), ("R_UpperArm", "R_Forearm", "R_Hand"), ("L_Thigh", "L_Calf", "L_Foot"), ("R_Thigh", "R_Calf", "R_Foot")];
        for (index, limb) in limbs.into_iter().enumerate() {
            let [start, middle, end] = [limb.0, limb.1, limb.2].map(|name| skeleton.bone_index(&format!("Bip01_{name}")).unwrap());
            let rest = |bone: usize| skeleton.bones()[bone].world_translation;
            let at = |bone: usize| bones.positions[bone];
            for (from, to) in [(start, middle), (middle, end)] {
                let error = (at(from).distance(at(to)) - rest(from).distance(rest(to))).abs();
                findings.note("limb length error", error, || format!("{} {}", limb.0, context()));
            }
            if index >= 2 {
                continue;
            }
            let (upper, lower) = ((at(middle) - at(start)).normalize(), (at(end) - at(middle)).normalize());
            let built_hinge = (rest(middle) - rest(start)).cross(Vec3::Z).normalize();
            let hinge = bones.turns[start] * skeleton.bones()[start].world_rotation.inverse() * built_hinge;
            let folded = upper.angle_between(lower).to_degrees();
            let backward = -upper.cross(lower).dot(hinge).clamp(-1.0, 1.0).asin().to_degrees();
            findings.note("elbow backward", backward, || format!("{} {:?} {}", limb.0, view.state, context()));
            findings.note("elbow folded", folded, || format!("{} {:?} {}", limb.0, view.state, context()));
        }
    }

    fn check_weapon(&mut self, puppet: &Puppet, view: &FighterView, context: &dyn Fn() -> String, findings: &mut Findings) {
        let style = puppet.weapon.style;
        if let Some(weapon) = puppet.frame().weapons[0].filter(|_| !puppet.weapon.is_dropped()) {
            let gap = weapon.translation.distance(puppet.points().hands[1]);
            findings.note("weapon away from the hand", gap, || format!("{:?} {}", view.state, context()));
        }
        for weapon in puppet.frame().weapons.iter().flatten() {
            let (low, high) = (style.lowest_corner, style.highest_corner);
            for x in [low.x, high.x] {
                for y in [low.y, high.y] {
                    for z in [low.z, high.z] {
                        let corner = weapon.translation + weapon.rotation * vec3(x, y, z);
                        findings.note("weapon below ground", -corner.y, || format!("{:?} {}", view.state, context()));
                    }
                }
            }
        }
        if matches!(style.carry, Carry::TwoHanded { .. }) && view.state == FighterState::Stand && view.state_seconds > 0.25 && view.velocity.length() < SLOWEST_RUN {
            self.frames_standing += 1;
            self.frames_with_loose_hand += u32::from(!puppet.holds_with_second_hand);
            if self.frames_standing > 300 {
                let share = self.frames_with_loose_hand as f32 / self.frames_standing as f32;
                findings.note("share of standing time with a loose second hand", share, context);
            }
        }
        if matches!(style.carry, Carry::TwoHanded { .. }) && puppet.holds_with_second_hand {
            let weapon = puppet.frame().weapons[0].unwrap();
            let along = weapon.rotation * Vec3::Y;
            let from_grip = puppet.points().hands[0] - weapon.translation;
            let at = from_grip.dot(along).clamp(style.lowest_corner.y, style.highest_corner.y);
            findings.note("left hand off the handle", from_grip.distance(along * at), || format!("{:?} right{:.2} left{:.2} weapon{:.2} along{along:.2} {}", view.state, puppet.points().hands[1], puppet.points().hands[0], weapon.translation, context()));
        }
    }
}

fn is_finite(puppet: &Puppet) -> bool {
    let frame = puppet.frame();
    let points = frame.points;
    frame.bone_rotations.iter().all(|turn| turn.is_finite() && turn.is_normalized())
        && frame.root_position.is_finite()
        && frame.root_heading.is_finite()
        && frame.pelvis_translation.is_finite()
        && frame.weapons.iter().flatten().all(|weapon| weapon.translation.is_finite() && weapon.rotation.is_normalized())
        && frame.trail.iter().all(|sample| sample.base.is_finite() && sample.tip.is_finite())
        && frame.cloth.iter().all(|strip| strip.points.iter().all(|point| point.is_finite()))
        && [points.head, points.chest, points.hips].iter().chain(&points.hands).chain(&points.feet).all(|point| point.is_finite())
}

fn distance_to_segment(point: Vec3, from: Vec3, to: Vec3) -> f32 {
    let line = to - from;
    let share = ((point - from).dot(line) / line.length_squared().max(1e-6)).clamp(0.0, 1.0);
    point.distance(from + line * share)
}

fn contact_distance(attacker: &Puppet, limb: Option<StrikingLimb>, victim: &Puppet) -> f32 {
    let torso = victim.points();
    let to_torso = |point: Vec3| distance_to_segment(point, torso.hips, torso.head);
    match limb {
        Some(StrikingLimb::Hand(side)) => to_torso(attacker.points().hands[side.index()]),
        Some(StrikingLimb::Foot(side)) => to_torso(attacker.points().feet[side.index()]),
        None => {
            let frame = attacker.frame();
            let edge = attacker.weapon.style.edge;
            let blades = frame.weapons.iter().flatten().map(|weapon| {
                let along = weapon.rotation * Vec3::Y;
                let (from, to) = if frame.chain.is_some() { (-0.17, 0.17) } else { (0.0, edge[1]) };
                (weapon.translation + along * from, weapon.translation + along * to)
            });
            blades
                .flat_map(|(from, to)| (0..=20).map(move |step| from.lerp(to, step as f32 / 20.0)))
                .map(to_torso)
                .fold(f32::INFINITY, f32::min)
        }
    }
}

struct Contact {
    attacker: usize,
    limb: Option<StrikingLimb>,
    label: String,
    is_airborne: bool,
    closest: f32,
    frames_left: i32,
}

pub struct Screen {
    fight: Match,
    before: Match,
    history: Vec<(Match, [PlayerInput; 2])>,
    bots: [Bot; 2],
    // Ticks and the buttons both players hold then; without it the bots play.
    script: Vec<(u32, [Buttons; 2])>,
    puppets: [Puppet; 2],
    watchers: [Watcher; 2],
    contacts: Vec<Contact>,
    // During the last drawn frame.
    hits_felt: Vec<(usize, HitZone, Vec3)>,
    refresh_rate: f32,
    clock: f32,
    label: String,
    rollback_every: Option<u32>,
    was_held: [bool; 2],
    drawing: Duration,
    frames: u32,
}

impl Screen {
    fn new(choices: [FighterChoice; 2], refresh_rate: f32, seed: u64) -> Self {
        let fight = Match::new(&MatchSetup { choices: choices.to_vec(), seed });
        let moves = load_moves();
        let puppets = choices.map(|choice| Puppet::new(load_skeleton(model_of(choice.fighter)), choice.fighter, choice.weapon, moves.clone()).unwrap());
        Self {
            before: fight.clone(),
            history: Vec::new(),
            script: Vec::new(),
            bots: [0, 1].map(|player| Bot::new(player, BotLevel::ALL[2 + (seed as usize + player) % 3], seed + player as u64)),
            watchers: [0, 1].map(|player: usize| Watcher::new(&puppets[player])),
            puppets,
            contacts: Vec::new(),
            hits_felt: Vec::new(),
            refresh_rate,
            clock: 0.0,
            label: format!("{:?}/{:?} vs {:?}/{:?} {refresh_rate} Hz", choices[0].fighter, choices[0].weapon, choices[1].fighter, choices[1].weapon),
            rollback_every: None,
            was_held: [false; 2],
            drawing: Duration::ZERO,
            frames: 0,
            fight,
        }
    }

    fn tick(&mut self) -> bool {
        let inputs = if self.script.is_empty() { [0, 1].map(|player: usize| self.bots[player].next_input(&self.fight)) } else { self.scripted_inputs() };
        self.history.push((self.fight.clone(), inputs));
        if self.history.len() > 6 {
            self.history.remove(0);
        }
        let mut events = Vec::new();
        self.before = self.fight.clone();
        self.fight.advance(&inputs, &mut events);
        let is_new_round = self.fight.round() != self.before.round();
        if self.rollback_every.is_some_and(|every| self.fight.tick().is_multiple_of(every)) && !is_new_round {
            self.roll_back();
            return false;
        }
        for event in &events {
            if let FightEvent::Hit { attacker, victim, zone, .. } = *event {
                let [from, to] = [attacker, victim].map(|player| self.fight.fighters()[player].spot);
                let direction = vec3((to.x_um - from.x_um) as f32, 0.0, (to.z_um - from.z_um) as f32);
                self.puppets[victim].feel_hit(zone, direction);
                self.hits_felt.push((victim, zone, direction));
            }
            self.expect_contact(event);
        }
        is_new_round
    }

    fn scripted_inputs(&self) -> [PlayerInput; 2] {
        let mut ticks_left = self.fight.tick();
        for (ticks, held) in &self.script {
            if ticks_left < *ticks {
                return held.map(PlayerInput::holding);
            }
            ticks_left -= ticks;
        }
        [PlayerInput::NONE; 2]
    }

    // The far player's last inputs turn out to be different from what was shown.
    fn roll_back(&mut self) {
        let mut corrected = self.history[0].0.clone();
        let mut ignored = Vec::new();
        for index in 0..self.history.len() {
            let mut inputs = self.history[index].1;
            inputs[1] = self.history[0].1[1];
            self.history[index].0 = corrected.clone();
            self.before = corrected.clone();
            corrected.advance(&inputs, &mut ignored);
        }
        self.fight = corrected;
    }

    fn expect_contact(&mut self, event: &FightEvent) {
        let FightEvent::Hit { attacker, source, is_parried: false, .. } = *event else {
            return;
        };
        if !matches!(source, HitSource::Body | HitSource::Weapon(_)) {
            return;
        }
        let (fighter, victim) = (&self.fight.fighters()[attacker], &self.fight.fighters()[1 - attacker]);
        let Some(spec) = fighter.strike_spec() else {
            return;
        };
        let clip = Clip::of_strike(spec);
        let limb = match clip.striking_limb() {
            StrikingLimb::Hand(side) if is_mirrored_for(self.puppets[attacker].weapon.style, clip) => StrikingLimb::Hand(side.other()),
            limb => limb,
        };
        let gap = fighter.spot.distance_um(victim.spot) as f32 * 1e-6;
        self.contacts.push(Contact {
            attacker,
            limb: (!spec.uses_weapon).then_some(limb),
            label: format!("{:?} {clip:?} gap {gap:.2} at tick {}, {}", fighter.weapon, self.fight.tick(), self.label),
            is_airborne: !fighter.is_grounded() || !victim.is_grounded(),
            closest: f32::INFINITY,
            frames_left: 2,
        });
    }

    fn draw(&mut self, findings: &mut Findings) {
        let seconds = 1.0 / self.refresh_rate;
        self.clock += seconds * 60.0;
        self.hits_felt.clear();
        while self.clock >= 1.0 {
            self.clock -= 1.0;
            if self.tick() {
                self.before = self.fight.clone();
                for player in 0..2 {
                    self.puppets[player].reset(&FighterView::of(&self.fight.fighters()[player]));
                    self.watchers[player].forget();
                }
                self.contacts.clear();
            }
        }
        let share = self.clock;
        let views = [0, 1].map(|player: usize| FighterView::between(&self.before.fighters()[player], &self.fight.fighters()[player], share));
        let roots_before = [0, 1].map(|player: usize| self.puppets[player].frame().root_position);
        let started = Instant::now();
        let opponents = [1, 0].map(|player: usize| self.puppets[player].points().as_opponent());
        for player in 0..2 {
            self.puppets[player].update(seconds, &views[player], &views[1 - player], opponents[player]);
        }
        self.drawing += started.elapsed();
        self.frames += 1;
        for player in 0..2 {
            let tick = self.fight.tick();
            let label = &self.label;
            let context = || format!("player {player} at tick {tick} share {share:.2}, {label}");
            let sight = Sight { puppet: &self.puppets[player], view: &views[player], seconds, context: &context };
            self.watchers[player].look(&sight, findings);
            let moved = self.puppets[player].frame().root_position.distance(roots_before[player]) / seconds;
            if moved < 40.0 {
                findings.note(&format!("root speed {:?}", views[player].state), moved, context);
            }
        }
        self.check_throw(&views, findings);
        self.check_getting_up(&views, findings);
        for contact in &mut self.contacts {
            let distance = contact_distance(&self.puppets[contact.attacker], contact.limb, &self.puppets[1 - contact.attacker]);
            contact.closest = contact.closest.min(distance);
            contact.frames_left -= 1;
            if contact.frames_left == 0 {
                let place = if contact.is_airborne { "airborne contact" } else { "contact" };
                let clip = contact.label.split(" gap").next().unwrap();
                findings.note(&format!("{place} {clip}"), contact.closest, || contact.label.clone());
            }
        }
        self.contacts.retain(|contact| contact.frames_left > 0);
    }

    fn check_throw(&mut self, views: &[FighterView; 2], findings: &mut Findings) {
        for player in 0..2 {
            let held = &self.puppets[1 - player];
            let was_held = std::mem::replace(&mut self.was_held[1 - player], views[1 - player].state == FighterState::Held);
            if was_held && views[1 - player].state == FighterState::Fallen {
                let bones = place_bones(held).positions;
                let at = |name: &str| bones[held.body.skeleton().bone_index(name).unwrap()].y;
                let back = at("Bip01_Pelvis").min(at("Bip01_Spine2")) - HIPS_THICKNESS;
                findings.note("back above the floor at the slam", back, || format!("tick {} {}", self.fight.tick(), self.label));
            }
            if !(views[player].is_holding_opponent && views[1 - player].state == FighterState::Held && views[player].state_seconds > 0.11) {
                continue;
            }
            let (hips, chest) = (held.points().hips, held.points().chest);
            for hand in self.puppets[player].points().hands {
                let gap = distance_to_segment(hand, hips, chest) - BODY_RADIUS;
                findings.note(&format!("grasp gap at {:.1}", views[player].state_seconds), gap, || format!("{:.2} s tick {} {}", views[player].state_seconds, self.fight.tick(), self.label));
            }
        }
    }

    fn check_getting_up(&self, views: &[FighterView; 2], findings: &mut Findings) {
        for (puppet, view) in self.puppets.iter().zip(views) {
            if view.state == FighterState::GettingUp && view.state_seconds < 0.03 {
                findings.note("getting up away from the fight's spot", ((puppet.points().hips - view.spot) * vec3(1.0, 0.0, 1.0)).length(), || format!("{:.3} hips{:.2} root{:.2} spot{:.2} tick {} {}", view.state_seconds, puppet.points().hips, puppet.frame().root_position, view.spot, self.fight.tick(), self.label));
            }
        }
    }
}

fn choice(fighter: FighterName, weapon: Weapon) -> FighterChoice {
    FighterChoice::new(fighter, weapon)
}

const PARTS: usize = 4;

// Every fighter with every weapon once.
const FIGHTS: usize = FighterName::ALL.len() * Weapon::ALL.len() / 2;

fn screen_for(fight: usize) -> Screen {
    let fighters = FighterName::ALL.len();
    let pair = |index: usize| choice(FighterName::ALL[index % fighters], Weapon::ALL[index / fighters]);
    let refresh_rate = [60.0, 75.0, 144.0][(fight / fighters + fight) % 3];
    Screen::new([pair(fight), pair(FIGHTS + (fight * 5 + 3) % FIGHTS)], refresh_rate, fight as u64)
}

fn check_part(part: usize) {
    let mut findings = Findings::default();
    let (mut drawing, mut frames) = (Duration::ZERO, 0);
    for fight in (part..FIGHTS).step_by(PARTS) {
        let mut screen = screen_for(fight);
        for _ in 0..(screen.refresh_rate * 40.0) as usize {
            screen.draw(&mut findings);
            if matches!(screen.fight.phase(), MatchPhase::MatchOver { .. }) {
                break;
            }
        }
        drawing += screen.drawing;
        frames += screen.frames;
    }
    findings.print();
    println!("{frames} frames, both puppets {:.4} ms per frame", drawing.as_secs_f64() * 1000.0 / f64::from(frames));
    findings.assert_all_rules();
}

#[test]
fn fights_look_right_part_1() {
    check_part(0);
}

#[test]
fn fights_look_right_part_2() {
    check_part(1);
}

#[test]
fn fights_look_right_part_3() {
    check_part(2);
}

#[test]
fn fights_look_right_part_4() {
    check_part(3);
}

#[test]
fn rollback_corrections_do_not_pop() {
    let mut findings = Findings::default();
    for fight in (0..FIGHTS).step_by(5) {
        let mut screen = screen_for(fight);
        screen.rollback_every = Some(23);
        screen.label += " corrected";
        for _ in 0..(screen.refresh_rate * 30.0) as usize {
            screen.draw(&mut findings);
        }
    }
    findings.print();
    findings.assert_all_rules();
}

#[test]
fn menu_idles_are_smooth_and_stand_still() {
    let mut findings = Findings::default();
    for (index, fighter) in FighterName::ALL.into_iter().enumerate() {
        for weapon in [Weapon::Fists, Weapon::ALL[index + 1], Weapon::ALL[(index + 7) % Weapon::ALL.len()]] {
            let mut puppet = Puppet::new(load_skeleton(model_of(fighter)), fighter, weapon, load_moves()).unwrap();
            puppet.show_idle(0.0, Vec3::ZERO, 0.0);
            let (mut watcher, view) = (Watcher::new(&puppet), FighterView::standing());
            for frame in 0..60 * 15 {
                let seconds = 1.0 / 60.0;
                puppet.show_idle(seconds, Vec3::ZERO, 0.0);
                let context = || format!("{fighter:?}/{weapon:?} at {:.2} s", frame as f32 * seconds);
                watcher.look(&Sight { puppet: &puppet, view: &view, seconds, context: &context }, &mut findings);
            }
        }
    }
    findings.print();
    findings.assert_all_rules();
}

#[test]
fn weapons_can_change_while_the_menu_shows_a_fighter() {
    let mut findings = Findings::default();
    for fighter in FighterName::ALL {
        let mut puppet = Puppet::new(load_skeleton(model_of(fighter)), fighter, Weapon::Fists, load_moves()).unwrap();
        let (mut watcher, view, seconds) = (Watcher::new(&puppet), FighterView::standing(), 1.0 / 60.0);
        for frame in 0..60 * 8 {
            let weapon = Weapon::ALL[(frame / 11) % Weapon::ALL.len()];
            if frame % 11 == 0 {
                puppet.choose_weapon(weapon);
            }
            puppet.show_idle(seconds, Vec3::ZERO, 0.0);
            assert_eq!(puppet.frame().weapons[0].is_some(), weapon != Weapon::Fists, "{fighter:?} {weapon:?}");
            let context = || format!("{fighter:?}/{weapon:?} frame {frame}");
            watcher.look(&Sight { puppet: &puppet, view: &view, seconds, context: &context }, &mut findings);
        }
    }
    findings.print();
    findings.assert_all_rules();
}

const INTRO_TICKS: u32 = 74;
const JUMP_STYLES_SHOWN: [FighterName; 3] = [FighterName::Kenji, FighterName::Leo, FighterName::Brutus];

fn scripted(first: FighterChoice, plan: &[(u32, Buttons)], refresh_rate: f32) -> Screen {
    let mut screen = Screen::new([first, choice(FighterName::Kai, Weapon::Fists)], refresh_rate, 3);
    screen.script = vec![(INTRO_TICKS, [Buttons::NONE; 2])];
    screen.script.extend(plan.iter().map(|(ticks, held)| (*ticks, [*held, Buttons::NONE])));
    screen.label = format!("{:?}/{:?} {plan:?}", first.fighter, first.weapon);
    screen
}

fn play(screen: &mut Screen, findings: &mut Findings) {
    let ticks: u32 = screen.script.iter().map(|(ticks, _)| ticks).sum();
    while screen.fight.tick() < ticks + 30 {
        screen.draw(findings);
    }
}

fn eight_ways() -> [Buttons; 8] {
    use Buttons as B;
    [B::FORWARD, B::FORWARD | B::LEFT, B::LEFT, B::BACK | B::LEFT, B::BACK, B::BACK | B::RIGHT, B::RIGHT, B::FORWARD | B::RIGHT]
}

#[test]
fn feet_stay_planted_and_joints_bend_right_whichever_way_a_fighter_moves() {
    let mut findings = Findings::default();
    for fighter in JUMP_STYLES_SHOWN {
        for (index, way) in eight_ways().into_iter().enumerate() {
            let weapon = Weapon::ALL[(index * 3 + fighter as usize) % Weapon::ALL.len()];
            for block in [Buttons::NONE, Buttons::BLOCK] {
                let turned_around = eight_ways()[(index + 4) % 8];
                play(&mut scripted(choice(fighter, weapon), &[(70, way | block), (12, block), (50, turned_around | block)], 60.0), &mut findings);
            }
        }
    }
    findings.print();
    findings.assert_all_rules();
}

#[test]
fn dodges_look_right_in_eight_directions() {
    let mut findings = Findings::default();
    for fighter in JUMP_STYLES_SHOWN {
        for way in eight_ways() {
            for weapon in [Weapon::Fists, Weapon::Spear] {
                play(&mut scripted(choice(fighter, weapon), &[(30, Buttons::BACK), (6, way), (3, way | Buttons::DODGE), (60, Buttons::NONE)], 60.0), &mut findings);
            }
        }
    }
    findings.print();
    findings.assert_all_rules();
}

#[test]
fn tools_and_protections_are_used_smoothly() {
    let mut findings = Findings::default();
    for (index, fighter) in FighterName::ALL.into_iter().enumerate() {
        for weapon in [Weapon::Fists, Weapon::ALL[index + 1]] {
            for button in [Buttons::TOOL, Buttons::PROTECT] {
                for way in [Buttons::NONE, Buttons::LEFT, Buttons::JUMP] {
                    play(&mut scripted(choice(fighter, weapon), &[(30, way), (3, way | button), (50, way.without(Buttons::JUMP))], 60.0), &mut findings);
                }
            }
        }
    }
    findings.print();
    findings.assert_all_rules();
}

#[test]
fn a_tool_leaves_the_hand_in_front_of_the_thrower() {
    for fighter in FighterName::ALL {
        let mut screen = scripted(choice(fighter, Weapon::Fists), &[(10, Buttons::NONE), (3, Buttons::TOOL), (30, Buttons::NONE)], 60.0);
        let mut ignored = Findings::default();
        while screen.fight.fighters()[0].state != FighterState::Tossing || screen.fight.fighters()[0].state_centiticks < 1100 {
            screen.draw(&mut ignored);
            assert!(screen.fight.tick() < 200, "{fighter:?} never throws");
        }
        let (frame, view) = (screen.puppets[0].frame(), FighterView::of(&screen.fight.fighters()[0]));
        let reach = (frame.points.hands[frame.tossing_hand] - frame.points.chest).dot(view.forward());
        assert!(reach > 0.25, "{fighter:?} lets go {reach:.2} m in front of the chest");
    }
}

#[test]
fn throws_and_falls_look_right_from_every_side() {
    let mut findings = Findings::default();
    for around in [0, 40, 80, 120] {
        for fighter in JUMP_STYLES_SHOWN {
            for (button, ticks) in [(Buttons::THROW, 3), (Buttons::ATTACK, 60)] {
                let way = Buttons::FORWARD;
                let circle = if around % 80 == 0 { Buttons::LEFT } else { Buttons::RIGHT };
                play(&mut scripted(choice(fighter, Weapon::Fists), &[(around, circle), (75, way), (ticks, way | button), (220, Buttons::NONE)], 60.0), &mut findings);
            }
        }
    }
    findings.print();
    findings.assert_all_rules();
}

#[test]
fn a_fight_turned_by_any_angle_gives_the_same_poses() {
    for (fight, angle) in [(2, 0.7), (19, 2.4), (44, -1.9), (71, 3.1)] {
        let mut screen = screen_for(fight);
        let turn = Quat::from_rotation_y(angle);
        let turned_points = |points: OpponentPoints| OpponentPoints { head: turn * points.head, chest: turn * points.chest, hips: turn * points.hips };
        let mut turned = [0, 1].map(|player: usize| {
            let Fighter { name, weapon, .. } = screen.fight.fighters()[player];
            Puppet::new(load_skeleton(model_of(name)), name, weapon, load_moves()).unwrap()
        });
        let mut ignored = Findings::default();
        let (mut frames, mut different_frames) = (0, 0);
        while screen.fight.fighters().iter().all(|fighter| !matches!(fighter.state, FighterState::Fallen | FighterState::Held | FighterState::Lifted)) {
            let points_before = [1, 0].map(|player: usize| screen.puppets[player].points().as_opponent());
            screen.draw(&mut ignored);
            let views = [0, 1].map(|player: usize| {
                FighterView::between(&screen.before.fighters()[player], &screen.fight.fighters()[player], screen.clock).turned(angle)
            });
            for (victim, zone, direction) in &screen.hits_felt {
                turned[*victim].feel_hit(*zone, turn * *direction);
            }
            for player in 0..2 {
                turned[player].update(1.0 / screen.refresh_rate, &views[player], &views[1 - player], turned_points(points_before[player]));
                let (straight, other) = (screen.puppets[player].frame(), turned[player].frame());
                let ends = |points: &BodyPoints| [points.head, points.hips, points.hands[0], points.hands[1], points.feet[0], points.feet[1]];
                let farthest = ends(&straight.points).iter().zip(ends(&other.points)).map(|(one, two)| (turn * *one).distance(two)).fold(0.0, f32::max);
                let widest = straight.bone_rotations.iter().zip(&other.bone_rotations).map(|(one, two)| one.angle_between(*two).to_degrees()).fold(0.0, f32::max);
                frames += 1;
                different_frames += u32::from(farthest > 0.02 || widest > 3.0);
            }
        }
        // A foot may leave the ground a frame earlier. Ragdolls are not compared: rounding alone lets them fall a little differently.
        println!("fight {fight} turned by {angle}: {different_frames} of {frames} frames differ");
        assert!(frames > 200 && different_frames * 50 < frames, "fight {fight} turned by {angle}: {different_frames} of {frames} frames differ");
    }
}

#[test]
fn hits_push_the_body_part_that_was_hit_the_right_way() {
    for angle in [0.0, 1.5, 3.0, -1.5] {
        let direction = Quat::from_rotation_y(angle) * Vec3::Z;
        let moved = |zone: HitZone| {
            let mut puppets = [0, 1].map(|_| Puppet::new(load_skeleton("leo"), FighterName::Leo, Weapon::Fists, load_moves()).unwrap());
            let healthy = FighterView::standing();
            let hurt = FighterView { health: healthy.health - 10.0, ..healthy };
            let opponent = FighterView { spot: Vec3::Z * 1.2, ..healthy };
            let points = OpponentPoints { head: vec3(0.0, 1.6, 1.2), chest: vec3(0.0, 1.3, 1.2), hips: vec3(0.0, 0.9, 1.2) };
            for puppet in &mut puppets {
                puppet.reset(&healthy);
            }
            puppets[1].feel_hit(zone, direction);
            for _ in 0..7 {
                puppets[0].update(1.0 / 60.0, &healthy, &opponent, points);
                puppets[1].update(1.0 / 60.0, &hurt, &opponent, points);
            }
            let [calm, struck] = puppets.map(|puppet| *puppet.points());
            [struck.head - calm.head, struck.chest - calm.chest, struck.hips - calm.hips]
        };
        let [head, body, legs] = [HitZone::Head, HitZone::Body, HitZone::Legs].map(moved);
        println!("{angle}: head {head:.3?} body {body:.3?} legs {legs:.3?}");
        assert!(head[0].dot(direction) > 0.05, "a blow to the head at {angle} moves it by {}", head[0]);
        assert!(body[2].dot(direction) > 0.01, "a blow to the body at {angle} moves the hips by {}", body[2]);
        assert!(legs[2].y < -0.03, "a blow to the legs at {angle} drops the hips by {}", legs[2].y);
        assert!(head[0].dot(direction) > legs[0].dot(direction));
    }
}
