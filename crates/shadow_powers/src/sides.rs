use crate::menus::pieces::{ENEMY, TEAM_MATE, YOU};
use crate::session::Session;
use bevy::prelude::*;
use fight_core::team_of;

/// What a fighter is to the person at this keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    You,
    Friend,
    Target,
    Opponent,
}

pub const TARGET_MARK: LinearRgba = LinearRgba::rgb(1.0, 0.66, 0.04);

pub fn role_of(session: &Session, player: usize) -> Role {
    if player == session.local_player {
        Role::You
    } else if team_of(player) == team_of(session.local_player) {
        Role::Friend
    } else if session.after.fighters()[session.watched_player()].target == player {
        Role::Target
    } else {
        Role::Opponent
    }
}

impl Role {
    pub fn color(self) -> LinearRgba {
        match self {
            Self::You => LinearRgba::rgb(0.06, 0.5, 1.0),
            Self::Friend => LinearRgba::rgb(0.06, 0.85, 0.32),
            Self::Target | Self::Opponent => LinearRgba::rgb(1.0, 0.07, 0.03),
        }
    }

    /// The same colours, lighter, for words on dark ground.
    pub fn ink(self) -> u32 {
        match self {
            Self::You => YOU,
            Self::Friend => TEAM_MATE,
            Self::Target | Self::Opponent => ENEMY,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::You => "You",
            Self::Friend => "Team mate",
            Self::Target | Self::Opponent => "Enemy",
        }
    }
}
