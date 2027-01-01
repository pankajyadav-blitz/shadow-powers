//! Mixes all sounds into one stream: places them left and right, lets the arena answer, makes room for big moments and never clips.

use super::cue::{Cue, Kind};
use super::library::locked;
use super::tape::{Band, Clip, RATE, SAMPLES_PER_SECOND, Sieve};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_4, PI};
use std::sync::{Arc, Mutex};

pub const BLOCK_FRAMES: usize = 64;
const SOUNDS_AT_ONCE_MAXIMUM: usize = 32;
/// Nobody collects new sounds on a computer without speakers.
const STARTS_WAITING_MAXIMUM: usize = 64;
const LEAVING_SECONDS: f32 = 0.012;
const HIGHEST_OUTPUT: f32 = 0.89;
const LOOK_AHEAD_FRAMES: usize = 128;
const LIMIT_RELEASE_SECONDS: f32 = 0.16;
const DUCK_RELEASE_SECONDS: f32 = 0.55;
const HUSHED_HERTZ: f32 = 380.0;
const OPEN_HERTZ: f32 = 17_000.0;
const HUSHED_VOLUME: f32 = 0.1;
/// A paused fight is heard from behind a wall.
const PAUSED_HUSH: f32 = 0.5;

pub type Frame = [f32; 2];

pub struct Start {
    pub clip: Arc<Clip>,
    pub cue: Cue,
    pub volume: f32,
    /// -1 is left, 1 is right.
    pub side: f32,
    /// Far sounds lose what is above this.
    pub clear_to_hertz: f32,
    pub pace: f32,
    pub wait_seconds: f32,
    /// Sounds of the same mouth cut each other off.
    pub mouth: Option<usize>,
    /// Stays clear while everything else is hushed.
    pub is_close: bool,
}

#[derive(Clone)]
pub struct Bed {
    pub clip: Arc<Clip>,
    pub cue: Cue,
    pub volume: f32,
}

/// Everything goes quiet and dull for a moment.
#[derive(Clone, Copy)]
pub struct Hush {
    pub hold_seconds: f32,
    pub release_seconds: f32,
}

/// What the game tells the mixer.
pub struct Desk {
    starts: Vec<Start>,
    beds: Vec<Bed>,
    hush: Option<Hush>,
    pub is_paused: bool,
    pub sound_level: f32,
    pub music_level: f32,
    pub echo_seconds: f32,
    pub echo_volume: f32,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            starts: Vec::new(),
            beds: Vec::new(),
            hush: None,
            is_paused: false,
            sound_level: 1.0,
            music_level: 1.0,
            echo_seconds: 1.2,
            echo_volume: 0.15,
        }
    }
}

impl Desk {
    pub fn start(&mut self, start: Start) {
        if self.starts.len() < STARTS_WAITING_MAXIMUM {
            self.starts.push(start);
        }
    }

    pub fn lay_beds(&mut self, beds: Vec<Bed>) {
        self.beds = beds;
    }

    pub fn hush(&mut self, hush: Hush) {
        self.hush = Some(hush);
    }
}

fn sample_at(clip: &Clip, index: isize, is_round: bool) -> f32 {
    let length = clip.samples.len() as isize;
    let index = if is_round { index.rem_euclid(length) } else { index };
    if (0..length).contains(&index) { f32::from(clip.samples[index as usize]) / f32::from(i16::MAX) } else { 0.0 }
}

/// A smooth curve through the four samples around the place.
fn read(clip: &Clip, place: f64, is_round: bool) -> f32 {
    let near = place as isize;
    let share = (place - near as f64) as f32;
    let [before, from, to, after] = [-1, 0, 1, 2].map(|offset| sample_at(clip, near + offset, is_round));
    let slope = (to - before) * 0.5;
    let bend = before - 2.5 * from + 2.0 * to - 0.5 * after;
    let twist = (after - before) * 0.5 + 1.5 * (from - to);
    ((twist * share + bend) * share + slope) * share + from
}

struct Playing {
    start: Start,
    place: f64,
    step: f64,
    wait_frames: usize,
    gains: Frame,
    dulling: f32,
    dull: f32,
    /// Falls to 0 once the sound has to make room.
    leaving: Option<f32>,
}

