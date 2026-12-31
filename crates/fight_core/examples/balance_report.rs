use fight_core::random::SeededRandom;
use fight_core::{Bot, BotLevel, FighterChoice, FighterName, Match, MatchSetup, Weapon};

const DEFAULT_MATCHES_PER_LEVEL: u32 = 12_000;

#[derive(Clone, Copy, Default)]
struct Record {
    wins: u32,
    matches: u32,
}

impl Record {
    fn add(&mut self, has_won: bool) {
        self.matches += 1;
        self.wins += u32::from(has_won);
    }

    fn win_percent(self) -> f64 {
        100.0 * f64::from(self.wins) / f64::from(self.matches.max(1))
    }
}

fn play(setup: MatchSetup, level: BotLevel) -> (usize, u32) {
    let mut fight = Match::new(&setup);
    let mut bots = [0, 1].map(|player| Bot::new(player, level, setup.seed ^ (player as u64 + 1)));
    let mut events = Vec::new();
    loop {
        if let Some(winner) = fight.winner() {
            return (winner, fight.round());
        }
        fight.advance(
            &[bots[0].next_input(&fight), bots[1].next_input(&fight)],
            &mut events,
        );
        events.clear();
    }
}

fn main() {
    let matches_per_level = std::env::args()
        .nth(1)
        .and_then(|count| count.parse().ok())
        .unwrap_or(DEFAULT_MATCHES_PER_LEVEL);
    let mut random = SeededRandom::new(1);
    for level in balance_levels() {
        let mut by_fighter = [Record::default(); 12];
        let mut by_weapon = [Record::default(); 14];
        let mut by_matchup = [[Record::default(); 12]; 12];
        let mut by_side = Record::default();
        let mut rounds = 0;
        for _ in 0..matches_per_level {
            let picks = [0, 1].map(|_| {
                (
                    random.between(0, 11) as usize,
                    random.between(0, 13) as usize,
                )
            });
            let choices = picks
                .map(|(fighter, weapon)| {
                    FighterChoice::new(FighterName::ALL[fighter], Weapon::ALL[weapon])
                })
                .to_vec();
            let (winner, rounds_played) = play(
                MatchSetup {
                    choices,
                    seed: random.next_u64(),
                },
                level,
            );
            rounds += rounds_played;
            by_side.add(winner == 0);
            for player in 0..2 {
                let (fighter, weapon) = picks[player];
                let (opposing_fighter, opposing_weapon) = picks[1 - player];
                if fighter != opposing_fighter {
                    by_fighter[fighter].add(winner == player);
                    by_matchup[fighter][opposing_fighter].add(winner == player);
                }
                if weapon != opposing_weapon {
                    by_weapon[weapon].add(winner == player);
                }
            }
        }
        println!(
            "\n{level:?} bots, {matches_per_level} matches, {:.2} rounds each, first side wins {:.1} %",
            f64::from(rounds) / f64::from(matches_per_level),
            by_side.win_percent()
        );
        for (index, fighter) in FighterName::ALL.iter().enumerate() {
            let matchups: Vec<_> = (0..12)
                .map(|other| {
                    if other == index {
                        "   -".into()
                    } else {
                        format!("{:4.0}", by_matchup[index][other].win_percent())
                    }
                })
                .collect();
            println!(
                "{:<10} {:5.1} %   against each: {}",
                format!("{fighter:?}"),
                by_fighter[index].win_percent(),
                matchups.join(" ")
            );
        }
        for (index, weapon) in Weapon::ALL.iter().enumerate() {
            println!(
                "{:<10} {:5.1} %",
                format!("{weapon:?}"),
                by_weapon[index].win_percent()
            );
        }
    }
}

fn balance_levels() -> Vec<BotLevel> {
    let chosen = std::env::args().nth(2);
    BotLevel::ALL
        .into_iter()
        .filter(|level| {
            chosen
                .as_ref()
                .is_none_or(|names| names.contains(&format!("{level:?}")))
        })
        .collect()
}
