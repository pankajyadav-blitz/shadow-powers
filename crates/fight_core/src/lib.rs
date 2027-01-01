pub mod bot;
pub mod checksum;
pub mod events;
pub mod fight;
pub mod fighter;
pub mod ground;
pub mod hits;
pub mod input;
pub mod move_timings;
pub mod players;
pub mod powers;
pub mod protection;
pub mod random;
pub mod roster;
pub mod skills;
pub mod strikes;
pub mod throws;
pub mod tools;
pub mod units;
pub mod zones;

pub use bot::{Bot, BotLevel};
pub use events::FightEvent;
pub use fight::{FighterChoice, Match, MatchDecider, MatchPhase, MatchSetup, RoundOutcome};
pub use fighter::{Fighter, FighterState, Strike};
pub use ground::{Ground, Heading};
pub use hits::HitSource;
pub use input::{Buttons, PlayerInput};
pub use players::{PLAYERS_MAXIMUM, team_of};
pub use powers::{ActivePower, PowerKind};
pub use protection::{Protection, ProtectionKind};
pub use roster::{FighterName, Weapon};
pub use skills::WeaponSkill;
pub use strikes::{StrikeKind, StrikeSpec};
pub use tools::{FlyingTool, ToolKind};
pub use zones::HitZone;

#[cfg(test)]
mod battlefield_tests;
#[cfg(test)]
mod match_ending_tests;
#[cfg(test)]
mod scenario_tests;
#[cfg(test)]
mod skill_tests;
#[cfg(test)]
mod throw_and_duck_tests;
