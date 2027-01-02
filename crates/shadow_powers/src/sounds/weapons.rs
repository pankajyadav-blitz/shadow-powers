//! What every weapon sounds like in the air, in a body, against a guard and against another weapon.

use super::recordings::lay_over;
use super::tape::{BELL, Band, Grains, PLATE, Ringing, STEEL, Tape, WOOD, struck, swell};
use fight_core::Weapon;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Force {
    Light,
    Heavy,
}

impl Force {
    fn is_heavy(self) -> bool {
        self == Self::Heavy
    }
}

/// How a weapon cuts the air.
struct Swing {
    seconds: f32,
    lowest_hertz: f32,
    highest_hertz: f32,
    /// How clear the pitch of the air is: a broad club is dull, a thin edge whistles.
    sharpness: f32,
    /// A second, higher voice of the thin edge.
    whistle: f32,
    /// One cut for each blade that follows another.
    cuts: u8,
    extra: InTheAir,
}

#[derive(Clone, Copy, PartialEq)]
enum InTheAir {
    Nothing,
    /// The blade itself sings at this pitch.
    Singing(f32),
    /// Links or a joint rattle along.
    Rattling { hertz: f32, per_second: f32 },
    /// The crack at the end of a whip.
    Cracking,
    /// Ribs of a fan open and close.
    Fluttering(f32),
    /// A hollow head hums.
    Humming(f32),
}

/// What a weapon does to a body.
enum Bite {
    Punch,
    /// A cut of this length; the brighter, the keener the edge.
    Cut { hertz: f32, seconds: f32, depth: f32 },
    Stab { hertz: f32, points: u8 },
    /// A dull blow, 1 is the size of a stick and 2 of a big club.
    Crush { size: f32, crunch: f32 },
    Tear { claws: u8 },
    Lash,
    Links,
}

struct WeaponVoice {
    swing: Swing,
    bite: Bite,
    body: Ringing,
    body_hertz: f32,
    ring_seconds: f32,
    /// How much of the weapon itself is heard when it strikes flesh.
    body_share: f32,
}

const fn swing(seconds: f32, lowest_hertz: f32, highest_hertz: f32, sharpness: f32, whistle: f32, cuts: u8, extra: InTheAir) -> Swing {
    Swing {
        seconds,
        lowest_hertz,
        highest_hertz,
        sharpness,
        whistle,
        cuts,
        extra,
    }
}

const fn voice(swing: Swing, bite: Bite, body: Ringing, body_hertz: f32, ring_seconds: f32, body_share: f32) -> WeaponVoice {
    WeaponVoice {
        swing,
        bite,
        body,
        body_hertz,
        ring_seconds,
        body_share,
    }
}

const fn cut(hertz: f32, seconds: f32, depth: f32) -> Bite {
    Bite::Cut { hertz, seconds, depth }
}

