mod common;

use common::InvariantChecker;
use fight_core::fighter::FULL_ENERGY_MILLI;
use fight_core::random::SeededRandom;
use fight_core::{
    Bot, BotLevel, Buttons, FightEvent, FighterChoice, FighterName, FighterState, Match,
    MatchSetup, PlayerInput, PowerKind, Weapon, team_of,
};
use std::collections::BTreeSet;

const LONGEST_MATCH_TICKS: u32 = 60 * 60 * 10;

fn play_bots(setup: MatchSetup, levels: [BotLevel; 2]) -> Match {
    let mut fight = Match::new(&setup);
    let mut bots: Vec<_> = (0..setup.choices.len())
        .map(|player| {
            let level = levels[team_of(player)];
            Bot::new(player, level, setup.seed + 17 * player as u64 + 1)
        })
        .collect();
    let mut checker = InvariantChecker::new(&fight);
    let mut events = Vec::new();
    while fight.winner().is_none() {
        let inputs: Vec<_> = bots.iter_mut().map(|bot| bot.next_input(&fight)).collect();
        events.clear();
        fight.advance(&inputs, &mut events);
        checker.check(&fight, &events);
        assert!(
            fight.tick() < LONGEST_MATCH_TICKS,
            "{setup:?} never finished"
        );
    }
    fight
}

fn choice(fighter: usize, weapon: usize) -> FighterChoice {
    FighterChoice::new(FighterName::ALL[fighter], Weapon::ALL[weapon])
}

fn random_setup(random: &mut SeededRandom) -> MatchSetup {
    random_setup_for(2, random)
}

fn random_setup_for(player_count: usize, random: &mut SeededRandom) -> MatchSetup {
    let choices = (0..player_count).map(|_| {
        choice(
            random.between(0, FighterName::ALL.len() as i32 - 1) as usize,
            random.between(0, Weapon::ALL.len() as i32 - 1) as usize,
        )
    });
    MatchSetup {
        choices: choices.collect(),
        seed: random.next_u64() >> 8,
    }
}

#[test]
fn bots_finish_a_match_with_every_pair_of_fighters_and_weapons() {
    let mut matches = 0u64;
    let mut ticks = 0u64;
    let kits = FighterName::ALL.len() * Weapon::ALL.len();
    for pairing in (0..kits * kits).step_by(11) {
        let (first, second) = (pairing % kits, (pairing / kits * 5 + pairing) % kits);
        let setup = MatchSetup {
            choices: [first, second]
                .map(|kit| choice(kit % FighterName::ALL.len(), kit / FighterName::ALL.len()))
                .to_vec(),
            seed: pairing as u64,
        };
        let level = BotLevel::ALL[pairing % 5];
        ticks += u64::from(play_bots(setup, [level, BotLevel::ALL[(pairing / 5) % 5]]).tick());
        matches += 1;
    }
    println!("{matches} matches, {ticks} ticks");
}

#[test]
fn teams_of_two_always_finish() {
    let mut random = SeededRandom::new(41);
    let mut ticks = 0u64;
    for attempt in 0..900 {
        let setup = random_setup_for(3 + attempt % 2, &mut random);
        let levels = [BotLevel::ALL[attempt % 5], BotLevel::ALL[attempt / 5 % 5]];
        ticks += u64::from(play_bots(setup, levels).tick());
    }
    println!("900 team matches, {} ticks each", ticks / 900);
}

#[test]
fn random_buttons_never_break_the_rules() {
    let mut random = SeededRandom::new(2024);
    let mut released_powers = BTreeSet::new();
    let mut visited_states = BTreeSet::new();
    let mut ticks = 0u64;
    for attempt in 0..1500 {
        let player_count = 2 + attempt % 3;
        let mut fight = Match::new(&random_setup_for(player_count, &mut random));
        let mut checker = InvariantChecker::new(&fight);
        let mut inputs = vec![PlayerInput::NONE; player_count];
        let mut events = Vec::new();
        while fight.winner().is_none() && fight.tick() < 9000 {
            for (input, fighter) in inputs.iter_mut().zip(fight.fighters()) {
                input.pressed_since_last_tick = if random.happens(5) {
                    random_buttons(&mut random)
                } else {
                    Buttons::NONE
                };
                if random.happens(20) {
                    input.held = random_buttons(&mut random);
                }
                let is_saving_for_a_super =
                    attempt % 2 == 0 && fighter.energy_milli < FULL_ENERGY_MILLI;
                if is_saving_for_a_super {
                    input.held = input.held.without(Buttons::POWER | Buttons::PROTECT);
                    input.pressed_since_last_tick = input
                        .pressed_since_last_tick
                        .without(Buttons::POWER | Buttons::PROTECT);
                }
            }
            events.clear();
            fight.advance(&inputs, &mut events);
            checker.check(&fight, &events);
            released_powers.extend(events.iter().filter_map(|event| {
                if let FightEvent::PowerReleased { power, .. } = event {
                    Some(format!("{power:?}"))
                } else {
                    None
                }
            }));
            visited_states.extend(
                fight
                    .fighters()
                    .iter()
                    .map(|fighter| format!("{:?}", fighter.state)),
            );
        }
        ticks += u64::from(fight.tick());
    }
    println!("1500 matches, {ticks} ticks");
    assert_eq!(
        released_powers.len(),
        FighterName::ALL.len() * 2,
        "{released_powers:?}"
    );
    assert_eq!(visited_states.len(), 15, "{visited_states:?}");
    assert!(released_powers.contains(&format!("{:?}", PowerKind::Tornado)));
    assert!(visited_states.contains(&format!("{:?}", FighterState::Lifted)));
}

