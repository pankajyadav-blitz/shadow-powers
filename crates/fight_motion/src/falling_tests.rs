use fight_core::fighter::ARENA_RADIUS_UM;
use fight_core::{FighterName, FighterState, HitZone, Weapon};
use glam::{Quat, Vec3, vec3};

use crate::golden_tests::{load_moves, load_skeleton};
use crate::puppet::{Defeat, OpponentPoints, Puppet};
use crate::quality_tests::{model_of, place_bones};
use crate::view::FighterView;

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const GRAVITY: f32 = 9.8;
const SECONDS_ON_THE_FLOOR: f32 = 1.25;
const SHOWN_BONES: [&str; 17] = [
    "Pelvis", "Spine2", "Neck", "Head", "L_UpperArm", "L_Forearm", "L_Hand", "R_UpperArm", "R_Forearm", "R_Hand", "L_Thigh", "L_Calf", "L_Foot", "L_Toe0", "R_Thigh", "R_Calf", "R_Foot",
];

const FASTEST_BONE: f32 = 15.0;
const HIGHEST_LYING_HIPS: f32 = 0.33;
const HIGHEST_LYING_HEAD: f32 = 0.34;
const HIGHEST_LYING_HAND: f32 = 0.25;
// The middle of the joint, with the knee cap below it.
const HIGHEST_KNEELING_KNEE: f32 = 0.12;
const HIGHEST_KNEELING_FOOT: f32 = 0.2;
const MOST_BENT_NECK_DEGREES: f32 = 62.0;
const LARGEST_QUIET_MOVEMENT: f32 = 0.001;
const LONGEST_SLIDE: f32 = 1.8;
// The hip bone of the model lies up to this far from the joint the fall steers.
const FARTHEST_FROM_THE_FIGHT: f32 = 0.07;

struct Fall {
    label: String,
    frames: Vec<[Vec3; SHOWN_BONES.len()]>,
    spot: Vec3,
}

#[derive(Clone, Copy, PartialEq)]
enum Rest {
    Lying,
    // The loser of a round.
    Kneeling,
}

impl Rest {
    // Metres above the floor at the end.
    fn heights(self) -> &'static [(&'static str, [f32; 2])] {
        match self {
            Self::Lying => &[
                ("Pelvis", [0.0, HIGHEST_LYING_HIPS]), ("Neck", [0.0, HIGHEST_LYING_HEAD]), ("Head", [0.0, HIGHEST_LYING_HEAD]), ("L_Hand", [0.0, HIGHEST_LYING_HAND]),
                ("R_Hand", [0.0, HIGHEST_LYING_HAND]), ("L_Foot", [0.0, HIGHEST_LYING_HAND]), ("R_Foot", [0.0, HIGHEST_LYING_HAND]),
            ],
            Self::Kneeling => &[
                ("Pelvis", [0.3, 0.62]), ("Neck", [0.7, 1.2]), ("Head", [0.75, 1.3]), ("L_Hand", [0.0, 0.6]), ("R_Hand", [0.0, 0.6]),
                ("L_Calf", [0.0, HIGHEST_KNEELING_KNEE]), ("R_Calf", [0.0, HIGHEST_KNEELING_KNEE]), ("L_Foot", [0.0, HIGHEST_KNEELING_FOOT]), ("R_Foot", [0.0, HIGHEST_KNEELING_FOOT]),
            ],
        }
    }
}

struct LastBlow {
    zone: HitZone,
    // 0 comes from the front, a quarter turn from the left.
    from: f32,
    push: f32,
    lift: f32,
    defeat: Option<Defeat>,
    spot: Vec3,
}