fn voice_of(weapon: Weapon) -> WeaponVoice {
    use InTheAir::{Cracking, Fluttering, Humming, Nothing, Rattling, Singing};
    match weapon {
        Weapon::Fists => voice(swing(0.13, 260.0, 850.0, 0.9, 0.0, 1, Nothing), Bite::Punch, WOOD, 240.0, 0.05, 0.15),
        Weapon::Sword => voice(swing(0.21, 420.0, 2300.0, 2.2, 0.35, 1, Singing(1480.0)), cut(5200.0, 0.15, 0.6), STEEL, 640.0, 0.75, 0.16),
        Weapon::Daggers => voice(swing(0.11, 1100.0, 4300.0, 2.6, 0.5, 2, Nothing), cut(7400.0, 0.07, 0.2), STEEL, 1580.0, 0.3, 0.12),
        Weapon::Staff => voice(swing(0.24, 210.0, 780.0, 4.5, 0.15, 1, Humming(170.0)), Bite::Crush { size: 1.0, crunch: 0.3 }, WOOD, 410.0, 0.42, 1.7),
        Weapon::Hammer => voice(swing(0.36, 90.0, 430.0, 1.0, 0.0, 1, Humming(62.0)), Bite::Crush { size: 2.1, crunch: 1.2 }, PLATE, 215.0, 0.5, 0.45),
        Weapon::Nunchaku => voice(swing(0.2, 340.0, 1250.0, 3.2, 0.1, 2, Rattling { hertz: 2900.0, per_second: 60.0 }), Bite::Crush { size: 0.7, crunch: 0.4 }, WOOD, 1060.0, 0.16, 2.0),
        Weapon::Spear => voice(swing(0.17, 520.0, 1900.0, 5.5, 0.3, 1, Nothing), Bite::Stab { hertz: 3400.0, points: 1 }, WOOD, 530.0, 0.14, 0.35),
        Weapon::Axes => voice(swing(0.22, 240.0, 1300.0, 1.4, 0.1, 2, Singing(980.0)), Bite::Cut { hertz: 2700.0, seconds: 0.1, depth: 1.3 }, PLATE, 560.0, 0.4, 0.2),
        Weapon::Sai => voice(swing(0.13, 1000.0, 3200.0, 7.0, 0.3, 2, Singing(2350.0)), Bite::Stab { hertz: 5200.0, points: 2 }, STEEL, 1120.0, 0.9, 0.5),
        Weapon::Scythe => voice(swing(0.34, 300.0, 1750.0, 2.9, 0.4, 1, Singing(760.0)), cut(3600.0, 0.3, 0.9), STEEL, 430.0, 1.0, 0.22),
        Weapon::Mace => voice(swing(0.29, 130.0, 620.0, 1.3, 0.05, 1, Humming(95.0)), Bite::Crush { size: 1.6, crunch: 2.4 }, PLATE, 470.0, 0.28, 0.4),
        Weapon::Trident => voice(swing(0.2, 430.0, 1600.0, 4.0, 0.25, 1, Singing(1210.0)), Bite::Stab { hertz: 2900.0, points: 3 }, STEEL, 520.0, 0.8, 0.26),
        Weapon::Sabres => voice(swing(0.17, 620.0, 2900.0, 2.4, 0.4, 2, Singing(1930.0)), cut(6200.0, 0.12, 0.45), STEEL, 860.0, 0.6, 0.15),
        Weapon::Greatsword => voice(swing(0.38, 150.0, 1050.0, 1.7, 0.2, 1, Singing(520.0)), cut(2900.0, 0.24, 1.6), STEEL, 290.0, 1.3, 0.22),
        Weapon::Glaive => voice(swing(0.29, 340.0, 1900.0, 3.4, 0.3, 1, Humming(215.0)), cut(4300.0, 0.2, 0.8), STEEL, 720.0, 0.45, 0.15),
        Weapon::Claws => voice(swing(0.12, 900.0, 3300.0, 1.9, 0.3, 3, Nothing), Bite::Tear { claws: 4 }, STEEL, 2050.0, 0.2, 0.05),
        Weapon::Katana => voice(swing(0.19, 700.0, 3600.0, 4.2, 0.6, 1, Singing(2680.0)), cut(8600.0, 0.2, 0.5), STEEL, 980.0, 0.95, 0.12),
        Weapon::Tonfas => voice(swing(0.15, 300.0, 1050.0, 2.0, 0.05, 2, Humming(240.0)), Bite::Crush { size: 0.9, crunch: 0.7 }, WOOD, 640.0, 0.24, 1.5),
        Weapon::Fans => voice(swing(0.19, 900.0, 2600.0, 1.3, 0.1, 1, Fluttering(46.0)), cut(6900.0, 0.1, 0.15), PLATE, 1750.0, 0.22, 0.3),
        Weapon::Gada => voice(swing(0.33, 110.0, 520.0, 1.2, 0.05, 1, Humming(118.0)), Bite::Crush { size: 1.9, crunch: 0.6 }, BELL, 330.0, 1.1, 1.1),
        Weapon::Rapier => voice(swing(0.12, 1500.0, 5200.0, 6.5, 0.8, 1, Singing(3300.0)), Bite::Stab { hertz: 7200.0, points: 1 }, STEEL, 1360.0, 0.9, 0.12),
        Weapon::Chain => voice(swing(0.32, 260.0, 1150.0, 1.5, 0.05, 1, Rattling { hertz: 3600.0, per_second: 130.0 }), Bite::Links, PLATE, 1420.0, 0.16, 0.8),
        Weapon::Sickles => voice(swing(0.2, 480.0, 2200.0, 4.5, 0.9, 2, Singing(1690.0)), Bite::Cut { hertz: 5600.0, seconds: 0.17, depth: 0.35 }, STEEL, 1240.0, 0.35, 0.2),
        Weapon::Halberd => voice(swing(0.34, 190.0, 1150.0, 2.0, 0.15, 1, Rattling { hertz: 1500.0, per_second: 22.0 }), Bite::Cut { hertz: 2200.0, seconds: 0.16, depth: 1.9 }, PLATE, 340.0, 0.6, 0.24),
        Weapon::Scimitar => voice(swing(0.24, 480.0, 2650.0, 2.7, 0.5, 1, Singing(1130.0)), cut(4700.0, 0.26, 0.5), STEEL, 560.0, 1.05, 0.18),
        Weapon::Whip => voice(swing(0.3, 380.0, 3100.0, 2.2, 0.1, 1, Cracking), Bite::Lash, WOOD, 260.0, 0.05, 0.05),
        Weapon::Crescent => voice(swing(0.27, 600.0, 2200.0, 5.0, 0.7, 1, Singing(1560.0)), cut(6400.0, 0.24, 0.35), BELL, 1180.0, 1.2, 0.2),
        Weapon::Gauntlets => voice(swing(0.16, 180.0, 700.0, 1.1, 0.0, 1, Rattling { hertz: 2100.0, per_second: 30.0 }), Bite::Crush { size: 1.2, crunch: 1.0 }, PLATE, 760.0, 0.3, 1.3),
    }
}

