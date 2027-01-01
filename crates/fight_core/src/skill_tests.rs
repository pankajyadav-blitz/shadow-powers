use crate::events::FightEvent;
use crate::fighter::{FULL_ENERGY_MILLI, FULL_HEALTH_MILLI, FighterState};
use crate::ground::Heading;
use crate::input::Buttons;
use crate::roster::{FighterName, Weapon};
use crate::scenario_tests::Scenario;

const NONE: Buttons = Buttons::NONE;

fn duel(attacking: Weapon, defending: Weapon, gap_mm: i32) -> Scenario {
    Scenario::new(
        (FighterName::Leo, attacking),
        (FighterName::Kai, defending),
        gap_mm,
    )
}

fn close_gap_mm(weapon: Weapon) -> i32 {
    crate::strikes::StrikeKind::Attack { step: 0 }
        .spec(weapon)
        .ideal_gap_um
        / 1000
}

fn damage_of_first_hit(scenario: &mut Scenario, attack: Buttons, defence: Buttons) -> i32 {
    scenario.run(1, attack, defence);
    scenario.run(70, NONE, defence);
    scenario
        .events
        .iter()
        .find_map(|event| match event {
            FightEvent::Hit {
                attacker: 0,
                damage_milli,
                ..
            } => Some(*damage_milli),
            _ => None,
        })
        .expect("the strike lands")
}

#[test]
fn daggers_hurt_most_from_behind() {
    let gap_mm = close_gap_mm(Weapon::Daggers);
    let from_ahead = damage_of_first_hit(
        &mut duel(Weapon::Daggers, Weapon::Fists, gap_mm),
        Buttons::ATTACK,
        NONE,
    );
    let mut scenario = duel(Weapon::Daggers, Weapon::Fists, gap_mm);
    let victim = &mut scenario.fight.fighters[1];
    victim.facing = Heading::EAST;
    victim.stun_completely(6000);
    let from_behind = damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE);
    assert_eq!(from_behind, from_ahead * 160 / 100);
}

#[test]
fn a_spear_hurts_most_at_its_tip() {
    let at = |gap_mm: i32| {
        let mut scenario = duel(Weapon::Spear, Weapon::Fists, gap_mm);
        damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE)
    };
    assert_eq!(at(1580), at(1300) * 130 / 100);
}

#[test]
fn a_hammer_hurts_through_a_block_and_tonfas_soften_it() {
    let lost_by_blocking_with = |attacking: Weapon, defending: Weapon| {
        let mut scenario = duel(attacking, defending, close_gap_mm(attacking));
        scenario.run(20, NONE, Buttons::BLOCK);
        scenario.run(1, Buttons::ATTACK, Buttons::BLOCK);
        scenario.run(60, NONE, Buttons::BLOCK);
        FULL_HEALTH_MILLI - scenario.fight.fighters[1].health_milli
    };
    let (hammer, mace) = (
        lost_by_blocking_with(Weapon::Hammer, Weapon::Fists),
        lost_by_blocking_with(Weapon::Mace, Weapon::Fists),
    );
    assert!(hammer > mace * 3, "{hammer} {mace}");
    assert!(lost_by_blocking_with(Weapon::Hammer, Weapon::Tonfas) < hammer / 2);
}

#[test]
fn claws_keep_bleeding_and_a_scythe_heals() {
    let mut scenario = duel(Weapon::Claws, Weapon::Fists, close_gap_mm(Weapon::Claws));
    let hit_milli = damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE);
    scenario.run(60, NONE, NONE);
    let lost_milli = FULL_HEALTH_MILLI - scenario.fight.fighters[1].health_milli;
    assert!(lost_milli > hit_milli + 3000, "{lost_milli} {hit_milli}");

    let mut scenario = duel(Weapon::Scythe, Weapon::Fists, close_gap_mm(Weapon::Scythe));
    scenario.fight.fighters[0].health_milli = FULL_HEALTH_MILLI / 2;
    let hit_milli = damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE);
    let healed_milli = scenario.fight.fighters[0].health_milli - FULL_HEALTH_MILLI / 2;
    assert!((healed_milli - hit_milli * 20 / 100).abs() < 100);
}

#[test]
fn a_katana_opens_with_its_strongest_blow() {
    let mut scenario = duel(Weapon::Katana, Weapon::Fists, close_gap_mm(Weapon::Katana));
    let first = damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE);
    let mut scenario = duel(Weapon::Katana, Weapon::Fists, close_gap_mm(Weapon::Katana));
    scenario.fight.fighters[0].combo_hits = 1;
    scenario.fight.fighters[0].combo_hits_centiticks = 6000;
    let later = damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE);
    assert_eq!(first, later * 130 / 100);
}

#[test]
fn axes_finish_weak_opponents_and_a_glaive_slows() {
    let gap_mm = close_gap_mm(Weapon::Axes);
    let healthy = damage_of_first_hit(
        &mut duel(Weapon::Axes, Weapon::Fists, gap_mm),
        Buttons::ATTACK,
        NONE,
    );
    let mut scenario = duel(Weapon::Axes, Weapon::Fists, gap_mm);
    scenario.fight.fighters[1].health_milli = FULL_HEALTH_MILLI * 30 / 100;
    let weak = damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE);
    assert_eq!(weak, healthy * 140 / 100);

    let mut scenario = duel(Weapon::Glaive, Weapon::Fists, close_gap_mm(Weapon::Glaive));
    damage_of_first_hit(&mut scenario, Buttons::ATTACK, NONE);
    assert!(scenario.fight.fighters[1].slowed_centiticks > 0);
}

