use crate::events::FightEvent;
use crate::fight::{FighterChoice, Match, MatchPhase, MatchSetup};
use crate::fighter::{ARENA_RADIUS_UM, FULL_ENERGY_MILLI, FighterState};
use crate::ground::{Ground, Heading};
use crate::hits::HitSource;
use crate::input::{Buttons, PlayerInput};
use crate::protection::ProtectionKind;
use crate::roster::{FighterName, Weapon};
use crate::scenario_tests::{Scenario, fists_duel};
use crate::tools::ToolKind;
use crate::zones::HitZone;

const NONE: Buttons = Buttons::NONE;

fn facing_off(first: FighterName, second: FighterName, gap_mm: i32) -> Scenario {
    let mut scenario = Scenario::new((first, Weapon::Fists), (second, Weapon::Fists), gap_mm);
    for fighter in &mut scenario.fight.fighters {
        fighter.energy_milli = FULL_ENERGY_MILLI / 2;
    }
    scenario
}

fn team_fight(fighters: [FighterName; 4]) -> Match {
    let mut fight = Match::new(&MatchSetup {
        choices: fighters
            .map(|fighter| FighterChoice::new(fighter, Weapon::Fists))
            .to_vec(),
        seed: 3,
    });
    while fight.phase() != MatchPhase::Fight {
        fight.advance(&[PlayerInput::NONE; 4], &mut Vec::new());
    }
    fight
}

fn run_team(
    fight: &mut Match,
    ticks: u32,
    pressing: usize,
    buttons: Buttons,
    events: &mut Vec<FightEvent>,
) {
    let mut inputs = [PlayerInput::NONE; 4];
    inputs[pressing] = PlayerInput::holding(buttons);
    for _ in 0..ticks {
        fight.advance(&inputs, events);
    }
}

fn hits_on(events: &[FightEvent], player: usize) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, FightEvent::Hit { victim, .. } if *victim == player))
        .count()
}

#[test]
fn circling_goes_all_the_way_around_while_looking_at_the_opponent() {
    for button in [Buttons::LEFT, Buttons::RIGHT] {
        let mut scenario = fists_duel(2000);
        let centre = scenario.fight.fighters[1].spot;
        let mut quarters_visited = [false; 4];
        for _ in 0..900 {
            scenario.run(1, button, NONE);
            let fighter = &scenario.fight.fighters[0];
            let way = fighter.spot.heading_to(centre).unwrap();
            assert!(fighter.facing.agreement_percent(way) > 95);
            let gap_um = fighter.spot.distance_um(centre);
            assert!((1_800_000..2_250_000).contains(&gap_um), "{gap_um}");
            let from_centre = fighter.spot - centre;
            let quarter = usize::from(from_centre.x_um > 0) * 2 + usize::from(from_centre.z_um > 0);
            quarters_visited[quarter] = true;
        }
        assert_eq!(quarters_visited, [true; 4]);
    }
    let mut scenario = fists_duel(2000);
    scenario.run(10, Buttons::LEFT, NONE);
    let left_of_start = Heading::EAST.left().along(scenario.fight.fighters[0].spot);
    assert!(left_of_start > 100_000);
}

#[test]
fn two_direction_keys_walk_diagonally_and_not_faster() {
    let speed = |buttons: Buttons| {
        let mut scenario = fists_duel(2000);
        scenario.run(12, buttons, NONE);
        scenario.fight.fighters[0].velocity
    };
    let diagonal = speed(Buttons::BACK | Buttons::LEFT);
    assert!(
        diagonal.x_um < -1_000_000 && diagonal.z_um < -1_000_000,
        "{diagonal:?}"
    );
    assert!(diagonal.length_um() < 2_200_000);
    let guarded = speed(Buttons::BLOCK | Buttons::LEFT).length_um();
    assert!((700_000..1_100_000).contains(&guarded), "{guarded}");
}

