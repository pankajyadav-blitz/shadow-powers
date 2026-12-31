pub mod bot;
pub mod checksum;
pub mod events;
pub mod fight;
pub mod fighter;
pub mod hits;
pub mod input;
pub mod move_timings;
pub mod powers;
pub mod random;
pub mod roster;
pub mod strikes;
pub mod throws;
pub mod units;

pub use bot::{Bot, BotLevel};
pub use events::FightEvent;
pub use fight::{FighterChoice, Match, MatchDecider, MatchPhase, MatchSetup, RoundOutcome};
pub use fighter::{Fighter, FighterState, Strike};
pub use hits::HitSource;
pub use input::{Buttons, PlayerInput};
pub use powers::{ActivePower, PowerKind};
pub use roster::{FighterName, Weapon};
pub use strikes::{StrikeKind, StrikeSpec};

#[cfg(test)]
mod match_ending_tests;
#[cfg(test)]
mod scenario_tests;
#[cfg(test)]
mod throw_and_duck_tests;
