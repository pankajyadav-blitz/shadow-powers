//! Breaths, shouts and cries without words: recorded people, and for a missing recording a throat that opens and closes and a mouth that shapes what comes out of it.

use super::recordings::recording;
use super::tape::{Band, RATE, Sieve, Tape, along, samples_in, struck, swell};
use fight_core::FighterName;
use std::f32::consts::{PI, TAU};

const STEP: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Utterance {
    /// With a quick blow.
    Strike,
    /// With a heavy blow.
    Shout,
    /// While a power is let go.
    Cast,
    /// With a jump, a throw or a dodge.
    Effort,
    Hurt,
    BadlyHurt,
    Death,
    Victory,
}

impl Utterance {
    pub const ALL: [Self; 8] = [Self::Strike, Self::Shout, Self::Cast, Self::Effort, Self::Hurt, Self::BadlyHurt, Self::Death, Self::Victory];

    pub fn variants(self) -> u8 {
        match self {
            Self::Strike | Self::Hurt => 3,
            Self::Shout | Self::BadlyHurt => 2,
            Self::Cast | Self::Effort | Self::Death | Self::Victory => 1,
        }
    }

    fn file_word(self) -> &'static str {
        match self {
            Self::Strike => "strike",
            Self::Shout => "shout",
            Self::Cast => "cast",
            Self::Effort => "effort",
            Self::Hurt => "hurt",
            Self::BadlyHurt => "badly_hurt",
            Self::Death => "death",
            Self::Victory => "victory",
        }
    }
}

/// What makes the voice of a fighter their own.
#[derive(Clone, Copy)]
struct Throat {
    /// The pitch at rest.
    hertz: f32,
    /// 1 is a grown man of middle height; a smaller mouth has higher tones.
    mouth: f32,
    breath: f32,
    roughness: f32,
    /// How often the folds of the throat flap when it growls.
    growl_hertz: f32,
    growl: f32,
    /// How far the pitch jumps when it matters.
    range: f32,
    /// How hard they push; calm people stay low.
    push: f32,
    /// How long they take.
    length: f32,
    strangeness: Strangeness,
}

#[derive(Clone, Copy, PartialEq)]
enum Strangeness {
    None,
    /// Comes out of an iron cage.
    Helmet,
    /// Three voices that drift in smoke.
    Smoke,
    /// Mostly teeth and air.
    Hiss,
    /// Croaks like a big bird.
    Croak,
    /// A beast under the voice.
    Beast,
    /// Echoes out of a hole without an end.
    Void,
}

const fn throat(hertz: f32, mouth: f32, breath: f32, roughness: f32, range: f32, push: f32, length: f32) -> Throat {
    Throat {
        hertz,
        mouth,
        breath,
        roughness,
        growl_hertz: 34.0,
        growl: 0.0,
        range,
        push,
        length,
        strangeness: Strangeness::None,
    }
}

impl Throat {
    const fn growling(self, growl_hertz: f32, growl: f32) -> Self {
        Self { growl_hertz, growl, ..self }
    }

    const fn with(self, strangeness: Strangeness) -> Self {
        Self { strangeness, ..self }
    }
}