#[test]
fn nobody_leaves_the_circle() {
    let mut scenario = fists_duel(3000);
    for buttons in [Buttons::BACK, Buttons::BACK | Buttons::LEFT, Buttons::LEFT] {
        scenario.run(400, buttons, buttons);
        for fighter in scenario.fight.fighters() {
            assert!(fighter.spot.length_um() <= ARENA_RADIUS_UM);
        }
    }
}

#[test]
fn a_dodge_goes_where_the_keys_point_and_lets_a_strike_pass() {
    for (button, wanted) in [
        (Buttons::FORWARD, Heading::EAST),
        (Buttons::BACK, -Heading::EAST),
        (Buttons::LEFT, Heading::EAST.left()),
        (Buttons::RIGHT, Heading::EAST.right()),
        (NONE, -Heading::EAST),
    ] {
        let mut scenario = fists_duel(6000);
        let start = scenario.fight.fighters[0].spot;
        scenario.run(1, button | Buttons::DODGE, NONE);
        scenario.run(26, NONE, NONE);
        let moved = scenario.fight.fighters[0].spot - start;
        assert!(
            (1_900_000..2_700_000).contains(&moved.length_um()),
            "{moved:?}"
        );
        assert!(wanted.agreement_percent(moved.heading().unwrap()) > 95);
    }
    let mut scenario = fists_duel(900);
    scenario.fight.fighters[1].energy_milli = 0;
    scenario.run(1, Buttons::ATTACK, NONE);
    while scenario.fight.fighters[0].ticks_to_contact().unwrap() > 4 {
        scenario.run(1, NONE, NONE);
    }
    scenario.run(1, NONE, Buttons::DODGE | Buttons::FORWARD);
    scenario.run(20, NONE, NONE);
    assert_eq!(scenario.health_lost(1), 0);
    assert!(
        scenario
            .events
            .contains(&FightEvent::DodgedPerfectly { player: 1 })
    );
    assert!(scenario.fight.fighters[1].energy_milli > 9000);
}

#[test]
fn dodging_over_and_over_leaves_openings() {
    let mut scenario = fists_duel(2000);
    let mut open_ticks = 0;
    for tick in 0..600 {
        let press = if tick % 2 == 0 { Buttons::DODGE } else { NONE };
        scenario.run(1, press | Buttons::LEFT, NONE);
        open_ticks += i32::from(!scenario.fight.fighters[0].is_dodging());
    }
    assert!(open_ticks > 380, "{open_ticks}");
}

#[test]
fn every_fighter_has_a_tool_that_reaches_and_hurts() {
    for fighter in FighterName::ALL {
        let mut scenario = facing_off(fighter, FighterName::Leo, 3000);
        let carried = scenario.fight.fighters[0].belt.carried;
        scenario.tap(Buttons::TOOL, 90);
        let lost = scenario.health_lost(1);
        println!("{:?}: {lost}", fighter.tool());
        assert!(
            (4500..=14_000).contains(&lost),
            "{:?} took {lost}",
            fighter.tool()
        );
        assert_eq!(scenario.fight.fighters[0].belt.carried, carried - 1);
        scenario.run(300, NONE, NONE);
        assert!(scenario.fight.flying_tools().is_empty());
        assert_eq!(scenario.fight.fighters[0].belt.carried, carried);
    }
}

#[test]
fn tools_run_out() {
    let mut scenario = facing_off(FighterName::Kenji, FighterName::Leo, 5000);
    for _ in 0..12 {
        scenario.tap(Buttons::TOOL, 12);
    }
    let thrown = scenario
        .events
        .iter()
        .filter(|event| {
            matches!(
                event,
                FightEvent::ToolThrown {
                    tool: ToolKind::NinjaStar,
                    ..
                }
            )
        })
        .count();
    assert!((4..=5).contains(&thrown), "{thrown}");
}