/// Loudest and highest in the middle, where a blow is fastest.
pub fn whoosh(tape: &mut Tape, start_seconds: f32, seconds: f32, hertz: (f32, f32), sharpness: f32, volume: f32) {
    let (lowest, highest) = hertz;
    let pitches = [(0.0, lowest), (0.5, highest), (1.0, lowest * 1.25)];
    tape.moving_hiss(swell(volume, seconds * 0.55, seconds).at(start_seconds), &pitches, Band::Around(sharpness));
}

/// A very short blow of air that moves faster than sound.
pub fn whip_crack(tape: &mut Tape, start_seconds: f32, volume: f32) {
    tape.hiss(struck(volume * 1.5, 0.012).at(start_seconds), 5200.0, 2600.0, Band::High);
    tape.hiss(struck(volume, 0.06).at(start_seconds), 4200.0, 1100.0, Band::Around(0.8));
    tape.thump(struck(volume * 0.5, 0.05).at(start_seconds), 900.0, 240.0, 0.006);
    for (gap, share) in [(0.043, 0.22), (0.097, 0.12), (0.161, 0.07)] {
        tape.hiss(struck(volume * share, 0.07).at(start_seconds + gap), 2600.0, 900.0, Band::Around(0.8));
    }
}

pub fn swing_sound(weapon: Weapon, force: Force, variant: u8) -> Tape {
    let Swing {
        seconds,
        lowest_hertz,
        highest_hertz,
        sharpness,
        whistle,
        cuts,
        extra,
    } = voice_of(weapon).swing;
    let mut tape = Tape::new(1000 + weapon as u64 * 32 + u64::from(variant) + if force.is_heavy() { 16 } else { 0 });
    let (length, pitch, cuts) = if force.is_heavy() { (1.4, 0.78, 1 + cuts / 2) } else { (1.0, 1.0, cuts) };
    let pitch = pitch * tape.between(0.94, 1.07);
    let seconds = seconds * length * tape.between(0.93, 1.07);
    for number in 0..cuts {
        let start = f32::from(number) * seconds * 0.42;
        let higher = pitch * (1.0 + 0.13 * f32::from(number));
        let volume = 1.0 - 0.2 * f32::from(number);
        whoosh(&mut tape, start, seconds, (lowest_hertz * higher, highest_hertz * higher), sharpness, volume);
        whoosh(&mut tape, start, seconds * 0.9, (lowest_hertz * 0.5 * higher, highest_hertz * 0.42 * higher), 0.9, 0.5);
        if whistle > 0.0 {
            whoosh(&mut tape, start + seconds * 0.12, seconds * 0.8, (highest_hertz * 0.9 * higher, highest_hertz * 1.55 * higher), 14.0, whistle * 0.7);
        }
    }
    if force.is_heavy() {
        whoosh(&mut tape, 0.0, seconds, (70.0, 240.0), 0.9, 0.7);
    }
    let loudest_at = seconds * 0.5;
    match extra {
        InTheAir::Nothing => {}
        InTheAir::Singing(hertz) => {
            for (ratio, volume) in [(1.0, 0.04), (1.503, 0.022), (2.76, 0.012)] {
                tape.tone(swell(volume, seconds * 0.5, seconds * 1.35).at(seconds * 0.15), hertz * ratio * pitch, hertz * ratio * pitch * 0.985);
            }
        }
        InTheAir::Rattling { hertz, per_second } => {
            let grains = Grains {
                start_seconds: 0.0,
                seconds: seconds * 1.15,
                per_second,
                lowest_hertz: hertz * 0.7 * pitch,
                highest_hertz: hertz * 1.9 * pitch,
                length_seconds: 0.035,
                volume: 0.5,
                tone_share: 0.75,
            };
            tape.scatter_shaped(grains, |share| (share * 3.1).sin().abs().max(0.25));
        }
        InTheAir::Cracking => whip_crack(&mut tape, seconds * 0.82, if force.is_heavy() { 3.2 } else { 2.0 }),
        InTheAir::Fluttering(times_per_second) => {
            tape.flutter(times_per_second * if force.is_heavy() { 0.7 } else { 1.0 }, 0.75);
            for rib in 0..7 {
                let start = loudest_at * 0.5 + rib as f32 * 0.011;
                tape.hiss(struck(0.5, 0.012).at(start), 3400.0, 2100.0, Band::Around(2.5));
            }
        }
        InTheAir::Humming(hertz) => {
            tape.tone(swell(0.28, seconds * 0.5, seconds), hertz * 0.8 * pitch, hertz * 1.25 * pitch);
            tape.tone(swell(0.12, seconds * 0.5, seconds), hertz * 2.0 * pitch, hertz * 2.7 * pitch);
        }
    }
    tape
}