fn throat_of(fighter: FighterName) -> Throat {
    match fighter {
        FighterName::Leo => throat(128.0, 1.0, 0.25, 0.25, 1.15, 0.85, 1.0),
        FighterName::Kai => throat(152.0, 1.06, 0.22, 0.12, 1.3, 0.8, 0.82),
        FighterName::Axel => throat(104.0, 0.93, 0.35, 0.3, 0.85, 0.65, 1.1),
        FighterName::Jonah => throat(92.0, 0.91, 0.3, 0.35, 0.9, 0.8, 1.12),
        FighterName::Mira => throat(252.0, 1.22, 0.45, 0.05, 1.1, 0.55, 0.85),
        FighterName::Kenji => throat(118.0, 0.98, 0.6, 0.2, 0.9, 0.55, 0.75),
        FighterName::Tara => throat(205.0, 1.13, 0.35, 0.2, 1.15, 0.7, 0.9),
        FighterName::Brutus => throat(71.0, 0.81, 0.25, 0.55, 0.9, 1.0, 1.3).growling(27.0, 0.35),
        FighterName::Veer => throat(112.0, 0.95, 0.2, 0.2, 1.2, 0.95, 1.1),
        FighterName::Ishani => throat(222.0, 1.16, 0.3, 0.08, 1.25, 0.75, 1.0),
        FighterName::Morgan => throat(98.0, 0.96, 0.4, 0.6, 1.0, 0.8, 1.05).growling(41.0, 0.25),
        FighterName::Kaal => throat(64.0, 0.86, 0.5, 0.4, 0.7, 0.6, 1.35).with(Strangeness::Void),
        FighterName::Zara => throat(192.0, 1.1, 0.3, 0.35, 1.2, 0.85, 0.92),
        FighterName::Bagha => throat(82.0, 0.84, 0.35, 0.7, 1.15, 1.0, 1.25).growling(31.0, 0.75).with(Strangeness::Beast),
        FighterName::Nyra => throat(214.0, 1.14, 0.65, 0.12, 0.95, 0.5, 1.15),
        FighterName::Otto => throat(138.0, 0.99, 0.3, 0.45, 1.45, 0.9, 0.88),
        FighterName::Hana => throat(286.0, 1.26, 0.35, 0.03, 1.2, 0.6, 0.8),
        FighterName::Vikram => throat(86.0, 0.88, 0.18, 0.35, 1.1, 1.0, 1.2),
        FighterName::Dhruv => throat(134.0, 1.03, 0.42, 0.08, 1.05, 0.6, 0.95),
        FighterName::Rook => throat(88.0, 0.9, 0.35, 0.4, 0.8, 0.8, 1.15).with(Strangeness::Helmet),
        FighterName::Raven => throat(176.0, 1.08, 0.5, 0.9, 1.1, 0.85, 0.85).growling(63.0, 0.85).with(Strangeness::Croak),
        FighterName::Tusk => throat(58.0, 0.76, 0.35, 0.5, 1.05, 1.0, 1.45).growling(22.0, 0.4),
        FighterName::Djinn => throat(108.0, 0.97, 0.7, 0.2, 1.0, 0.7, 1.25).with(Strangeness::Smoke),
        FighterName::Naga => throat(146.0, 1.05, 0.8, 0.3, 0.9, 0.6, 1.1).with(Strangeness::Hiss),
        FighterName::Luna => throat(238.0, 1.18, 0.6, 0.02, 0.9, 0.45, 1.1),
        FighterName::Tenzin => throat(106.0, 0.96, 0.55, 0.1, 0.55, 0.4, 1.0),
    }
}

/// The five lowest tones of an open mouth, in hertz.
type Mouth = [f32; 5];
const WIDE: Mouth = [760.0, 1220.0, 2580.0, 3500.0, 4500.0];
const ROUND: Mouth = [520.0, 920.0, 2450.0, 3300.0, 4300.0];
const HALF_OPEN: Mouth = [600.0, 1380.0, 2480.0, 3450.0, 4450.0];
const CLOSING: Mouth = [380.0, 1180.0, 2350.0, 3300.0, 4200.0];
const TIGHT: Mouth = [460.0, 1750.0, 2550.0, 3600.0, 4600.0];

/// Calm people do not cry out at the end.
const LAST_BREATH: u8 = 1;

/// Everything one utterance does over its time; all curves run from 0 to 1.
struct Gesture {
    seconds: f32,
    /// Octaves above the pitch at rest.
    octaves: &'static [(f32, f32)],
    voice: &'static [(f32, f32)],
    breath: &'static [(f32, f32)],
    mouths: [Mouth; 3],
    strain: f32,
}

