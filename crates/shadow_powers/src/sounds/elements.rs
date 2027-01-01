//! What the 26 fighters fight with besides weapons: every element charges, flies, strikes and ends a fight in its own way.

use super::damage::{bubbles, crackle, shatter};
use super::tape::{BELL, Band, GLASS, Grains, PLATE, RATE, SKIN, STEEL, Tape, WOOD, along, samples_in, struck, swell};
use super::weapons::{crunch, rattle_links, squelch, whip_crack, whoosh};
use fight_core::{FighterName, PowerKind, ProtectionKind, ToolKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Charge,
    Release,
    Impact,
}

pub fn owner_of(power: PowerKind) -> FighterName {
    FighterName::ALL
        .into_iter()
        .find(|fighter| fighter.power() == power || fighter.super_power() == power)
        .expect("every power belongs to a fighter")
}

/// A big low push of air and earth; most strong things end with one.
fn boom(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.thump(struck(volume, seconds).at(start), 105.0, 34.0, 0.06);
    tape.hiss(struck(volume * 0.9, seconds * 0.7).at(start), 900.0, 70.0, Band::Low);
}

fn flames(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.hiss(swell(volume, seconds * 0.18, seconds).at(start), 320.0, 1500.0, Band::Low);
    tape.hiss(swell(volume * 0.4, seconds * 0.25, seconds).at(start), 1400.0, 500.0, Band::Around(0.9));
    crackle(tape, start, seconds, 70.0, volume * 0.8);
}

fn spark(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.hiss(struck(volume, 0.035).at(start), 6500.0, 3200.0, Band::High);
    for arc in 0..(seconds * 38.0) as usize {
        let at = start + tape.between(0.0, seconds).powi(2) / seconds.max(0.01);
        let hertz = tape.between(1800.0, 6500.0);
        let share = 1.0 / (1.0 + arc as f32 * 0.07);
        tape.hiss(struck(volume * 0.7 * share, 0.014).at(at), hertz, hertz * 0.6, Band::Around(1.1));
    }
}

fn thunder(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    spark(tape, start, 0.16, volume);
    boom(tape, start + 0.02, seconds * 0.6, volume);
    for roll in 0..5 {
        let at = start + 0.12 + roll as f32 * seconds * 0.15;
        let loudness = volume * (0.7 - roll as f32 * 0.11);
        tape.hiss(swell(loudness, 0.06, seconds * 0.45).at(at), 260.0, 80.0, Band::Low);
    }
}

fn stones(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    for (lowest_hertz, highest_hertz, length_seconds) in [(140.0, 420.0, 0.05), (500.0, 1700.0, 0.02)] {
        tape.scatter_shaped(
            Grains {
                start_seconds: start,
                seconds,
                per_second: 60.0,
                lowest_hertz,
                highest_hertz,
                length_seconds,
                volume,
                tone_share: 0.25,
            },
            |share| (1.0 - share).powf(1.4),
        );
    }
}

fn gust(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    whoosh(tape, start, seconds, (280.0, 1250.0), 3.0, volume);
    whoosh(tape, start + seconds * 0.1, seconds * 0.8, (620.0, 2500.0), 5.0, volume * 0.5);
    whoosh(tape, start, seconds, (120.0, 480.0), 1.0, volume * 0.9);
}

fn water(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.moving_hiss(swell(volume, seconds * 0.35, seconds).at(start), &[(0.0, 300.0), (0.35, 2100.0), (1.0, 420.0)], Band::Low);
    tape.hiss(swell(volume * 0.45, seconds * 0.4, seconds).at(start), 2400.0, 5200.0, Band::Around(0.8));
    bubbles(tape, start + seconds * 0.2, seconds * 0.8, 32.0, volume * 0.35);
}

/// Not of this world: two low tones that rub against each other and air that runs backwards.
fn darkness(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    for (hertz, share) in [(61.0, 1.0), (65.5, 0.9), (123.0, 0.4), (184.0, 0.25)] {
        tape.tone(swell(volume * share * 0.7, seconds * 0.4, seconds).at(start), hertz * 1.5, hertz * 0.8);
    }
    tape.hiss(swell(volume * 0.9, seconds * 0.8, seconds).at(start), 240.0, 1100.0, Band::Around(3.5));
}

fn holy_light(tape: &mut Tape, start: f32, seconds: f32, hertz: f32, volume: f32) {
    for (ratio, share) in [(1.0, 1.0), (1.5, 0.7), (2.0, 0.6), (3.0, 0.35), (4.02, 0.2)] {
        tape.tone(swell(volume * share * 0.45, seconds * 0.12, seconds).at(start), hertz * ratio * 0.995, hertz * ratio);
        tape.tone(swell(volume * share * 0.3, seconds * 0.2, seconds).at(start), hertz * ratio * 1.006, hertz * ratio * 1.004);
    }
    tape.hiss(swell(volume * 0.4, seconds * 0.15, seconds * 0.7).at(start), 2200.0, 6200.0, Band::Around(1.2));
}