/// Small breaking noises, like gristle and bone.
pub fn crunch(tape: &mut Tape, start_seconds: f32, strength: f32) {
    for (gap, hertz, volume) in [(0.004, 1900.0, 0.5), (0.013, 1250.0, 0.65), (0.021, 2300.0, 0.4), (0.034, 950.0, 0.5), (0.052, 1500.0, 0.25)] {
        let hertz = hertz * tape.between(0.85, 1.18);
        tape.hiss(struck(volume * strength, 0.016).at(start_seconds + gap), hertz, hertz * 0.7, Band::Around(3.5));
    }
}

/// The wet part of a wound.
pub fn squelch(tape: &mut Tape, start_seconds: f32, seconds: f32, strength: f32) {
    tape.scatter_shaped(
        Grains {
            start_seconds,
            seconds,
            per_second: 240.0,
            lowest_hertz: 380.0,
            highest_hertz: 1700.0,
            length_seconds: 0.014,
            volume: 0.55 * strength,
            tone_share: 0.35,
        },
        |share| 1.0 - share,
    );
}

fn bite_into(tape: &mut Tape, bite: &Bite, force: Force, pitch: f32) {
    let weight = if force.is_heavy() { 1.45 } else { 1.0 };
    match *bite {
        Bite::Punch => {
            tape.hiss(struck(1.0, 0.045), 1700.0 * pitch, 620.0 * pitch, Band::Around(1.1));
            tape.hiss(struck(0.5 * weight, 0.09), 700.0, 180.0, Band::Low);
            tape.thump(struck(0.75 * weight, 0.13 * weight), 190.0 * pitch, 72.0, 0.018);
        }
        Bite::Cut { hertz, seconds, depth } => {
            let seconds = seconds * weight.sqrt();
            tape.hiss(struck(0.9, seconds).rising(0.004), hertz * pitch, hertz * 0.32 * pitch, Band::Around(1.3));
            tape.hiss(swell(0.45, seconds * 0.3, seconds * 1.1), hertz * 1.5 * pitch, hertz * 0.7 * pitch, Band::Around(3.0));
            squelch(tape, seconds * 0.15, seconds * 1.1, 0.6 + depth * 0.4);
            tape.thump(struck((0.25 + depth * 0.4) * weight, 0.11 + depth * 0.04), 150.0 / depth.sqrt().max(0.6), 52.0, 0.022);
            if depth > 1.0 {
                crunch(tape, 0.0, 0.8 * weight);
            }
        }
        Bite::Stab { hertz, points } => {
            for point in 0..points {
                let start = f32::from(point) * 0.016;
                tape.hiss(struck(0.9, 0.045).at(start).rising(0.003), hertz * pitch, hertz * 0.25 * pitch, Band::Around(1.8));
                tape.thump(struck(0.5 * weight, 0.07).at(start), 260.0 * pitch, 95.0, 0.012);
            }
            squelch(tape, 0.02, 0.07 * weight, 1.0);
            tape.hiss(swell(0.11, 0.03, 0.1).at(0.08), hertz * 0.35, hertz * 0.7, Band::Around(2.4));
        }
        Bite::Crush { size, crunch: breaking } => {
            tape.hiss(struck(0.9, 0.05 * size.sqrt()), 1500.0 / size * pitch, 380.0 / size, Band::Around(0.9));
            tape.hiss(struck(0.8 * weight, 0.13 * size.sqrt()), 620.0 / size, 110.0, Band::Low);
            tape.thump(struck(0.55 * size * weight, 0.14 * size), 210.0 / size * pitch, 78.0 / size.sqrt(), 0.02 * size);
            // Small speakers play no deep tones, so a big blow needs a knock above them.
            tape.hiss(struck(0.9 * weight, 0.075 * size.sqrt()), 760.0 / size.sqrt() * pitch, 330.0 / size.sqrt(), Band::Around(1.7));
            crunch(tape, 0.0, breaking * weight);
            if breaking > 2.0 {
                squelch(tape, 0.02, 0.15, 1.6);
            }
            tape.drive(1.5);
        }
        Bite::Tear { claws } => {
            for claw in 0..claws {
                let start = f32::from(claw) * 0.021;
                let hertz = (4200.0 + 700.0 * f32::from(claw)) * pitch;
                tape.hiss(struck(0.8, 0.07 * weight).at(start).rising(0.005), hertz, hertz * 0.35, Band::Around(1.9));
            }
            squelch(tape, 0.02, 0.16 * weight, 1.5);
            tape.thump(struck(0.35 * weight, 0.1), 160.0, 65.0, 0.02);
        }
        Bite::Lash => {
            whip_crack(tape, 0.0, 1.0 * weight);
            tape.hiss(struck(0.8, 0.07), 2300.0 * pitch, 900.0, Band::Around(1.4));
            tape.hiss(swell(0.25, 0.04, 0.16).at(0.03), 3200.0, 1300.0, Band::Around(2.0));
        }
        Bite::Links => {
            tape.hiss(struck(0.8, 0.07), 1100.0 * pitch, 320.0, Band::Around(1.0));
            tape.thump(struck(0.5 * weight, 0.12), 170.0, 66.0, 0.02);
            rattle_links(tape, 0.0, 0.2 * weight, 0.9);
        }
    }
}