fn gesture(utterance: Utterance, variant: u8) -> Gesture {
    match (utterance, variant) {
        (Utterance::Strike, 0) => Gesture {
            seconds: 0.24,
            octaves: &[(0.0, 0.15), (0.2, 0.42), (1.0, -0.15)],
            voice: &[(0.08, 0.0), (0.2, 1.0), (0.5, 0.6), (0.85, 0.0)],
            breath: &[(0.0, 0.0), (0.08, 0.9), (0.3, 0.3), (1.0, 0.0)],
            mouths: [HALF_OPEN, WIDE, HALF_OPEN],
            strain: 0.45,
        },
        (Utterance::Strike, 1) => Gesture {
            seconds: 0.2,
            octaves: &[(0.0, 0.3), (0.3, 0.2), (1.0, -0.2)],
            voice: &[(0.0, 0.0), (0.06, 1.0), (0.4, 0.5), (0.62, 0.0)],
            breath: &[(0.3, 0.1), (0.65, 0.8), (1.0, 0.0)],
            mouths: [CLOSING, ROUND, CLOSING],
            strain: 0.4,
        },
        (Utterance::Strike, _) => Gesture {
            seconds: 0.22,
            octaves: &[(0.0, 0.0), (1.0, -0.3)],
            voice: &[(0.0, 0.0), (0.2, 0.16), (0.6, 0.0)],
            breath: &[(0.0, 0.0), (0.12, 1.3), (0.4, 0.6), (1.0, 0.0)],
            mouths: [TIGHT, HALF_OPEN, CLOSING],
            strain: 0.2,
        },
        (Utterance::Shout, 0) => Gesture {
            seconds: 0.46,
            octaves: &[(0.0, 0.1), (0.22, 0.75), (0.6, 0.6), (1.0, -0.1)],
            voice: &[(0.04, 0.0), (0.16, 1.0), (0.6, 0.85), (0.95, 0.0)],
            breath: &[(0.0, 0.0), (0.05, 0.9), (0.2, 0.25), (0.8, 0.45), (1.0, 0.0)],
            mouths: [HALF_OPEN, WIDE, WIDE],
            strain: 0.8,
        },
        (Utterance::Shout, _) => Gesture {
            seconds: 0.38,
            octaves: &[(0.0, 0.35), (0.3, 0.55), (1.0, 0.0)],
            voice: &[(0.0, 0.0), (0.1, 0.9), (0.45, 1.0), (0.9, 0.0)],
            breath: &[(0.0, 0.3), (0.4, 0.3), (0.85, 0.6), (1.0, 0.0)],
            mouths: [TIGHT, HALF_OPEN, ROUND],
            strain: 0.9,
        },
        (Utterance::Cast, _) => Gesture {
            seconds: 0.72,
            octaves: &[(0.0, -0.1), (0.35, 0.15), (0.55, 0.7), (0.8, 0.5), (1.0, 0.05)],
            voice: &[(0.0, 0.0), (0.2, 0.25), (0.45, 0.4), (0.55, 1.0), (0.8, 0.7), (1.0, 0.0)],
            breath: &[(0.0, 0.5), (0.3, 0.7), (0.5, 0.4), (0.85, 0.5), (1.0, 0.0)],
            mouths: [CLOSING, WIDE, ROUND],
            strain: 0.75,
        },
        (Utterance::Effort, _) => Gesture {
            seconds: 0.2,
            octaves: &[(0.0, 0.1), (0.4, 0.3), (1.0, 0.05)],
            voice: &[(0.0, 0.0), (0.1, 0.6), (0.5, 0.3), (0.8, 0.0)],
            breath: &[(0.0, 0.2), (0.5, 0.7), (1.0, 0.0)],
            mouths: [CLOSING, CLOSING, HALF_OPEN],
            strain: 0.35,
        },
        (Utterance::Hurt, 0) => Gesture {
            seconds: 0.26,
            octaves: &[(0.0, 0.6), (0.25, 0.4), (1.0, -0.2)],
            voice: &[(0.0, 0.0), (0.05, 1.0), (0.4, 0.6), (0.85, 0.0)],
            breath: &[(0.0, 0.5), (0.3, 0.2), (0.7, 0.5), (1.0, 0.0)],
            mouths: [HALF_OPEN, HALF_OPEN, CLOSING],
            strain: 0.55,
        },
        (Utterance::Hurt, 1) => Gesture {
            seconds: 0.3,
            octaves: &[(0.0, 0.2), (0.2, 0.45), (1.0, 0.05)],
            voice: &[(0.0, 0.0), (0.08, 0.8), (0.55, 0.7), (0.95, 0.0)],
            breath: &[(0.0, 0.1), (0.9, 0.2), (1.0, 0.0)],
            mouths: [CLOSING, CLOSING, CLOSING],
            strain: 0.7,
        },
        (Utterance::Hurt, _) => Gesture {
            seconds: 0.28,
            octaves: &[(0.0, 0.3), (1.0, -0.35)],
            voice: &[(0.0, 0.0), (0.05, 0.75), (0.25, 0.35), (0.6, 0.0)],
            breath: &[(0.0, 1.0), (0.4, 0.8), (1.0, 0.0)],
            mouths: [WIDE, HALF_OPEN, CLOSING],
            strain: 0.35,
        },
        (Utterance::BadlyHurt, 0) => Gesture {
            seconds: 0.55,
            octaves: &[(0.0, 0.5), (0.15, 0.95), (0.5, 0.7), (1.0, -0.1)],
            voice: &[(0.0, 0.0), (0.05, 1.0), (0.55, 0.85), (1.0, 0.0)],
            breath: &[(0.0, 0.5), (0.4, 0.3), (0.85, 0.7), (1.0, 0.0)],
            mouths: [WIDE, WIDE, HALF_OPEN],
            strain: 1.0,
        },
        (Utterance::BadlyHurt, _) => Gesture {
            seconds: 0.5,
            octaves: &[(0.0, 0.7), (0.3, 0.5), (1.0, -0.25)],
            voice: &[(0.0, 0.0), (0.04, 1.0), (0.4, 0.8), (0.9, 0.0)],
            breath: &[(0.0, 0.8), (0.5, 0.4), (0.9, 0.8), (1.0, 0.0)],
            mouths: [HALF_OPEN, ROUND, CLOSING],
            strain: 0.9,
        },
        (Utterance::Death, LAST_BREATH) => Gesture {
            seconds: 1.15,
            octaves: &[(0.0, 0.35), (0.12, 0.5), (0.5, 0.05), (1.0, -0.45)],
            voice: &[(0.0, 0.0), (0.03, 0.9), (0.25, 0.5), (0.5, 0.16), (0.75, 0.0)],
            breath: &[(0.0, 0.5), (0.25, 0.7), (0.6, 1.0), (1.0, 0.0)],
            mouths: [HALF_OPEN, ROUND, CLOSING],
            strain: 0.55,
        },
        (Utterance::Death, _) => Gesture {
            seconds: 1.25,
            octaves: &[(0.0, 0.6), (0.1, 1.05), (0.35, 0.85), (0.6, 0.35), (0.85, -0.25), (1.0, -0.5)],
            voice: &[(0.0, 0.0), (0.02, 1.0), (0.35, 0.9), (0.55, 0.45), (0.72, 0.18), (0.85, 0.0)],
            breath: &[(0.0, 0.6), (0.3, 0.35), (0.6, 0.6), (0.8, 0.75), (1.0, 0.0)],
            mouths: [WIDE, WIDE, CLOSING],
            strain: 1.0,
        },
        (Utterance::Victory, _) => Gesture {
            seconds: 0.85,
            octaves: &[(0.0, 0.0), (0.2, 0.3), (0.45, 0.5), (0.8, 0.35), (1.0, 0.1)],
            voice: &[(0.0, 0.0), (0.12, 0.8), (0.6, 1.0), (1.0, 0.0)],
            breath: &[(0.0, 0.6), (0.2, 0.25), (0.8, 0.4), (1.0, 0.0)],
            mouths: [HALF_OPEN, ROUND, WIDE],
            strain: 0.6,
        },
    }
}