#[test]
fn a_greatsword_chop_is_not_stopped_by_a_jab() {
    let state_after_a_jab = |weapon: Weapon| {
        let mut scenario = duel(weapon, Weapon::Fists, 900);
        scenario.run(6, NONE, Buttons::ATTACK);
        scenario.run(1, Buttons::FORWARD | Buttons::ATTACK, NONE);
        scenario.run(18, NONE, NONE);
        assert!(
            scenario
                .events
                .iter()
                .any(|event| matches!(event, FightEvent::Hit { victim: 0, .. }))
        );
        scenario.fight.fighters[0].state
    };
    assert_eq!(state_after_a_jab(Weapon::Greatsword), FighterState::Strike);
    assert_eq!(state_after_a_jab(Weapon::Mace), FighterState::Stunned);
}

fn with_power(fighter: FighterName, gap_mm: i32) -> Scenario {
    let mut scenario = Scenario::new(
        (fighter, Weapon::Fists),
        (FighterName::Leo, Weapon::Fists),
        gap_mm,
    );
    scenario.fight.fighters[0].energy_milli = FULL_ENERGY_MILLI / 2;
    scenario
}

#[test]
fn sand_slows_a_pounce_tears_and_blood_heals() {
    let mut scenario = with_power(FighterName::Zara, 2500);
    scenario.run(1, Buttons::POWER, NONE);
    scenario.run(40, NONE, NONE);
    assert!(scenario.fight.fighters[1].slowed_centiticks > 0);

    let mut scenario = with_power(FighterName::Bagha, 3500);
    scenario.run(1, Buttons::POWER, NONE);
    scenario.run(45, NONE, NONE);
    assert!(scenario.fight.fighters[1].bleeding_centiticks > 0);

    let mut scenario = with_power(FighterName::Nyra, 3000);
    scenario.fight.fighters[0].health_milli = FULL_HEALTH_MILLI / 2;
    scenario.run(1, Buttons::POWER, NONE);
    scenario.run(60, NONE, NONE);
    assert!(scenario.fight.fighters[0].health_milli > FULL_HEALTH_MILLI / 2 + 3000);
}

#[test]
fn a_dodge_shakes_off_the_time_bomb() {
    let health_after = |dodges: bool| {
        let mut scenario = with_power(FighterName::Otto, 3500);
        scenario.run(1, Buttons::POWER, NONE);
        scenario.run(50, NONE, NONE);
        if dodges {
            scenario.run(1, NONE, Buttons::BACK | Buttons::DODGE);
            scenario.run(40, NONE, Buttons::BACK);
        }
        scenario.run(90, NONE, NONE);
        scenario.fight.fighters[1].health_milli
    };
    assert!(health_after(false) < FULL_HEALTH_MILLI - 15_000);
    assert_eq!(health_after(true), FULL_HEALTH_MILLI);
}

#[test]
fn a_fuse_bomb_explodes_in_the_air_and_catches_whoever_is_near() {
    let mut scenario = with_power(FighterName::Otto, 3000);
    scenario.run(1, Buttons::TOOL, NONE);
    scenario.run(80, NONE, NONE);
    assert!(
        scenario
            .events
            .iter()
            .any(|event| matches!(event, FightEvent::ToolExploded { .. }))
    );
    assert!(
        scenario
            .events
            .iter()
            .any(|event| matches!(event, FightEvent::Hit { victim: 1, .. }))
    );
}

#[test]
fn a_roar_stops_an_attacker() {
    let mut scenario = with_power(FighterName::Bagha, 1500);
    scenario.run(1, Buttons::PROTECT, NONE);
    scenario.run(10, NONE, NONE);
    assert_eq!(scenario.fight.fighters[1].state, FighterState::Stunned);
}

#[test]
fn a_falling_star_misses_whoever_keeps_moving() {
    let health_after = |moves: Buttons| {
        let mut scenario = with_power(FighterName::Dhruv, 4000);
        scenario.run(1, Buttons::POWER, moves);
        scenario.run(90, NONE, moves);
        scenario.fight.fighters[1].health_milli
    };
    assert!(health_after(NONE) < FULL_HEALTH_MILLI - 15_000);
    assert_eq!(health_after(Buttons::LEFT), FULL_HEALTH_MILLI);
}

#[test]
fn a_moon_arc_cuts_on_its_way_out_and_back() {
    let mut scenario = with_power(FighterName::Luna, 2500);
    scenario.run(1, Buttons::POWER, NONE);
    scenario.run(110, NONE, NONE);
    let lost_milli = FULL_HEALTH_MILLI - scenario.fight.fighters[1].health_milli;
    assert!((14_000..17_000).contains(&lost_milli), "{lost_milli}");
}

#[test]
fn a_shackle_slows_a_snake_poisons_and_crows_draw_blood() {
    let victim_after = |fighter: FighterName| {
        let mut scenario = with_power(fighter, 3000);
        scenario.run(1, Buttons::POWER, NONE);
        scenario.run(75, NONE, NONE);
        scenario.fight.fighters.swap_remove(1)
    };
    assert!(victim_after(FighterName::Rook).slowed_centiticks > 0);
    assert!(victim_after(FighterName::Naga).poisoned_centiticks > 0);
    assert!(victim_after(FighterName::Raven).bleeding_centiticks > 0);
}

#[test]
fn a_war_drum_beats_three_times_and_only_nearby() {
    let lost_at = |gap_mm: i32| {
        let mut scenario = with_power(FighterName::Vikram, gap_mm);
        scenario.run(1, Buttons::POWER, NONE);
        scenario.run(75, NONE, NONE);
        FULL_HEALTH_MILLI - scenario.fight.fighters[1].health_milli
    };
    assert_eq!(lost_at(1500), 3 * 5400);
    assert_eq!(lost_at(4500), 0);
}