fn glitter(tape: &mut Tape, start: f32, seconds: f32, hertz: f32, volume: f32) {
    tape.scatter_shaped(
        Grains {
            start_seconds: start,
            seconds,
            per_second: 34.0,
            lowest_hertz: hertz,
            highest_hertz: hertz * 3.2,
            length_seconds: 0.22,
            volume: volume * 0.45,
            tone_share: 1.0,
        },
        |share| 1.0 - share * 0.8,
    );
}

/// Many light leaves in the wind.
fn leaves(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.scatter_shaped(
        Grains {
            start_seconds: start,
            seconds,
            per_second: 190.0,
            lowest_hertz: 2400.0,
            highest_hertz: 7000.0,
            length_seconds: 0.016,
            volume: volume * 0.5,
            tone_share: 0.0,
        },
        |share| (share * std::f32::consts::PI).sin(),
    );
    whoosh(tape, start, seconds, (500.0, 1700.0), 2.4, volume * 0.6);
}

pub fn big_drum(tape: &mut Tape, start: f32, hertz: f32, volume: f32) {
    tape.ring(SKIN, hertz, 0.95, volume * 0.8, start);
    tape.thump(struck(volume * 1.1, 0.42).at(start), hertz * 2.1, hertz * 0.92, 0.022);
    // The stroke of the stick and the wooden body carry the drum on small speakers.
    tape.thump(struck(volume * 0.45, 0.16).at(start), hertz * 6.0, hertz * 3.1, 0.02);
    tape.hiss(struck(volume * 0.6, 0.03).at(start), 1500.0, 500.0, Band::Around(1.0));
    tape.hiss(struck(volume * 0.4, 0.2).at(start), 320.0, 110.0, Band::Low);
}

/// A rough call, high then low.
fn caw(tape: &mut Tape, start: f32, hertz: f32, volume: f32) {
    let mut call = Tape::new(start.to_bits().into());
    let seconds = 0.24;
    let mut turn = 0.0f32;
    call.add(swell(1.0, 0.03, seconds), |call, share, _| {
        let pitch = hertz * (1.12 - 0.3 * share) * (1.0 + call.white() * 0.25);
        turn = (turn + pitch / RATE).fract();
        (1.0 - 2.0 * turn) * if turn < 0.5 { 1.0 } else { 0.4 } + call.white() * 0.5
    });
    call.resonate(1500.0, 5.0, 2.5);
    call.resonate(2400.0, 6.0, 2.0);
    call.filter(700.0, Band::High);
    let loudness = volume / call.peak().max(1e-6);
    tape.mix(&call, start, loudness);
}

fn wings(tape: &mut Tape, start: f32, beats: usize, volume: f32) {
    for beat in 0..beats {
        let at = start + beat as f32 * 0.071 + tape.between(0.0, 0.02);
        let loudness = volume * tape.between(0.5, 1.0);
        tape.hiss(swell(loudness, 0.02, 0.065).at(at), 1500.0, 520.0, Band::Around(1.0));
    }
}

fn snake_hiss(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.moving_hiss(swell(volume, seconds * 0.2, seconds).at(start), &[(0.0, 4200.0), (0.25, 6600.0), (1.0, 4800.0)], Band::Around(1.7));
}

fn rattlesnake(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    for beat in 0..(seconds * 52.0) as usize {
        let at = start + beat as f32 / 52.0;
        tape.hiss(struck(volume, 0.012).at(at), 5800.0, 4300.0, Band::Around(2.2));
    }
}

fn beast(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    let mut roar = Tape::new(606);
    let pitches = [(0.0, 92.0), (0.25, 148.0), (1.0, 64.0)];
    let mut turn = 0.0f32;
    roar.add(swell(1.0, seconds * 0.2, seconds), |roar, share, _| {
        turn = (turn + along(&pitches, share) * (1.0 + roar.white() * 0.3) / RATE).fract();
        1.0 - 2.0 * turn + roar.white() * 0.8
    });
    roar.flutter(29.0, 0.7);
    roar.resonate(430.0, 4.0, 2.5);
    roar.resonate(900.0, 5.0, 2.0);
    roar.resonate(2300.0, 5.0, 0.8);
    roar.filter(3400.0, Band::Low);
    roar.drive(2.0);
    let loudness = volume / roar.peak().max(1e-6);
    tape.mix(&roar, start, loudness);
}

/// Comes down from far up: the tone falls and grows louder.
fn falling_whistle(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    for (ratio, share) in [(1.0, 1.0), (1.51, 0.4)] {
        tape.tone(swell(volume * 0.45 * share, seconds * 0.9, seconds).at(start), 2300.0 * ratio, 620.0 * ratio);
    }
    tape.hiss(swell(volume, seconds * 0.93, seconds).at(start), 3600.0, 700.0, Band::Around(3.0));
}

fn heavy_steps(tape: &mut Tape, start: f32, count: usize, gap: f32, volume: f32) {
    for step in 0..count {
        let at = start + step as f32 * gap + tape.between(0.0, gap * 0.15);
        let loudness = volume * tape.between(0.75, 1.0);
        boom(tape, at, 0.34, loudness);
        stones(tape, at, 0.16, loudness * 0.3);
    }
}

