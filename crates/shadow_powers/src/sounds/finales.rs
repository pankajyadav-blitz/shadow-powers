//! What is heard while a beaten fighter goes down: every winner has a finish of its own, in step with what is seen.

use super::elements::{bars, beast, big_drum, blast, boom, falling_whistle, gust, palm_strike, rattlesnake, shock, unleash};
use super::tape::{BELL, Band, GLASS, PLATE, STEEL, Tape, WOOD, struck, swell};
use super::weapons::{crunch, rattle_links, squelch, whip_crack, whoosh};
use FighterName::*;
use Stage::*;
use fight_core::FighterName;

/// The fight is slow for this long after the last blow, and a finish with it.
const SLOW_SECONDS: f32 = 1.1;
const SLOW_SPEED: f32 = 0.28;
const LONGEST_OPENING_SECONDS: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FinishPart {
    Opening,
    Blow,
    Last,
}

#[derive(Clone, Copy)]
pub enum Stage {
    Plays(FinishPart),
    /// The body meets the floor, from 0 softly to 1 with all its weight.
    Lands(f32),
}

const OPENING: Stage = Plays(FinishPart::Opening);
const BLOW: Stage = Plays(FinishPart::Blow);
const LAST: Stage = Plays(FinishPart::Last);

/// The moments of `finishes.rs`, in seconds of the finish.
pub fn stages_of(winner: FighterName) -> &'static [(f32, Stage)] {
    match winner {
        Leo => &[(0.02, OPENING), (0.45, LAST), (1.62, Lands(0.3))],
        Kai => &[(0.02, BLOW), (0.24, BLOW), (0.5, BLOW), (0.78, LAST), (1.55, Lands(0.25))],
        Axel => &[(0.04, OPENING), (1.34, LAST), (1.34, Lands(0.6))],
        Jonah => &[(0.2, BLOW), (0.72, BLOW), (1.2, LAST), (1.2, Lands(0.7))],
        Mira => &[(0.04, OPENING), (1.5, Lands(0.4))],
        Kenji => &[(0.3, OPENING), (0.62, LAST), (1.66, Lands(0.2))],
        Tara => &[(0.05, OPENING), (1.78, Lands(0.2))],
        Brutus => &[(0.03, LAST), (0.74, BLOW), (0.74, Lands(1.0)), (1.16, Lands(0.4))],
        Veer => &[(0.05, OPENING), (1.85, Lands(0.15))],
        Ishani => &[(0.24, OPENING), (0.36, LAST), (1.72, Lands(0.15))],
        Morgan => &[(0.0, OPENING), (1.6, Lands(0.2))],
        Kaal => &[(0.05, OPENING), (1.22, LAST), (1.52, Lands(0.5))],
        Zara => &[(0.03, OPENING), (1.72, Lands(0.2))],
        Bagha => &[(0.02, OPENING), (0.06, BLOW), (0.36, Lands(0.6)), (0.52, BLOW), (0.76, BLOW), (0.98, BLOW), (1.28, Lands(0.3))],
        Nyra => &[(0.08, OPENING), (1.24, Lands(0.15)), (1.78, Lands(0.2))],
        Otto => &[(0.0, OPENING), (0.42, LAST), (1.4, Lands(0.7))],
        Hana => &[(0.05, OPENING), (1.9, LAST), (1.93, Lands(0.0))],
        Vikram => &[(0.06, BLOW), (0.44, BLOW), (0.84, LAST), (1.52, Lands(0.3))],
        Dhruv => &[(0.0, OPENING), (1.36, LAST), (1.36, Lands(0.5))],
        Rook => &[(0.02, OPENING), (0.16, BLOW), (0.5, BLOW), (0.5, Lands(0.25)), (1.48, LAST), (1.5, Lands(0.5))],
        Raven => &[(0.0, OPENING), (1.08, LAST), (1.6, Lands(0.6))],
        Tusk => &[(0.04, LAST), (1.4, BLOW), (1.4, Lands(0.9))],
        Djinn => &[(0.03, OPENING), (1.95, LAST), (1.95, Lands(0.0))],
        Naga => &[(0.0, OPENING), (0.14, BLOW), (1.52, Lands(0.4))],
        Luna => &[(0.05, OPENING), (1.98, LAST), (1.98, Lands(0.0))],
        Tenzin => &[(0.04, LAST), (0.8, Lands(0.25)), (1.7, Lands(0.15))],
    }
}