impl Playing {
    fn new(start: Start) -> Self {
        let turn = (start.side.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
        Self {
            place: 0.0,
            step: f64::from(start.clip.samples_per_second) / f64::from(SAMPLES_PER_SECOND) * f64::from(start.pace),
            wait_frames: (start.wait_seconds * RATE) as usize,
            gains: [turn.cos() * start.volume, turn.sin() * start.volume],
            dulling: 1.0 - (-2.0 * PI * start.clear_to_hertz / RATE).exp(),
            dull: 0.0,
            leaving: None,
            start,
        }
    }

    fn is_over(&self) -> bool {
        self.place >= self.start.clip.samples.len() as f64 || self.leaving.is_some_and(|share| share <= 0.0)
    }

    fn next(&mut self) -> f32 {
        if self.wait_frames > 0 {
            self.wait_frames -= 1;
            return 0.0;
        }
        let sample = read(&self.start.clip, self.place, false);
        self.place += self.step;
        self.dull += (sample - self.dull) * self.dulling;
        match &mut self.leaving {
            Some(share) => {
                *share -= 1.0 / (LEAVING_SECONDS * RATE);
                self.dull * share.max(0.0)
            }
            None => self.dull,
        }
    }
}

struct PlayingBed {
    bed: Bed,
    place: f64,
    volume: f32,
    wanted_volume: f32,
}

/// Eight delays that feed each other, for the walls of the arena.
struct Echo {
    lines: [Vec<f32>; 8],
    places: [usize; 8],
    dull: [f32; 8],
}

const ECHO_LENGTHS: [usize; 8] = [1123, 1361, 1559, 1789, 2053, 2287, 2539, 2803];

impl Echo {
    fn new() -> Self {
        Self {
            lines: ECHO_LENGTHS.map(|length| vec![0.0; length]),
            places: [0; 8],
            dull: [0.0; 8],
        }
    }

    fn answer(&mut self, sample: f32, keep: &[f32; 8]) -> Frame {
        let mut heard = [0.0; 8];
        for (number, line) in self.lines.iter().enumerate() {
            self.dull[number] += (line[self.places[number]] - self.dull[number]) * 0.42;
            heard[number] = self.dull[number] * keep[number];
        }
        let shared = heard.iter().sum::<f32>() * 0.25;
        for (number, line) in self.lines.iter_mut().enumerate() {
            // The tiny number keeps the processor from working on numbers too small to hear.
            line[self.places[number]] = sample + heard[number] - shared + 1e-12;
            self.places[number] = (self.places[number] + 1) % line.len();
        }
        [heard[0] - heard[2] + heard[4] - heard[6], heard[1] - heard[3] + heard[5] - heard[7]]
    }
}

/// Sees a loud moment coming and turns down in time.
struct Limiter {
    waiting: VecDeque<Frame>,
    /// Gains that are still needed, lowest first, with the frame they end at.
    lowest: VecDeque<(u64, f32)>,
    recent: VecDeque<f32>,
    total: f64,
    gain: f32,
    frame: u64,
}

impl Limiter {
    fn new() -> Self {
        Self {
            waiting: VecDeque::from(vec![[0.0; 2]; LOOK_AHEAD_FRAMES]),
            lowest: VecDeque::new(),
            recent: VecDeque::from(vec![1.0; LOOK_AHEAD_FRAMES]),
            total: LOOK_AHEAD_FRAMES as f64,
            gain: 1.0,
            frame: 0,
        }
    }