fn palm_strike(tape: &mut Tape, start: f32, volume: f32) {
    tape.thump(struck(volume, 0.34).at(start), 170.0, 58.0, 0.03);
    tape.hiss(struck(volume * 0.8, 0.07).at(start), 1300.0, 420.0, Band::Around(0.9));
    whoosh(tape, start, 0.4, (160.0, 620.0), 1.0, volume * 0.7);
    tape.ring(BELL, 196.0, 1.5, volume * 0.4, start);
}

fn blast(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.hiss(struck(volume, 0.05).at(start), 5200.0, 1500.0, Band::High);
    tape.hiss(struck(volume * 1.6, seconds).at(start), 2800.0, 90.0, Band::Low);
    tape.thump(struck(volume * 1.4, seconds * 0.9).at(start), 120.0, 30.0, 0.07);
    stones(tape, start + 0.12, seconds, volume * 0.35);
}

/// Blood that is drawn through the air: a pulse that runs backwards.
fn blood(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    for beat in 0..3 {
        let at = start + beat as f32 * seconds * 0.28;
        tape.hiss(swell(volume, seconds * 0.24, seconds * 0.3).at(at), 260.0, 1300.0, Band::Around(2.6));
        tape.thump(struck(volume * 0.8, 0.16).at(at + seconds * 0.25), 110.0, 48.0, 0.02);
    }
    squelch(tape, start, seconds, volume * 0.8);
}

fn sand(tape: &mut Tape, start: f32, seconds: f32, volume: f32) {
    tape.hiss(swell(volume * 0.7, seconds * 0.25, seconds).at(start), 1500.0, 3800.0, Band::Around(0.7));
    tape.scatter_shaped(
        Grains {
            start_seconds: start,
            seconds,
            per_second: 420.0,
            lowest_hertz: 3000.0,
            highest_hertz: 9000.0,
            length_seconds: 0.004,
            volume: volume * 0.7,
            tone_share: 0.0,
        },
        |share| (share * std::f32::consts::PI).sin(),
    );
    whoosh(tape, start, seconds, (180.0, 620.0), 1.1, volume);
}

fn bars(tape: &mut Tape, start: f32, volume: f32) {
    for (gap, hertz) in [(0.0, 310.0), (0.055, 390.0), (0.11, 262.0), (0.17, 335.0)] {
        tape.ring(PLATE, hertz, 0.8, volume * 0.7, start + gap);
        tape.hiss(struck(volume * 0.5, 0.03).at(start + gap), 2600.0, 900.0, Band::Around(0.9));
    }
    tape.thump(struck(volume, 0.25).at(start + 0.17), 130.0, 52.0, 0.03);
}

/// Everything an element does, from a small spell to the end of a fight.
fn unleash(tape: &mut Tape, owner: FighterName, start: f32, seconds: f32, volume: f32) {
    match owner {
        FighterName::Leo => flames(tape, start, seconds, volume),
        FighterName::Kai => thunder(tape, start, seconds, volume),
        FighterName::Axel => {
            shatter(tape, start, seconds, volume);
            tape.hiss(swell(volume * 0.3, seconds * 0.3, seconds).at(start), 6400.0, 2800.0, Band::Around(1.4));
        }
        FighterName::Jonah => {
            boom(tape, start, seconds, volume);
            stones(tape, start, seconds, volume * 0.8);
        }
        FighterName::Mira => gust(tape, start, seconds, volume),
        FighterName::Kenji | FighterName::Kaal => darkness(tape, start, seconds, volume),
        FighterName::Tara => {
            bubbles(tape, start, seconds, 34.0, volume * 0.8);
            tape.hiss(swell(volume * 0.7, seconds * 0.2, seconds).at(start), 900.0, 2400.0, Band::Around(1.3));
        }
        FighterName::Brutus => {
            tape.ring(PLATE, 148.0, seconds * 1.3, volume, start);
            tape.ring(PLATE, 237.0, seconds, volume * 0.6, start + 0.01);
            boom(tape, start, seconds * 0.6, volume * 0.7);
        }
        FighterName::Veer => holy_light(tape, start, seconds, 294.0, volume),
        FighterName::Ishani => {
            holy_light(tape, start, seconds, 440.0, volume * 0.7);
            tape.ring(BELL, 880.0, seconds * 1.4, volume * 0.5, start);
        }
        FighterName::Morgan => water(tape, start, seconds, volume),
        FighterName::Zara => sand(tape, start, seconds, volume),
        FighterName::Bagha => beast(tape, start, seconds, volume),
        FighterName::Nyra => blood(tape, start, seconds, volume),
        FighterName::Otto => blast(tape, start, seconds, volume),
        FighterName::Hana => leaves(tape, start, seconds, volume),
        FighterName::Vikram => big_drum(tape, start, 62.0, volume),
        FighterName::Dhruv => {
            glitter(tape, start, seconds, 1400.0, volume);
            boom(tape, start, seconds * 0.6, volume * 0.8);
        }
        FighterName::Rook => {
            rattle_links(tape, start, seconds * 0.8, volume);
            bars(tape, start, volume * 0.6);
        }
        FighterName::Raven => {
            wings(tape, start, (seconds * 13.0) as usize, volume * 0.8);
            for (gap, hertz) in [(0.05, 430.0), (0.24, 510.0), (0.47, 390.0), (0.7, 470.0)] {
                if gap < seconds * 0.8 {
                    caw(tape, start + gap, hertz, volume * 0.75);
                }
            }
        }
        FighterName::Tusk => heavy_steps(tape, start, (seconds / 0.17).ceil() as usize, 0.17, volume * 0.8),
        FighterName::Djinn => {
            flames(tape, start, seconds, volume * 0.7);
            for hertz in [233.0, 349.0, 415.0] {
                tape.tone(swell(volume * 0.16, seconds * 0.4, seconds).at(start), hertz, hertz * 1.06);
            }
        }
        FighterName::Naga => {
            snake_hiss(tape, start, seconds, volume * 0.8);
            rattlesnake(tape, start + seconds * 0.1, seconds * 0.7, volume * 0.5);
        }
        FighterName::Luna => {
            tape.ring(GLASS, 587.0, seconds * 1.8, volume * 0.8, start);
            tape.ring(BELL, 880.0, seconds * 1.6, volume * 0.4, start + 0.03);
            whoosh(tape, start, seconds * 0.6, (700.0, 2300.0), 5.0, volume * 0.6);
        }
        FighterName::Tenzin => palm_strike(tape, start, volume),
    }
}

