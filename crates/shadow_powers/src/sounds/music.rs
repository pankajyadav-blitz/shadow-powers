//! Drums, a low drone and a plucked string: quiet in the menus, and in a fight a second layer that grows with the danger.

use super::elements::big_drum;
use super::tape::{Band, RATE, SKIN, Tape, WOOD, samples_in, steady, struck, swell};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Music {
    Menu,
    Fight,
    /// Played over the other fight music, in step with it.
    Danger,
}

impl Music {
    #[cfg(test)]
    pub const ALL: [Self; 3] = [Self::Menu, Self::Fight, Self::Danger];

    pub fn seconds(self) -> f32 {
        let (bars, beat_seconds) = match self {
            Self::Menu => (12, MENU_BEAT_SECONDS),
            Self::Fight | Self::Danger => (FIGHT_BARS, FIGHT_BEAT_SECONDS),
        };
        bars as f32 * 4.0 * beat_seconds
    }
}

const MENU_BEAT_SECONDS: f32 = 60.0 / 66.0;
const FIGHT_BEAT_SECONDS: f32 = 60.0 / 96.0;
const FIGHT_BARS: usize = 16;

#[derive(Clone, Copy)]
pub enum Note {
    D,
    E,
    F,
    G,
    A,
    C,
    HighD,
}

impl Note {
    /// Octave 0 starts at the D below the middle of a piano.
    pub fn hertz(self, octave: i32) -> f32 {
        let steps = match self {
            Self::D => 0.0,
            Self::E => 1.0,
            Self::F => 3.0,
            Self::G => 5.0,
            Self::A => 7.0,
            Self::C => 10.0,
            Self::HighD => 12.0,
        };
        146.83 * (octave as f32 + steps / 12.0).exp2()
    }
}

/// A string under tension: noise that goes round and gets duller every time.
pub fn pluck(tape: &mut Tape, start: f32, hertz: f32, seconds: f32, volume: f32) {
    let round = RATE / hertz - 0.5;
    let (length, share) = (round as usize, round.fract());
    let mut string: Vec<f32> = Vec::with_capacity(length + 2);
    let mut dull = 0.0;
    for _ in 0..length + 2 {
        dull += (tape.white() - dull) * 0.45;
        string.push(dull);
    }
    let middle = string.iter().sum::<f32>() / string.len() as f32;
    string.iter_mut().for_each(|sample| *sample -= middle);
    let keep = (-6.9 / (seconds * hertz)).exp();
    let (mut place, mut last) = (0usize, 0.0f32);
    let size = string.len();
    tape.add(struck(volume * 2.2, seconds).at(start).rising(0.002), |_, _, _| {
        // The delay is between two samples, or the string would be out of tune.
        let near = string[(place + size - length) % size];
        let far = string[(place + size - length - 1) % size];
        let now = near * (1.0 - share) + far * share;
        let bent = (now + last) * 0.5 * keep;
        last = now;
        string[place] = bent;
        place = (place + 1) % size;
        now
    });
}

/// Every tone fits a whole number of waves into the loop, so the end meets the start.
fn drone(tape: &mut Tape, seconds: f32, tones: &[(f32, f32)], waves_of_loudness: f32) {
    for (number, &(hertz, volume)) in tones.iter().enumerate() {
        let fitting = (hertz * seconds).round() / seconds;
        let turns = (waves_of_loudness + number as f32).round();
        let phase = tape.chance();
        let volume = steady(volume, seconds);
        tape.add(volume, |_, share, age_seconds| {
            let wave = ((age_seconds * fitting).fract() * TAU).sin();
            wave * (0.62 + 0.38 * ((share * turns + phase) * TAU).sin())
        });
    }
}

fn menu_music(tape: &mut Tape, seconds: f32) {
    drone(
        tape,
        seconds,
        &[(73.4, 0.07), (110.0, 0.055), (146.8, 0.05), (147.3, 0.045), (220.2, 0.034), (293.7, 0.024), (440.5, 0.012), (587.0, 0.006)],
        2.0,
    );
    for bar in 0..12 {
        let start = bar as f32 * 4.0 * MENU_BEAT_SECONDS;
        big_drum(tape, start, 58.0, 0.2);
        if bar % 2 == 1 {
            big_drum(tape, start + 2.5 * MENU_BEAT_SECONDS, 64.0, 0.1);
            big_drum(tape, start + 3.0 * MENU_BEAT_SECONDS, 58.0, 0.14);
        }
        if bar % 4 == 3 {
            tape.ring(WOOD, 690.0, 0.12, 0.05, start + 3.5 * MENU_BEAT_SECONDS);
        }
    }
    let melody: [(f32, Note, i32, f32); 21] = [
        (4.0, Note::A, 0, 0.2),
        (6.0, Note::D, 1, 0.24),
        (7.0, Note::F, 1, 0.18),
        (8.0, Note::E, 1, 0.22),
        (10.0, Note::D, 1, 0.18),
        (14.0, Note::C, 0, 0.16),
        (15.0, Note::A, 0, 0.2),
        (20.0, Note::D, 1, 0.22),
        (21.5, Note::F, 1, 0.16),
        (22.0, Note::G, 1, 0.22),
        (24.0, Note::A, 1, 0.24),
        (26.5, Note::G, 1, 0.14),
        (27.0, Note::F, 1, 0.18),
        (28.0, Note::D, 1, 0.22),
        (32.0, Note::F, 0, 0.18),
        (33.0, Note::G, 0, 0.16),
        (34.0, Note::A, 0, 0.22),
        (38.0, Note::E, 1, 0.16),
        (39.0, Note::F, 1, 0.14),
        (40.0, Note::D, 1, 0.22),
        (44.0, Note::D, 0, 0.2),
    ];
    for (beat, note, octave, volume) in melody {
        pluck(tape, beat * MENU_BEAT_SECONDS, note.hertz(octave), 3.2, volume * 0.8);
    }
}

