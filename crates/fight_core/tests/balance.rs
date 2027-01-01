use fight_core::{Bot, BotLevel, FighterChoice, FighterName, Match, MatchSetup, Weapon};
use std::thread;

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

/// How often each choice wins when everything else is drawn at random, in percent.
fn win_percents(count: usize, choice: impl Fn(usize, usize) -> FighterChoice + Sync) -> Vec<i32> {
    const MATCHES: usize = 180;
    let choice = &choice;
    thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                scope.spawn(move || {
                    (worker..count)
                        .step_by(4)
                        .map(|own| {
                            let wins = (0..MATCHES)
                                .filter(|&round| {
                                    let other = (own + 1 + round % (count - 1)) % count;
                                    let side = round / 2 % 2;
                                    let mut choices =
                                        [choice(own, round), choice(other, round * 7 + 3)];
                                    choices.rotate_left(side);
                                    winner_of(choices, (own * MATCHES + round) as u64) == side
                                })
                                .count();
                            (own, (wins * 100 / MATCHES) as i32)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut percents: Vec<_> = workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect();
        percents.sort_unstable();
        percents.into_iter().map(|(_, percent)| percent).collect()
    })
}

#[test]
fn no_weapon_and_no_fighter_is_hopeless_or_unbeatable() {
    let weapons = win_percents(Weapon::ALL.len(), |weapon, round| {
        FighterChoice::new(
            FighterName::ALL[round % FighterName::ALL.len()],
            Weapon::ALL[weapon],
        )
    });
    let fighters = win_percents(FighterName::ALL.len(), |fighter, round| {
        FighterChoice::new(
            FighterName::ALL[fighter],
            Weapon::ALL[round % Weapon::ALL.len()],
        )
    });
    for (weapon, percent) in Weapon::ALL.iter().zip(&weapons) {
        println!("{weapon:?} {percent}");
    }
    for (fighter, percent) in FighterName::ALL.iter().zip(&fighters) {
        println!("{fighter:?} {percent}");
    }
    assert!(
        weapons
            .iter()
            .chain(&fighters)
            .all(|percent| (35..=66).contains(percent))
    );
}