fn watch_fall(victim: FighterName, weapon: Weapon, blow: &LastBlow, seconds: f32) -> Fall {
    let mut puppet = Puppet::new(load_skeleton(model_of(victim)), victim, weapon, load_moves()).unwrap();
    let mut view = FighterView { name: victim, spot: blow.spot, ..FighterView::standing() };
    let opponent = FighterView { spot: blow.spot + Vec3::Z * 1.3, facing: std::f32::consts::PI, ..view };
    let points = OpponentPoints { head: blow.spot + vec3(0.0, 1.6, 1.3), chest: blow.spot + vec3(0.0, 1.3, 1.3), hips: blow.spot + vec3(0.0, 0.9, 1.3) };
    puppet.reset(&view);
    let update = |puppet: &mut Puppet, view: &FighterView| puppet.update(FRAME_SECONDS, view, &opponent, points);
    for _ in 0..40 {
        update(&mut puppet, &view);
    }
    let direction = Quat::from_rotation_y(blow.from) * Vec3::NEG_Z;
    view = FighterView { state: FighterState::Fallen, state_seconds: 0.0, velocity: direction * blow.push, lift_speed: blow.lift, is_grounded: false, health: if blow.defeat.is_some() { 0.0 } else { 40.0 }, ..view };
    puppet.feel_hit(blow.zone, direction);
    if let Some(defeat) = blow.defeat {
        puppet.learn_defeat(defeat);
    }
    let bones = SHOWN_BONES.map(|name| puppet.body.skeleton().bone_index(&format!("Bip01_{name}")).unwrap());
    let mut frames = Vec::new();
    while view.state_seconds < seconds {
        update(&mut puppet, &view);
        let turn = Quat::from_rotation_y(puppet.frame().root_heading);
        let placed = place_bones(&puppet).positions;
        frames.push(bones.map(|bone| puppet.frame().root_position + turn * placed[bone]));
        view.state_seconds += FRAME_SECONDS;
        view.spot = (view.spot + view.velocity * FRAME_SECONDS).clamp_length_max(ARENA_RADIUS_UM as f32 * 1e-6);
        view.velocity *= 1.0 - 4.0 * FRAME_SECONDS;
        view.lift_speed -= GRAVITY * FRAME_SECONDS;
        view.height += view.lift_speed * FRAME_SECONDS;
        if view.height <= 0.0 {
            view = FighterView { height: 0.0, lift_speed: 0.0, is_grounded: true, ..view };
        }
    }
    Fall { label: format!("{victim:?}/{weapon:?} from {:.1}, {:?}, {:?}", blow.from, blow.zone, blow.defeat.map(|defeat| defeat.winner)), frames, spot: view.spot }
}

impl Fall {
    fn distance_from_the_fight(&self) -> f32 {
        (self.frames.last().unwrap()[0] - self.spot).with_y(0.0).length()
    }

    fn problems(&self, rest: Rest, quiet_after: f32) -> Vec<String> {
        let mut problems = Vec::new();
        let mut note = |is_wrong: bool, text: String| {
            if is_wrong {
                problems.push(format!("{}: {text}", self.label));
            }
        };
        let (mut fastest, mut lowest) = ((0.0, 0, ""), (1.0f32, 0, ""));
        for (frame, pair) in self.frames.windows(2).enumerate() {
            for (index, bone) in SHOWN_BONES.into_iter().enumerate() {
                let speed = pair[0][index].distance(pair[1][index]) / FRAME_SECONDS;
                if speed > fastest.0 {
                    fastest = (speed, frame, bone);
                }
                if pair[1][index].y < lowest.0 {
                    lowest = (pair[1][index].y, frame, bone);
                }
            }
        }
        note(fastest.0 > FASTEST_BONE, format!("{} jumps with {:.1} m/s in frame {}", fastest.2, fastest.0, fastest.1));
        note(lowest.0 < 0.0, format!("{} is {:.3} m below the floor in frame {}", lowest.2, -lowest.0, lowest.1));
        let last = self.frames.last().unwrap();
        let at = |name: &str| last[SHOWN_BONES.iter().position(|bone| *bone == name).unwrap()];
        for &(bone, [lowest, highest]) in rest.heights() {
            note(!(lowest..=highest).contains(&at(bone).y), format!("{bone} rests {:.2} m above the floor", at(bone).y));
        }
        let neck_bend = (at("Neck") - at("Pelvis")).angle_between(at("Head") - at("Neck")).to_degrees();
        note(neck_bend > MOST_BENT_NECK_DEGREES, format!("the neck is bent by {neck_bend:.0} degrees"));
        let quiet_from = (quiet_after / FRAME_SECONDS) as usize;
        if let Some(first) = self.frames.get(quiet_from) {
            let (moved, bone) = self.frames[quiet_from..].iter().flat_map(|frame| (0..first.len()).map(|index| (frame[index].distance(first[index]), SHOWN_BONES[index]))).fold((0.0, ""), |most, next| if next.0 > most.0 { next } else { most });
            note(moved > LARGEST_QUIET_MOVEMENT, format!("{bone} still moves {moved:.4} m after {quiet_after} s"));
        }
        problems
    }
}

