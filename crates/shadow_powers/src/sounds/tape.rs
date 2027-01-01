//! The tools every sound is built from: shaped noise, tones, struck things and small grains on a strip of samples.

use fight_core::random::SeededRandom;
use std::f32::consts::{PI, TAU};

pub const SAMPLES_PER_SECOND: u32 = 44_100;
pub const RATE: f32 = SAMPLES_PER_SECOND as f32;
/// Slow changes are worked out once per step and not for every sample.
const STEP: usize = 16;
const SUDDEN_ATTACK_SECONDS: f32 = 0.0008;
/// Every clip is brought to this loudness, so the mixing desk knows what it gets.
const REFERENCE_LOUDNESS: f32 = 0.1;
const HIGHEST_PEAK: f32 = 0.97;
/// The deepest sounds would need more than the speakers can give.
const HIGHEST_VOLUME: f32 = 0.75;

pub fn samples_in(seconds: f32) -> usize {
    (seconds * RATE) as usize
}

pub fn decibels(level: f32) -> f32 {
    10.0f32.powf(level / 20.0)
}

/// A value between the points of a curve; before the first and after the last point it stays the same.
pub fn along(points: &[(f32, f32)], place: f32) -> f32 {
    let Some(next) = points.iter().position(|(at, _)| *at > place) else {
        return points.last().map_or(0.0, |(_, height)| *height);
    };
    if next == 0 {
        return points[0].1;
    }
    let ((from, low), (to, high)) = (points[next - 1], points[next]);
    let share = (place - from) / (to - from);
    low + (high - low) * share * share * (3.0 - 2.0 * share)
}

/// A smooth curve through four samples; the share says how far it is from the second to the third.
pub fn curve_between([before, from, to, after]: [f32; 4], share: f32) -> f32 {
    let slope = (to - before) * 0.5;
    let bend = before - 2.5 * from + 2.0 * to - 0.5 * after;
    let twist = (after - before) * 0.5 + 1.5 * (from - to);
    ((twist * share + bend) * share + slope) * share + from
}

#[derive(Clone, Copy)]
enum Fading {
    /// Falls quickly at first, like everything that was struck.
    Struck(f32),
    /// Comes and goes softly.
    Soft,
    /// Stays the same, for loops.
    Steady,
}

#[derive(Clone, Copy)]
pub struct Envelope {
    volume: f32,
    start_seconds: f32,
    attack_seconds: f32,
    seconds: f32,
    fading: Fading,
}

pub const fn struck(volume: f32, seconds: f32) -> Envelope {
    Envelope {
        volume,
        start_seconds: 0.0,
        attack_seconds: SUDDEN_ATTACK_SECONDS,
        seconds,
        fading: Fading::Struck(5.5),
    }
}

pub const fn swell(volume: f32, attack_seconds: f32, seconds: f32) -> Envelope {
    Envelope {
        volume,
        start_seconds: 0.0,
        attack_seconds,
        seconds,
        fading: Fading::Soft,
    }
}

pub const fn steady(volume: f32, seconds: f32) -> Envelope {
    Envelope {
        volume,
        start_seconds: 0.0,
        attack_seconds: 0.0,
        seconds,
        fading: Fading::Steady,
    }
}

impl Envelope {
    pub const fn at(self, start_seconds: f32) -> Self {
        Self { start_seconds, ..self }
    }

    /// Rises slower but still fades like something struck.
    pub const fn rising(self, attack_seconds: f32) -> Self {
        Self { attack_seconds, ..self }
    }

    fn loudness(&self, age_seconds: f32) -> f32 {
        if age_seconds < self.attack_seconds {
            let share = age_seconds / self.attack_seconds;
            return self.volume * share * share * (3.0 - 2.0 * share);
        }
        let share = ((age_seconds - self.attack_seconds) / (self.seconds - self.attack_seconds).max(1e-4)).min(1.0);
        self.volume
            * match self.fading {
                Fading::Struck(steepness) => (-steepness * share).exp() * (1.0 - share),
                Fading::Soft => (share * PI * 0.5).cos().powi(2),
                Fading::Steady => 1.0,
            }
    }
}

#[derive(Clone, Copy)]
pub enum Band {
    Low,
    /// Around the pitch; the number says how narrow.
    Around(f32),
    High,
}