/// A single tone of the mouth.
#[derive(Clone, Copy, Default)]
struct MouthTone {
    first: f32,
    second: f32,
    gain: f32,
    near: f32,
    far: f32,
}

impl MouthTone {
    fn tune(&mut self, hertz: f32, width_hertz: f32) {
        let keep = (-PI * width_hertz / RATE).exp();
        self.far = -keep * keep;
        self.near = 2.0 * keep * (TAU * (hertz / RATE).min(0.46)).cos();
        self.gain = 1.0 - self.near - self.far;
    }

    fn pass(&mut self, sample: f32) -> f32 {
        let output = self.gain * sample + self.near * self.first + self.far * self.second;
        self.second = self.first;
        self.first = output;
        output
    }
}

fn mouth_at(mouths: &[Mouth; 3], share: f32, tone: usize) -> f32 {
    along(&[(0.0, mouths[0][tone]), (0.35, mouths[1][tone]), (1.0, mouths[2][tone])], share)
}

/// The folds of the throat: open slowly, shut at once. One turn of the returned wave is one puff of air.
fn puff(turn: f32, open_share: f32) -> f32 {
    if turn >= open_share {
        let closed = (turn - open_share) / (1.0 - open_share);
        return -0.55 * (-closed * 14.0).exp();
    }
    let place = turn / open_share;
    2.0 * place - 3.0 * place * place + 0.45 * (1.0 - place) * place
}

