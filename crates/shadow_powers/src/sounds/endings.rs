//! The final blow, the fall of a body and its weapon, and what is played for the winner and the loser.

use super::elements::big_drum;
use super::life::{Floor, step_on};
use super::music::{Note, pluck};
use super::recordings::lay_over;
use super::tape::{BELL, Band, Grains, Tape, struck, swell};
use super::weapons::{crunch, drop_on, squelch};
use fight_core::Weapon;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phrase {
    RoundBegins,
    FightBegins,
    RoundWon,
    RoundLost,
    MatchWon,
    MatchLost,
}

impl Phrase {
    pub const ALL: [Self; 6] = [Self::RoundBegins, Self::FightBegins, Self::RoundWon, Self::RoundLost, Self::MatchWon, Self::MatchLost];
}

/// Deep enough to feel, with enough above it for small speakers.
pub fn final_blow_sound() -> Tape {
    let mut tape = Tape::new(40_000);
    tape.hiss(struck(1.2, 0.05), 3200.0, 900.0, Band::Around(0.8));
    crunch(&mut tape, 0.0, 1.6);
    lay_over(&mut tape, "blows/final_0", 1.0);
    squelch(&mut tape, 0.01, 0.16, 0.9);
    tape.thump(struck(1.6, 0.9), 165.0, 41.0, 0.06);
    tape.thump(struck(0.9, 0.5), 330.0, 82.0, 0.045);
    tape.hiss(struck(1.1, 0.5), 620.0, 60.0, Band::Low);
    tape.drive(2.0);
    let (volume, seconds) = (tape.peak(), 2.6);
    // The ears ring after it.
    for (hertz, share) in [(1310.0, 0.05), (1966.0, 0.035), (2637.0, 0.02)] {
        tape.tone(swell(volume * share, 0.25, seconds).at(0.08), hertz, hertz * 0.998);
    }
    tape.ring(BELL, 73.4, 3.0, volume * 0.35, 0.0);
    tape
}

pub fn heartbeat_sound() -> Tape {
    let mut tape = Tape::new(40_100);
    for (start, volume) in [(0.0, 1.0), (0.19, 0.7)] {
        tape.thump(struck(volume, 0.2).at(start).rising(0.008), 96.0, 47.0, 0.05);
        tape.thump(struck(volume * 0.35, 0.1).at(start).rising(0.006), 190.0, 110.0, 0.03);
    }
    tape.drive(1.8);
    tape.filter(420.0, Band::Low);
    tape
}

pub fn body_fall_sound(floor: Floor, variant: u8) -> Tape {
    let mut tape = Tape::new(40_200 + floor as u64 * 8 + u64::from(variant));
    // Hips first, then the back, then an arm.
    for (start, volume, hertz) in [(0.0, 1.0, 120.0), (0.07, 0.75, 155.0), (0.19, 0.32, 210.0)] {
        tape.thump(struck(volume, 0.24).at(start), hertz, hertz * 0.38, 0.03);
        tape.hiss(struck(volume * 0.8, 0.12).at(start), 700.0, 150.0, Band::Low);
        tape.hiss(struck(volume * 0.4, 0.05).at(start), 1400.0, 600.0, Band::Around(0.9));
        step_on(&mut tape, floor, start, volume);
    }
    lay_over(&mut tape, &format!("blows/fall_{variant}"), 0.8);
    tape.hiss(swell(0.13, 0.06, 0.3).at(0.08), 2200.0, 900.0, Band::Around(0.8));
    tape
}

pub fn weapon_drop_sound(weapon: Weapon, floor: Floor) -> Tape {
    let mut tape = Tape::new(40_300 + weapon as u64 * 8 + floor as u64);
    drop_on(&mut tape, weapon, floor.hardness());
    step_on(&mut tape, floor, 0.0, 0.5);
    tape
}

