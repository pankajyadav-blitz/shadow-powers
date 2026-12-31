use crate::events::FightEvent;
use crate::fighter::{ARENA_RADIUS_UM, FighterState};
use crate::ground::Ground;
use crate::hits::HitSource;
use crate::input::Buttons;
use crate::roster::{FighterName, Weapon};
use crate::scenario_tests::{Scenario, fists_duel};
use crate::strikes::StrikeKind;

const NONE: Buttons = Buttons::NONE;
const THROW: Buttons = Buttons::THROW;

fn has_grabbed(scenario: &Scenario) -> bool {
    scenario
        .events
        .iter()
        .any(|event| matches!(event, FightEvent::Grabbed { .. }))
}

fn grabbed_after_a_tap() -> Scenario {
    let mut scenario = fists_duel(850);
    scenario.run(1, THROW, NONE);
    while scenario.fight.fighters[1].state != FighterState::Held {
        scenario.run(1, NONE, NONE);
    }
    scenario
}

#[test]
fn a_throw_beats_a_block_and_slams_for_twenty() {
    for defence in [NONE, Buttons::BLOCK, Buttons::DUCK] {
        let mut scenario = fists_duel(850);
        scenario.run(5, NONE, defence);
        scenario.run(1, THROW, defence);
        let mut highest_um = 0;
        for _ in 0..60 {
            scenario.run(1, NONE, defence);
            highest_um = highest_um.max(scenario.fight.fighters[1].height_um);
        }
        assert_eq!(scenario.health_lost(1), 20_000, "{defence:?}");
        assert_eq!(scenario.fight.fighters[1].state, FighterState::Fallen);
        assert!(highest_um > 700_000, "lifted only {highest_um}");
        assert!(scenario.events.iter().any(|event| matches!(
            event,
            FightEvent::Hit {
                attacker: 0,
                source: HitSource::Throw,
                is_blocked: false,
                ..
            }
        )));
    }
}

#[test]
fn the_slam_lands_620_ms_after_the_grab_and_the_thrower_needs_420_ms_to_recover() {
    let mut scenario = grabbed_after_a_tap();
    let ticks_until = |scenario: &mut Scenario, player: usize, state: FighterState| {
        (0..90)
            .find(|_| {
                scenario.run(1, NONE, NONE);
                scenario.fight.fighters[player].state == state
            })
            .unwrap()
    };
    let slam_ticks = ticks_until(&mut scenario, 1, FighterState::Fallen);
    assert!((36..=38).contains(&slam_ticks), "{slam_ticks}");
    let fighters = &scenario.fight.fighters;
    let gap_um = fighters[0].spot.distance_um(fighters[1].spot);
    assert!((600_000..750_000).contains(&gap_um), "{gap_um}");
    scenario.events.clear();
    let recovery_ticks = ticks_until(&mut scenario, 0, FighterState::Stand);
    assert!((24..=36).contains(&recovery_ticks), "{recovery_ticks}");
}

#[test]
fn a_throw_at_the_wall_moves_the_thrower_back_instead_of_shortening_the_slam() {
    let mut scenario = grabbed_after_a_tap();
    scenario.fight.fighters[0].spot = Ground::new(8_700_000, 0);
    scenario.run(45, NONE, NONE);
    let [thrower, thrown] = &scenario.fight.fighters[..] else {
        unreachable!()
    };
    assert!(thrown.spot.length_um() <= ARENA_RADIUS_UM);
    assert!(thrown.spot.distance_um(thrower.spot) > 600_000);
}

#[test]
fn a_throw_misses_a_jump_and_a_distant_opponent_and_can_be_punished() {
    let mut jumped = fists_duel(850);
    jumped.run(1, THROW, Buttons::JUMP);
    jumped.run(40, NONE, NONE);
    assert!(!has_grabbed(&jumped));

    let mut punished = fists_duel(1100);
    punished.run(1, THROW, NONE);
    punished.run(12, NONE, NONE);
    assert!(!has_grabbed(&punished));
    punished.run(1, NONE, Buttons::ATTACK);
    punished.run(14, NONE, NONE);
    assert!(punished.health_lost(0) > 0);
}

#[test]
fn a_throw_cannot_catch_someone_in_stun_getting_up_or_protected() {
    for state in [
        FighterState::Stunned,
        FighterState::Fallen,
        FighterState::GettingUp,
        FighterState::Stand,
    ] {
        let mut scenario = fists_duel(850);
        let opponent = &mut scenario.fight.fighters[1];
        opponent.enter(state);
        opponent.stun_centiticks = 3000;
        opponent.protected_centiticks = 3000;
        scenario.run(1, THROW, NONE);
        scenario.run(12, NONE, NONE);
        assert!(!has_grabbed(&scenario), "{state:?}");
    }
}

#[test]
fn pressing_throw_soon_after_the_grab_escapes_without_damage() {
    for (ticks_after_the_grab, has_escaped) in [(1, true), (9, true), (16, false)] {
        let mut scenario = grabbed_after_a_tap();
        scenario.run(ticks_after_the_grab, NONE, NONE);
        scenario.run(1, NONE, THROW);
        scenario.run(30, NONE, NONE);
        assert_eq!(
            scenario
                .events
                .contains(&FightEvent::ThrowEscaped { player: 1 }),
            has_escaped,
            "{ticks_after_the_grab}"
        );
        assert_eq!(
            scenario.health_lost(1),
            if has_escaped { 0 } else { 20_000 }
        );
        assert_eq!(scenario.health_lost(0), 0);
        if has_escaped {
            let [first, second] = &scenario.fight.fighters[..] else {
                unreachable!()
            };
            assert!(second.spot.distance_um(first.spot) > 1_200_000);
            assert_eq!(
                [first.state, second.state],
                [FighterState::Stand; 2],
                "the escape press must not start a new throw"
            );
        }
    }
}