fn victim_of(index: usize) -> (FighterName, Weapon) {
    (FighterName::ALL[(index * 7 + 5) % FighterName::ALL.len()], Weapon::ALL[index % Weapon::ALL.len()])
}

#[test]
fn every_finish_ends_still_on_the_floor_lying_or_kneeling() {
    let mut problems = Vec::new();
    for (index, winner) in FighterName::ALL.into_iter().enumerate() {
        for (turn, ends_the_round) in [(0.0, true), (1.6, false), (3.1, true), (-1.6, true)] {
            let (victim, weapon) = victim_of(index);
            let blow = LastBlow { zone: HitZone::Body, from: turn, push: 1.6, lift: 2.2, defeat: Some(Defeat { winner, ends_the_round }), spot: Vec3::ZERO };
            let fall = watch_fall(victim, weapon, &blow, 4.6);
            problems.extend(fall.problems(if ends_the_round { Rest::Kneeling } else { Rest::Lying }, 4.1));
            if fall.distance_from_the_fight() > LONGEST_SLIDE {
                problems.push(format!("{}: rests {:.2} m away from the fight's spot", fall.label, fall.distance_from_the_fight()));
            }
        }
    }
    assert!(problems.is_empty(), "{} problems\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn a_body_that_flies_far_stays_in_the_arena() {
    let radius = ARENA_RADIUS_UM as f32 * 1e-6;
    for winner in [FighterName::Brutus, FighterName::Otto, FighterName::Morgan, FighterName::Tusk] {
        let spot = Vec3::NEG_Z * (radius - 0.4);
        let blow = LastBlow { zone: HitZone::Body, from: 0.0, push: 1.6, lift: 2.2, defeat: Some(Defeat { winner, ends_the_round: true }), spot };
        let hips = watch_fall(FighterName::Leo, Weapon::Fists, &blow, 3.0).frames.last().unwrap()[0];
        assert!(hips.with_y(0.0).length() < radius + 0.1, "{winner:?}: the body lies {:.2} m from the middle", hips.with_y(0.0).length());
    }
}

#[test]
fn knocked_down_fighters_lie_well_wherever_the_blow_came_from() {
    let mut problems = Vec::new();
    for eighth in 0..8 {
        for (index, zone) in [HitZone::Head, HitZone::Body, HitZone::Legs].into_iter().enumerate() {
            for lift in [1.6, 3.8] {
                let (victim, weapon) = victim_of(eighth * 3 + index);
                let blow = LastBlow { zone, from: eighth as f32 * 0.785, push: 1.6, lift, defeat: None, spot: Vec3::ZERO };
                let fall = watch_fall(victim, weapon, &blow, SECONDS_ON_THE_FLOOR);
                problems.extend(fall.problems(Rest::Lying, f32::INFINITY));
                let away = fall.distance_from_the_fight();
                if away > FARTHEST_FROM_THE_FIGHT {
                    problems.push(format!("{}: lies {away:.2} m away from where it gets up", fall.label));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{} problems\n{}", problems.len(), problems.join("\n"));
}
