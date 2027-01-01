//! Takes the orders to play something, chooses a variant and a place, and hands it to the mixer.

use super::cue::Cue;
use super::endings::MenuSound;
use super::library::{Library, locked};
use super::life::Ambience;
use super::mixer::{Bed, Desk, Hush, Start};
use super::music::Music;
use super::tape::decibels;
use bevy::ecs::resource::Resource;
use bevy::log::debug;
use bevy::math::Vec3;
use fight_core::random::SeededRandom;
use fight_core::{FighterName, Weapon};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const NEAR_METRES: f32 = 3.5;
const WIDEST_SIDE: f32 = 0.7;
/// What one sound may differ from the next one of its kind.
const PACE_SPREAD: f32 = 0.045;
const LEVEL_SPREAD_DECIBELS: f32 = 1.3;

/// One sound to be played; by default right here and now.
#[derive(Clone, Copy)]
pub struct Play {
    cue: Cue,
    place: Option<Vec3>,
    decibels: f32,
    pace: f32,
    after_seconds: f32,
    mouth: Option<usize>,
    is_close: bool,
}

impl Play {
    pub fn new(cue: Cue) -> Self {
        Self {
            cue,
            place: None,
            decibels: 0.0,
            pace: 1.0,
            after_seconds: 0.0,
            mouth: None,
            is_close: false,
        }
    }

    pub fn at(self, place: Vec3) -> Self {
        Self { place: Some(place), ..self }
    }

    pub fn louder(self, decibels: f32) -> Self {
        Self {
            decibels: self.decibels + decibels,
            ..self
        }
    }

    pub fn pace(self, pace: f32) -> Self {
        Self { pace, ..self }
    }

    pub fn after(self, seconds: f32) -> Self {
        Self { after_seconds: seconds, ..self }
    }

    pub fn from_mouth(self, player: usize) -> Self {
        Self { mouth: Some(player), ..self }
    }

    pub fn close(self) -> Self {
        Self { is_close: true, ..self }
    }
}

/// Where the sounds are heard: the camera.
#[derive(Clone, Copy)]
pub struct Ear {
    pub place: Vec3,
    pub right: Vec3,
}

#[derive(Clone, Copy)]
struct LastPlay {
    at_seconds: f32,
    variant: u8,
}

#[derive(Resource)]
pub struct SoundBoard {
    pub library: Library,
    pub desk: Arc<Mutex<Desk>>,
    pub ear: Ear,
    pub clock_seconds: f32,
    last_plays: HashMap<Cue, LastPlay>,
    dice: SeededRandom,
}

impl SoundBoard {
    pub fn new(library: Library) -> Self {
        Self {
            library,
            desk: Arc::default(),
            ear: Ear {
                place: Vec3::new(0.0, 1.3, 7.0),
                right: Vec3::X,
            },
            clock_seconds: 0.0,
            last_plays: HashMap::new(),
            dice: SeededRandom::new(7),
        }
    }

    fn spread(&mut self) -> f32 {
        self.dice.between(-1000, 1000) as f32 / 1000.0
    }

    pub fn happens(&mut self, chance: f32) -> bool {
        self.dice.happens((chance * 100.0) as i32)
    }

    pub fn play(&mut self, play: Play) {
        let begins_at = self.clock_seconds + play.after_seconds;
        let last = self.last_plays.get(&play.cue).copied();
        if last.is_some_and(|last| (begins_at - last.at_seconds).abs() < play.cue.shortest_gap_seconds()) {
            return;
        }
        let variants = play.cue.variants();
        let variant = match last {
            Some(last) if variants > 1 => (last.variant + self.dice.between(1, i32::from(variants) - 1) as u8) % variants,
            _ => self.dice.between(0, i32::from(variants) - 1) as u8,
        };
        let Some(clip) = self.library.find(play.cue, variant) else {
            debug!("{:?} is not ready yet", play.cue);
            return;
        };
        self.last_plays.insert(play.cue, LastPlay { at_seconds: begins_at, variant });
        let (side, farness) = match play.place {
            Some(place) => {
                let way = place - self.ear.place;
                let distance = way.length().max(0.1);
                (self.ear.right.dot(way) / distance * 1.3, distance / NEAR_METRES)
            }
            None => (0.0, 1.0),
        };
        let fainter = farness.max(0.7).powf(-0.85);
        let level = play.cue.level_decibels() + play.decibels + self.spread() * LEVEL_SPREAD_DECIBELS;
        let start = Start {
            volume: clip.volume * decibels(level) * fainter * std::f32::consts::SQRT_2,
            side: side.clamp(-WIDEST_SIDE, WIDEST_SIDE),
            clear_to_hertz: (19_000.0 / farness.max(1.0).powf(0.8)).max(2500.0),
            pace: play.pace * (1.0 + self.spread() * PACE_SPREAD),
            wait_seconds: play.after_seconds,
            mouth: play.mouth,
            is_close: play.is_close,
            cue: play.cue,
            clip,
        };
        locked(&self.desk).start(start);
    }

    #[cfg(feature = "rehearsal")]
    pub fn describe(&self) -> String {
        format!("{:.1} MB of sounds ready, {} still to be made", self.library.bytes() as f32 / 1e6, self.library.waiting_count())
    }

    pub fn play_menu(&mut self, sound: MenuSound) {
        self.play(Play::new(Cue::Menu(sound)).close());
    }

    /// The special end that the winner gives the loser; it strikes 0.42 seconds after it begins.
    pub fn play_finish(&mut self, winner: FighterName, place: Vec3) {
        self.play(Play::new(Cue::Finish(winner)).at(place).close());
    }

    pub fn hush(&self, hold_seconds: f32, release_seconds: f32) {
        locked(&self.desk).hush(Hush {
            hold_seconds,
            release_seconds,
        });
    }

    /// Loops that are heard from now on; what is missing from the list fades away.
    pub fn lay_beds(&self, beds: &[(Cue, f32)]) {
        let ready = beds
            .iter()
            .filter(|(_, share)| *share > 0.0)
            .filter_map(|(cue, share)| {
                let clip = self.library.find(*cue, 0)?;
                let volume = clip.volume * decibels(cue.level_decibels()) * share;
                Some(Bed { clip, cue: *cue, volume })
            })
            .collect();
        locked(&self.desk).lay_beds(ready);
    }
}

/// Whom and what the library has made sounds for.
#[derive(Clone, PartialEq)]
pub struct Preparation {
    pub warriors: Vec<(FighterName, Weapon)>,
    pub ambience: Ambience,
    pub is_fighting: bool,
}

impl Preparation {
    pub fn cues(&self) -> Vec<Cue> {
        let floor = self.ambience.floor();
        let mut cues = if self.is_fighting { Vec::new() } else { Cue::always() };
        cues.extend(self.warriors.iter().flat_map(|(fighter, weapon)| Cue::of_warrior(*fighter, *weapon, floor)));
        cues.extend(Cue::of_arena(self.ambience));
        cues.extend([Cue::Music(Music::Fight), Cue::Music(Music::Danger)]);
        if self.is_fighting {
            cues.extend(Cue::always());
        }
        cues
    }
}