    fn pass(&mut self, frame: Frame) -> Frame {
        let peak = frame[0].abs().max(frame[1].abs());
        let needed = (HIGHEST_OUTPUT / peak.max(1e-9)).min(1.0);
        while self.lowest.back().is_some_and(|(_, gain)| *gain >= needed) {
            self.lowest.pop_back();
        }
        self.lowest.push_back((self.frame + LOOK_AHEAD_FRAMES as u64, needed));
        while self.lowest.front().is_some_and(|(end, _)| *end < self.frame) {
            self.lowest.pop_front();
        }
        self.frame += 1;
        let lowest = self.lowest.front().map_or(1.0, |(_, gain)| *gain);
        self.gain = lowest.min(self.gain + (1.0 - self.gain) / (LIMIT_RELEASE_SECONDS * RATE));
        self.recent.push_back(self.gain);
        self.total += f64::from(self.gain) - f64::from(self.recent.pop_front().unwrap_or(1.0));
        self.waiting.push_back(frame);
        let gain = (self.total / LOOK_AHEAD_FRAMES as f64) as f32;
        self.waiting.pop_front().unwrap_or_default().map(|sample| (sample * gain).clamp(-HIGHEST_OUTPUT, HIGHEST_OUTPUT))
    }
}

pub struct Mixer {
    desk: Arc<Mutex<Desk>>,
    playing: Vec<Playing>,
    beds: Vec<PlayingBed>,
    duck: f32,
    /// Follows the duck softly, or music would click.
    stepped_back: f32,
    hush: f32,
    hush_frames: usize,
    hush_release_seconds: f32,
    is_paused: bool,
    sound_level: f32,
    music_level: f32,
    wanted_levels: (f32, f32),
    echo: Echo,
    echo_keep: [f32; 8],
    echo_volume: f32,
    wall: [Sieve; 2],
    limiter: Limiter,
}

fn nearer(current: f32, wanted: f32, seconds: f32) -> f32 {
    current + (wanted - current) * (1.0 - (-(BLOCK_FRAMES as f32) / (seconds * RATE)).exp())
}

impl Mixer {
    pub fn new(desk: Arc<Mutex<Desk>>) -> Self {
        Self {
            desk,
            playing: Vec::new(),
            beds: Vec::new(),
            duck: 0.0,
            stepped_back: 0.0,
            hush: 0.0,
            hush_frames: 0,
            hush_release_seconds: 1.0,
            is_paused: false,
            sound_level: 1.0,
            music_level: 1.0,
            wanted_levels: (1.0, 1.0),
            echo: Echo::new(),
            echo_keep: [0.0; 8],
            echo_volume: 0.0,
            wall: [Sieve::default(); 2],
            limiter: Limiter::new(),
        }
    }

    fn begin(&mut self, start: Start) {
        let kind = start.cue.kind();
        self.duck = self.duck.max(start.cue.duck());
        for other in &mut self.playing {
            if start.mouth.is_some() && other.start.mouth == start.mouth && other.leaving.is_none() {
                other.leaving = Some(1.0);
            }
        }
        self.make_way(|playing| playing.start.cue.kind() == kind, kind.most_at_once());
        self.make_way(|playing| !matches!(playing.start.cue.kind(), Kind::Ending), SOUNDS_AT_ONCE_MAXIMUM);
        self.playing.push(Playing::new(start));
    }

    /// The oldest ones go first.
    fn make_way(&mut self, belongs: impl Fn(&Playing) -> bool, most: usize) {
        let staying = self.playing.iter().filter(|playing| playing.leaving.is_none() && belongs(playing)).count();
        let leaving = (staying + 1).saturating_sub(most);
        for playing in self.playing.iter_mut().filter(|playing| playing.leaving.is_none() && belongs(playing)).take(leaving) {
            playing.leaving = Some(1.0);
        }
    }

    fn read_desk(&mut self) {
        let desk = self.desk.clone();
        // The speakers must never wait for the game.
        let Ok(mut desk) = desk.try_lock() else { return };
        for start in std::mem::take(&mut desk.starts) {
            self.begin(start);
        }
        for playing in &mut self.beds {
            playing.wanted_volume = desk.beds.iter().find(|bed| bed.cue == playing.bed.cue).map_or(0.0, |bed| bed.volume);
        }
        for bed in &desk.beds {
            if !self.beds.iter().any(|playing| playing.bed.cue == bed.cue) {
                // The layers of one piece of music have the same length and stay in step.
                let partner = self.beds.iter().find(|playing| matches!(playing.bed.cue, Cue::Music(_)) && playing.bed.clip.samples.len() == bed.clip.samples.len());
                self.beds.push(PlayingBed {
                    place: partner.map_or(0.0, |partner| partner.place),
                    bed: bed.clone(),
                    volume: 0.0,
                    wanted_volume: bed.volume,
                });
            }
        }
        self.beds.retain(|playing| playing.wanted_volume > 0.0 || playing.volume > 1e-4);
        if let Some(hush) = desk.hush.take() {
            self.hush_frames = (hush.hold_seconds * RATE) as usize;
            self.hush_release_seconds = hush.release_seconds;
        }
        self.is_paused = desk.is_paused;
        self.wanted_levels = (desk.sound_level, desk.music_level);
        self.echo_keep = ECHO_LENGTHS.map(|length| 10.0f32.powf(-3.0 * length as f32 / RATE / desk.echo_seconds));
        self.echo_volume = desk.echo_volume;
    }