pub fn parts_of(winner: FighterName) -> impl Iterator<Item = FinishPart> {
    [FinishPart::Opening, FinishPart::Blow, FinishPart::Last]
        .into_iter()
        .filter(move |part| stages_of(winner).iter().any(|(_, stage)| matches!(stage, Plays(played) if played == part)))
}

fn heard_seconds(finish_seconds: f32) -> f32 {
    let slow_share = SLOW_SECONDS * SLOW_SPEED;
    if finish_seconds < slow_share { finish_seconds / SLOW_SPEED } else { SLOW_SECONDS + finish_seconds - slow_share }
}

/// An opening lasts until the next thing that it leads to.
fn opening_seconds(winner: FighterName) -> f32 {
    let stages = stages_of(winner);
    let starts_at = stages[0].0;
    let leads_to = stages[1..].iter().find(|(_, stage)| matches!(stage, Plays(FinishPart::Last) | Lands(_))).map_or(starts_at + 1.0, |(moment, _)| *moment);
    (heard_seconds(leads_to) - heard_seconds(starts_at)).clamp(0.3, LONGEST_OPENING_SECONDS)
}

pub fn finish_sound(winner: FighterName, part: FinishPart) -> Tape {
    let mut tape = Tape::new(37_000 + winner as u64 * 4 + part as u64);
    match part {
        FinishPart::Opening => open(&mut tape, winner, opening_seconds(winner)),
        FinishPart::Blow => strike(&mut tape, winner),
        FinishPart::Last => strike_last(&mut tape, winner),
    }
    tape
}

fn open(tape: &mut Tape, winner: FighterName, seconds: f32) {
    match winner {
        Axel => {
            tape.hiss(swell(0.25, seconds * 0.7, seconds), 5200.0, 7600.0, Band::Around(1.6));
            // Ice creaks faster and faster until it breaks.
            for crack in 0..16 {
                let share = crack as f32 / 16.0;
                let start = seconds * share.sqrt();
                tape.ring(GLASS, 1900.0 + share * 2100.0, 0.16, 0.2 + share * 0.3, start);
                tape.hiss(struck(0.3 + share * 0.4, 0.02).at(start), 4800.0, 2600.0, Band::Around(2.0));
            }
        }
        Kenji => {
            whoosh(tape, 0.0, seconds, (1900.0, 5200.0), 9.0, 0.6);
            unleash(tape, winner, 0.0, seconds, 0.35);
        }
        Mira | Zara => {
            let turns = (seconds / 0.42).ceil() as usize;
            for turn in 0..turns {
                gust(tape, turn as f32 * 0.42, 0.62, 0.55);
            }
            unleash(tape, winner, 0.0, seconds, 0.9);
        }
        Ishani => whoosh(tape, 0.0, seconds.max(0.35), (700.0, 3400.0), 6.0, 1.0),
        Bagha => beast(tape, 0.0, 1.3, 1.0),
        Otto => {
            tape.hiss(swell(0.6, seconds * 0.9, seconds), 4600.0, 7400.0, Band::Around(1.3));
            for tick in 0..10 {
                tape.ring(WOOD, 1900.0, 0.03, 0.6, seconds * (tick as f32 / 10.0).sqrt());
            }
        }
        Dhruv => falling_whistle(tape, 0.0, seconds, 1.0),
        Rook => rattle_links(tape, 0.0, 0.7, 1.0),
        Naga => {
            rattlesnake(tape, 0.0, 0.5, 0.6);
            unleash(tape, winner, 0.3, 2.2, 0.5);
        }
        _ => unleash(tape, winner, 0.0, seconds, 1.0),
    }
}