pub fn phrase_sound(phrase: Phrase) -> Tape {
    let mut tape = Tape::new(41_000 + phrase as u64);
    match phrase {
        Phrase::RoundBegins => {
            tape.ring(BELL, 98.0, 3.2, 1.0, 0.0);
            tape.ring(BELL, 147.0, 2.4, 0.4, 0.01);
            tape.hiss(struck(0.35, 0.3), 1800.0, 300.0, Band::Low);
        }
        Phrase::FightBegins => {
            big_drum(&mut tape, 0.0, 66.0, 1.0);
            big_drum(&mut tape, 0.13, 58.0, 1.0);
            tape.hiss(struck(0.3, 0.2).at(0.13), 5200.0, 2600.0, Band::Around(0.8));
        }
        Phrase::RoundWon => {
            big_drum(&mut tape, 0.0, 62.0, 0.6);
            for (start, note) in [(0.0, Note::D), (0.16, Note::F), (0.32, Note::A), (0.52, Note::HighD)] {
                pluck(&mut tape, start, note.hertz(1), 1.3, 0.5);
            }
            tape.ring(BELL, Note::HighD.hertz(1), 1.6, 0.3, 0.52);
        }
        Phrase::RoundLost => {
            big_drum(&mut tape, 0.0, 52.0, 0.5);
            for (start, note) in [(0.0, Note::A), (0.24, Note::F), (0.5, Note::E), (0.82, Note::D)] {
                pluck(&mut tape, start, note.hertz(0), 1.5, 0.5);
            }
        }
        Phrase::MatchWon => {
            for (start, hertz, volume) in [(0.0, 62.0, 0.8), (0.18, 66.0, 0.5), (0.36, 62.0, 0.7), (0.72, 55.0, 1.0), (1.44, 55.0, 1.0)] {
                big_drum(&mut tape, start, hertz, volume * 0.8);
            }
            for (start, note, octave) in [(0.0, Note::D, 1), (0.18, Note::F, 1), (0.36, Note::G, 1), (0.54, Note::A, 1), (0.72, Note::C, 1), (0.9, Note::A, 1), (1.08, Note::C, 1), (1.44, Note::HighD, 1)] {
                pluck(&mut tape, start, note.hertz(octave), 1.8, 0.5);
                pluck(&mut tape, start, note.hertz(octave - 1), 1.8, 0.28);
            }
            for (ratio, share) in [(1.0, 1.0), (1.5, 0.7), (2.0, 0.55), (3.0, 0.3)] {
                tape.tone(swell(0.2 * share, 0.6, 2.6).at(0.72), 146.8 * ratio, 146.8 * ratio);
            }
            tape.ring(BELL, 293.7, 3.0, 0.5, 1.44);
        }
        Phrase::MatchLost => {
            tape.ring(BELL, 73.4, 3.6, 0.9, 0.0);
            for (start, note) in [(0.35, Note::A), (0.85, Note::G), (1.3, Note::F), (1.95, Note::D)] {
                pluck(&mut tape, start, note.hertz(0), 2.0, 0.55);
            }
            for hertz in [73.4, 110.0, 146.8] {
                tape.tone(swell(0.22, 1.2, 3.4).at(0.2), hertz, hertz * 0.997);
            }
            tape.scatter(Grains {
                start_seconds: 0.4,
                seconds: 2.4,
                per_second: 9.0,
                lowest_hertz: 300.0,
                highest_hertz: 900.0,
                length_seconds: 0.05,
                volume: 0.05,
                tone_share: 0.0,
            });
        }
    }
    tape
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuSound {
    Move,
    Pick,
    Back,
}

pub fn menu_sound(sound: MenuSound) -> Tape {
    let mut tape = Tape::new(42_000 + sound as u64);
    match sound {
        MenuSound::Move => {
            tape.ping(587.0, 0.09, 0.5, 0.0);
            tape.hiss(struck(0.35, 0.02), 2400.0, 1200.0, Band::Around(1.5));
        }
        MenuSound::Pick => {
            pluck(&mut tape, 0.0, Note::D.hertz(1), 0.5, 0.6);
            pluck(&mut tape, 0.06, Note::A.hertz(1), 0.6, 0.6);
            tape.thump(struck(0.5, 0.12), 180.0, 74.0, 0.02);
        }
        MenuSound::Back => {
            pluck(&mut tape, 0.0, Note::A.hertz(0), 0.35, 0.6);
            pluck(&mut tape, 0.06, Note::D.hertz(0), 0.45, 0.6);
        }
    }
    tape
}
