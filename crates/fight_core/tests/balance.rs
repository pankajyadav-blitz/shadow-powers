use fight_core::random::SeededRandom;
use fight_core::{Bot, BotLevel, FighterChoice, FighterName, Match, MatchSetup, Weapon};
use std::ops::RangeInclusive;
use std::thread;

const WORKERS: usize = 8;
const FAIR_PERCENTS: RangeInclusive<i32> = 43..=57;
/// Bare hands are the simplest choice, so they may be a little weaker than a weapon.
const FAIR_PERCENTS_FOR_FISTS: RangeInclusive<i32> = 36..=52;
const WINNABLE_PERCENTS: RangeInclusive<i32> = 20..=80;

struct Outcome {
    winner: (usize, usize),
    loser: (usize, usize),
}

fn winner_of(choices: [FighterChoice; 2], seed: u64) -> usize {
    let mut fight = Match::new(&MatchSetup {
        choices: choices.to_vec(),
        seed,
    });
    let mut bots = [0, 1].map(|player| Bot::new(player, BotLevel::Hard, seed * 2 + player as u64));
    while fight.winner().is_none() {
        let inputs: Vec<_> = bots.iter_mut().map(|bot| bot.next_input(&fight)).collect();
        fight.advance(&inputs, &mut Vec::new());
    }
    fight.winner().unwrap()
}

/// Plays matches between two different fighters with weapons drawn at random.
fn outcomes(
    match_count: usize,
    fighters_of: impl Fn(usize, &mut SeededRandom) -> [usize; 2] + Sync,
) -> Vec<Outcome> {
    let fighters_of = &fighters_of;
    thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS)
            .map(|worker| {
                scope.spawn(move || {
                    (worker..match_count)
                        .step_by(WORKERS)
                        .map(|index| {
                            let mut random = SeededRandom::new(index as u64 + 1);
                            let fighters = fighters_of(index, &mut random);
                            let sides = fighters.map(|fighter| {
                                let weapon = random.between(0, Weapon::ALL.len() as i32 - 1);
                                (fighter, weapon as usize)
                            });
                            let choices = sides.map(|(fighter, weapon)| {
                                FighterChoice::new(FighterName::ALL[fighter], Weapon::ALL[weapon])
                            });
                            let winner = winner_of(choices, index as u64);
                            Outcome {
                                winner: sides[winner],
                                loser: sides[1 - winner],
                            }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    })
}

fn win_percent(wins: usize, losses: usize) -> i32 {
    (wins * 100 / (wins + losses).max(1)) as i32
}

#[test]
fn every_fighter_and_every_weapon_has_a_fair_chance() {
    const MATCHES: usize = 40_000;
    let outcomes = outcomes(MATCHES, |_, random| {
        let count = FighterName::ALL.len() as i32;
        let first = random.between(0, count - 1);
        let second = (first + random.between(1, count - 1)) % count;
        [first as usize, second as usize]
    });
    let mut unfair = Vec::new();
    for (index, fighter) in FighterName::ALL.iter().enumerate() {
        let percent = win_percent(
            outcomes.iter().filter(|o| o.winner.0 == index).count(),
            outcomes.iter().filter(|o| o.loser.0 == index).count(),
        );
        println!("{fighter:?} {percent}");
        if !FAIR_PERCENTS.contains(&percent) {
            unfair.push(format!("{fighter:?} {percent}"));
        }
    }
    for (index, weapon) in Weapon::ALL.iter().enumerate() {
        let (wins, losses) = outcomes.iter().filter(|o| o.winner.1 != o.loser.1).fold(
            (0, 0),
            |(wins, losses), o| {
                (
                    wins + usize::from(o.winner.1 == index),
                    losses + usize::from(o.loser.1 == index),
                )
            },
        );
        let percent = win_percent(wins, losses);
        println!("{weapon:?} {percent}");
        let fair = if *weapon == Weapon::Fists {
            FAIR_PERCENTS_FOR_FISTS
        } else {
            FAIR_PERCENTS
        };
        if !fair.contains(&percent) {
            unfair.push(format!("{weapon:?} {percent}"));
        }
    }
    assert!(unfair.is_empty(), "{unfair:?}");
}

#[test]
fn no_fighter_is_a_sure_win_against_another() {
    const MATCHES_PER_PAIR: usize = 100;
    let count = FighterName::ALL.len();
    let pairs: Vec<[usize; 2]> = (0..count)
        .flat_map(|first| (first + 1..count).map(move |second| [first, second]))
        .collect();
    let outcomes = outcomes(pairs.len() * MATCHES_PER_PAIR, |index, _| {
        let mut pair = pairs[index / MATCHES_PER_PAIR];
        pair.rotate_left(index % 2);
        pair
    });
    let mut hopeless = Vec::new();
    for [first, second] in &pairs {
        let wins = |winner: usize, loser: usize| {
            outcomes
                .iter()
                .filter(|o| o.winner.0 == winner && o.loser.0 == loser)
                .count()
        };
        let percent = win_percent(wins(*first, *second), wins(*second, *first));
        if !WINNABLE_PERCENTS.contains(&percent) {
            hopeless.push(format!(
                "{:?} against {:?}: {percent}",
                FighterName::ALL[*first],
                FighterName::ALL[*second]
            ));
        }
    }
    println!("{hopeless:#?}");
    assert!(hopeless.is_empty());
}
