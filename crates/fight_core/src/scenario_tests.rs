use crate::events::FightEvent;
use crate::fight::{FighterChoice, Match, MatchPhase, MatchSetup};
use crate::fighter::{CAST_TOTAL_CENTITICKS, FULL_ENERGY_MILLI, FULL_HEALTH_MILLI, FighterState};
use crate::ground::{Ground, Heading};
use crate::hits::HitSource;
use crate::input::{Buttons, PlayerInput};
use crate::powers::PowerKind;
use crate::roster::{FighterName, Weapon};
use crate::strikes::StrikeKind;

const NONE: Buttons = Buttons::NONE;

pub(crate) struct Scenario {
    pub fight: Match,
    pub events: Vec<FightEvent>,
}

impl Scenario {
    pub(crate) fn new(
        first: (FighterName, Weapon),
        second: (FighterName, Weapon),
        gap_mm: i32,
    ) -> Self {
        let choices = [first, second]
            .map(|(fighter, weapon)| FighterChoice::new(fighter, weapon))
            .to_vec();
        let mut scenario = Self {
            fight: Match::new(&MatchSetup { choices, seed: 5 }),
            events: Vec::new(),
        };
        scenario.run(80, NONE, NONE);
        assert_eq!(scenario.fight.phase(), MatchPhase::Fight);
        scenario.fight.fighters[0].spot = Ground::new(-gap_mm * 500, 0);
        scenario.fight.fighters[1].spot = Ground::new(gap_mm * 500, 0);
        scenario.fight.fighters[0].energy_milli = FULL_ENERGY_MILLI / 2;
        scenario.events.clear();
        scenario
    }

    pub(crate) fn run(&mut self, ticks: u32, first: Buttons, second: Buttons) {
        for _ in 0..ticks {
            self.fight
                .advance(&[first, second].map(PlayerInput::holding), &mut self.events);
        }
    }

    pub(crate) fn tap(&mut self, button: Buttons, then_ticks: u32) {
        self.run(1, button, NONE);
        self.run(then_ticks, NONE, NONE);
    }

    pub(crate) fn health_lost(&self, player: usize) -> i32 {
        FULL_HEALTH_MILLI - self.fight.fighters[player].health_milli
    }

    pub(crate) fn strikes_started(&self) -> Vec<StrikeKind> {
        self.events
            .iter()
            .filter_map(|event| {
                if let FightEvent::StrikeStarted { player: 0, strike } = event {
                    Some(*strike)
                } else {
                    None
                }
            })
            .collect()
    }
}

pub(crate) fn fists_duel(gap_mm: i32) -> Scenario {
    Scenario::new(
        (FighterName::Leo, Weapon::Fists),
        (FighterName::Leo, Weapon::Fists),
        gap_mm,
    )
}

#[test]
fn a_jab_to_the_head_hits_harder_and_gives_energy() {
    let mut scenario = fists_duel(800);
    scenario.fight.fighters[0].energy_milli = 0;
    scenario.fight.fighters[1].energy_milli = 0;
    scenario.tap(Buttons::ATTACK, 30);
    assert_eq!(scenario.health_lost(1), 6760);
    let energy_over_time_milli = 31 * 1300 / 60;
    let energy = |player: usize| scenario.fight.fighters[player].energy_milli;
    assert!((energy(0) - 10_140 - energy_over_time_milli).abs() < 60);
    assert!((energy(1) - 6084 - energy_over_time_milli).abs() < 60);
}

#[test]
fn blocking_softens_a_jab_but_not_a_heavy() {
    let mut scenario = fists_duel(800);
    scenario.run(6, NONE, Buttons::BLOCK);
    scenario.run(1, Buttons::ATTACK, Buttons::BLOCK);
    scenario.run(40, NONE, Buttons::BLOCK);
    assert_eq!(scenario.health_lost(1), 804);
    let mut scenario = fists_duel(800);
    scenario.run(1, Buttons::ATTACK | Buttons::FORWARD, Buttons::BLOCK);
    scenario.run(60, NONE, Buttons::BLOCK);
    assert_eq!(scenario.health_lost(1), 15_000);
    assert!(
        scenario
            .events
            .contains(&FightEvent::KnockedDown { player: 1 })
    );
}

