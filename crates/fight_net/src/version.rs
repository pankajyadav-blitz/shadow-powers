use fight_core::{Bot, BotLevel, FighterChoice, FighterName, Match, MatchSetup, Weapon};
use std::sync::OnceLock;

const PROTOCOL: u16 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameVersion {
    pub protocol: u16,
    pub rules_fingerprint: u32,
}

impl GameVersion {
    pub fn current() -> Self {
        static CURRENT: OnceLock<GameVersion> = OnceLock::new();
        *CURRENT.get_or_init(|| Self {
            protocol: PROTOCOL,
            rules_fingerprint: fingerprint_of_rules(),
        })
    }
}

// Two builds with different fight numbers would drift apart, so sample fights are part of the version.
fn fingerprint_of_rules() -> u32 {
    const SAMPLE_TICKS: u32 = 3000;
    let mut fingerprint = 0u64;
    for (index, weapon) in Weapon::ALL.into_iter().enumerate() {
        let choices = [0, 1].map(|player| {
            FighterChoice::new(
                FighterName::ALL[(index * 2 + player) % FighterName::ALL.len()],
                weapon,
            )
        });
        let mut fight = Match::new(&MatchSetup {
            choices,
            seed: index as u64,
        });
        let mut bots = [0, 1].map(|player| Bot::new(player, BotLevel::Hard, player as u64));
        for _ in 0..SAMPLE_TICKS {
            let inputs = [bots[0].next_input(&fight), bots[1].next_input(&fight)];
            fight.advance(inputs, &mut Vec::new());
        }
        fingerprint = fingerprint.rotate_left(7) ^ fight.checksum();
    }
    (fingerprint ^ (fingerprint >> 32)) as u32
}