#[test]
fn a_duck_a_side_dodge_and_a_block_all_answer_ninja_stars() {
    let lost_when = |answer: Buttons, is_held: bool| {
        let mut scenario = facing_off(FighterName::Kenji, FighterName::Leo, 4000);
        scenario.run(1, Buttons::TOOL, NONE);
        scenario.run(14, NONE, if is_held { answer } else { NONE });
        scenario.run(1, NONE, answer);
        scenario.run(40, NONE, if is_held { answer } else { NONE });
        scenario.health_lost(1)
    };
    let unanswered = lost_when(NONE, true);
    assert_eq!(lost_when(Buttons::DUCK, true), 0);
    assert_eq!(lost_when(Buttons::DODGE | Buttons::LEFT, false), 0);
    assert!(lost_when(Buttons::BLOCK, true) * 5 < unanswered);
}

#[test]
fn mirrors_send_tools_and_flying_powers_back() {
    for (button, source) in [
        (Buttons::TOOL, HitSource::Tool(ToolKind::FlameDagger)),
        (Buttons::POWER, HitSource::Power(FighterName::Leo.power())),
    ] {
        for shielded in [FighterName::Veer, FighterName::Mira] {
            let mut scenario = facing_off(FighterName::Leo, shielded, 4000);
            scenario.run(1, button, NONE);
            scenario.run(9, NONE, NONE);
            scenario.run(1, NONE, Buttons::PROTECT);
            scenario.run(100, NONE, NONE);
            assert_eq!(scenario.health_lost(1), 0, "{source:?}");
            assert!(scenario.health_lost(0) > 4000, "{source:?}");
            assert!(scenario.events.iter().any(|event| matches!(
                event,
                FightEvent::Hit { attacker: 1, victim: 0, source: returned, .. } if *returned == source
            )));
        }
    }
}

#[test]
fn every_protection_softens_a_super_and_ends() {
    for fighter in FighterName::ALL {
        let lost = |is_protected: bool| {
            let mut scenario = facing_off(FighterName::Kai, fighter, 2500);
            scenario.fight.fighters[0].energy_milli = FULL_ENERGY_MILLI;
            scenario.run(1, Buttons::POWER, NONE);
            scenario.run(50, NONE, NONE);
            scenario.run(1, NONE, if is_protected { Buttons::PROTECT } else { NONE });
            scenario.run(1 + 500, NONE, NONE);
            let has_begun = scenario
                .events
                .iter()
                .any(|event| matches!(event, FightEvent::Protected { player: 1, .. }));
            assert_eq!(scenario.fight.fighters[1].protection, None);
            (scenario.health_lost(1), has_begun || !is_protected)
        };
        let ((bare, _), (shielded, has_begun)) = (lost(false), lost(true));
        println!("{:?}: {shielded} instead of {bare}", fighter.protection());
        assert!(has_begun, "{fighter:?}");
        assert!(
            shielded * 100 < bare * 85,
            "{fighter:?}: {shielded} of {bare}"
        );
    }
}

#[test]
fn close_attackers_are_paid_back() {
    let after_a_jab_into = |shielded: FighterName| {
        let mut scenario = facing_off(FighterName::Leo, shielded, 900);
        scenario.run(1, NONE, Buttons::PROTECT);
        scenario.run(6, NONE, NONE);
        scenario.run(1, Buttons::ATTACK, NONE);
        while hits_on(&scenario.events, 1) == 0
            && !scenario
                .events
                .iter()
                .any(|event| matches!(event, FightEvent::Absorbed { .. }))
        {
            scenario.run(1, NONE, NONE);
            assert!(scenario.fight.tick() < 400, "{shielded:?}");
        }
        scenario
    };
    let burnt = after_a_jab_into(FighterName::Leo);
    assert!(burnt.fight.fighters[0].burning_centiticks > 0);
    let frozen = after_a_jab_into(FighterName::Axel);
    assert!(frozen.fight.fighters[0].frozen_centiticks > 0);
    let poisoned = after_a_jab_into(FighterName::Tara);
    assert!(poisoned.fight.fighters[0].poisoned_centiticks > 0);
    let reflected = after_a_jab_into(FighterName::Veer);
    assert!(reflected.health_lost(0) > 0);
    let unmoved = after_a_jab_into(FighterName::Jonah);
    assert_ne!(unmoved.fight.fighters[1].state, FighterState::Stunned);
}

