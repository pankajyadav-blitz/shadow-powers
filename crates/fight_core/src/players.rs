pub const PLAYERS_MAXIMUM: usize = 4;
pub const TEAM_COUNT: usize = 2;

pub fn team_of(player: usize) -> usize {
    player % TEAM_COUNT
}

pub fn are_opponents(first: usize, second: usize) -> bool {
    team_of(first) != team_of(second)
}

/// The opponent standing across at the start of a round.
pub(crate) fn first_target(player: usize, player_count: usize) -> usize {
    let across = player ^ 1;
    if across < player_count {
        across
    } else {
        1 - team_of(player)
    }
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct PlayerSet(u8);

impl PlayerSet {
    pub const NOBODY: Self = Self(0);

    pub fn contains(self, player: usize) -> bool {
        self.0 & (1 << player) != 0
    }

    pub fn add(&mut self, player: usize) {
        self.0 |= 1 << player;
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}