#[test]
fn tapping_attack_chains_the_three_strike_combo() {
    for weapon in Weapon::ALL {
        let mut scenario = Scenario::new(
            (FighterName::Leo, weapon),
            (FighterName::Leo, Weapon::Fists),
            1000,
        );
        for _ in 0..14 {
            scenario.tap(Buttons::ATTACK, 7);
        }
        let expected: Vec<_> = (0..3).map(|step| StrikeKind::Attack { step }).collect();
        assert_eq!(scenario.strikes_started()[..3], expected, "{weapon:?}");
    }
}

#[test]
fn a_press_is_remembered_for_a_fifth_of_a_second() {
    for (ticks_early, is_remembered) in [(8, true), (14, false)] {
        let mut scenario = fists_duel(3000);
        scenario.fight.fighters[0].state = FighterState::Cast;
        scenario.fight.fighters[0].state_centiticks = CAST_TOTAL_CENTITICKS - ticks_early * 100;
        scenario.tap(Buttons::ATTACK, 25);
        assert_eq!(
            !scenario.strikes_started().is_empty(),
            is_remembered,
            "{ticks_early}"
        );
    }
}

#[test]
fn a_fighter_cannot_be_hit_while_charging_a_super() {
    let mut scenario = fists_duel(800);
    scenario.fight.fighters[1].energy_milli = FULL_ENERGY_MILLI;
    scenario.run(8, Buttons::ATTACK, NONE);
    scenario.run(1, NONE, Buttons::POWER);
    scenario.run(56, NONE, NONE);
    assert_eq!(scenario.health_lost(1), 0);
}

#[test]
fn every_power_lands_on_a_standing_opponent_with_comparable_damage() {
    for fighter in FighterName::ALL {
        for (energy_milli, power, lowest, highest) in [
            (FULL_ENERGY_MILLI - 5000, fighter.power(), 9000, 22_000),
            (FULL_ENERGY_MILLI, fighter.super_power(), 33_000, 42_000),
        ] {
            let mut scenario = Scenario::new(
                (fighter, Weapon::Fists),
                (FighterName::Leo, Weapon::Fists),
                2000,
            );
            scenario.fight.fighters[0].energy_milli = energy_milli;
            scenario.tap(Buttons::POWER, 420);
            let lost = scenario.health_lost(1);
            println!("{power:?}: {lost}");
            assert!((lowest..=highest).contains(&lost), "{power:?} took {lost}");
            assert!(
                scenario
                    .events
                    .contains(&FightEvent::PowerReleased { player: 0, power })
            );
            assert_eq!(scenario.fight.fighters[0].state, FighterState::Stand);
            assert_eq!(scenario.fight.fighters[1].state, FighterState::Stand);
            assert!(scenario.fight.powers().is_empty(), "{power:?} never ended");
        }
    }
}

#[test]
fn ground_and_flying_powers_can_be_jumped() {
    for (fighter, jump_after_ticks) in [(FighterName::Jonah, 18), (FighterName::Axel, 18)] {
        let mut scenario = Scenario::new(
            (fighter, Weapon::Fists),
            (FighterName::Leo, Weapon::Fists),
            2400,
        );
        scenario.tap(Buttons::POWER, jump_after_ticks);
        scenario.run(1, NONE, Buttons::JUMP);
        scenario.run(80, NONE, NONE);
        assert_eq!(scenario.health_lost(1), 0, "{fighter:?}");
    }
}

#[test]
fn ice_freezes_and_thaws() {
    let mut scenario = Scenario::new(
        (FighterName::Axel, Weapon::Fists),
        (FighterName::Leo, Weapon::Fists),
        2000,
    );
    scenario.tap(Buttons::POWER, 50);
    assert!(scenario.fight.fighters[1].frozen_centiticks > 0);
    scenario.run(90, NONE, NONE);
    assert!(scenario.events.contains(&FightEvent::Thawed { player: 1 }));
}

#[test]
fn shadow_step_lands_behind_the_opponent_or_in_front_at_the_wall() {
    let mut scenario = Scenario::new(
        (FighterName::Kenji, Weapon::Sword),
        (FighterName::Leo, Weapon::Fists),
        3000,
    );
    scenario.tap(Buttons::POWER, 40);
    assert!(
        scenario.fight.fighters[0].spot.x_um > scenario.fight.fighters[1].spot.x_um - 4_500_000
    );
    assert_eq!(scenario.health_lost(1), 15_000);
    assert_eq!(scenario.fight.fighters[0].facing, -Heading::EAST);
    let mut scenario = Scenario::new(
        (FighterName::Kenji, Weapon::Sword),
        (FighterName::Leo, Weapon::Fists),
        17_600,
    );
    scenario.tap(Buttons::POWER, 24);
    assert_eq!(scenario.fight.fighters[0].spot.x_um, 7_900_000);
    assert_eq!(scenario.fight.fighters[0].facing, Heading::EAST);
}