#[test]
fn a_hidden_ninja_cannot_be_hit_until_the_ninja_attacks() {
    let mut scenario = facing_off(FighterName::Leo, FighterName::Kenji, 900);
    scenario.run(1, NONE, Buttons::PROTECT);
    scenario.run(6, NONE, NONE);
    assert!(scenario.fight.fighters[1].is_hidden());
    scenario.tap(Buttons::ATTACK, 30);
    assert_eq!(scenario.health_lost(1), 0);
    scenario.run(1, NONE, Buttons::ATTACK);
    assert!(!scenario.fight.fighters[1].is_hidden());
}

#[test]
fn head_body_and_leg_hits_differ() {
    let zone_and_damage = |weapon: Weapon, button: Buttons| {
        let mut scenario = Scenario::new(
            (FighterName::Leo, weapon),
            (FighterName::Leo, Weapon::Fists),
            950,
        );
        scenario.tap(button, 45);
        let zone = scenario.events.iter().find_map(|event| match event {
            FightEvent::Hit { zone, .. } => Some(*zone),
            _ => None,
        });
        (
            zone,
            scenario.health_lost(1),
            scenario.fight.fighters[1].limping_centiticks > 0,
        )
    };
    assert_eq!(
        zone_and_damage(Weapon::Fists, Buttons::ATTACK),
        (Some(HitZone::Head), 9100, false)
    );
    assert_eq!(
        zone_and_damage(Weapon::Sword, Buttons::ATTACK),
        (Some(HitZone::Body), 7500, false)
    );
    assert_eq!(
        zone_and_damage(Weapon::Sword, Buttons::KICK),
        (Some(HitZone::Legs), 5600, true)
    );
}

#[test]
fn a_block_does_not_cover_the_back() {
    let mut scenario = fists_duel(900);
    scenario.run(1, Buttons::ATTACK, Buttons::BLOCK);
    scenario.fight.fighters[1].facing = Heading::EAST;
    while hits_on(&scenario.events, 1) == 0 {
        scenario.fight.fighters[1].facing = Heading::EAST;
        scenario.run(1, NONE, Buttons::BLOCK);
        scenario.fight.fighters[1].facing = Heading::EAST;
        assert!(scenario.fight.tick() < 200);
    }
    assert!(
        scenario
            .events
            .iter()
            .any(|event| matches!(event, FightEvent::Hit { .. }))
    );
}

#[test]
fn sidestepping_early_makes_a_thrust_miss() {
    let mut scenario = Scenario::new(
        (FighterName::Leo, Weapon::Spear),
        (FighterName::Leo, Weapon::Fists),
        1900,
    );
    scenario.run(1, Buttons::ATTACK | Buttons::FORWARD, NONE);
    scenario.run(6, NONE, NONE);
    scenario.run(1, NONE, Buttons::DODGE | Buttons::LEFT);
    scenario.run(45, NONE, NONE);
    assert_eq!(scenario.health_lost(1), 0);
}

#[test]
fn friends_are_never_hurt() {
    for fighter in FighterName::ALL {
        for buttons in [
            Buttons::ATTACK,
            Buttons::KICK,
            Buttons::THROW,
            Buttons::TOOL,
            Buttons::POWER,
        ] {
            for energy_milli in [FULL_ENERGY_MILLI / 2, FULL_ENERGY_MILLI] {
                let mut fight = team_fight([
                    fighter,
                    FighterName::Leo,
                    FighterName::Kai,
                    FighterName::Leo,
                ]);
                fight.fighters[0].spot = Ground::new(0, 0);
                fight.fighters[0].facing = Heading::EAST;
                fight.fighters[0].energy_milli = energy_milli;
                fight.fighters[2].spot = Ground::new(900_000, 0);
                fight.fighters[1].spot = Ground::new(2_600_000, 0);
                fight.fighters[3].spot = Ground::new(6_000_000, 3_000_000);
                let mut events = Vec::new();
                run_team(&mut fight, 1, 0, buttons, &mut events);
                run_team(&mut fight, 240, 0, NONE, &mut events);
                assert_eq!(hits_on(&events, 2), 0, "{fighter:?} {buttons:?}");
                assert_eq!(fight.fighters[2].health_milli, 100_000);
            }
        }
    }
}