fn sing(throat: &Throat, gesture: &Gesture, seed: u64) -> Tape {
    let seconds = gesture.seconds * throat.length;
    let mut tape = Tape::silent(seed, seconds);
    let strain = (gesture.strain * (0.45 + throat.push * 0.7)).min(1.0);
    // Nobody cries out with a clean voice.
    let own_roughness = throat.roughness + 0.3 * (strain - 0.5).max(0.0);
    let pitch_shift = tape.between(-0.06, 0.06);
    let open_share = 0.72 - 0.26 * strain;
    let roughness = own_roughness * (0.45 + 0.75 * strain);
    let growl = throat.growl * (0.5 + 0.5 * strain);
    let (mut turn, mut growl_turn) = (0.0f32, 0.0f32);
    let (mut stumble, mut strength, mut is_odd) = (1.0f32, 1.0f32, false);
    let (mut hertz, mut voice, mut breath) = (throat.hertz, 0.0f32, 0.0f32);
    let (mut dull, mut wander) = (0.0f32, 0.0f32);
    let mut tones = [MouthTone::default(); 5];
    let mut breath_sieve = Sieve::default();
    breath_sieve.tune(900.0, 0.7);
    let brightness = 0.3 + 0.6 * strain;
    let mut edge_sieve = Sieve::default();
    edge_sieve.tune(3200.0, 0.7);
    for index in 0..tape.samples.len() {
        let share = index as f32 / tape.samples.len() as f32;
        if index % STEP == 0 {
            wander += (tape.white() - wander) * 0.09;
            let octaves = along(gesture.octaves, share) * throat.range + pitch_shift + wander * 0.2;
            hertz = throat.hertz * octaves.exp2();
            voice = along(gesture.voice, share);
            breath = along(gesture.breath, share) * (0.25 + throat.breath);
            let wider = 1.0 + 0.16 * strain;
            for (number, tone) in tones.iter_mut().enumerate() {
                let pitch = mouth_at(&gesture.mouths, share, number) * throat.mouth * if number == 0 { wider } else { 1.0 };
                // A shrill voice pulls the lowest tone of the mouth up with it.
                let pitch = if number == 0 { pitch.max(hertz * 1.03) } else { pitch };
                let width = [85.0, 105.0, 170.0, 260.0, 360.0][number] * (1.0 + 0.7 * throat.breath);
                tone.tune(pitch, width);
            }
        }
        turn += hertz * stumble / RATE;
        if turn >= 1.0 {
            turn -= 1.0;
            is_odd = !is_odd;
            stumble = 1.0 + tape.white() * (0.018 + 0.12 * roughness);
            strength = 1.0 - tape.chance() * 0.55 * roughness - if is_odd { 0.45 * roughness } else { 0.0 };
        }
        growl_turn = (growl_turn + throat.growl_hertz * stumble / RATE).fract();
        let flap = 1.0 - growl * (0.5 + 0.5 * (growl_turn * TAU).sin()).powi(2);
        let pushed = puff(turn, open_share) * strength * flap;
        dull += (pushed - dull) * brightness;
        let white = tape.white();
        let air = breath_sieve.pass(white, Band::High);
        let open = if turn < open_share { 1.0 } else { 0.35 };
        let air_in_voice = air * voice * (0.05 + 0.16 * throat.breath + 0.18 * roughness) * open * flap;
        let source = dull * voice + air_in_voice + air * breath * 0.42;
        // The teeth let some of the sharp edge through that the mouth would swallow; five tones turn the wave upside down, so it is taken away to add up.
        let edge = edge_sieve.pass(source, Band::High) * (0.1 + 0.22 * strain);
        tape.samples[index] = tones.iter_mut().fold(source, |sample, tone| tone.pass(sample)) - edge;
    }
    tape
}