    fn follow_moment(&mut self) {
        self.duck = nearer(self.duck, 0.0, DUCK_RELEASE_SECONDS);
        self.stepped_back = nearer(self.stepped_back, self.duck, 0.012);
        let resting = if self.is_paused { PAUSED_HUSH } else { 0.0 };
        if self.hush_frames > 0 {
            self.hush_frames = self.hush_frames.saturating_sub(BLOCK_FRAMES);
            self.hush = nearer(self.hush, 1.0, 0.006);
        } else {
            self.hush = nearer(self.hush, resting, if self.hush > resting { self.hush_release_seconds / 3.0 } else { 0.1 });
        }
        for wall in &mut self.wall {
            wall.tune(OPEN_HERTZ * (HUSHED_HERTZ / OPEN_HERTZ).powf(self.hush), 0.707);
        }
    }

    fn wall_volume(&self) -> f32 {
        1.0 - (1.0 - HUSHED_VOLUME) * self.hush
    }

    pub fn fill(&mut self, block: &mut [Frame; BLOCK_FRAMES]) {
        self.read_desk();
        let music_before = self.music_level * (1.0 - self.stepped_back);
        let wall_before = self.wall_volume();
        self.follow_moment();
        self.music_level = nearer(self.music_level, self.wanted_levels.1, 0.08);
        let music_after = self.music_level * (1.0 - self.stepped_back);
        let wall_after = self.wall_volume();
        let mut behind_wall = [[0.0f32; 2]; BLOCK_FRAMES];
        let mut close = [[0.0f32; 2]; BLOCK_FRAMES];
        let mut to_echo = [0.0f32; BLOCK_FRAMES];
        for playing in &mut self.playing {
            let bus = if playing.start.is_close { &mut close } else { &mut behind_wall };
            let echo_share = playing.start.cue.echo_share() * playing.start.volume;
            for (frame, echoed) in bus.iter_mut().zip(&mut to_echo) {
                let sample = playing.next();
                frame[0] += sample * playing.gains[0];
                frame[1] += sample * playing.gains[1];
                *echoed += sample * echo_share;
            }
        }
        self.playing.retain(|playing| !playing.is_over());
        for playing in &mut self.beds {
            let from = playing.volume;
            let seconds = if playing.wanted_volume > from { 1.1 } else { 0.5 };
            playing.volume = nearer(from, playing.wanted_volume, seconds);
            let clip = &playing.bed.clip;
            let length = clip.samples.len() as f64;
            let step = f64::from(clip.samples_per_second) / f64::from(SAMPLES_PER_SECOND);
            // Air from both sides is the same recording at two places; music stays in the middle.
            let apart = if matches!(playing.bed.cue, Cue::Ambience(_)) { length * 0.5 } else { 0.0 };
            for (index, frame) in behind_wall.iter_mut().enumerate() {
                let share = index as f32 / BLOCK_FRAMES as f32;
                let volume = (from + (playing.volume - from) * share) * (music_before + (music_after - music_before) * share);
                let left = read(clip, playing.place, true);
                let right = if apart > 0.0 { read(clip, (playing.place + apart) % length, true) } else { left };
                frame[0] += left * volume;
                frame[1] += right * volume;
                playing.place = (playing.place + step) % length;
            }
        }
        let level_before = self.sound_level;
        self.sound_level = nearer(self.sound_level, self.wanted_levels.0, 0.08);
        for (index, output) in block.iter_mut().enumerate() {
            let share = index as f32 / BLOCK_FRAMES as f32;
            let level = level_before + (self.sound_level - level_before) * share;
            let wall_volume = wall_before + (wall_after - wall_before) * share;
            let answer = self.echo.answer(to_echo[index], &self.echo_keep);
            let mut mixed = [0.0; 2];
            for side in 0..2 {
                let muffled = self.wall[side].pass(behind_wall[index][side], Band::Low) * wall_volume;
                mixed[side] = (muffled + close[index][side] + answer[side] * self.echo_volume) * level;
            }
            *output = self.limiter.pass(mixed);
        }
    }
}

/// The endless stream that the speakers read.
pub struct MixedStream {
    mixer: Mixer,
    block: [Frame; BLOCK_FRAMES],
    place: usize,
}

impl MixedStream {
    pub fn new(desk: Arc<Mutex<Desk>>) -> Self {
        // Sounds that waited for the speakers to open would all come at once.
        locked(&desk).starts.clear();
        Self {
            mixer: Mixer::new(desk),
            block: [[0.0; 2]; BLOCK_FRAMES],
            place: BLOCK_FRAMES * 2,
        }
    }
}

impl Iterator for MixedStream {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.place == BLOCK_FRAMES * 2 {
            self.mixer.fill(&mut self.block);
            self.place = 0;
        }
        let sample = self.block[self.place / 2][self.place % 2];
        self.place += 1;
        Some(sample)
    }
}