#[test]
fn iron_charge_shrugs_off_a_jab() {
    let mut scenario = Scenario::new(
        (FighterName::Brutus, Weapon::Fists),
        (FighterName::Leo, Weapon::Fists),
        900,
    );
    scenario.run(1, Buttons::POWER, Buttons::ATTACK);
    scenario.run(60, NONE, NONE);
    assert_eq!(scenario.health_lost(0), 4056);
    assert!(
        scenario
            .events
            .contains(&FightEvent::KnockedDown { player: 1 })
    );
}

#[test]
fn walking_out_of_the_poison_cloud_saves_health() {
    let mut staying = Scenario::new(
        (FighterName::Tara, Weapon::Fists),
        (FighterName::Leo, Weapon::Fists),
        2400,
    );
    staying.tap(Buttons::POWER, 260);
    let mut leaving = Scenario::new(
        (FighterName::Tara, Weapon::Fists),
        (FighterName::Leo, Weapon::Fists),
        2400,
    );
    leaving.tap(Buttons::POWER, 60);
    leaving.run(200, NONE, Buttons::BACK);
    assert!(
        leaving.health_lost(1) + 3000 < staying.health_lost(1),
        "{} against {}",
        leaving.health_lost(1),
        staying.health_lost(1)
    );
}

#[test]
fn blocking_with_sai_stuns_the_attacker() {
    for (weapon, is_stunned) in [(Weapon::Sai, true), (Weapon::Sword, false)] {
        let mut scenario = Scenario::new(
            (FighterName::Leo, Weapon::Sword),
            (FighterName::Leo, weapon),
            1200,
        );
        scenario.run(1, Buttons::ATTACK, Buttons::BLOCK);
        let mut was_stunned = false;
        for _ in 0..40 {
            scenario.run(1, NONE, Buttons::BLOCK);
            was_stunned |= scenario.fight.fighters[0].state == FighterState::Stunned;
        }
        assert_eq!(was_stunned, is_stunned, "{weapon:?}");
    }
}

#[test]
fn strikes_that_connect_together_hurt_both_fighters() {
    let mut scenario = fists_duel(800);
    scenario.run(1, Buttons::ATTACK, Buttons::ATTACK);
    scenario.run(30, NONE, NONE);
    assert_eq!(
        [scenario.health_lost(0), scenario.health_lost(1)],
        [6760, 6760]
    );
}

#[test]
fn time_out_gives_the_round_to_the_healthier_fighter() {
    let mut scenario = fists_duel(3000);
    scenario.fight.fighters[1].health_milli = 90_000;
    scenario.run(3700, NONE, NONE);
    assert_eq!(scenario.fight.wins(0), 1);
    assert!(scenario.events.iter().any(|event| matches!(event, FightEvent::RoundEnded(outcome) if outcome.winner == Some(0) && !outcome.is_knockout)));
}

#[test]
fn overlapping_fighters_are_eased_apart() {
    for spot in [
        Ground::CENTRE,
        Ground::new(9_000_000, 0),
        Ground::new(-6_000_000, 6_000_000),
        Ground::new(0, -8_900_000),
    ] {
        let mut scenario = fists_duel(3000);
        scenario.fight.fighters[0].spot = spot;
        scenario.fight.fighters[1].spot = spot;
        scenario.run(1, NONE, NONE);
        for fighter in scenario.fight.fighters() {
            assert!(fighter.spot.distance_um(spot) <= 130_000);
        }
        scenario.run(30, NONE, NONE);
        let fighters = scenario.fight.fighters();
        assert!(fighters[0].spot.distance_um(fighters[1].spot) >= 619_000);
    }
}

#[test]
fn hits_report_their_source() {
    let mut scenario = Scenario::new(
        (FighterName::Leo, Weapon::Spear),
        (FighterName::Leo, Weapon::Staff),
        1600,
    );
    scenario.tap(Buttons::ATTACK, 40);
    assert!(scenario.events.iter().any(|event| matches!(
        event,
        FightEvent::Hit {
            source: HitSource::Weapon(Weapon::Spear),
            is_blade: true,
            is_blocked: false,
            ..
        }
    )));
    let mut scenario = fists_duel(2000);
    scenario.tap(Buttons::POWER, 60);
    assert!(scenario.events.iter().any(|event| matches!(
        event,
        FightEvent::Hit {
            source: HitSource::Power(PowerKind::Fireball),
            ..
        }
    )));
}

