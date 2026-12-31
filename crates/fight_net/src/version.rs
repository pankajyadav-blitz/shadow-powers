use fight_core::{
    Bot, BotLevel, FighterChoice, FighterName, Match, MatchSetup, PLAYERS_MAXIMUM, PlayerInput,
    Weapon,
};
use std::sync::OnceLock;

const PROTOCOL: u16 = 4;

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
    const SAMPLE_TICKS: u32 = 1500;
    const TEAM_FIGHTS: usize = 3;
    let duels = Weapon::ALL
        .into_iter()
        .enumerate()
        .map(|(index, weapon)| (index, [weapon; 2].to_vec()));
    let team_fights = (0..TEAM_FIGHTS).map(|index| {
        (
            index,
            Weapon::ALL[index * PLAYERS_MAXIMUM..][..PLAYERS_MAXIMUM].to_vec(),
        )
    });
    let mut fingerprint = 0u64;
    for (index, weapons) in duels.chain(team_fights) {
        let player_count = weapons.len();
        let choices = weapons
            .into_iter()
            .enumerate()
            .map(|(player, weapon)| {
                let fighter =
                    FighterName::ALL[(index * player_count + player) % FighterName::ALL.len()];
                FighterChoice::new(fighter, weapon)
            })
            .collect();
        let mut fight = Match::new(&MatchSetup {
            choices,
            seed: index as u64,
        });
        let mut bots: Vec<Bot> = (0..player_count)
            .map(|player| Bot::new(player, BotLevel::Hard, player as u64))
            .collect();
        for _ in 0..SAMPLE_TICKS {
            let inputs: Vec<PlayerInput> =
                bots.iter_mut().map(|bot| bot.next_input(&fight)).collect();
            fight.advance(&inputs, &mut Vec::new());
        }
        fingerprint = fingerprint.rotate_left(7) ^ fight.checksum();
    }
    (fingerprint ^ (fingerprint >> 32)) as u32
}