fn charge(tape: &mut Tape, owner: FighterName, seconds: f32) {
    unleash(tape, owner, 0.0, seconds, 0.45);
    // Everything gathers toward the moment of release, so the element itself stays in the background.
    let length = tape.samples.len().max(1) as f32;
    for (index, sample) in tape.samples.iter_mut().enumerate() {
        *sample *= 0.15 + 0.85 * (index as f32 / length).powf(1.5);
    }
    tape.hiss(swell(0.5, seconds * 0.85, seconds), 240.0, 3400.0, Band::Around(1.6));
    tape.tone(swell(0.22, seconds * 0.85, seconds), 74.0, 330.0);
}

fn release(tape: &mut Tape, power: PowerKind) {
    let owner = owner_of(power);
    match power {
        PowerKind::Fireball => {
            flames(tape, 0.0, 0.6, 1.0);
            tape.thump(struck(0.9, 0.2), 180.0, 60.0, 0.03);
        }
        PowerKind::FireBeam => {
            flames(tape, 0.0, 1.5, 1.1);
            tape.hiss(swell(0.8, 0.1, 1.4), 180.0, 420.0, Band::Around(1.0));
            tape.flutter(17.0, 0.25);
            boom(tape, 0.0, 0.7, 0.9);
        }
        PowerKind::LightningStrike => spark(tape, 0.0, 0.32, 0.7),
        PowerKind::WindBlade => {
            gust(tape, 0.0, 0.45, 1.0);
            whoosh(tape, 0.0, 0.35, (1700.0, 4600.0), 9.0, 0.7);
        }
        PowerKind::Tornado => {
            for turn in 0..7 {
                gust(tape, turn as f32 * 0.19, 0.42, 0.9);
            }
            tape.hiss(swell(0.9, 0.5, 1.7), 130.0, 260.0, Band::Around(1.5));
        }
        PowerKind::ShadowStep => {
            darkness(tape, 0.0, 0.35, 0.8);
            whoosh(tape, 0.0, 0.3, (900.0, 3000.0), 3.0, 0.7);
        }
        PowerKind::IronCharge => {
            unleash(tape, owner, 0.0, 0.5, 0.8);
            heavy_steps(tape, 0.05, 4, 0.12, 0.6);
        }
        PowerKind::SpiritTrident => {
            unleash(tape, owner, 0.0, 0.7, 0.8);
            tape.ring(STEEL, 740.0, 0.9, 0.5, 0.0);
            whoosh(tape, 0.0, 0.4, (600.0, 2600.0), 4.0, 0.8);
        }
        PowerKind::VoidPull => {
            darkness(tape, 0.0, 0.8, 1.0);
            tape.hiss(swell(0.8, 0.65, 0.75), 3000.0, 240.0, Band::Around(2.0));
        }
        PowerKind::SandBlast => {
            sand(tape, 0.0, 0.7, 1.0);
            boom(tape, 0.0, 0.35, 0.6);
        }
        PowerKind::TimeBomb => {
            whoosh(tape, 0.0, 0.2, (400.0, 1300.0), 1.6, 0.7);
            tape.hiss(swell(0.35, 0.2, 1.15), 5200.0, 7000.0, Band::Around(1.2));
            for tick in 0..8 {
                let start = 0.25 + 0.9 * (1.0 - (1.0 - tick as f32 / 8.0).powf(1.5));
                tape.ring(WOOD, 1900.0, 0.03, 0.9, start);
            }
        }
        PowerKind::FallingStar => falling_whistle(tape, 0.0, 0.62, 0.9),
        PowerKind::Shackle => {
            rattle_links(tape, 0.0, 0.55, 1.0);
            whoosh(tape, 0.0, 0.35, (300.0, 1300.0), 1.8, 0.8);
        }
        PowerKind::Stampede => {
            heavy_steps(tape, 0.0, 6, 0.09, 0.9);
            tape.hiss(swell(0.5, 0.3, 0.7), 260.0, 130.0, Band::Low);
        }
        PowerKind::FlameWave => {
            unleash(tape, owner, 0.0, 0.8, 0.9);
            whoosh(tape, 0.0, 0.7, (180.0, 900.0), 1.2, 1.0);
        }
        PowerKind::VenomSpit => {
            snake_hiss(tape, 0.0, 0.18, 0.6);
            squelch(tape, 0.1, 0.18, 1.3);
            whoosh(tape, 0.12, 0.26, (700.0, 2400.0), 2.4, 0.8);
        }
        PowerKind::MoonArc => {
            unleash(tape, owner, 0.0, 0.7, 0.8);
            whoosh(tape, 0.05, 0.6, (900.0, 3000.0), 8.0, 0.6);
        }
        PowerKind::SpiritPalm => palm_strike(tape, 0.0, 1.0),
        PowerKind::TigerPounce => {
            beast(tape, 0.0, 0.6, 0.9);
            whoosh(tape, 0.15, 0.35, (260.0, 1100.0), 1.4, 0.7);
        }
        PowerKind::WarDrum => whoosh(tape, 0.0, 0.16, (160.0, 500.0), 1.0, 0.5),
        _ => {
            let seconds = if power.is_super() { 1.1 } else { 0.65 };
            unleash(tape, owner, 0.0, seconds, 0.9);
            if power.is_super() {
                boom(tape, 0.0, 0.8, 0.8);
            }
        }
    }
}