fn duel(attacking: Weapon, defending: Weapon, gap_um: i32) -> Scenario {
    Scenario::new(
        (FighterName::Leo, attacking),
        (FighterName::Leo, defending),
        gap_um / 1000,
    )
}

fn chained_gap_um(weapon: Weapon) -> i32 {
    StrikeKind::Attack { step: 0 }.spec(weapon).ideal_gap_um
}

fn stand_ahead(scenario: &mut Scenario, gap_um: i32) {
    let [first, second] = &mut scenario.fight.fighters[..] else {
        unreachable!()
    };
    first.facing = Heading::EAST;
    second.facing = -Heading::EAST;
    second.spot = first.spot + Ground::new(gap_um, 0);
}

fn contacts(events: &[FightEvent]) -> Vec<(bool, bool)> {
    events
        .iter()
        .filter_map(|event| {
            if let FightEvent::Hit {
                attacker: 0,
                is_blocked,
                is_parried,
                ..
            } = event
            {
                Some((*is_blocked, *is_parried))
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn holding_block_after_the_first_light_hit_guards_the_second_for_every_weapon() {
    for weapon in Weapon::ALL {
        let mut scenario = duel(weapon, Weapon::Fists, chained_gap_um(weapon));
        while contacts(&scenario.events).is_empty() {
            scenario.run(1, Buttons::ATTACK, NONE);
        }
        for tick in 0..60 {
            scenario.run(
                1,
                if tick % 4 == 0 { NONE } else { Buttons::ATTACK },
                Buttons::BLOCK,
            );
        }
        let contacts = contacts(&scenario.events);
        assert_eq!(contacts[0], (false, false), "{weapon:?}");
        assert_eq!(contacts[1], (true, false), "{weapon:?}: {contacts:?}");
        let lost = scenario.health_lost(1);
        assert!(
            lost < StrikeKind::Attack { step: 0 }.spec(weapon).damage_milli * 2,
            "{weapon:?} lost {lost}"
        );
    }
}

#[test]
fn a_counter_pressed_during_stun_comes_out_on_the_first_free_tick() {
    for (button, energy_milli, expected) in [
        (Buttons::ATTACK, 0, FighterState::Strike),
        (Buttons::KICK, 0, FighterState::Strike),
        (Buttons::THROW, 0, FighterState::Throwing),
        (Buttons::POWER, FULL_ENERGY_MILLI / 2, FighterState::Cast),
        (Buttons::POWER, FULL_ENERGY_MILLI, FighterState::Super),
    ] {
        let mut scenario = duel(Weapon::Hammer, Weapon::Fists, 1_200_000);
        scenario.fight.fighters[1].energy_milli = energy_milli;
        scenario.run(1, Buttons::ATTACK, NONE);
        while scenario.fight.fighters[1].state != FighterState::Stunned {
            scenario.run(1, NONE, NONE);
        }
        scenario.run(1, NONE, button);
        while scenario.fight.fighters[1].state == FighterState::Stunned {
            scenario.run(1, NONE, NONE);
        }
        assert_eq!(scenario.fight.fighters[1].state, FighterState::Stand);
        scenario.run(1, NONE, NONE);
        assert_eq!(scenario.fight.fighters[1].state, expected);
    }
}

#[test]
fn a_well_timed_block_parries_and_opens_the_attacker() {
    for weapon in Weapon::ALL {
        let mut scenario = duel(weapon, Weapon::Fists, chained_gap_um(weapon));
        scenario.run(1, Buttons::ATTACK, NONE);
        while scenario.fight.fighters[0].ticks_to_contact().unwrap() > 3 {
            scenario.run(1, NONE, NONE);
        }
        while contacts(&scenario.events).is_empty() {
            scenario.run(1, NONE, Buttons::BLOCK);
        }
        assert_eq!(contacts(&scenario.events), [(true, true)], "{weapon:?}");
        assert_eq!(scenario.health_lost(1), 0);
        stand_ahead(&mut scenario, 850_000);
        scenario.run(1, NONE, Buttons::ATTACK);
        let mut ticks = 0;
        while scenario.health_lost(0) == 0 && ticks < 40 {
            assert!(
                scenario.fight.fighters[0].is_unable_to_act(),
                "{weapon:?} recovered before the counter"
            );
            scenario.run(1, Buttons::BLOCK, NONE);
            ticks += 1;
        }
        assert_eq!(scenario.health_lost(0), 8788, "{weapon:?}");
    }
}

#[test]
fn tapping_block_over_and_over_does_not_parry_everything() {
    let mut scenario = fists_duel(800);
    let mut parries = 0;
    for tick in 0..600 {
        scenario.run(
            1,
            if tick % 30 == 0 {
                Buttons::ATTACK
            } else {
                NONE
            },
            if tick % 6 < 3 { Buttons::BLOCK } else { NONE },
        );
        parries = contacts(&scenario.events)
            .iter()
            .filter(|(_, is_parried)| *is_parried)
            .count();
    }
    assert_eq!(parries, 0);
}

#[test]
fn recovery_can_be_cancelled_into_block_or_a_step_back_but_the_wind_up_cannot() {
    for button in [Buttons::BLOCK, Buttons::BACK] {
        for weapon in Weapon::ALL {
            let mut scenario = duel(weapon, Weapon::Fists, 3_500_000);
            scenario.run(1, Buttons::ATTACK, NONE);
            let mut ticks_after_contact = 0;
            while scenario.fight.fighters[0].state == FighterState::Strike {
                let is_before_contact = scenario.fight.fighters[0].ticks_to_contact().unwrap() > 0;
                scenario.run(1, button, NONE);
                ticks_after_contact += i32::from(!is_before_contact);
                assert!(
                    !is_before_contact || scenario.fight.fighters[0].state == FighterState::Strike
                );
            }
            assert!(
                (4..=9).contains(&ticks_after_contact),
                "{weapon:?}: {ticks_after_contact}"
            );
        }
    }
}

#[test]
fn each_hit_of_a_string_stuns_less_and_ends_in_protection() {
    let mut scenario = fists_duel(800);
    let mut stuns = Vec::new();
    while scenario.fight.fighters[1].protected_centiticks == 0 {
        stand_ahead(&mut scenario, 800_000);
        let hits_before = contacts(&scenario.events).len();
        scenario.run(
            1,
            if scenario.fight.tick().is_multiple_of(2) {
                Buttons::ATTACK
            } else {
                NONE
            },
            NONE,
        );
        if contacts(&scenario.events).len() > hits_before {
            stuns.push(scenario.fight.fighters[1].stun_centiticks);
        }
        assert!(stuns.len() < 8);
    }
    assert!(stuns.len() >= 4, "{stuns:?}");
    assert!(stuns[1] < stuns[0] * 34 / 30, "{stuns:?}");
    assert!(stuns[3] < stuns[0] / 2 + 100, "{stuns:?}");
}

#[test]
fn the_latest_direction_wins_and_releasing_it_returns_to_the_other() {
    let both = Buttons::LEFT | Buttons::RIGHT;
    let mut scenario = fists_duel(4000);
    let direction = |scenario: &Scenario| scenario.fight.fighters[0].velocity.z_um.signum();
    scenario.run(10, Buttons::RIGHT, NONE);
    assert_eq!(direction(&scenario), 1);
    scenario.run(10, both, NONE);
    assert_eq!(direction(&scenario), -1);
    scenario.run(10, Buttons::RIGHT, NONE);
    assert_eq!(direction(&scenario), 1);
    scenario.run(10, both, NONE);
    scenario.run(10, Buttons::LEFT, NONE);
    assert_eq!(direction(&scenario), -1);
    scenario.run(10, both, NONE);
    assert_eq!(direction(&scenario), 1);
}

#[test]
fn walking_starts_and_stops_within_a_few_ticks() {
    let mut scenario = fists_duel(4000);
    scenario.run(6, Buttons::FORWARD, NONE);
    let full_um_per_s = scenario.fight.fighters[0].velocity.length_um();
    assert!(full_um_per_s > 2_300_000 * 9 / 10);
    scenario.run(6, NONE, NONE);
    assert!(scenario.fight.fighters[0].velocity.length_um() < full_um_per_s / 10);
}

#[test]
fn a_press_and_release_inside_one_tick_still_counts() {
    let tap = |buttons: Buttons| {
        let mut scenario = fists_duel(2000);
        scenario.fight.advance(
            &[PlayerInput::tapping(buttons), PlayerInput::NONE],
            &mut scenario.events,
        );
        scenario.run(1, NONE, NONE);
        scenario
    };
    assert_eq!(
        tap(Buttons::ATTACK).fight.fighters[0].state,
        FighterState::Strike
    );
    assert_eq!(
        tap(Buttons::POWER).fight.fighters[0].state,
        FighterState::Cast
    );
    assert!(tap(Buttons::JUMP).fight.fighters[0].height_um > 0);
}

#[test]
fn keys_pressed_together_all_count() {
    let mut scenario = fists_duel(2600);
    scenario.run(1, Buttons::FORWARD | Buttons::JUMP | Buttons::KICK, NONE);
    scenario.run(3, Buttons::FORWARD | Buttons::JUMP, NONE);
    let fighter = &scenario.fight.fighters[0];
    assert!(fighter.height_um > 0 && fighter.velocity.x_um > 2_000_000);
    assert_eq!(scenario.strikes_started(), [StrikeKind::FrontKick]);

    let mut scenario = fists_duel(2600);
    scenario.run(5, Buttons::BLOCK, NONE);
    scenario.run(1, Buttons::ATTACK, NONE);
    assert_eq!(scenario.strikes_started(), [StrikeKind::Attack { step: 0 }]);

    let mut scenario = fists_duel(2600);
    scenario.run(1, Buttons::FORWARD | Buttons::ATTACK, NONE);
    assert_eq!(scenario.strikes_started(), [StrikeKind::HeavyAttack]);

    let mut scenario = fists_duel(2600);
    scenario.run(1, Buttons::ATTACK | Buttons::KICK | Buttons::POWER, NONE);
    assert_eq!(scenario.fight.fighters[0].state, FighterState::Cast);
}

#[test]
fn the_second_of_two_attack_buttons_stays_buffered() {
    let mut scenario = fists_duel(2600);
    scenario.fight.fighters[0].state = FighterState::Stunned;
    scenario.fight.fighters[0].stun_centiticks = 2000;
    scenario.run(1, Buttons::KICK | Buttons::ATTACK, NONE);
    while scenario.strikes_started().is_empty() {
        scenario.run(1, NONE, NONE);
    }
    assert_eq!(scenario.strikes_started(), [StrikeKind::Kick { step: 0 }]);
    assert!(scenario.fight.fighters[0].remembers(Buttons::ATTACK));
}

fn with_lying_victim(caster: FighterName, gap_mm: i32) -> Scenario {
    let mut scenario = Scenario::new((caster, Weapon::Sword), (FighterName::Leo, Weapon::Sword), gap_mm);
    let facing = scenario.fight.fighters[0].facing;
    scenario.fight.fighters[1].fall_down(facing, 0, 0, &mut Vec::new());
    while !scenario.fight.fighters[1].is_lying() {
        scenario.run(1, NONE, NONE);
    }
    scenario.fight.fighters[0].energy_milli = FULL_ENERGY_MILLI;
    scenario
}

#[test]
fn a_super_power_hurts_an_opponent_who_lies_on_the_ground() {
    let misses: Vec<FighterName> = FighterName::ALL
        .into_iter()
        .filter(|caster| {
            let mut scenario = with_lying_victim(*caster, 1400);
            for _ in 0..150 {
                scenario.run(1, Buttons::POWER, NONE);
                if scenario.health_lost(1) > 0 {
                    return !scenario.fight.fighters[1].is_lying();
                }
            }
            true
        })
        .collect();
    assert!(misses.is_empty(), "no harm on the ground from {misses:?}");
}

#[test]
fn a_power_pressed_while_lying_starts_after_getting_up() {
    let mut scenario = with_lying_victim(FighterName::Leo, 1400);
    scenario.fight.fighters[1].energy_milli = FULL_ENERGY_MILLI;
    scenario.run(1, NONE, Buttons::POWER);
    scenario.run(200, NONE, NONE);
    let has_started = scenario.events.iter().any(|event| matches!(event, FightEvent::PowerStarted { player: 1, power } if power.is_super()));
    assert!(has_started);
}

#[test]
fn fists_and_weapons_still_miss_a_fighter_on_the_ground() {
    let mut scenario = with_lying_victim(FighterName::Leo, 1000);
    scenario.tap(Buttons::ATTACK, 20);
    assert_eq!(scenario.health_lost(1), 0);
}