#[test]
fn a_wide_swing_hits_both_opponents() {
    let mut fight = team_fight([FighterName::Leo; 4]);
    fight.fighters[0].weapon = Weapon::Greatsword;
    fight.fighters[0].spot = Ground::new(0, 0);
    fight.fighters[2].spot = Ground::new(-5_000_000, 0);
    fight.fighters[1].spot = Ground::new(1_300_000, 400_000);
    fight.fighters[3].spot = Ground::new(1_300_000, -400_000);
    let mut events = Vec::new();
    run_team(&mut fight, 1, 0, Buttons::ATTACK, &mut events);
    run_team(&mut fight, 50, 0, NONE, &mut events);
    assert_eq!([hits_on(&events, 1), hits_on(&events, 3)], [1, 1]);
}

#[test]
fn a_team_loses_only_when_both_have_fallen() {
    let mut fight = team_fight([FighterName::Leo; 4]);
    let mut events = Vec::new();
    fight.fighters[1].health_milli = 1;
    fight.fighters[0].spot = Ground::new(0, 0);
    fight.fighters[1].spot = Ground::new(900_000, 0);
    fight.fighters[2].spot = Ground::new(-4_000_000, 0);
    fight.fighters[3].spot = Ground::new(5_000_000, 0);
    run_team(&mut fight, 1, 0, Buttons::ATTACK, &mut events);
    run_team(&mut fight, 60, 0, NONE, &mut events);
    assert!(events.contains(&FightEvent::Defeated { player: 1 }));
    assert_eq!(fight.phase(), MatchPhase::Fight);
    assert_eq!(
        fight.fighters[0].target, 3,
        "the aim moves to the opponent still standing"
    );
    fight.fighters[3].health_milli = 1;
    fight.fighters[3].spot = fight.fighters[0].spot + fight.fighters[0].facing.times(900_000);
    run_team(&mut fight, 1, 0, Buttons::ATTACK, &mut events);
    run_team(&mut fight, 60, 0, NONE, &mut events);
    assert!(matches!(fight.phase(), MatchPhase::RoundOver(outcome) if outcome.winner == Some(0)));
    assert_eq!(fight.wins(0), 1);
}

#[test]
fn tab_changes_the_target_and_turns_the_fighter() {
    let mut fight = team_fight([FighterName::Leo; 4]);
    let mut events = Vec::new();
    let first = fight.fighters[0].target;
    run_team(&mut fight, 1, 0, Buttons::TARGET, &mut events);
    run_team(&mut fight, 30, 0, NONE, &mut events);
    let second = fight.fighters[0].target;
    assert_ne!(first, second);
    let fighter = &fight.fighters[0];
    let way = fighter
        .spot
        .heading_to(fight.fighters[second].spot)
        .unwrap();
    assert!(fighter.facing.agreement_percent(way) > 97);
    run_team(&mut fight, 1, 0, Buttons::TARGET, &mut events);
    assert_eq!(fight.fighters[0].target, first);
}

#[test]
fn a_blessing_also_covers_the_friend_nearby() {
    let mut fight = team_fight([
        FighterName::Ishani,
        FighterName::Leo,
        FighterName::Leo,
        FighterName::Leo,
    ]);
    fight.fighters[2].health_milli = 50_000;
    fight.fighters[0].energy_milli = FULL_ENERGY_MILLI / 2;
    let mut events = Vec::new();
    run_team(&mut fight, 1, 0, Buttons::PROTECT, &mut events);
    run_team(&mut fight, 10, 0, NONE, &mut events);
    let kinds: Vec<_> = fight
        .fighters
        .iter()
        .map(|fighter| fighter.protection.map(|protection| protection.kind))
        .collect();
    let blessing = Some(ProtectionKind::LotusBlessing);
    assert_eq!(kinds, [blessing, None, blessing, None]);
    assert_eq!(fight.fighters[2].health_milli, 59_000);
}