#[test]
fn two_throws_at_once_break_each_other_and_the_earlier_one_wins_otherwise() {
    let mut together = fists_duel(850);
    together.run(1, THROW, THROW);
    together.run(12, NONE, NONE);
    let [first, second] = &together.fight.fighters[..] else {
        unreachable!()
    };
    assert_eq!(first.spot, -second.spot);
    assert_eq!([first.state, second.state], [FighterState::Stunned; 2]);
    assert_eq!(together.health_lost(0) + together.health_lost(1), 0);

    let mut second_is_first = fists_duel(850);
    second_is_first.run(1, NONE, THROW);
    second_is_first.run(1, THROW, NONE);
    second_is_first.run(60, NONE, NONE);
    assert_eq!(second_is_first.health_lost(0), 20_000);
    assert_eq!(second_is_first.health_lost(1), 0);
}

#[test]
fn a_thrower_who_is_hit_drops_the_opponent() {
    let mut scenario = grabbed_after_a_tap();
    scenario.fight.fighters[0].stun_completely(1200);
    scenario.run(1, NONE, NONE);
    assert_eq!(scenario.fight.fighters[1].state, FighterState::Stand);
    assert_eq!(scenario.health_lost(1), 0);
}

#[test]
fn high_strikes_pass_over_a_duck_and_the_others_do_not() {
    for weapon in Weapon::ALL {
        for (button, step) in [
            (Buttons::ATTACK, StrikeKind::Attack { step: 0 }),
            (Buttons::KICK, StrikeKind::Kick { step: 0 }),
            (Buttons::FORWARD | Buttons::ATTACK, StrikeKind::HeavyAttack),
            (Buttons::FORWARD | Buttons::KICK, StrikeKind::FrontKick),
        ] {
            let mut scenario = Scenario::new(
                (FighterName::Leo, weapon),
                (FighterName::Leo, Weapon::Fists),
                1000,
            );
            scenario.run(3, NONE, Buttons::DUCK);
            assert!(scenario.fight.fighters[1].is_ducking);
            scenario.run(1, button, Buttons::DUCK);
            assert_eq!(scenario.strikes_started(), [step]);
            scenario.run(60, NONE, Buttons::DUCK);
            assert_eq!(
                scenario.health_lost(1) == 0,
                step.spec(weapon).is_high,
                "{weapon:?} {step:?}"
            );
        }
    }
    assert!(StrikeKind::Attack { step: 0 }.spec(Weapon::Fists).is_high);
    assert!(StrikeKind::Attack { step: 0 }.spec(Weapon::Sword).is_high);
    assert!(!StrikeKind::HeavyAttack.spec(Weapon::Hammer).is_high);
}

#[test]
fn ducking_stops_walking_gives_way_to_block_and_allows_attacks() {
    let mut scenario = fists_duel(2600);
    scenario.run(10, Buttons::FORWARD, NONE);
    scenario.run(15, Buttons::FORWARD | Buttons::DUCK, NONE);
    let spot = scenario.fight.fighters[0].spot;
    scenario.run(10, Buttons::FORWARD | Buttons::DUCK, NONE);
    assert!(scenario.fight.fighters[0].spot.distance_um(spot) < 5000);

    scenario.run(1, Buttons::DUCK | Buttons::BLOCK, NONE);
    let fighter = &scenario.fight.fighters[0];
    assert!(fighter.is_blocking && !fighter.is_ducking);

    scenario.run(2, Buttons::DUCK, NONE);
    scenario.run(1, Buttons::DUCK | Buttons::KICK, NONE);
    assert_eq!(scenario.strikes_started(), [StrikeKind::Kick { step: 0 }]);
    assert!(!scenario.fight.fighters[0].is_ducking);
}

#[test]
fn void_pull_drags_the_opponent_close() {
    let mut scenario = Scenario::new(
        (FighterName::Kaal, Weapon::Fists),
        (FighterName::Leo, Weapon::Fists),
        4000,
    );
    scenario.tap(Buttons::POWER, 80);
    let fighters = &scenario.fight.fighters;
    assert!(fighters[1].spot.distance_um(fighters[0].spot) < 1_100_000);
}

#[test]
fn throwing_over_and_over_always_leaves_a_chance_to_act() {
    let mut scenario = fists_duel(850);
    let (mut free_ticks, mut grabs) = (0, 0);
    let mut fewest_free_ticks = u32::MAX;
    for tick in 0..900 {
        let fighters = &scenario.fight.fighters;
        let gap_um = fighters[1].spot.distance_um(fighters[0].spot);
        let press = if tick % 2 == 0 && gap_um < 900_000 {
            THROW
        } else {
            NONE
        };
        scenario.events.clear();
        scenario.fight.fighters[1].health_milli = 100_000;
        scenario.run(1, Buttons::FORWARD | press, NONE);
        if has_grabbed(&scenario) {
            if grabs > 0 {
                fewest_free_ticks = fewest_free_ticks.min(free_ticks);
            }
            grabs += 1;
            free_ticks = 0;
        }
        if !scenario.fight.fighters[1].is_unable_to_act() {
            free_ticks += 1;
        }
    }
    assert!(grabs >= 3, "{grabs}");
    println!("{grabs} throws in a row, at least {fewest_free_ticks} free ticks between them");
    assert!(fewest_free_ticks >= 20, "{fewest_free_ticks}");
}