fn impact(tape: &mut Tape, power: PowerKind, variant: u8) {
    let owner = owner_of(power);
    match power {
        PowerKind::IceTrail => {
            let hertz = tape.between(1300.0, 2100.0);
            tape.ring(GLASS, hertz, 0.14, 0.6, 0.0);
            tape.hiss(struck(0.7, 0.05), 4200.0, 1500.0, Band::Around(1.3));
            crunch(tape, 0.0, 0.6);
        }
        PowerKind::WarDrum => big_drum(tape, 0.0, [70.0, 62.0, 56.0][usize::from(variant) % 3], 1.0),
        PowerKind::ThunderDrums => {
            big_drum(tape, 0.0, [66.0, 58.0, 52.0][usize::from(variant) % 3], 1.0);
            spark(tape, 0.0, 0.14, 0.45);
            tape.hiss(swell(0.5, 0.1, 0.7), 220.0, 80.0, Band::Low);
        }
        PowerKind::FallingStar => {
            blast(tape, 0.0, 0.7, 0.9);
            glitter(tape, 0.0, 0.7, 1600.0, 0.7);
        }
        PowerKind::MeteorShower => {
            falling_whistle(tape, 0.0, 0.12, 0.4);
            blast(tape, 0.09, 0.45, 0.8);
            glitter(tape, 0.1, 0.4, 1600.0, 0.5);
        }
        PowerKind::IronCage => bars(tape, 0.0, 0.9),
        PowerKind::CrowFlock | PowerKind::CrowStorm => {
            wings(tape, 0.0, 5, 0.9);
            let hertz = tape.between(380.0, 540.0);
            caw(tape, 0.02, hertz, 0.9);
        }
        PowerKind::Earthquake => {
            boom(tape, 0.0, 0.6, 1.2);
            stones(tape, 0.0, 0.5, 0.8);
        }
        PowerKind::SnakePit => {
            snake_hiss(tape, 0.0, 0.3, 0.9);
            squelch(tape, 0.05, 0.1, 1.0);
            tape.thump(struck(0.6, 0.1).at(0.05), 190.0, 80.0, 0.015);
        }
        PowerKind::ThousandPalms => {
            palm_strike(tape, 0.0, 0.9);
            tape.samples.truncate(samples_in(0.55));
        }
        PowerKind::TimeBomb | PowerKind::BombRain => blast(tape, 0.0, 0.9, 1.0),
        PowerKind::TridentRain => {
            tape.ring(STEEL, 690.0, 0.6, 0.6, 0.0);
            unleash(tape, owner, 0.0, 0.35, 0.5);
            crunch(tape, 0.0, 0.8);
        }
        PowerKind::TigerHunt => {
            beast(tape, 0.0, 0.34, 0.7);
            for claw in 0..3 {
                tape.hiss(struck(0.8, 0.07).at(claw as f32 * 0.025), 4300.0, 1500.0, Band::Around(1.9));
            }
        }
        PowerKind::ShadowClones => {
            darkness(tape, 0.0, 0.3, 0.7);
            tape.hiss(struck(0.8, 0.12).rising(0.004), 5600.0, 1700.0, Band::Around(1.4));
        }
        PowerKind::LightningStrike => thunder(tape, 0.0, 1.0, 1.0),
        PowerKind::FallingBoulders => {
            boom(tape, 0.0, 0.5, 1.1);
            stones(tape, 0.0, 0.6, 1.0);
            crunch(tape, 0.0, 1.2);
        }
        _ => {
            unleash(tape, owner, 0.0, if power.is_super() { 0.45 } else { 0.7 }, 0.9);
            tape.thump(struck(0.8, 0.22), 170.0, 52.0, 0.03);
            tape.hiss(struck(0.9, 0.07), 1700.0, 420.0, Band::Around(0.9));
        }
    }
}