/// A filter whose pitch may move while it runs.
#[derive(Clone, Copy, Default)]
pub struct Sieve {
    bend: f32,
    damping: f32,
    first: f32,
    second: f32,
}

impl Sieve {
    pub fn tune(&mut self, hertz: f32, sharpness: f32) {
        self.bend = (PI * (hertz / RATE).clamp(0.0001, 0.45)).tan();
        self.damping = 1.0 / sharpness;
    }

    pub fn pass(&mut self, sample: f32, band: Band) -> f32 {
        let (bend, damping) = (self.bend, self.damping);
        let high = (sample - (damping + bend) * self.first - self.second) / (1.0 + bend * (bend + damping));
        let middle = self.first + bend * high;
        let low = self.second + bend * middle;
        self.first = middle + bend * high;
        self.second = low + bend * middle;
        match band {
            Band::Low => low,
            Band::Around(_) => middle * damping,
            Band::High => high,
        }
    }
}

/// How something rings when it is struck: pitch, loudness and length of each of its tones, compared with the lowest one.
pub type Ringing = &'static [(f32, f32, f32)];

pub const STEEL: Ringing = &[(1.0, 1.0, 1.0), (2.756, 0.8, 0.8), (2.79, 0.5, 0.7), (5.404, 0.6, 0.5), (8.933, 0.4, 0.3), (9.02, 0.3, 0.28), (13.34, 0.25, 0.16)];
pub const PLATE: Ringing = &[(1.0, 1.0, 1.0), (1.47, 0.7, 0.9), (2.09, 0.8, 0.7), (2.56, 0.6, 0.65), (3.42, 0.5, 0.45), (4.16, 0.45, 0.4), (5.43, 0.35, 0.28), (7.3, 0.25, 0.18)];
pub const BELL: Ringing = &[(0.5, 0.5, 1.3), (1.0, 1.0, 1.0), (1.19, 0.7, 0.8), (1.5, 0.45, 0.65), (2.0, 0.6, 0.6), (2.52, 0.35, 0.4), (3.01, 0.3, 0.3), (4.17, 0.2, 0.2)];
pub const WOOD: Ringing = &[(1.0, 1.0, 1.0), (2.57, 0.55, 0.6), (4.7, 0.35, 0.35), (7.1, 0.2, 0.2)];
pub const SKIN: Ringing = &[(1.0, 1.0, 1.0), (1.59, 0.6, 0.55), (2.14, 0.45, 0.42), (2.3, 0.35, 0.36), (2.65, 0.3, 0.3), (3.16, 0.2, 0.22)];
pub const GLASS: Ringing = &[(1.0, 1.0, 1.0), (2.32, 0.8, 0.75), (4.25, 0.6, 0.5), (6.63, 0.45, 0.35), (9.38, 0.3, 0.2)];

/// Many tiny sounds thrown over a stretch of time.
#[derive(Clone, Copy)]
pub struct Grains {
    pub start_seconds: f32,
    pub seconds: f32,
    pub per_second: f32,
    pub lowest_hertz: f32,
    pub highest_hertz: f32,
    pub length_seconds: f32,
    pub volume: f32,
    /// 0 is all noise, 1 is all tone.
    pub tone_share: f32,
}

pub struct Tape {
    pub samples: Vec<f32>,
    dice: SeededRandom,
}

impl Tape {
    pub fn new(seed: u64) -> Self {
        Self {
            samples: Vec::new(),
            dice: SeededRandom::new(seed),
        }
    }

    pub fn silent(seed: u64, seconds: f32) -> Self {
        Self {
            samples: vec![0.0; samples_in(seconds)],
            dice: SeededRandom::new(seed),
        }
    }