/// Iron links that fall over each other.
pub fn rattle_links(tape: &mut Tape, start_seconds: f32, seconds: f32, volume: f32) {
    for (lowest_hertz, highest_hertz, share) in [(1900.0, 3100.0, 1.0), (3600.0, 6200.0, 0.7)] {
        tape.scatter_shaped(
            Grains {
                start_seconds,
                seconds,
                per_second: 110.0,
                lowest_hertz,
                highest_hertz,
                length_seconds: 0.05,
                volume: 0.5 * volume * share,
                tone_share: 0.85,
            },
            |share| (1.0 - share).powf(0.7),
        );
    }
}

pub fn hit_sound(weapon: Weapon, force: Force, variant: u8) -> Tape {
    let voice = voice_of(weapon);
    let mut tape = Tape::new(4000 + weapon as u64 * 32 + u64::from(variant) + if force.is_heavy() { 16 } else { 0 });
    let pitch = tape.between(0.93, 1.07) * if force.is_heavy() { 0.84 } else { 1.0 };
    bite_into(&mut tape, &voice.bite, force, pitch);
    // Flesh stops most of the ringing.
    tape.ring(voice.body, voice.body_hertz * pitch, voice.ring_seconds * 0.45, voice.body_share, 0.0);
    match voice.swing.extra {
        InTheAir::Rattling { hertz, .. } if !matches!(voice.bite, Bite::Links) => {
            // The loose parts of the weapon follow the blow.
            for (gap, volume) in [(0.028, 0.9), (0.061, 0.5), (0.089, 0.25)] {
                tape.ring(voice.body, hertz * (1.0 + gap * 2.0) * pitch, 0.07, volume, gap);
            }
        }
        InTheAir::Fluttering(_) => {
            for rib in 0..5 {
                tape.hiss(struck(0.9, 0.014).at(0.012 + rib as f32 * 0.019), 2600.0, 1700.0, Band::Around(3.0));
            }
        }
        _ => {}
    }
    tape
}