pub fn power_sound(power: PowerKind, act: Act, variant: u8) -> Tape {
    let mut tape = Tape::new(30_000 + power as u64 * 32 + act as u64 * 8 + u64::from(variant));
    match act {
        Act::Charge => charge(&mut tape, owner_of(power), if power.is_super() { 0.95 } else { 0.32 }),
        Act::Release => release(&mut tape, power),
        Act::Impact => impact(&mut tape, power, variant),
    }
    tape
}

pub fn explosion_sound(variant: u8) -> Tape {
    let mut tape = Tape::new(33_000 + u64::from(variant));
    blast(&mut tape, 0.0, 0.9, 1.0);
    tape
}

/// What flies, how it cuts the air, and what it is made of.
pub fn toss_sound(tool: ToolKind) -> Tape {
    let mut tape = Tape::new(34_000 + tool as u64);
    let (hertz, seconds, sharpness, spins_per_second) = match tool {
        ToolKind::FlameDagger | ToolKind::LightningKunai => ((900.0, 3600.0), 0.22, 3.5, 21.0),
        ToolKind::NinjaStar | ToolKind::MoonBlade => ((1600.0, 5200.0), 0.24, 5.0, 34.0),
        ToolKind::WindChakram | ToolKind::SunDisc | ToolKind::BronzeDisc => ((800.0, 2400.0), 0.36, 6.0, 26.0),
        ToolKind::BoneBoomerang => ((300.0, 1100.0), 0.42, 2.6, 15.0),
        ToolKind::PoisonDart | ToolKind::BloodNeedle | ToolKind::HairPin | ToolKind::FangDart => ((2200.0, 6000.0), 0.15, 5.0, 0.0),
        ToolKind::LotusArrow | ToolKind::Harpoon | ToolKind::Javelin => ((500.0, 2300.0), 0.28, 4.0, 0.0),
        ToolKind::IronBall | ToolKind::SlingStone | ToolKind::FuseBomb | ToolKind::OilLamp => ((170.0, 700.0), 0.28, 1.1, 0.0),
        ToolKind::Manacle => ((260.0, 1100.0), 0.34, 1.4, 12.0),
        ToolKind::SandKnife | ToolKind::ShadowBlade | ToolKind::IceShard | ToolKind::StarShard => ((1000.0, 3900.0), 0.2, 3.0, 24.0),
        ToolKind::Feather => ((1200.0, 3000.0), 0.24, 1.2, 30.0),
        ToolKind::PrayerBead => ((600.0, 2000.0), 0.22, 2.4, 0.0),
    };
    whoosh(&mut tape, 0.0, seconds, hertz, sharpness, 1.0);
    whoosh(&mut tape, 0.0, seconds * 0.6, (hertz.0 * 0.4, hertz.1 * 0.4), 0.9, 0.5);
    if spins_per_second > 0.0 {
        tape.flutter(spins_per_second, 0.7);
    }
    match tool {
        ToolKind::FlameDagger | ToolKind::OilLamp => flames(&mut tape, 0.02, 0.3, 0.45),
        ToolKind::LightningKunai => spark(&mut tape, 0.0, 0.2, 0.45),
        ToolKind::IceShard => tape.ring(GLASS, 2300.0, 0.3, 0.3, 0.0),
        ToolKind::WindChakram => tape.ring(STEEL, 1450.0, 0.5, 0.2, 0.0),
        ToolKind::SunDisc => holy_light(&mut tape, 0.0, 0.4, 523.0, 0.35),
        ToolKind::BronzeDisc => tape.ring(BELL, 520.0, 0.7, 0.4, 0.0),
        ToolKind::ShadowBlade => darkness(&mut tape, 0.0, 0.3, 0.45),
        ToolKind::LotusArrow => {
            // The string of the bow.
            tape.ring(WOOD, 196.0, 0.16, 1.0, 0.0);
            tape.hiss(struck(0.7, 0.03), 1800.0, 700.0, Band::Around(1.4));
        }
        ToolKind::Harpoon | ToolKind::Manacle => rattle_links(&mut tape, 0.02, 0.35, 0.7),
        ToolKind::Javelin => tape.tone(swell(0.3, 0.1, 0.28), 150.0, 210.0),
        ToolKind::SandKnife => sand(&mut tape, 0.0, 0.22, 0.4),
        ToolKind::FuseBomb => tape.hiss(swell(0.3, 0.1, 0.5), 5200.0, 6800.0, Band::Around(1.4)),
        ToolKind::HairPin => tape.ring(GLASS, 3100.0, 0.2, 0.2, 0.0),
        ToolKind::StarShard => glitter(&mut tape, 0.0, 0.3, 1900.0, 0.7),
        ToolKind::Feather => leaves(&mut tape, 0.0, 0.24, 0.6),
        ToolKind::FangDart => snake_hiss(&mut tape, 0.0, 0.14, 0.4),
        ToolKind::MoonBlade => tape.ring(GLASS, 1180.0, 0.6, 0.3, 0.0),
        ToolKind::PrayerBead => {
            for gap in [0.0, 0.035, 0.065, 0.1] {
                let bead_hertz = tape.between(1300.0, 1800.0);
                tape.ring(WOOD, bead_hertz, 0.05, 0.6, gap);
            }
        }
        ToolKind::NinjaStar | ToolKind::IronBall | ToolKind::SlingStone | ToolKind::PoisonDart | ToolKind::BoneBoomerang | ToolKind::BloodNeedle => {}
    }
    tape
}