#[test]
fn restoring_and_replaying_gives_identical_checksums() {
    let mut random = SeededRandom::new(77);
    let mut rollbacks = 0;
    for attempt in 0..200 {
        let setup = random_setup_for(if attempt % 2 == 0 { 2 } else { 4 }, &mut random);
        let mut fight = Match::new(&setup);
        let mut bots: Vec<_> = (0..setup.choices.len())
            .map(|player| Bot::new(player, BotLevel::Hard, setup.seed + player as u64))
            .collect();
        let mut history: Vec<(Match, Vec<PlayerInput>)> = Vec::new();
        while fight.winner().is_none() {
            let inputs: Vec<_> = bots.iter_mut().map(|bot| bot.next_input(&fight)).collect();
            history.push((fight.clone(), inputs.clone()));
            let mut events = Vec::new();
            fight.advance(&inputs, &mut events);
            if random.happens(10) {
                let depth = (random.between(1, 12) as usize).min(history.len());
                let replay = &history[history.len() - depth..];
                let mut replayed = replay[0].0.clone();
                for (tick_before, wrong_guess) in [
                    (&replay[0].0, Buttons::ATTACK),
                    (&replay[0].0, Buttons::POWER),
                ] {
                    let mut mispredicted = tick_before.clone();
                    let guesses = vec![PlayerInput::holding(wrong_guess); inputs.len()];
                    mispredicted.advance(&guesses, &mut Vec::new());
                }
                let mut replayed_events = Vec::new();
                for (expected, inputs) in replay {
                    assert_eq!(replayed.checksum(), expected.checksum());
                    replayed_events.clear();
                    replayed.advance(inputs, &mut replayed_events);
                }
                assert_eq!(replayed.checksum(), fight.checksum());
                assert_eq!(replayed_events, events);
                rollbacks += 1;
            }
        }
    }
    println!("{rollbacks} rollbacks");
}

#[test]
fn neither_side_has_an_advantage() {
    let mut random = SeededRandom::new(9);
    for round in 0..400 {
        let setup = random_setup(&mut random);
        // Two simultaneous shadow steps chase each other, so their positions are not mirrored.
        if setup.choices[0].fighter == FighterName::Kenji {
            continue;
        }
        let mut fight = Match::new(&MatchSetup {
            choices: vec![setup.choices[0]; 2],
            seed: round,
        });
        let mut held = Buttons::NONE;
        for _ in 0..6000 {
            if fight.winner().is_some() {
                break;
            }
            if random.happens(20) {
                held = random_buttons(&mut random);
            }
            fight.advance(&[PlayerInput::holding(held); 2], &mut Vec::new());
            let [first, second] = fight.fighters() else {
                unreachable!()
            };
            assert!(
                first.spot.distance_um(-second.spot) < 5000,
                "tick {}: {:?}",
                fight.tick(),
                fight.fighters()
            );
            assert_eq!(
                (
                    first.health_milli,
                    first.energy_milli,
                    first.state,
                    first.height_um
                ),
                (
                    second.health_milli,
                    second.energy_milli,
                    second.state,
                    second.height_um
                ),
                "tick {}",
                fight.tick()
            );
        }
    }
}

fn random_buttons(random: &mut SeededRandom) -> Buttons {
    Buttons::from_bits(random.next_u64() as u16 & random.next_u64() as u16)
}

#[test]
fn every_button_combination_works_from_every_state() {
    let mut random = SeededRandom::new(31);
    let mut tried = BTreeSet::new();
    for attempt in 0..60 {
        let mut setup = random_setup(&mut random);
        if attempt % 2 == 0 {
            setup.choices[1].fighter = FighterName::Mira;
        }
        let mut fight = Match::new(&setup);
        let mut bots =
            [0, 1].map(|player| Bot::new(player, BotLevel::Normal, setup.seed + player as u64));
        while fight.winner().is_none() {
            let state = format!("{:?}", fight.fighters()[0].state);
            if tried.insert((state, fight.tick().is_multiple_of(4))) || random.happens(1) {
                for _ in 0..1500 {
                    let bits = random.next_u64() as u16 & Buttons::ALL.bits();
                    let mut branch = fight.clone();
                    let mut checker = InvariantChecker::new(&branch);
                    let mut events = Vec::new();
                    for input in [
                        PlayerInput::holding(Buttons::from_bits(bits)),
                        PlayerInput::holding(Buttons::from_bits(bits)),
                        PlayerInput::tapping(Buttons::from_bits(!bits)),
                        PlayerInput::NONE,
                        PlayerInput::NONE,
                    ] {
                        events.clear();
                        branch.advance(&[input, PlayerInput::NONE], &mut events);
                        checker.check(&branch, &events);
                    }
                }
            }
            let inputs = [bots[0].next_input(&fight), bots[1].next_input(&fight)];
            fight.advance(&inputs, &mut Vec::new());
        }
    }
    assert_eq!(
        tried
            .iter()
            .map(|(state, _)| state)
            .collect::<BTreeSet<_>>()
            .len(),
        15,
        "{tried:?}"
    );
}

#[test]
fn each_bot_level_beats_the_one_below_it() {
    let mut random = SeededRandom::new(12);
    for levels in BotLevel::ALL.windows(2) {
        let stronger_wins = (0..400)
            .filter(|attempt| {
                let stronger = attempt % 2;
                let levels = if stronger == 1 {
                    [levels[0], levels[1]]
                } else {
                    [levels[1], levels[0]]
                };
                play_bots(random_setup(&mut random), levels).winner() == Some(stronger)
            })
            .count();
        println!(
            "{:?} beats {:?} in {} %",
            levels[1],
            levels[0],
            stronger_wins / 4
        );
        assert!(stronger_wins >= 220, "{levels:?}: {stronger_wins} of 400");
    }
}
