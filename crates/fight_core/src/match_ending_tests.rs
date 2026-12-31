use crate::events::FightEvent;
use crate::fight::{FighterChoice, Match, MatchDecider, MatchPhase, MatchSetup};
use crate::input::PlayerInput;
use crate::roster::{FighterName, Weapon};

fn idle_match(seed: u64, health_percent: i32) -> Match {
    Match::new(&MatchSetup {
        choices: [0, 1]
            .map(|_| FighterChoice {
                health_percent,
                ..FighterChoice::new(FighterName::Leo, Weapon::Fists)
            })
            .to_vec(),
        seed,
    })
}

fn play_idly_to_the_end(fight: &mut Match) -> (u32, usize, MatchDecider) {
    let mut events = Vec::new();
    while fight.winner().is_none() {
        fight.advance(&[PlayerInput::NONE; 2], &mut events);
        assert!(fight.tick() < 60 * 60 * 6);
    }
    let sudden_death_rounds: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            FightEvent::RoundStarted {
                round,
                is_sudden_death: true,
            } => Some(*round),
            _ => None,
        })
        .collect();
    assert_eq!(sudden_death_rounds, [fight.round()]);
    match events.last() {
        Some(FightEvent::MatchEnded { winner, decided_by }) => {
            (fight.round(), *winner, *decided_by)
        }
        _ => panic!("no end"),
    }
}

#[test]
fn two_drawn_rounds_lead_to_sudden_death_at_a_quarter_health() {
    let mut fight = idle_match(3, 120);
    while !fight.is_sudden_death() {
        fight.advance(&[PlayerInput::NONE; 2], &mut Vec::new());
    }
    assert_eq!(fight.round(), 3);
    for fighter in fight.fighters() {
        assert_eq!(fighter.full_health_milli(), 120_000);
        assert_eq!(fighter.health_milli, 30_000);
    }
}

#[test]
fn a_drawn_sudden_death_goes_to_the_fighter_who_dealt_more_damage() {
    for stronger in 0..2 {
        let mut fight = idle_match(3, 100);
        fight.damage_dealt_milli[stronger] = 500;
        assert_eq!(
            play_idly_to_the_end(&mut fight),
            (3, stronger, MatchDecider::DamageDealt)
        );
    }
}

#[test]
fn a_completely_even_match_is_decided_by_a_seeded_coin() {
    let winners: Vec<_> = (0..40)
        .map(|seed| {
            let first = play_idly_to_the_end(&mut idle_match(seed, 100));
            assert_eq!(first, play_idly_to_the_end(&mut idle_match(seed, 100)));
            assert_eq!(first.2, MatchDecider::CoinToss);
            first.1
        })
        .collect();
    let second_wins = winners.iter().sum::<usize>();
    assert!((8..=32).contains(&second_wins), "{winners:?}");
}

#[test]
fn a_time_out_compares_the_share_of_full_health() {
    let mut fight = Match::new(&MatchSetup {
        choices: [100, 200]
            .map(|health_percent| FighterChoice {
                health_percent,
                ..FighterChoice::new(FighterName::Leo, Weapon::Fists)
            })
            .to_vec(),
        seed: 1,
    });
    fight.fighters[0].health_milli = 90_000;
    fight.fighters[1].health_milli = 150_000;
    loop {
        fight.advance(&[PlayerInput::NONE; 2], &mut Vec::new());
        if let MatchPhase::RoundOver(outcome) = fight.phase() {
            assert_eq!(outcome.winner, Some(0));
            break;
        }
    }
}