pub fn tool_hit_sound(tool: ToolKind) -> Tape {
    let mut tape = Tape::new(35_000 + tool as u64);
    let is_blunt = matches!(
        tool,
        ToolKind::IronBall | ToolKind::SlingStone | ToolKind::FuseBomb | ToolKind::OilLamp | ToolKind::BoneBoomerang | ToolKind::PrayerBead | ToolKind::Manacle | ToolKind::BronzeDisc
    );
    if is_blunt {
        tape.thump(struck(0.9, 0.14), 210.0, 72.0, 0.018);
        tape.hiss(struck(0.8, 0.05), 1400.0, 500.0, Band::Around(1.0));
        crunch(&mut tape, 0.0, 0.7);
    } else {
        tape.hiss(struck(0.9, 0.05).rising(0.003), 5200.0, 1300.0, Band::Around(1.6));
        tape.thump(struck(0.6, 0.08), 240.0, 90.0, 0.012);
        squelch(&mut tape, 0.01, 0.07, 0.9);
    }
    match tool {
        ToolKind::FlameDagger | ToolKind::OilLamp => flames(&mut tape, 0.0, 0.35, 0.6),
        ToolKind::LightningKunai => spark(&mut tape, 0.0, 0.25, 0.8),
        ToolKind::IceShard => shatter(&mut tape, 0.0, 0.3, 0.6),
        ToolKind::SunDisc => holy_light(&mut tape, 0.0, 0.4, 523.0, 0.5),
        ToolKind::BronzeDisc => tape.ring(BELL, 520.0, 1.0, 0.7, 0.0),
        ToolKind::WindChakram | ToolKind::NinjaStar | ToolKind::MoonBlade | ToolKind::HairPin => tape.ring(STEEL, 1700.0, 0.3, 0.25, 0.0),
        ToolKind::Manacle | ToolKind::Harpoon => rattle_links(&mut tape, 0.0, 0.35, 0.8),
        ToolKind::SandKnife => sand(&mut tape, 0.0, 0.25, 0.5),
        ToolKind::StarShard => glitter(&mut tape, 0.0, 0.4, 1900.0, 0.8),
        ToolKind::ShadowBlade => darkness(&mut tape, 0.0, 0.3, 0.6),
        ToolKind::PrayerBead | ToolKind::BoneBoomerang => tape.ring(WOOD, 940.0, 0.08, 0.8, 0.0),
        ToolKind::PoisonDart | ToolKind::FangDart => bubbles(&mut tape, 0.02, 0.2, 40.0, 0.5),
        _ => {}
    }
    tape
}

