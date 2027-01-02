use crate::cast::describe_fighter;
use crate::quality::{QualityLevel, QualityMemory};
use crate::story::STORY_FIGHTS;
use bevy::prelude::*;
use fight_core::{FighterName, Weapon};
use serde_json::{Value, json};
use std::io;
use std::path::PathBuf;

/// Short enough to stand over a fighter's head.
pub const NAME_LENGTH_MAXIMUM: usize = 6;
pub const TEAM_WORD_LENGTH_MAXIMUM: usize = 16;
/// Volume goes from 0, silent, to this.
pub const FULL_LEVEL: u8 = 3;
/// What another version found out about the speed says nothing about the pictures of this one.
const PICTURES_OF_VERSION: &str = env!("CARGO_PKG_VERSION_MAJOR");

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Progress {
    pub fights_won: usize,
    pub player_name: String,
    /// Friends with the same word find each other from any Wi-Fi.
    pub team_word: String,
    pub is_full_screen: bool,
    pub quality: QualityMemory,
    pub music_level: u8,
    pub sound_level: u8,
}

const FOLDER: &str = "RiseOfFighters";
/// The game had this name before version 5.
const FOLDER_OF_OLDER_VERSIONS: &str = "ShadowPowers";

fn save_file() -> Option<PathBuf> {
    save_file_in(FOLDER)
}

fn save_file_in(folder_of_game: &str) -> Option<PathBuf> {
    let home = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let folder = home("APPDATA")
        .or_else(|| home("XDG_DATA_HOME"))
        .or_else(|| home("HOME").map(|home| home.join(".local/share")))?;
    Some(folder.join(folder_of_game).join("progress.json"))
}

pub fn save_beside_progress(name: &str, text: &str) -> io::Result<PathBuf> {
    let file = save_file().ok_or(io::ErrorKind::NotFound)?.with_file_name(name);
    file.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(&file, text)?;
    Ok(file)
}

impl Progress {
    pub fn load() -> Self {
        let saved: Value = [FOLDER, FOLDER_OF_OLDER_VERSIONS]
            .into_iter()
            .filter_map(save_file_in)
            .find_map(|file| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self::from_saved(&saved)
    }

    fn from_saved(saved: &Value) -> Self {
        let level = |name: &str| saved[name].as_u64().map_or(FULL_LEVEL, |level| level.min(u64::from(FULL_LEVEL)) as u8);
        let quality_level = |name: &str| saved[name].as_str().and_then(QualityLevel::from_word);
        let is_measured_here = saved["picture_speed_measured_in"] == PICTURES_OF_VERSION;
        let measured = |name: &str| quality_level(name).filter(|_| is_measured_here);
        Self {
            fights_won: (saved["fights_won"].as_u64().unwrap_or(0) as usize).min(STORY_FIGHTS.len()),
            player_name: saved["player_name"].as_str().unwrap_or("Player").chars().take(NAME_LENGTH_MAXIMUM).collect(),
            team_word: saved["team_word"].as_str().unwrap_or_default().chars().take(TEAM_WORD_LENGTH_MAXIMUM).collect(),
            is_full_screen: saved["is_full_screen"].as_bool().unwrap_or(true),
            quality: QualityMemory {
                chosen_by_player: quality_level("picture_quality"),
                found_by_speed: measured("picture_quality_by_speed"),
                too_slow: measured("picture_quality_too_slow"),
            },
            music_level: level("music_level"),
            sound_level: level("sound_level"),
        }
    }

    pub fn save(&self) {
        let Some(file) = save_file() else { return };
        let word = |level: Option<QualityLevel>| level.map(QualityLevel::word);
        let unfinished_file = file.with_extension("unfinished");
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                std::fs::write(
                    &unfinished_file,
                    json!({
                        "fights_won": self.fights_won,
                        "player_name": self.player_name,
                        "team_word": self.team_word,
                        "is_full_screen": self.is_full_screen,
                        "picture_quality": word(self.quality.chosen_by_player),
                        "picture_quality_by_speed": word(self.quality.found_by_speed),
                        "picture_quality_too_slow": word(self.quality.too_slow),
                        "picture_speed_measured_in": PICTURES_OF_VERSION,
                        "music_level": self.music_level,
                        "sound_level": self.sound_level,
                    })
                    .to_string(),
                )
            })
            .and_then(|()| std::fs::rename(&unfinished_file, &file));
        if let Err(error) = written {
            warn!("progress could not be saved: {error}");
        }
    }

    fn guardian_fight(fighter: FighterName) -> Option<usize> {
        STORY_FIGHTS.iter().position(|fight| fight.is_guardian && fight.opponent == fighter)
    }

    pub fn has_fighter(&self, fighter: FighterName) -> bool {
        Self::guardian_fight(fighter).is_none_or(|fight| fight < self.fights_won)
    }

    pub fn has_weapon(&self, weapon: Weapon) -> bool {
        FighterName::ALL
            .into_iter()
            .find(|fighter| describe_fighter(*fighter).own_weapon == weapon)
            .is_none_or(|owner| self.has_fighter(owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_save_files_start_with_full_volume() {
        let old = Progress::from_saved(&json!({ "fights_won": 3, "player_name": "Ada", "is_full_screen": false }));
        assert_eq!((old.fights_won, old.music_level, old.sound_level), (3, FULL_LEVEL, FULL_LEVEL));
        let quiet = Progress::from_saved(&json!({ "music_level": 0, "sound_level": 200 }));
        assert_eq!((quiet.music_level, quiet.sound_level), (0, FULL_LEVEL));
    }

    #[test]
    fn the_speed_measured_with_older_pictures_is_forgotten_but_not_the_choice_of_the_player() {
        let mut saved = json!({ "picture_quality": "High", "picture_quality_by_speed": "Low", "picture_quality_too_slow": "Medium" });
        let older = Progress::from_saved(&saved).quality;
        assert_eq!(older, QualityMemory { chosen_by_player: Some(QualityLevel::High), found_by_speed: None, too_slow: None });
        saved["picture_speed_measured_in"] = PICTURES_OF_VERSION.into();
        let own = Progress::from_saved(&saved).quality;
        assert_eq!((own.found_by_speed, own.too_slow), (Some(QualityLevel::Low), Some(QualityLevel::Medium)));
    }

    #[test]
    fn beating_a_guardian_opens_their_fighter_and_weapon() {
        let mut progress = Progress::from_saved(&json!({ "fights_won": 1 }));
        assert!(progress.has_fighter(FighterName::Leo) && progress.has_weapon(Weapon::Fists));
        assert!(!progress.has_fighter(FighterName::Kenji) && !progress.has_weapon(Weapon::Nunchaku));
        progress.fights_won = 2;
        assert!(progress.has_fighter(FighterName::Kenji) && progress.has_weapon(Weapon::Nunchaku));
        assert!(!progress.has_fighter(FighterName::Kaal));
        progress.fights_won = STORY_FIGHTS.len();
        assert!(FighterName::ALL.into_iter().all(|fighter| progress.has_fighter(fighter)));
        assert!(Weapon::ALL.into_iter().all(|weapon| progress.has_weapon(weapon)));
    }
}