    /// The recording at the speed of all tapes, without a click at its end.
    pub fn of_recording(recorded: &[f32], samples_per_second: u32) -> Self {
        let step = samples_per_second as f32 / RATE;
        let recorded_at = |index: isize| usize::try_from(index).ok().and_then(|index| recorded.get(index)).copied().unwrap_or(0.0);
        let samples = (0..(recorded.len() as f32 / step) as usize)
            .map(|index| {
                let place = index as f32 * step;
                let near = place as isize;
                curve_between([-1, 0, 1, 2].map(|offset| recorded_at(near + offset)), place.fract())
            })
            .collect();
        let mut tape = Self { samples, ..Self::new(0) };
        tape.fade_out(0.01);
        tape
    }

    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / RATE
    }

    /// Between 0 and 1.
    pub fn chance(&mut self) -> f32 {
        (self.dice.next_u64() >> 40) as f32 / 16_777_216.0
    }

    pub fn between(&mut self, lowest: f32, highest: f32) -> f32 {
        lowest + (highest - lowest) * self.chance()
    }

    /// Between -1 and 1.
    pub fn white(&mut self) -> f32 {
        self.chance() * 2.0 - 1.0
    }

    fn make_room(&mut self, last: usize) {
        if self.samples.len() < last {
            self.samples.resize(last, 0.0);
        }
    }

    /// The sample maker is told how much of the sound has passed, as a share and in seconds.
    pub fn add(&mut self, envelope: Envelope, mut sample_at: impl FnMut(&mut Self, f32, f32) -> f32) {
        let first = samples_in(envelope.start_seconds);
        let count = samples_in(envelope.seconds);
        self.make_room(first + count);
        let mut loudness = 0.0;
        let mut growth = 0.0;
        for index in 0..count {
            if index % STEP == 0 {
                let age_seconds = index as f32 / RATE;
                loudness = envelope.loudness(age_seconds);
                growth = (envelope.loudness(age_seconds + STEP as f32 / RATE) - loudness) / STEP as f32;
            }
            let age_seconds = index as f32 / RATE;
            let sample = sample_at(self, age_seconds / envelope.seconds, age_seconds);
            self.samples[first + index] += sample * loudness;
            loudness += growth;
        }
    }

    /// Noise through a filter that moves from one pitch to another.
    pub fn hiss(&mut self, envelope: Envelope, from_hertz: f32, to_hertz: f32, band: Band) {
        self.moving_hiss(envelope, &[(0.0, from_hertz), (1.0, to_hertz)], band);
    }

    pub fn moving_hiss(&mut self, envelope: Envelope, hertz: &[(f32, f32)], band: Band) {
        let sharpness = if let Band::Around(sharpness) = band { sharpness } else { 0.75 };
        let louder = if let Band::Around(sharpness) = band { sharpness.sqrt() * 2.2 } else { 1.0 };
        let mut sieve = Sieve::default();
        let mut steps = 0;
        self.add(envelope, |tape, share, _| {
            if steps % STEP == 0 {
                sieve.tune(along(hertz, share), sharpness);
            }
            steps += 1;
            let white = tape.white();
            sieve.pass(white, band) * louder
        });
    }

    pub fn tone(&mut self, envelope: Envelope, from_hertz: f32, to_hertz: f32) {
        let mut turn = 0.0f32;
        let ratio = (to_hertz / from_hertz).ln();
        self.add(envelope, |_, share, _| {
            turn = (turn + from_hertz * (ratio * share).exp() / RATE).fract();
            (turn * TAU).sin()
        });
    }

    /// A low blow: the pitch falls at once and then stays.
    pub fn thump(&mut self, envelope: Envelope, from_hertz: f32, to_hertz: f32, falling_seconds: f32) {
        let mut turn = 0.0f32;
        self.add(envelope, |_, _, age_seconds| {
            turn = (turn + (to_hertz + (from_hertz - to_hertz) * (-age_seconds / falling_seconds).exp()) / RATE).fract();
            (turn * TAU).sin()
        });
    }

    /// Something that rings after a blow; `seconds` is how long its lowest tone can be heard.
    pub fn ring(&mut self, ringing: Ringing, hertz: f32, seconds: f32, volume: f32, start_seconds: f32) {
        for &(ratio, loudness, length) in ringing {
            let pitch = hertz * ratio * self.between(0.994, 1.006);
            if pitch < RATE * 0.45 {
                self.ping(pitch, seconds * length, volume * loudness * 0.4, start_seconds);
            }
        }
    }

    pub fn ping(&mut self, hertz: f32, seconds: f32, volume: f32, start_seconds: f32) {
        let first = samples_in(start_seconds);
        let count = samples_in(seconds);
        self.make_room(first + count);
        let keep = (-6.9 / count.max(1) as f32).exp();
        let (turn_sine, turn_cosine) = (TAU * hertz / RATE).sin_cos();
        let phase = self.between(0.0, TAU);
        let (mut real, mut imaginary) = (phase.cos() * volume, phase.sin() * volume);
        for (index, sample) in self.samples[first..first + count].iter_mut().enumerate() {
            let attack = (index as f32 / 24.0).min(1.0);
            *sample += imaginary * attack;
            (real, imaginary) = ((real * turn_cosine - imaginary * turn_sine) * keep, (real * turn_sine + imaginary * turn_cosine) * keep);
        }
    }

    pub fn scatter(&mut self, grains: Grains) {
        self.scatter_shaped(grains, |_| 1.0);
    }

    /// The shape says how loud and how dense the grains are along the way.
    pub fn scatter_shaped(&mut self, grains: Grains, shape: impl Fn(f32) -> f32) {
        let count = (grains.seconds * grains.per_second) as usize;
        for _ in 0..count {
            let share = self.chance();
            let strength = shape(share);
            if self.chance() > strength {
                continue;
            }
            let hertz = grains.lowest_hertz * (grains.highest_hertz / grains.lowest_hertz).powf(self.chance());
            let length = grains.length_seconds * self.between(0.5, 1.5);
            let volume = grains.volume * self.between(0.25, 1.0) * strength;
            let start = grains.start_seconds + grains.seconds * share;
            if grains.tone_share > 0.0 {
                self.ping(hertz, length, volume * grains.tone_share, start);
            }
            if grains.tone_share < 1.0 {
                self.hiss(struck(volume * (1.0 - grains.tone_share), length).at(start), hertz, hertz * 0.7, Band::Around(1.6));
            }
        }
    }

    pub fn mix(&mut self, other: &Tape, start_seconds: f32, volume: f32) {
        let first = samples_in(start_seconds);
        self.make_room(first + other.samples.len());
        for (sample, added) in self.samples[first..].iter_mut().zip(&other.samples) {
            *sample += added * volume;
        }
    }

    /// Turns the loudness up and down all the time.
    pub fn flutter(&mut self, times_per_second: f32, depth: f32) {
        let mut turn = self.chance();
        for sample in &mut self.samples {
            turn = (turn + times_per_second / RATE).fract();
            *sample *= 1.0 - depth * (0.5 + 0.5 * (turn * TAU).cos());
        }
    }

    pub fn drive(&mut self, strength: f32) {
        let loudest = self.peak().max(1e-6);
        for sample in &mut self.samples {
            *sample = (*sample / loudest * strength).tanh() * loudest / strength.tanh();
        }
    }

    pub fn filter(&mut self, hertz: f32, band: Band) {
        let sharpness = if let Band::Around(sharpness) = band { sharpness } else { 0.707 };
        let mut sieve = Sieve::default();
        sieve.tune(hertz, sharpness);
        for sample in &mut self.samples {
            *sample = sieve.pass(*sample, band);
        }
    }

    /// Lifts a small band of pitches, like a hollow body does.
    pub fn resonate(&mut self, hertz: f32, sharpness: f32, strength: f32) {
        let mut sieve = Sieve::default();
        sieve.tune(hertz, sharpness);
        for sample in &mut self.samples {
            *sample += sieve.pass(*sample, Band::Around(sharpness)) * strength;
        }
    }

    /// The same sound again and again, each time weaker and duller.
    pub fn echo(&mut self, gap_seconds: f32, keep: f32, seconds_more: f32) {
        let gap = samples_in(gap_seconds).max(1);
        let length = self.samples.len() + samples_in(seconds_more);
        self.samples.resize(length, 0.0);
        let mut dull = 0.0;
        for index in gap..length {
            dull += (self.samples[index - gap] - dull) * 0.45;
            self.samples[index] += dull * keep;
        }
    }

    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    /// The loudest 60 milliseconds as the ear hears them: deep sounds count less, sharp ones more.
    pub fn loudness(&self) -> f32 {
        let window = samples_in(0.06);
        let (mut deep, mut dull) = (0.0f32, 0.0f32);
        let (mut total, mut loudest) = (0.0f64, 0.0f64);
        let mut squares = Vec::with_capacity(self.samples.len());
        for sample in &self.samples {
            deep += (sample - deep) * 0.014;
            let clear = sample - deep;
            dull += (clear - dull) * 0.2;
            let heard = clear + (clear - dull) * 0.58;
            squares.push(heard * heard);
        }
        for (index, square) in squares.iter().enumerate() {
            total += f64::from(*square);
            if index >= window {
                total -= f64::from(squares[index - window]);
            }
            loudest = loudest.max(total);
        }
        (loudest.max(0.0) / window as f64).sqrt() as f32
    }

    /// Nothing below hearing, no step at the start and none at the end.
    fn clean_up(&mut self) {
        self.filter(28.0, Band::High);
        let rise = 30.min(self.samples.len());
        for index in 0..rise {
            self.samples[index] *= index as f32 / rise as f32;
        }
        self.fade_out(0.012);
    }

    fn fade_out(&mut self, seconds: f32) {
        let fall = samples_in(seconds).min(self.samples.len());
        for (index, sample) in self.samples.iter_mut().rev().take(fall).enumerate() {
            *sample *= index as f32 / fall as f32;
        }
    }

    pub fn into_clip(mut self) -> Clip {
        self.clean_up();
        self.pack(1)
    }

    /// Half the memory, for sounds without the highest pitches.
    pub fn into_small_clip(mut self) -> Clip {
        self.clean_up();
        self.pack(2)
    }

    /// The end runs over into the start, so the clip can go round for ever.
    pub fn into_loop(mut self, overlap_seconds: f32) -> Clip {
        self.filter(28.0, Band::High);
        let overlap = samples_in(overlap_seconds);
        let length = (self.samples.len() - overlap) & !1;
        for index in 0..overlap {
            let share = index as f32 / overlap as f32 * PI * 0.5;
            self.samples[index] = self.samples[index] * share.sin() + self.samples[length + index] * share.cos();
        }
        self.samples.truncate(length);
        self.pack_round()
    }

    /// For music: what still rings after the end is heard at the start of the next round.
    pub fn into_bars(mut self, seconds: f32) -> Clip {
        let length = samples_in(seconds) & !1;
        let tail = self.samples.split_off(length.min(self.samples.len()));
        self.samples.resize(length, 0.0);
        for (index, sample) in tail.into_iter().enumerate() {
            self.samples[index % length] += sample;
        }
        self.pack_round()
    }

    fn pack(mut self, every: usize) -> Clip {
        if every == 2 {
            self.samples = halved(&self.samples, |samples, index| samples.get(index as usize).copied().unwrap_or(0.0));
        }
        self.measure(every)
    }

    /// Loops and music do without the highest pitches too.
    fn pack_round(mut self) -> Clip {
        self.samples = halved(&self.samples, |samples, index| samples[index.rem_euclid(samples.len() as isize) as usize]);
        self.measure(2)
    }

    fn measure(self, every: usize) -> Clip {
        let peak = self.peak().max(1e-6);
        let loudness = self.loudness().max(1e-6) / if every == 2 { 1.06 } else { 1.0 };
        let fitted = HIGHEST_PEAK / peak;
        Clip {
            samples: self.samples.iter().map(|sample| (sample * fitted * f32::from(i16::MAX)) as i16).collect(),
            samples_per_second: SAMPLES_PER_SECOND / every as u32,
            volume: (REFERENCE_LOUDNESS / (loudness * fitted)).min(HIGHEST_VOLUME),
        }
    }
}

/// Every second sample, after everything the slower strip cannot hold was filtered out.
fn halved(samples: &[f32], sample_at: impl Fn(&[f32], isize) -> f32) -> Vec<f32> {
    const REACH: isize = 15;
    let weights: Vec<f32> = (-REACH..=REACH)
        .map(|offset| {
            let place = offset as f32;
            let wave = if offset == 0 { 0.5 } else { (PI * place * 0.5).sin() / (PI * place) };
            wave * (0.5 + 0.5 * (PI * place / (REACH + 1) as f32).cos())
        })
        .collect();
    (0..samples.len() / 2)
        .map(|index| weights.iter().zip(-REACH..=REACH).map(|(weight, offset)| weight * sample_at(samples, index as isize * 2 + offset)).sum())
        .collect()
}

/// A finished sound, ready for the mixing desk.
pub struct Clip {
    pub samples: Vec<i16>,
    pub samples_per_second: u32,
    /// Brings the clip to the same loudness as all others.
    pub volume: f32,
}

impl Clip {
    #[cfg(any(test, feature = "rehearsal"))]
    pub fn bytes(&self) -> usize {
        self.samples.len() * 2
    }

    #[cfg(test)]
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.samples_per_second as f32
    }
}
