//! The announcer says the words that the game shows in the middle of the screen.

use super::recordings::recording;
use super::tape::Tape;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Announcement {
    Round(u32),
    SuddenDeath,
    Fight,
    Time,
    Draw,
    YouWin,
    YouLose,
}

impl Announcement {
    pub const ALL: [Self; 11] = [
        Self::Round(1),
        Self::Round(2),
        Self::Round(3),
        Self::Round(4),
        Self::Round(5),
        Self::SuddenDeath,
        Self::Fight,
        Self::Time,
        Self::Draw,
        Self::YouWin,
        Self::YouLose,
    ];

    fn file_name(self) -> String {
        match self {
            Self::Round(round) => format!("round_{round}"),
            Self::SuddenDeath => "sudden_death".into(),
            Self::Fight => "fight".into(),
            Self::Time => "time".into(),
            Self::Draw => "draw".into(),
            Self::YouWin => "you_win".into(),
            Self::YouLose => "you_lose".into(),
        }
    }
}

pub fn announcement_sound(announcement: Announcement) -> Tape {
    recording(&format!("announcer/{}", announcement.file_name())).unwrap_or_else(|| Tape::silent(0, 0.1))
}