fn strike(tape: &mut Tape, winner: FighterName) {
    match winner {
        Kai => shock(tape, 0.0, 0.34, 1.0),
        Bagha => {
            whoosh(tape, 0.0, 0.16, (900.0, 3600.0), 2.0, 0.8);
            squelch(tape, 0.04, 0.16, 1.2);
            crunch(tape, 0.05, 0.5);
        }
        Vikram => big_drum(tape, 0.0, 64.0, 1.0),
        Rook => {
            rattle_links(tape, 0.0, 0.22, 1.0);
            tape.ring(PLATE, 310.0, 0.5, 0.7, 0.02);
            tape.thump(struck(0.8, 0.2).at(0.02), 150.0, 60.0, 0.03);
        }
        Naga => {
            whip_crack(tape, 0.0, 0.7);
            squelch(tape, 0.0, 0.14, 1.2);
        }
        _ => {
            boom(tape, 0.0, 0.5, 0.8);
            // Small speakers only hear the knock and the stones.
            tape.thump(struck(0.8, 0.14), 420.0, 150.0, 0.02);
            tape.hiss(struck(1.0, 0.09), 1800.0, 420.0, Band::Around(0.8));
            unleash(tape, Jonah, 0.02, 0.6, 0.8);
        }
    }
}

fn strike_last(tape: &mut Tape, winner: FighterName) {
    match winner {
        Kenji => {
            tape.ring(STEEL, 1320.0, 1.6, 0.6, 0.0);
            tape.hiss(struck(1.0, 0.09), 5200.0, 1700.0, Band::Around(1.0));
            squelch(tape, 0.02, 0.2, 1.3);
            unleash(tape, winner, 0.05, 0.9, 0.5);
        }
        Ishani => {
            tape.ring(STEEL, 740.0, 1.1, 0.6, 0.0);
            boom(tape, 0.0, 0.5, 0.9);
            unleash(tape, winner, 0.0, 1.8, 0.8);
        }
        Kaal => {
            tape.ring(BELL, 82.0, 2.4, 0.8, 0.0);
            boom(tape, 0.0, 0.8, 1.1);
            tape.hiss(struck(0.9, 0.4), 2600.0, 140.0, Band::Low);
        }
        Otto => blast(tape, 0.0, 1.5, 1.0),
        Hana => {
            tape.ring(GLASS, 1046.0, 1.3, 0.5, 0.0);
            unleash(tape, winner, 0.0, 0.8, 0.5);
        }
        Vikram => {
            big_drum(tape, 0.0, 52.0, 1.2);
            boom(tape, 0.0, 0.9, 0.6);
        }
        Rook => {
            bars(tape, 0.0, 1.0);
            rattle_links(tape, 0.1, 0.5, 0.7);
        }
        Djinn => {
            whoosh(tape, 0.0, 0.7, (240.0, 900.0), 1.2, 0.9);
            tape.tone(swell(0.14, 0.1, 0.9), 233.0, 196.0);
        }
        Luna => {
            tape.ring(GLASS, 587.0, 2.0, 0.6, 0.0);
            tape.ring(BELL, 880.0, 1.6, 0.35, 0.03);
        }
        Tenzin => {
            palm_strike(tape, 0.0, 1.0);
            tape.ring(BELL, 131.0, 2.6, 0.6, 0.0);
        }
        Raven => unleash(tape, winner, 0.0, 0.7, 1.0),
        Tusk => {
            boom(tape, 0.0, 0.7, 1.1);
            crunch(tape, 0.0, 1.0);
            whoosh(tape, 0.05, 0.8, (180.0, 900.0), 1.3, 0.9);
        }
        _ => {
            unleash(tape, winner, 0.0, 1.35, 1.0);
            boom(tape, 0.0, 0.9, 0.75);
        }
    }
}