fn make_strange(tape: &mut Tape, throat: &Throat, gesture: &Gesture) {
    let seconds = tape.seconds();
    match throat.strangeness {
        Strangeness::None => {}
        Strangeness::Helmet => {
            tape.filter(210.0, Band::High);
            tape.filter(4200.0, Band::Low);
            for (hertz, strength) in [(410.0, 1.3), (930.0, 1.5), (1640.0, 1.2), (2720.0, 1.0)] {
                tape.resonate(hertz, 14.0, strength);
            }
            tape.echo(0.0031, 0.55, 0.06);
        }
        Strangeness::Smoke => {
            let own = std::mem::take(&mut tape.samples);
            let length = own.len() + samples_in(0.35);
            tape.samples = vec![0.0; length];
            for (delay, sway, rate, volume) in [(0.0, 0.0, 0.0, 0.7), (0.021, 0.004, 2.3, 0.6), (0.047, 0.007, 1.4, 0.55), (0.12, 0.009, 0.9, 0.3), (0.23, 0.012, 0.7, 0.18)] {
                for index in 0..length {
                    let age = index as f32 / RATE;
                    let place = (age - delay - sway * (1.0 + (age * rate * TAU).sin())) * RATE;
                    if place >= 0.0 && (place as usize) + 1 < own.len() {
                        let (near, share) = (place as usize, place.fract());
                        tape.samples[index] += (own[near] * (1.0 - share) + own[near + 1] * share) * volume;
                    }
                }
            }
            let strength = tape.peak() * 0.5;
            tape.hiss(swell(strength, seconds * 0.4, seconds + 0.3), 500.0, 1500.0, Band::Around(1.2));
        }
        Strangeness::Hiss => {
            let loudest = tape.peak();
            tape.samples.iter_mut().for_each(|sample| *sample *= 0.45);
            let mut teeth = Tape::new(77 + tape.samples.len() as u64);
            teeth.moving_hiss(swell(1.0, seconds * 0.18, seconds * 1.15), &[(0.0, 4600.0), (0.3, 6900.0), (1.0, 5200.0)], Band::Around(1.9));
            teeth.moving_hiss(swell(0.4, seconds * 0.2, seconds), &[(0.0, 2500.0), (1.0, 2100.0)], Band::Around(3.0));
            teeth.flutter(27.0, 0.45);
            let volume = loudest * 0.55 / teeth.peak().max(1e-6);
            tape.mix(&teeth, 0.0, volume);
        }
        Strangeness::Croak => {
            tape.resonate(1350.0 * throat.mouth, 5.0, 1.6);
            tape.resonate(2150.0 * throat.mouth, 6.0, 1.3);
            tape.filter(420.0, Band::High);
            tape.drive(2.2);
        }
        Strangeness::Beast => {
            let loudest = tape.peak();
            let mut chest = Tape::new(91 + tape.samples.len() as u64);
            let volume = 0.4 + 0.6 * gesture.strain;
            chest.moving_hiss(swell(volume, seconds * 0.25, seconds), &[(0.0, 210.0), (0.3, 430.0), (1.0, 170.0)], Band::Around(1.8));
            chest.moving_hiss(swell(volume * 0.5, seconds * 0.25, seconds), &[(0.0, 640.0), (0.3, 1150.0), (1.0, 520.0)], Band::Around(2.4));
            chest.flutter(throat.growl_hertz, 0.85);
            let share = loudest * 0.9 / chest.peak().max(1e-6);
            tape.mix(&chest, 0.0, share);
            tape.drive(1.8);
        }
        Strangeness::Void => {
            tape.filter(2600.0, Band::Low);
            tape.echo(0.071, 0.55, 0.5);
            let strength = tape.peak() * 0.3;
            tape.tone(swell(strength, seconds * 0.3, seconds * 1.2), throat.hertz * 0.5, throat.hertz * 0.42);
        }
    }
}