fn fight_music(tape: &mut Tape, seconds: f32) {
    drone(tape, seconds, &[(36.7, 0.05), (73.4, 0.09), (110.0, 0.055), (146.8, 0.05), (155.6, 0.018), (220.0, 0.026), (293.7, 0.016), (440.2, 0.007)], 3.0);
    for bar in 0..FIGHT_BARS {
        let start = bar as f32 * 4.0 * FIGHT_BEAT_SECONDS;
        for (beat, hertz, volume) in [(0.0, 56.0, 0.3), (1.5, 72.0, 0.13), (2.0, 62.0, 0.2), (3.5, 72.0, 0.12)] {
            big_drum(tape, start + beat * FIGHT_BEAT_SECONDS, hertz, volume);
        }
        if bar % 4 == 3 {
            for (beat, volume) in [(2.5, 0.12), (2.75, 0.14), (3.0, 0.18), (3.25, 0.2)] {
                big_drum(tape, start + beat * FIGHT_BEAT_SECONDS, 84.0, volume);
            }
        }
        if bar % 8 == 4 {
            pluck(tape, start, Note::D.hertz(0), 3.0, 0.14);
            pluck(tape, start + 2.0 * FIGHT_BEAT_SECONDS, Note::E.hertz(0), 2.4, 0.12);
        }
    }
}

/// A bow pressed hard on a low string, one short stroke.
fn low_stroke(tape: &mut Tape, start: f32, hertz: f32, seconds: f32, volume: f32) {
    let mut turn = 0.0f32;
    let mut stroke = Tape::new(samples_in(start) as u64);
    stroke.add(swell(1.0, 0.03, seconds), |stroke, _, _| {
        turn = (turn + hertz / RATE).fract();
        1.0 - 2.0 * turn + stroke.white() * 0.12
    });
    stroke.filter(850.0, Band::Low);
    tape.mix(&stroke, start, volume);
}

fn danger_music(tape: &mut Tape) {
    for bar in 0..FIGHT_BARS {
        let start = bar as f32 * 4.0 * FIGHT_BEAT_SECONDS;
        let low = match bar % 8 {
            4 | 5 => Note::F.hertz(-1),
            6 => Note::G.hertz(-1),
            7 => Note::E.hertz(-1),
            _ => Note::D.hertz(-1),
        };
        for half in 0..8 {
            let at = start + half as f32 * 0.5 * FIGHT_BEAT_SECONDS;
            let accent = [1.0, 0.55, 0.7, 0.9, 0.6, 0.55, 0.9, 0.65][half];
            low_stroke(tape, at, low, 0.25, 0.2 * accent);
            tape.ring(SKIN, 190.0, 0.13, 0.16 * accent, at);
            tape.hiss(struck(0.05 * accent, 0.05).at(at), 5200.0, 3800.0, Band::Around(1.0));
        }
        for quarter in [1, 3, 6, 7, 9, 11, 14, 15] {
            let at = start + quarter as f32 * 0.25 * FIGHT_BEAT_SECONDS;
            tape.ring(WOOD, 520.0, 0.07, 0.09, at);
        }
        for (beat, volume) in [(0.0, 0.34), (0.75, 0.2), (2.5, 0.26)] {
            big_drum(tape, start + beat * FIGHT_BEAT_SECONDS, 50.0, volume);
        }
    }
}

pub fn music_sound(music: Music) -> Tape {
    let seconds = music.seconds();
    let mut tape = Tape::silent(60_000 + music as u64, seconds);
    match music {
        Music::Menu => menu_music(&mut tape, seconds),
        Music::Fight => fight_music(&mut tape, seconds),
        Music::Danger => danger_music(&mut tape),
    }
    tape
}