#[test]
fn a_friend_can_free_a_held_fighter() {
    let mut fight = team_fight([FighterName::Leo; 4]);
    fight.fighters[0].spot = Ground::new(0, 0);
    fight.fighters[1].spot = Ground::new(850_000, 0);
    fight.fighters[2].spot = Ground::new(-5_000_000, 0);
    fight.fighters[3].spot = Ground::new(0, 900_000);
    let mut events = Vec::new();
    run_team(&mut fight, 1, 0, Buttons::THROW, &mut events);
    while fight.fighters[1].state != FighterState::Held {
        run_team(&mut fight, 1, 0, NONE, &mut events);
    }
    fight.fighters[3].target = 0;
    run_team(&mut fight, 1, 3, Buttons::ATTACK, &mut events);
    run_team(&mut fight, 60, 3, NONE, &mut events);
    assert!(hits_on(&events, 0) > 0);
    assert_eq!(fight.fighters[1].health_milli, 100_000);
}

/// The fighter aims at the far opponent while the other one stands in between.
fn hurt_in_the_way(
    fighter: FighterName,
    weapon: Weapon,
    buttons: Buttons,
    way_mm: (i32, i32),
    target_mm: i32,
) -> (Vec<FightEvent>, i32) {
    let mut fight = team_fight([
        fighter,
        FighterName::Leo,
        FighterName::Leo,
        FighterName::Leo,
    ]);
    fight.fighters[0].weapon = weapon;
    fight.fighters[0].facing = Heading::EAST;
    fight.fighters[0].spot = Ground::new(0, 0);
    fight.fighters[0].energy_milli = FULL_ENERGY_MILLI / 2;
    fight.fighters[2].spot = Ground::new(-5_000_000, 0);
    fight.fighters[1].spot = Ground::new(target_mm * 1000, 0);
    fight.fighters[3].spot = Ground::new(way_mm.0 * 1000, way_mm.1 * 1000);
    assert_eq!(fight.fighters[0].target, 1);
    let mut events = Vec::new();
    run_team(&mut fight, 1, 0, buttons, &mut events);
    run_team(&mut fight, 150, 0, NONE, &mut events);
    (events, 100_000 - fight.fighters[3].health_milli)
}

#[test]
fn every_strike_and_tool_hurts_an_opponent_in_the_way() {
    for weapon in Weapon::ALL {
        for buttons in [Buttons::ATTACK, Buttons::KICK, Buttons::TOOL] {
            let (_, damage) = hurt_in_the_way(FighterName::Leo, weapon, buttons, (1000, 0), 3000);
            assert!(damage > 0, "{weapon:?} {buttons:?}");
        }
    }
}

#[test]
fn every_power_that_crosses_the_ground_hurts_an_opponent_in_the_way() {
    use crate::powers::PowerKind;
    // These come down on the target itself or are laid at its feet.
    let from_above = [
        PowerKind::LightningStrike,
        PowerKind::FallingBoulders,
        PowerKind::PoisonCloud,
        PowerKind::TimeBomb,
    ];
    for fighter in FighterName::ALL {
        let is_hurt = [(1100, 0), (1700, 0), (2300, 500)].map(|way_mm| {
            let (events, damage) =
                hurt_in_the_way(fighter, Weapon::Fists, Buttons::POWER, way_mm, 2600);
            let is_from_above = events.iter().any(|event| {
                matches!(event, FightEvent::PowerReleased { power, .. } if from_above.contains(power))
            });
            damage > 0 || is_from_above
        });
        assert!(is_hurt.contains(&true), "{fighter:?}");
    }
}
