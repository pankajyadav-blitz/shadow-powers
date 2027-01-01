//! Steps, cloth and the air of every arena.

use super::damage::{bubbles, crackle};
use super::tape::{BELL, Band, GLASS, Grains, RATE, Tape, WOOD, along, samples_in, steady, struck, swell};
use super::weapons::whoosh;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Floor {
    Stone,
    Sand,
    Snow,
    Wood,
    Moss,
    Wet,
}

impl Floor {
    #[cfg(test)]
    pub const ALL: [Self; 6] = [Self::Stone, Self::Sand, Self::Snow, Self::Wood, Self::Moss, Self::Wet];

    /// How much a falling weapon rings on it.
    pub fn hardness(self) -> f32 {
        match self {
            Self::Stone => 1.0,
            Self::Wet => 0.9,
            Self::Wood => 0.65,
            Self::Moss => 0.3,
            Self::Sand => 0.15,
            Self::Snow => 0.08,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ambience {
    NightTemple,
    Lava,
    SnowWind,
    HighMountain,
    Sea,
    EveningField,
    Desert,
    Jungle,
    Storm,
    River,
    Bamboo,
    Cave,
}

impl Ambience {
    #[cfg(test)]
    pub const ALL: [Self; 12] = [
        Self::NightTemple,
        Self::Lava,
        Self::SnowWind,
        Self::HighMountain,
        Self::Sea,
        Self::EveningField,
        Self::Desert,
        Self::Jungle,
        Self::Storm,
        Self::River,
        Self::Bamboo,
        Self::Cave,
    ];

    /// Arenas are told apart by a word in their name, so new ones find their sound too.
    pub fn of_arena(name: &str) -> Self {
        let name = name.to_lowercase();
        let words = [
            ("volcano", Self::Lava),
            ("snow", Self::SnowWind),
            ("himalaya", Self::HighMountain),
            ("coast", Self::Sea),
            ("battlefield", Self::EveningField),
            ("desert", Self::Desert),
            ("jungle", Self::Jungle),
            ("storm", Self::Storm),
            ("ghat", Self::River),
            ("varanasi", Self::River),
            ("bamboo", Self::Bamboo),
            ("cave", Self::Cave),
            ("crystal", Self::Cave),
        ];
        words.into_iter().find(|(word, _)| name.contains(word)).map_or(Self::NightTemple, |(_, ambience)| ambience)
    }

    pub fn floor(self) -> Floor {
        match self {
            Self::NightTemple | Self::Lava | Self::Sea | Self::EveningField | Self::River | Self::Cave => Floor::Stone,
            Self::SnowWind | Self::HighMountain => Floor::Snow,
            Self::Desert => Floor::Sand,
            Self::Jungle => Floor::Moss,
            Self::Storm => Floor::Wet,
            Self::Bamboo => Floor::Wood,
        }
    }

    /// How long the place answers, in seconds, and how loud.
    pub fn echo(self) -> (f32, f32) {
        match self {
            Self::Cave => (2.6, 0.34),
            Self::NightTemple | Self::Lava => (1.5, 0.2),
            Self::Storm | Self::River => (1.2, 0.16),
            Self::HighMountain | Self::SnowWind => (1.8, 0.12),
            Self::Jungle | Self::Bamboo => (0.7, 0.12),
            Self::Sea | Self::EveningField | Self::Desert => (0.9, 0.09),
        }
    }
}

/// What the ground itself says under a foot, a body or a weapon.
pub fn step_on(tape: &mut Tape, floor: Floor, start: f32, volume: f32) {
    let grains = |per_second: f32, seconds: f32, lowest_hertz: f32, highest_hertz: f32, length_seconds: f32| Grains {
        start_seconds: start,
        seconds,
        per_second,
        lowest_hertz,
        highest_hertz,
        length_seconds,
        volume,
        tone_share: 0.0,
    };
    match floor {
        Floor::Stone => {
            tape.hiss(struck(volume * 0.6, 0.03).at(start), 2300.0, 900.0, Band::Around(1.2));
            tape.scatter(grains(160.0, 0.07, 2400.0, 5200.0, 0.004));
        }
        Floor::Sand => {
            tape.hiss(swell(volume * 0.5, 0.03, 0.14).at(start), 2900.0, 1700.0, Band::Around(0.8));
            tape.scatter(grains(500.0, 0.12, 2600.0, 7000.0, 0.003));
        }
        Floor::Snow => {
            // Snow squeaks while it is pressed together.
            tape.scatter(grains(420.0, 0.13, 900.0, 3400.0, 0.006));
            tape.hiss(swell(volume * 0.5, 0.05, 0.15).at(start), 1300.0, 2100.0, Band::Around(2.6));
        }
        Floor::Wood => {
            let hertz = tape.between(170.0, 230.0);
            tape.ring(WOOD, hertz, 0.14, volume * 0.9, start);
            tape.hiss(struck(volume * 0.3, 0.03).at(start), 1400.0, 700.0, Band::Around(1.2));
        }
        Floor::Moss => {
            tape.hiss(swell(volume * 0.7, 0.012, 0.1).at(start), 700.0, 380.0, Band::Around(1.0));
            tape.scatter(grains(130.0, 0.1, 1500.0, 4200.0, 0.006));
        }
        Floor::Wet => {
            tape.hiss(struck(volume * 0.5, 0.05).at(start), 1900.0, 700.0, Band::Around(1.0));
            tape.hiss(swell(volume * 0.5, 0.03, 0.13).at(start + 0.01), 2600.0, 4800.0, Band::Around(1.1));
            bubbles(tape, start + 0.01, 0.1, 40.0, volume * 0.35);
        }
    }
}

pub fn footstep_sound(floor: Floor, variant: u8) -> Tape {
    let mut tape = Tape::new(50_000 + floor as u64 * 16 + u64::from(variant));
    let pitch = tape.between(0.88, 1.12);
    tape.thump(struck(0.6, 0.08).rising(0.003), 140.0 * pitch, 66.0 * pitch, 0.015);
    step_on(&mut tape, floor, 0.0, 0.6);
    // The ball of the foot comes after the heel.
    step_on(&mut tape, floor, 0.05 * pitch, 0.35);
    tape
}

pub fn cloth_sound(variant: u8) -> Tape {
    let mut tape = Tape::new(50_200 + u64::from(variant));
    let pitch = tape.between(0.85, 1.2);
    tape.hiss(swell(0.6, 0.05, 0.16), 900.0 * pitch, 2400.0 * pitch, Band::Around(0.8));
    tape.hiss(swell(0.4, 0.03, 0.09).at(0.07), 2600.0 * pitch, 1300.0 * pitch, Band::Around(1.0));
    tape
}

pub fn jump_sound() -> Tape {
    let mut tape = Tape::new(50_300);
    whoosh(&mut tape, 0.0, 0.24, (240.0, 800.0), 1.1, 1.0);
    tape.hiss(swell(0.4, 0.05, 0.14), 1200.0, 2600.0, Band::Around(0.8));
    tape
}

pub fn dodge_sound(variant: u8) -> Tape {
    let mut tape = Tape::new(50_310 + u64::from(variant));
    let pitch = tape.between(0.9, 1.1);
    whoosh(&mut tape, 0.0, 0.26, (420.0 * pitch, 1900.0 * pitch), 1.3, 1.0);
    tape.hiss(swell(0.5, 0.07, 0.2), 1800.0, 3200.0, Band::Around(0.7));
    tape
}

pub fn grab_sound() -> Tape {
    let mut tape = Tape::new(50_320);
    tape.hiss(struck(1.0, 0.07), 1000.0, 320.0, Band::Around(0.9));
    tape.thump(struck(0.7, 0.1), 180.0, 82.0, 0.016);
    tape.hiss(swell(0.5, 0.05, 0.2).at(0.04), 1500.0, 2700.0, Band::Around(0.8));
    tape
}

const LOOP_SECONDS: f32 = 24.0;
pub const LOOP_OVERLAP_SECONDS: f32 = 3.0;
const WHOLE_SECONDS: f32 = LOOP_SECONDS + LOOP_OVERLAP_SECONDS;

/// Air that never stands still: pitch and strength wander between the given bounds.
fn wandering_wind(tape: &mut Tape, hertz: (f32, f32), sharpness: f32, volume: (f32, f32), changes: usize) {
    let points = |tape: &mut Tape, (lowest, highest): (f32, f32)| -> Vec<(f32, f32)> {
        (0..=changes).map(|index| (index as f32 / changes as f32, tape.between(lowest, highest))).collect()
    };
    let pitches = points(tape, hertz);
    let strengths = points(tape, volume);
    let mut wind = Tape::new(tape.between(1.0, 1e6) as u64);
    wind.moving_hiss(steady(1.0, WHOLE_SECONDS), &pitches, Band::Around(sharpness));
    let length = wind.samples.len() as f32;
    let mut strength = 0.0;
    for (index, sample) in wind.samples.iter_mut().enumerate() {
        if index % 64 == 0 {
            strength = along(&strengths, index as f32 / length);
        }
        *sample *= strength;
    }
    // Bells, birds and drops have to come through it.
    tape.mix(&wind, 0.0, 0.4);
}

/// A short song made of quick slides between pitches.
fn bird(tape: &mut Tape, start: f32, notes: &[(f32, f32, f32)], volume: f32) {
    let mut at = start;
    for &(from_hertz, to_hertz, seconds) in notes {
        tape.tone(swell(volume, seconds * 0.3, seconds).at(at), from_hertz, to_hertz);
        tape.tone(swell(volume * 0.2, seconds * 0.3, seconds).at(at), from_hertz * 2.0, to_hertz * 2.0);
        at += seconds * 1.35;
    }
}

fn crickets(tape: &mut Tape, hertz: f32, chirps_per_second: f32, volume: f32) {
    let mut song = Tape::new(hertz as u64);
    let (mut turn, mut wing) = (0.0f32, 0.0f32);
    song.add(steady(1.0, WHOLE_SECONDS), |_, _, age_seconds| {
        turn = (turn + hertz / RATE).fract();
        wing = (wing + 58.0 / RATE).fract();
        let chirp = ((age_seconds * chirps_per_second).fract() * 2.2).min(1.0);
        (turn * std::f32::consts::TAU).sin() * (wing * std::f32::consts::PI).sin().powi(2) * (chirp * std::f32::consts::PI).sin()
    });
    tape.mix(&song, 0.0, volume);
}

fn far_bell(tape: &mut Tape, start: f32, hertz: f32, volume: f32) {
    tape.ring(BELL, hertz, 6.0, volume, start);
}

pub fn ambience_sound(ambience: Ambience) -> Tape {
    let mut tape = Tape::silent(51_000 + ambience as u64, WHOLE_SECONDS);
    match ambience {
        Ambience::NightTemple => {
            wandering_wind(&mut tape, (150.0, 420.0), 1.4, (0.15, 0.5), 9);
            wandering_wind(&mut tape, (1400.0, 2600.0), 0.8, (0.01, 0.07), 11);
            crickets(&mut tape, 4150.0, 1.9, 0.012);
            far_bell(&mut tape, 6.0, 147.0, 0.12);
            far_bell(&mut tape, 17.5, 147.0, 0.08);
        }
        Ambience::Lava => {
            wandering_wind(&mut tape, (55.0, 120.0), 0.8, (0.6, 1.0), 12);
            wandering_wind(&mut tape, (280.0, 620.0), 0.8, (0.08, 0.25), 14);
            crackle(&mut tape, 0.0, WHOLE_SECONDS, 16.0, 0.35);
            for _ in 0..26 {
                let start = tape.between(0.0, WHOLE_SECONDS - 0.4);
                let hertz = tape.between(60.0, 130.0);
                tape.tone(struck(0.5, 0.22).at(start).rising(0.03), hertz, hertz * 2.1);
            }
        }
        Ambience::SnowWind => {
            wandering_wind(&mut tape, (260.0, 700.0), 2.2, (0.15, 0.7), 10);
            wandering_wind(&mut tape, (620.0, 1250.0), 13.0, (0.0, 0.22), 12);
            wandering_wind(&mut tape, (2400.0, 4200.0), 0.8, (0.02, 0.09), 14);
        }
        Ambience::HighMountain => {
            wandering_wind(&mut tape, (190.0, 560.0), 1.3, (0.2, 0.7), 8);
            wandering_wind(&mut tape, (900.0, 1700.0), 2.5, (0.01, 0.1), 12);
            for start in [3.5, 9.0, 15.2, 21.0] {
                // Prayer flags snap in the wind.
                for beat in 0..9 {
                    let at = start + beat as f32 * 0.085 + tape.between(0.0, 0.03);
                    let volume = tape.between(0.05, 0.16);
                    tape.hiss(swell(volume, 0.02, 0.07).at(at), 1100.0, 500.0, Band::Around(0.9));
                }
            }
            for (start, hertz) in [(6.5, 1180.0), (7.1, 1320.0), (19.0, 1180.0)] {
                tape.ring(BELL, hertz, 1.8, 0.025, start);
            }
        }
        Ambience::Sea => {
            for (start, length, volume) in [(-2.0, 9.0, 0.9), (5.0, 9.5, 1.0), (12.0, 9.0, 0.8), (18.5, 8.5, 0.95)] {
                let begin = f32::max(start, 0.0);
                tape.moving_hiss(swell(volume, length * 0.45, length).at(begin), &[(0.0, 260.0), (0.45, 1500.0), (1.0, 380.0)], Band::Low);
                tape.hiss(swell(volume * 0.22, length * 0.3, length * 0.6).at(begin + length * 0.35), 2600.0, 4600.0, Band::Around(0.7));
            }
            wandering_wind(&mut tape, (120.0, 300.0), 0.9, (0.25, 0.5), 8);
            for (start, volume) in [(4.0, 0.02), (4.7, 0.028), (16.4, 0.02)] {
                bird(&mut tape, start, &[(1500.0, 1950.0, 0.12), (1950.0, 1250.0, 0.35)], volume);
            }
        }
        Ambience::EveningField => {
            wandering_wind(&mut tape, (170.0, 480.0), 1.1, (0.15, 0.45), 8);
            wandering_wind(&mut tape, (2200.0, 3800.0), 0.7, (0.02, 0.08), 12);
            crickets(&mut tape, 3650.0, 2.7, 0.022);
            crickets(&mut tape, 4720.0, 1.3, 0.012);
            crackle(&mut tape, 0.0, WHOLE_SECONDS, 5.0, 0.12);
            bird(&mut tape, 8.5, &[(2300.0, 2700.0, 0.09), (2700.0, 2200.0, 0.1), (2350.0, 2750.0, 0.09)], 0.018);
        }
        Ambience::Desert => {
            wandering_wind(&mut tape, (210.0, 640.0), 1.6, (0.15, 0.8), 9);
            wandering_wind(&mut tape, (2800.0, 5200.0), 0.7, (0.03, 0.2), 9);
            wandering_wind(&mut tape, (700.0, 1050.0), 9.0, (0.0, 0.1), 11);
        }
        Ambience::Jungle => {
            wandering_wind(&mut tape, (300.0, 700.0), 0.8, (0.08, 0.22), 8);
            crickets(&mut tape, 4300.0, 4.3, 0.03);
            crickets(&mut tape, 5350.0, 2.1, 0.022);
            crickets(&mut tape, 2950.0, 0.8, 0.014);
            for _ in 0..7 {
                let start = tape.between(0.3, WHOLE_SECONDS - 2.0);
                let hertz = tape.between(1500.0, 3100.0);
                let volume = tape.between(0.02, 0.055);
                let notes = [(hertz, hertz * 1.25, 0.08), (hertz * 1.3, hertz * 0.95, 0.12), (hertz, hertz * 1.3, 0.07), (hertz * 1.25, hertz * 1.1, 0.16)];
                bird(&mut tape, start, &notes, volume);
            }
            for start in [2.2, 2.75, 11.4, 11.9, 12.5, 20.3] {
                tape.hiss(swell(0.16, 0.03, 0.16).at(start), 420.0, 330.0, Band::Around(7.0));
            }
        }
        Ambience::Storm => {
            wandering_wind(&mut tape, (1500.0, 2600.0), 0.6, (0.55, 0.8), 12);
            wandering_wind(&mut tape, (160.0, 420.0), 1.0, (0.2, 0.6), 9);
            tape.scatter(Grains {
                start_seconds: 0.0,
                seconds: WHOLE_SECONDS,
                per_second: 190.0,
                lowest_hertz: 1400.0,
                highest_hertz: 6500.0,
                length_seconds: 0.006,
                volume: 0.5,
                tone_share: 0.0,
            });
            for (start, volume) in [(4.5, 1.5), (16.0, 1.1)] {
                for roll in 0..7 {
                    let at = start + roll as f32 * 0.42 + tape.between(0.0, 0.2);
                    let strength = volume * (1.0 - roll as f32 * 0.12);
                    tape.hiss(swell(strength, 0.16, 1.1).at(at), 190.0, 75.0, Band::Low);
                }
            }
        }
        Ambience::River => {
            wandering_wind(&mut tape, (320.0, 620.0), 0.8, (0.25, 0.5), 20);
            wandering_wind(&mut tape, (1300.0, 2300.0), 0.9, (0.04, 0.14), 24);
            bubbles(&mut tape, 0.0, WHOLE_SECONDS - 0.2, 5.0, 0.07);
            for (start, hertz, volume) in [(2.0, 523.0, 0.05), (2.9, 523.0, 0.04), (3.8, 523.0, 0.045), (13.0, 196.0, 0.09), (20.5, 392.0, 0.035), (21.3, 392.0, 0.03)] {
                far_bell(&mut tape, start, hertz, volume);
            }
            crickets(&mut tape, 3900.0, 1.6, 0.01);
        }
        Ambience::Bamboo => {
            wandering_wind(&mut tape, (1700.0, 3600.0), 0.7, (0.05, 0.4), 9);
            wandering_wind(&mut tape, (240.0, 520.0), 1.0, (0.1, 0.35), 9);
            for (start, hertz) in [(2.5, 310.0), (2.95, 365.0), (8.1, 290.0), (13.6, 410.0), (13.8, 330.0), (19.4, 300.0), (20.2, 380.0)] {
                let volume = tape.between(0.14, 0.34);
                tape.ring(WOOD, hertz, 0.35, volume, start);
            }
            for start in [5.6, 16.5] {
                // Two stems rub against each other.
                for slip in 0..16 {
                    let at = start + slip as f32 * 0.055 + tape.between(0.0, 0.02);
                    let hertz = 520.0 + slip as f32 * 14.0;
                    tape.hiss(struck(0.1, 0.03).at(at), hertz, hertz * 0.92, Band::Around(9.0));
                }
            }
        }
        Ambience::Cave => {
            wandering_wind(&mut tape, (90.0, 180.0), 1.6, (0.3, 0.6), 8);
            for (hertz, volume) in [(220.0, 0.012), (331.0, 0.009), (441.5, 0.006)] {
                tape.tone(steady(volume, WHOLE_SECONDS), hertz, hertz * 1.003);
            }
            for _ in 0..17 {
                let start = tape.between(0.0, WHOLE_SECONDS - 1.5);
                let hertz = tape.between(700.0, 1700.0);
                let volume = tape.between(0.08, 0.3);
                for (gap, share) in [(0.0, 1.0), (0.19, 0.35), (0.37, 0.17), (0.61, 0.08)] {
                    tape.tone(struck(volume * share, 0.06).at(start + gap), hertz, hertz * 1.5);
                }
            }
            for start in [7.0, 18.2] {
                tape.ring(GLASS, 1318.0, 3.0, 0.03, start);
            }
        }
    }
    tape.samples.truncate(samples_in(WHOLE_SECONDS));
    tape
}
