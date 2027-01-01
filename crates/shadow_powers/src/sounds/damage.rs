//! What a blow does to the body that takes it, and what goes on hurting afterwards.

use super::recordings::lay_over;
use super::tape::{BELL, Band, GLASS, Grains, PLATE, STEEL, Tape, struck, swell};
use super::weapons::{crunch, squelch, whoosh};
use fight_core::HitZone;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pain {
    Small,
    Middle,
    Big,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ailment {
    Burning,
    Frozen,
    Thawed,
    Poisoned,
    Bleeding,
    Slowed,
}

impl Ailment {
    pub const ALL: [Self; 6] = [Self::Burning, Self::Frozen, Self::Thawed, Self::Poisoned, Self::Bleeding, Self::Slowed];
}

/// The layer under every weapon: a head cracks, a body booms, legs slap, and a real blow gives all of them their weight.
pub fn body_sound(zone: HitZone, pain: Pain, variant: u8) -> Tape {
    let (size, length) = match pain {
        Pain::Small => (0.55, 0.11),
        Pain::Middle => (1.0, 0.18),
        Pain::Big => (1.7, 0.36),
    };
    let mut tape = Tape::new(12_000 + zone as u64 * 64 + pain as u64 * 16 + u64::from(variant));
    let pitch = tape.between(0.92, 1.08);
    match zone {
        HitZone::Head => {
            tape.thump(struck(0.7 * size, length), 230.0 * pitch, 88.0 * pitch, 0.014);
            tape.hiss(struck(0.9, 0.035), 2500.0 * pitch, 1100.0, Band::Around(1.3));
            tape.ping(620.0 * pitch, 0.05, 0.35 * size, 0.0);
            crunch(&mut tape, 0.0, 0.5 * size);
        }
        HitZone::Body => {
            tape.thump(struck(1.0 * size, length * 1.25), 145.0 * pitch, 54.0 * pitch, 0.024);
            tape.hiss(struck(0.8, 0.09), 850.0 * pitch, 220.0, Band::Low);
            tape.hiss(struck(0.35, 0.05), 1500.0 * pitch, 700.0, Band::Around(1.0));
        }
        HitZone::Legs => {
            tape.thump(struck(0.6 * size, length * 0.8), 180.0 * pitch, 74.0 * pitch, 0.016);
            tape.hiss(struck(1.0, 0.05), 1250.0 * pitch, 560.0, Band::Around(1.5));
            tape.hiss(struck(0.3, 0.09).at(0.03), 420.0, 240.0, Band::Around(1.2));
        }
    }
    let (recorded_zone, recorded_share) = match zone {
        HitZone::Head => ("head", 0.9),
        HitZone::Body => ("body", 1.0),
        HitZone::Legs => ("legs", 0.8),
    };
    lay_over(&mut tape, &format!("blows/{recorded_zone}_{variant}"), recorded_share);
    if pain == Pain::Big {
        lay_over(&mut tape, &format!("blows/heavy_{variant}"), 0.9);
        tape.thump(struck(1.5, 0.45), 92.0 * pitch, 36.0, 0.05);
        tape.hiss(struck(0.9, 0.22), 420.0, 70.0, Band::Low);
        tape.hiss(struck(1.1, 0.12), 640.0, 250.0, Band::Around(1.4));
        squelch(&mut tape, 0.02, 0.12, 0.5);
        tape.drive(2.0);
    }
    tape
}

pub fn kick_swing(variant: u8) -> Tape {
    let mut tape = Tape::new(13_000 + u64::from(variant));
    let pitch = tape.between(0.9, 1.1);
    whoosh(&mut tape, 0.0, 0.19, (190.0 * pitch, 720.0 * pitch), 0.9, 1.0);
    // Trousers snap at the end of a kick.
    tape.hiss(struck(0.45, 0.05).at(0.1).rising(0.006), 1900.0, 800.0, Band::Around(0.9));
    tape
}

pub fn parry_sound(variant: u8) -> Tape {
    let mut tape = Tape::new(13_100 + u64::from(variant));
    let pitch = tape.between(0.97, 1.03);
    tape.ring(STEEL, 1180.0 * pitch, 1.0, 0.5, 0.0);
    tape.ring(BELL, 1770.0 * pitch, 1.1, 0.4, 0.008);
    tape.hiss(struck(1.0, 0.03), 6000.0, 3500.0, Band::High);
    tape.hiss(swell(0.4, 0.05, 0.3).at(0.02), 3800.0, 7600.0, Band::Around(4.0));
    tape.thump(struck(0.5, 0.09), 300.0, 120.0, 0.012);
    lay_over(&mut tape, &format!("blows/clash_{variant}"), 0.6);
    tape
}

pub fn guard_break_sound() -> Tape {
    let mut tape = Tape::new(13_200);
    tape.thump(struck(1.3, 0.4), 130.0, 42.0, 0.04);
    tape.hiss(struck(1.1, 0.16), 2600.0, 300.0, Band::Around(0.7));
    tape.ring(PLATE, 290.0, 0.55, 0.6, 0.0);
    crunch(&mut tape, 0.0, 1.4);
    crunch(&mut tape, 0.07, 0.8);
    tape
}

pub fn ailment_sound(ailment: Ailment, variant: u8) -> Tape {
    let mut tape = Tape::new(13_300 + ailment as u64 * 8 + u64::from(variant));
    match ailment {
        Ailment::Burning => {
            tape.hiss(swell(0.5, 0.15, 0.8), 380.0, 900.0, Band::Low);
            crackle(&mut tape, 0.0, 0.8, 55.0, 0.8);
        }
        Ailment::Frozen => {
            tape.hiss(swell(0.25, 0.1, 0.6), 7200.0, 3600.0, Band::Around(1.2));
            for (gap, hertz) in [(0.0, 1900.0), (0.06, 2600.0), (0.1, 3300.0), (0.17, 2200.0), (0.25, 4100.0)] {
                tape.ring(GLASS, hertz, 0.3, 0.35, gap);
                tape.hiss(struck(0.5, 0.02).at(gap), 4800.0, 3000.0, Band::Around(2.0));
            }
        }
        Ailment::Thawed => shatter(&mut tape, 0.0, 0.7, 1.0),
        Ailment::Poisoned => {
            bubbles(&mut tape, 0.0, 0.7, 26.0, 0.8);
            tape.hiss(swell(0.2, 0.1, 0.6), 3800.0, 2400.0, Band::Around(1.5));
        }
        Ailment::Bleeding => {
            squelch(&mut tape, 0.0, 0.14, 0.9);
            for gap in [0.14, 0.27, 0.45] {
                let hertz = tape.between(700.0, 1100.0);
                tape.tone(struck(0.4, 0.05).at(gap), hertz, hertz * 1.7);
            }
        }
        Ailment::Slowed => {
            tape.tone(swell(0.5, 0.05, 0.55), 210.0, 74.0);
            tape.tone(swell(0.25, 0.05, 0.55), 318.0, 108.0);
            tape.hiss(swell(0.5, 0.06, 0.5), 900.0, 160.0, Band::Around(2.0));
        }
    }
    tape
}

pub fn crackle(tape: &mut Tape, start_seconds: f32, seconds: f32, per_second: f32, volume: f32) {
    for (lowest_hertz, highest_hertz, length_seconds, share) in [(900.0, 3200.0, 0.006, 1.0), (2600.0, 7000.0, 0.003, 0.8)] {
        tape.scatter(Grains {
            start_seconds,
            seconds,
            per_second: per_second * share,
            lowest_hertz,
            highest_hertz,
            length_seconds,
            volume: volume * share,
            tone_share: 0.0,
        });
    }
}

pub fn bubbles(tape: &mut Tape, start_seconds: f32, seconds: f32, per_second: f32, volume: f32) {
    for _ in 0..(seconds * per_second) as usize {
        let start = start_seconds + tape.between(0.0, seconds);
        let hertz = tape.between(260.0, 900.0);
        let length = tape.between(0.025, 0.07);
        let loudness = volume * tape.between(0.3, 1.0);
        // A bubble closes, so its tone rises.
        tape.tone(struck(loudness, length).at(start).rising(0.004), hertz, hertz * 1.8);
    }
}

pub fn shatter(tape: &mut Tape, start_seconds: f32, seconds: f32, volume: f32) {
    tape.hiss(struck(volume, 0.09).at(start_seconds), 7000.0, 2600.0, Band::High);
    for (lowest_hertz, highest_hertz, per_second) in [(1600.0, 3600.0, 50.0), (3400.0, 8200.0, 80.0)] {
        tape.scatter_shaped(
            Grains {
                start_seconds,
                seconds,
                per_second,
                lowest_hertz,
                highest_hertz,
                length_seconds: 0.1,
                volume: 0.45 * volume,
                tone_share: 0.85,
            },
            |share| (1.0 - share) * (1.0 - share),
        );
    }
    tape.ring(GLASS, 1750.0, 0.5, 0.4 * volume, start_seconds);
}

/// A blow or a power comes back to its owner.
pub fn reflect_sound() -> Tape {
    let mut tape = Tape::new(13_400);
    tape.ring(GLASS, 1320.0, 0.7, 0.6, 0.0);
    tape.ring(BELL, 990.0, 0.8, 0.4, 0.01);
    tape.tone(swell(0.35, 0.12, 0.22), 420.0, 2100.0);
    tape.hiss(swell(0.5, 0.1, 0.25), 900.0, 5200.0, Band::Around(2.0));
    tape
}