pub fn recorded_voice(fighter: FighterName, utterance: Utterance, variant: u8) -> Option<Tape> {
    // The recordings keep the first names of the fighters, which the game no longer shows.
    let speaker = format!("{fighter:?}").to_lowercase();
    recording(&format!("voices/{speaker}_{}_{variant}", utterance.file_word()))
}

pub fn voice_sound(fighter: FighterName, utterance: Utterance, variant: u8) -> Tape {
    recorded_voice(fighter, utterance, variant).unwrap_or_else(|| made_voice(fighter, utterance, variant))
}

fn made_voice(fighter: FighterName, utterance: Utterance, variant: u8) -> Tape {
    let throat = throat_of(fighter);
    let is_calm = throat.push < 0.65;
    let mut gesture = gesture(utterance, if utterance == Utterance::Death && is_calm { LAST_BREATH } else { variant });
    let favourite = [WIDE, ROUND, HALF_OPEN, TIGHT][fighter as usize % 4];
    for mouth in &mut gesture.mouths {
        *mouth = std::array::from_fn(|tone| mouth[tone] * 0.65 + favourite[tone] * 0.35);
    }
    let mut tape = sing(&throat, &gesture, 20_000 + fighter as u64 * 64 + utterance as u64 * 8 + u64::from(variant));
    if throat.mouth < 0.9 {
        let strength = tape.peak();
        let length = tape.seconds();
        // A big chest hums along.
        tape.resonate(throat.hertz * 1.9, 1.2, 0.9);
        tape.hiss(swell(strength * 0.12, length * 0.3, length), 240.0, 130.0, Band::Around(1.2));
    }
    if gesture.strain * throat.push > 0.6 {
        tape.drive(0.9 + gesture.strain * 0.8);
    }
    make_strange(&mut tape, &throat, &gesture);
    if utterance == Utterance::Death {
        let (strength, length) = (tape.peak(), tape.seconds());
        tape.hiss(struck(strength * 0.18, 0.5).at(length * 0.72).rising(0.2), 700.0 * throat.mouth, 420.0 * throat.mouth, Band::Around(1.6));
        tape.echo(0.083, 0.22, 0.25);
    }
    tape
}