pub fn protection_sound(protection: ProtectionKind) -> Tape {
    let mut tape = Tape::new(36_000 + protection as u64);
    let owner = FighterName::ALL.into_iter().find(|fighter| fighter.protection() == protection).expect("every protection belongs to a fighter");
    match protection {
        ProtectionKind::StormBlink => {
            spark(&mut tape, 0.0, 0.3, 1.0);
            whoosh(&mut tape, 0.0, 0.25, (900.0, 4200.0), 2.6, 0.9);
        }
        ProtectionKind::StoneSkin | ProtectionKind::ThickHide => {
            stones(&mut tape, 0.0, 0.5, 1.0);
            tape.hiss(swell(0.7, 0.3, 0.5), 180.0, 420.0, Band::Around(1.4));
            tape.thump(struck(0.8, 0.25).at(0.38), 120.0, 55.0, 0.03);
        }
        ProtectionKind::SmokeBomb | ProtectionKind::SmokeForm => {
            tape.thump(struck(0.7, 0.14), 210.0, 70.0, 0.02);
            tape.hiss(struck(1.0, 0.7).rising(0.02), 1900.0, 420.0, Band::Around(0.8));
        }
        ProtectionKind::IronSkin | ProtectionKind::IronCell => {
            bars(&mut tape, 0.0, 0.8);
        }
        ProtectionKind::WarCry => {
            big_drum(&mut tape, 0.0, 66.0, 0.9);
            big_drum(&mut tape, 0.16, 58.0, 1.0);
            // A horn made from a shell.
            for (ratio, share) in [(1.0, 1.0), (2.0, 0.7), (3.0, 0.5), (4.0, 0.3), (5.0, 0.2)] {
                tape.tone(swell(0.22 * share, 0.15, 0.8).at(0.1), 172.0 * ratio, 176.0 * ratio);
            }
        }
        ProtectionKind::InnerPeace => {
            tape.ring(BELL, 262.0, 2.4, 0.9, 0.0);
            tape.ring(BELL, 393.0, 1.8, 0.3, 0.05);
        }
        ProtectionKind::TigerRoar => beast(&mut tape, 0.0, 1.1, 1.0),
        ProtectionKind::BlastVest => {
            for gap in [0.0, 0.08, 0.16] {
                tape.ring(PLATE, 900.0, 0.1, 0.8, gap);
            }
            tape.hiss(swell(0.5, 0.2, 0.5).at(0.1), 5200.0, 6800.0, Band::Around(1.4));
        }
        _ => {
            unleash(&mut tape, owner, 0.0, 0.7, 0.6);
            tape.tone(swell(0.25, 0.25, 0.8), 196.0, 294.0);
            tape.hiss(swell(0.45, 0.3, 0.7), 500.0, 2400.0, Band::Around(1.8));
        }
    }
    tape
}

/// The last blow of a won fight, fitting the animation that ends it: it gathers, it strikes, it fades.
pub fn finish_sound(winner: FighterName) -> Tape {
    let mut tape = Tape::new(37_000 + winner as u64);
    const STRIKE_AT: f32 = 0.42;
    let gathering = swell(0.45, STRIKE_AT * 0.95, STRIKE_AT);
    tape.hiss(gathering, 260.0, 2600.0, Band::Around(1.8));
    match winner {
        FighterName::Axel => {
            for (gap, hertz) in [(0.0, 2100.0), (0.13, 2700.0), (0.23, 3300.0), (0.31, 3900.0)] {
                tape.ring(GLASS, hertz, 0.2, 0.3, gap);
                tape.hiss(struck(0.4, 0.02).at(gap), 4800.0, 2800.0, Band::Around(2.0));
            }
        }
        FighterName::Dhruv => falling_whistle(&mut tape, 0.0, STRIKE_AT, 0.9),
        FighterName::Tusk => heavy_steps(&mut tape, 0.0, 2, 0.2, 0.7),
        FighterName::Vikram => {
            big_drum(&mut tape, 0.0, 70.0, 0.6);
            big_drum(&mut tape, 0.2, 64.0, 0.8);
        }
        FighterName::Bagha => beast(&mut tape, 0.0, 0.5, 0.6),
        FighterName::Rook => rattle_links(&mut tape, 0.0, 0.4, 0.9),
        FighterName::Naga => rattlesnake(&mut tape, 0.0, 0.4, 0.5),
        FighterName::Otto => tape.hiss(swell(0.5, 0.3, 0.42), 5000.0, 7200.0, Band::Around(1.4)),
        _ => {}
    }
    unleash(&mut tape, winner, STRIKE_AT, 1.35, 1.0);
    boom(&mut tape, STRIKE_AT, 0.9, 0.75);
    match winner {
        FighterName::Kenji => tape.ring(STEEL, 1320.0, 1.6, 0.4, STRIKE_AT),
        FighterName::Kaal => tape.ring(BELL, 82.0, 2.4, 0.7, STRIKE_AT),
        FighterName::Nyra => tape.hiss(struck(0.9, 0.3).at(STRIKE_AT).rising(0.004), 7600.0, 2100.0, Band::Around(1.5)),
        FighterName::Morgan => tape.hiss(swell(0.5, 0.2, 1.4).at(STRIKE_AT + 0.5), 900.0, 2600.0, Band::Around(0.8)),
        FighterName::Naga => whip_crack(&mut tape, STRIKE_AT, 1.2),
        FighterName::Hana => tape.ring(GLASS, 1046.0, 1.2, 0.3, STRIKE_AT + 0.1),
        FighterName::Rook => bars(&mut tape, STRIKE_AT + 0.25, 1.0),
        FighterName::Vikram => {
            big_drum(&mut tape, STRIKE_AT + 0.24, 58.0, 0.8);
            big_drum(&mut tape, STRIKE_AT + 0.48, 52.0, 1.0);
        }
        FighterName::Zara => tape.hiss(struck(0.8, 0.25).at(STRIKE_AT).rising(0.004), 6200.0, 1900.0, Band::Around(1.5)),
        FighterName::Tenzin => tape.ring(BELL, 131.0, 2.6, 0.6, STRIKE_AT),
        FighterName::Mira => tape.hiss(swell(0.5, 0.3, 1.3).at(STRIKE_AT + 0.3), 1600.0, 420.0, Band::Around(3.5)),
        _ => {}
    }
    tape
}