pub fn blocked_sound(weapon: Weapon, variant: u8) -> Tape {
    let voice = voice_of(weapon);
    let mut tape = Tape::new(7000 + weapon as u64 * 32 + u64::from(variant));
    let pitch = tape.between(0.94, 1.06);
    tape.ring(voice.body, voice.body_hertz * pitch, voice.ring_seconds * 0.6, 0.55, 0.0);
    tape.ring(voice.body, voice.body_hertz * 1.62 * pitch, voice.ring_seconds * 0.25, 0.3, 0.004);
    tape.hiss(struck(0.7, 0.05), 2400.0 * pitch, 700.0, Band::Around(0.9));
    tape.thump(struck(0.6, 0.1), 240.0 * pitch, 105.0, 0.014);
    match voice.bite {
        Bite::Links => rattle_links(&mut tape, 0.0, 0.34, 0.8),
        Bite::Lash => whip_crack(&mut tape, 0.0, 0.9),
        Bite::Punch => tape.hiss(struck(1.0, 0.06), 950.0, 420.0, Band::Around(1.3)),
        _ => {}
    }
    lay_steel_over(&mut tape, &voice, weapon, variant, 0.4);
    tape
}

/// Wood and bare hands stay without the recorded blades.
fn lay_steel_over(tape: &mut Tape, voice: &WeaponVoice, weapon: Weapon, variant: u8, share: f32) {
    if voice.body == STEEL {
        lay_over(tape, &format!("blows/clash_{}", (weapon as u8 + variant) % 4), share);
    }
}

pub fn clash_sound(weapon: Weapon, variant: u8) -> Tape {
    let voice = voice_of(weapon);
    let mut tape = Tape::new(9000 + weapon as u64 * 32 + u64::from(variant));
    let pitch = tape.between(0.93, 1.08);
    tape.ring(voice.body, voice.body_hertz * 1.3 * pitch, voice.ring_seconds * 1.35, 0.6, 0.0);
    tape.ring(voice.body, voice.body_hertz * 1.93 * pitch, voice.ring_seconds * 0.9, 0.35, 0.003);
    tape.hiss(struck(0.9, 0.025), 5200.0 * pitch, 3000.0, Band::High);
    if voice.body == WOOD {
        tape.thump(struck(0.7, 0.07), 420.0 * pitch, 180.0, 0.01);
    } else {
        // The edges slide along each other.
        let hertz = (voice.body_hertz * 5.0).clamp(2600.0, 6500.0);
        tape.hiss(swell(0.4, 0.03, 0.2).at(0.012), hertz * 0.8, hertz * 1.3, Band::Around(5.0));
    }
    match voice.bite {
        Bite::Links => rattle_links(&mut tape, 0.01, 0.45, 1.0),
        Bite::Lash => whip_crack(&mut tape, 0.0, 1.2),
        _ => {}
    }
    lay_steel_over(&mut tape, &voice, weapon, variant, 0.7);
    tape
}

/// The weapon falls from a dead hand: it jumps a few times and comes to rest.
pub fn drop_on(tape: &mut Tape, weapon: Weapon, hardness: f32) {
    let voice = voice_of(weapon);
    if matches!(weapon, Weapon::Fists | Weapon::Gauntlets | Weapon::Claws) {
        return;
    }
    let mut start = 0.0;
    let mut gap = 0.2;
    let mut volume = 1.0;
    while volume > 0.12 {
        let hertz = voice.body_hertz * tape.between(0.85, 1.25);
        tape.ring(voice.body, hertz, voice.ring_seconds * (0.15 + 0.75 * hardness), 0.6 * volume, start);
        tape.hiss(struck(0.5 * volume, 0.03).at(start), 1200.0 + 2600.0 * hardness, 700.0, Band::Around(1.0));
        if matches!(voice.bite, Bite::Links) {
            rattle_links(tape, start, 0.3, volume);
        }
        start += gap * tape.between(0.85, 1.1);
        gap *= 0.66;
        volume *= 0.35 + 0.33 * hardness;
    }
}

/// How long after its start a swing is loudest.
pub fn swing_peak_seconds(weapon: Weapon, force: Force) -> f32 {
    let Swing { seconds, extra, .. } = voice_of(weapon).swing;
    seconds * if force.is_heavy() { 1.4 } else { 1.0 } * if extra == InTheAir::Cracking { 0.82 } else { 0.55 }
}
