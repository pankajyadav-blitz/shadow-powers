use fight_core::{Buttons, FighterChoice, FighterName, Match, MatchSetup, PlayerInput, Weapon};
use std::thread;

const SHORT: [Weapon; 8] = [
    Weapon::Fists,
    Weapon::Daggers,
    Weapon::Nunchaku,
    Weapon::Sai,
    Weapon::Claws,
    Weapon::Tonfas,
    Weapon::Fans,
    Weapon::Gauntlets,
];
const LONG: [Weapon; 11] = [
    Weapon::Spear,
    Weapon::Trident,
    Weapon::Glaive,
    Weapon::Staff,
    Weapon::Greatsword,
    Weapon::Scythe,
    Weapon::Katana,
    Weapon::Halberd,
    Weapon::Chain,
    Weapon::Whip,
    Weapon::Rapier,
];

/// Two simple human ways to play: keep away and poke, or walk in and attack.
#[derive(Clone, Copy)]
enum Plan {
    KeepAway,
    WalkIn,
    BlockAndWalkIn,
}

fn input_of(plan: Plan, player: usize, fight: &Match, presses_now: bool) -> PlayerInput {
    let (me, opponent) = (&fight.fighters()[player], &fight.fighters()[1 - player]);
    let gap_um = me.spot.distance_um(opponent.spot);
    let reach_um = me.attack_reach_um();
    let is_attacked = opponent.strike.is_some_and(|strike| !strike.has_hit);
    let must_block = matches!(plan, Plan::BlockAndWalkIn)
        && is_attacked
        && opponent.ticks_to_contact().is_some_and(|ticks| ticks < 12);
    let steps_back = matches!(plan, Plan::KeepAway) && gap_um < reach_um + 400_000;
    PlayerInput {
        held: if must_block {
            Buttons::BLOCK
        } else if steps_back {
            Buttons::BACK
        } else {
            Buttons::FORWARD
        },
        pressed_since_last_tick: if presses_now && gap_um < reach_um && !must_block {
            Buttons::ATTACK
        } else {
            Buttons::NONE
        },
    }
}

fn is_won(plans: [Plan; 2], weapons: [Weapon; 2], seed: u64) -> bool {
    let fighter = |offset: u64| {
        FighterName::ALL[((seed * 5 + offset * 3) % FighterName::ALL.len() as u64) as usize]
    };
    let mut fight = Match::new(&MatchSetup {
        choices: [0, 1]
            .map(|player| FighterChoice::new(fighter(player as u64), weapons[player]))
            .to_vec(),
        seed,
    });
    let mut random = seed * 2 + 1;
    loop {
        if let Some(winner) = fight.winner() {
            return winner == 0;
        }
        let inputs = [0, 1].map(|player| {
            random = random
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            input_of(
                plans[player],
                player,
                &fight,
                (random >> 40).is_multiple_of(7),
            )
        });
        fight.advance(&inputs, &mut Vec::new());
    }
}

/// How often a long weapon beats the short ones, in percent.
fn long_weapon_wins(plans: [Plan; 2]) -> Vec<(Weapon, usize)> {
    const MATCHES: usize = 96;
    thread::scope(|scope| {
        let workers = LONG.map(|long| {
            scope.spawn(move || {
                let wins = (0..MATCHES)
                    .filter(|&seed| is_won(plans, [long, SHORT[seed % SHORT.len()]], seed as u64))
                    .count();
                (long, wins * 100 / MATCHES)
            })
        });
        workers.map(|worker| worker.join().unwrap()).to_vec()
    })
}

#[test]
fn a_long_weapon_does_not_win_by_itself() {
    let poking = long_weapon_wins([Plan::KeepAway, Plan::WalkIn]);
    let trading = long_weapon_wins([Plan::WalkIn, Plan::WalkIn]);
    let blocked = long_weapon_wins([Plan::KeepAway, Plan::BlockAndWalkIn]);
    let attacked = long_weapon_wins([Plan::WalkIn, Plan::BlockAndWalkIn]);
    println!(
        "keep away {poking:?}\nboth walk in {trading:?}\nkeep away against blocking {blocked:?}\nwalk in against blocking {attacked:?}"
    );
    for (weapon, percent) in poking {
        assert!(percent <= 72, "{weapon:?} wins {percent} % from afar");
    }
}
