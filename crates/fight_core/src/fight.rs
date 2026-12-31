use crate::checksum::checksum_of;
use crate::events::FightEvent;
use crate::fighter::{Fighter, FighterActions, FighterState, SUPER_CHARGE_CENTITICKS, push_apart};
use crate::hits::Hit;
use crate::input::{Buttons, Controls, InputReader, PlayerInput};
use crate::powers::{ActivePower, PowerScene};
use crate::random::SeededRandom;
use crate::roster::{FighterName, Weapon};
use crate::throws::resolve_throws;
use crate::units::{CENTITICKS_PER_TICK, centiticks_from_ms, um_from_mm};

pub const ROUND_CENTITICKS: i32 = centiticks_from_ms(60_000);
pub const WINS_NEEDED: u32 = 2;
const LOWEST_HEALTH_PERCENT: i32 = 10;
const HIGHEST_HEALTH_PERCENT: i32 = 1000;
pub const SUDDEN_DEATH_HEALTH_PERCENT: i32 = 25;
const DRAWS_BEFORE_SUDDEN_DEATH: u32 = 2;

const START_X_UM: [i32; 2] = [-um_from_mm(1350), um_from_mm(1350)];
const INTRO_TICKS: u32 = 72;
const VICTORY_POSE_TICKS: u32 = 114;
const ROUND_END_TICKS: u32 = 240;
const KNOCKOUT_SLOW_MOTION_CENTITICKS: i32 = centiticks_from_ms(1100);
const SLOW_MOTION_CENTITICKS_PER_TICK: i32 = 28;
const HIT_STOP_CENTITICKS_PER_TICK: i32 = 6;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct FighterChoice {
    pub fighter: FighterName,
    pub weapon: Weapon,
    pub health_percent: i32,
}

impl FighterChoice {
    pub const fn new(fighter: FighterName, weapon: Weapon) -> Self {
        Self {
            fighter,
            weapon,
            health_percent: 100,
        }
    }

    pub fn allowed_health_percent(&self) -> i32 {
        self.health_percent
            .clamp(LOWEST_HEALTH_PERCENT, HIGHEST_HEALTH_PERCENT)
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct MatchSetup {
    pub choices: [FighterChoice; 2],
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum MatchPhase {
    Intro,
    Fight,
    RoundOver(RoundOutcome),
    MatchOver { winner: usize },
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum MatchDecider {
    Wins,
    DamageDealt,
    CoinToss,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct RoundOutcome {
    pub winner: Option<usize>,
    pub is_knockout: bool,
}

#[derive(Clone, Debug, Hash)]
pub struct Match {
    tick: u32,
    round: u32,
    drawn_rounds: u32,
    phase: MatchPhase,
    phase_ticks: u32,
    clock_centiticks: i32,
    hit_stop_centiticks: i32,
    slow_motion_centiticks: i32,
    super_pause_centiticks: i32,
    super_pause_casters: [bool; 2],
    pub(crate) fighters: [Fighter; 2],
    powers: Vec<ActivePower>,
    input_readers: [InputReader; 2],
    random: SeededRandom,
}

impl Match {
    pub fn new(setup: &MatchSetup) -> Self {
        Self {
            tick: 0,
            round: 1,
            drawn_rounds: 0,
            phase: MatchPhase::Intro,
            phase_ticks: 0,
            clock_centiticks: ROUND_CENTITICKS,
            hit_stop_centiticks: 0,
            slow_motion_centiticks: 0,
            super_pause_centiticks: 0,
            super_pause_casters: [false; 2],
            fighters: [0, 1]
                .map(|player| Fighter::new(player, setup.choices[player], START_X_UM[player])),
            powers: Vec::new(),
            input_readers: Default::default(),
            random: SeededRandom::new(setup.seed),
        }
    }

    pub fn tick(&self) -> u32 {
        self.tick
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn is_sudden_death(&self) -> bool {
        self.drawn_rounds >= DRAWS_BEFORE_SUDDEN_DEATH
    }

    pub fn phase(&self) -> MatchPhase {
        self.phase
    }

    pub fn phase_ticks(&self) -> u32 {
        self.phase_ticks
    }

    pub fn round_seconds_left(&self) -> u32 {
        (self.clock_centiticks as u32).div_ceil(6000)
    }

    pub fn fighters(&self) -> &[Fighter; 2] {
        &self.fighters
    }

    pub fn powers(&self) -> &[ActivePower] {
        &self.powers
    }

    pub fn is_in_hit_stop(&self) -> bool {
        self.hit_stop_centiticks > 0
    }

    pub fn is_in_slow_motion(&self) -> bool {
        self.slow_motion_centiticks > 0
    }

    pub fn super_pause_casters(&self) -> Option<[bool; 2]> {
        (self.super_pause_centiticks > 0).then_some(self.super_pause_casters)
    }

    pub fn winner(&self) -> Option<usize> {
        if let MatchPhase::MatchOver { winner } = self.phase {
            Some(winner)
        } else {
            None
        }
    }

    pub fn checksum(&self) -> u64 {
        checksum_of(self)
    }

    pub fn advance(&mut self, inputs: [PlayerInput; 2], events: &mut Vec<FightEvent>) {
        self.tick += 1;
        self.phase_ticks += 1;
        if self.winner().is_some() {
            return self.advance_world(CENTITICKS_PER_TICK, Default::default(), events);
        }
        let controls = [0, 1].map(|player: usize| {
            let forward = if self.fighters[player].facing > 0 {
                Buttons::RIGHT
            } else {
                Buttons::LEFT
            };
            self.input_readers[player].read(inputs[player], forward)
        });
        self.slow_motion_centiticks = (self.slow_motion_centiticks - CENTITICKS_PER_TICK).max(0);
        self.advance_phase(events);
        if self.phase_ticks == 0 || self.winner().is_some() {
            return;
        }
        let centiticks = self.next_time_step();
        if self.phase == MatchPhase::Fight {
            self.advance_world(centiticks, controls, events);
            if self.clock_centiticks == 0 || self.fighters.iter().any(Fighter::is_defeated) {
                self.end_round(events);
            }
        } else {
            self.advance_world(centiticks, Default::default(), events);
        }
    }

    fn advance_phase(&mut self, events: &mut Vec<FightEvent>) {
        match self.phase {
            MatchPhase::Intro if self.phase_ticks == 1 => events.push(FightEvent::RoundStarted {
                round: self.round,
                is_sudden_death: self.is_sudden_death(),
            }),
            MatchPhase::Intro if self.phase_ticks > INTRO_TICKS => {
                self.phase = MatchPhase::Fight;
                self.phase_ticks = 1;
                events.push(FightEvent::FightStarted);
            }
            MatchPhase::RoundOver(outcome) if self.phase_ticks > ROUND_END_TICKS => {
                self.finish_round(outcome, events)
            }
            MatchPhase::RoundOver(RoundOutcome {
                winner: Some(winner),
                ..
            }) if self.phase_ticks > VICTORY_POSE_TICKS => self.pose_if_standing(winner),
            _ => {}
        }
    }

    fn pose_if_standing(&mut self, winner: usize) {
        let fighter = &mut self.fighters[winner];
        if fighter.state == FighterState::Stand && fighter.is_grounded() {
            fighter.enter(FighterState::Victory);
        }
    }

    fn next_time_step(&mut self) -> i32 {
        if self.hit_stop_centiticks > 0 {
            self.hit_stop_centiticks = (self.hit_stop_centiticks - CENTITICKS_PER_TICK).max(0);
            HIT_STOP_CENTITICKS_PER_TICK
        } else if self.slow_motion_centiticks > 0 {
            SLOW_MOTION_CENTITICKS_PER_TICK
        } else {
            CENTITICKS_PER_TICK
        }
    }

    fn advance_world(
        &mut self,
        centiticks: i32,
        controls: [Controls; 2],
        events: &mut Vec<FightEvent>,
    ) {
        let mut actions = FighterActions::default();
        let views = [1, 0].map(|opponent: usize| self.fighters[opponent].seen_by_opponent());
        let x_before_um = [0, 1].map(|player: usize| self.fighters[player].x_um);
        let health_before_milli = [0, 1].map(|player: usize| self.fighters[player].health_milli);
        let is_paused_for_super = self.super_pause_centiticks > 0;
        for player in 0..2 {
            if !is_paused_for_super {
                self.fighters[player].update(
                    centiticks,
                    controls[player],
                    views[player],
                    &mut actions,
                    events,
                );
            } else {
                self.fighters[player].note_presses(controls[player].pressed);
                if self.super_pause_casters[player] {
                    self.fighters[player].update(
                        centiticks,
                        Controls::default(),
                        views[player],
                        &mut actions,
                        events,
                    );
                }
            }
        }
        if is_paused_for_super {
            self.super_pause_centiticks = (self.super_pause_centiticks - centiticks).max(0);
        } else if self.phase == MatchPhase::Fight {
            self.clock_centiticks = (self.clock_centiticks - centiticks).max(0);
        }
        if actions.has_started_super.contains(&true) {
            self.super_pause_centiticks = SUPER_CHARGE_CENTITICKS;
            self.super_pause_casters = actions.has_started_super;
        }
        push_apart(&mut self.fighters, x_before_um, centiticks);
        self.land_hits(&actions.hits, events);
        if !is_paused_for_super {
            let is_fighting = self.phase == MatchPhase::Fight;
            let slam = resolve_throws(
                &mut self.fighters,
                controls.map(|controls| controls.pressed),
                is_fighting,
                events,
            );
            self.land_hits(slam.as_slice(), events);
        }
        for release in &actions.releases {
            if matches!(
                self.fighters[release.caster].state,
                FighterState::Cast | FighterState::Super
            ) {
                self.powers
                    .push(ActivePower::release(release, &mut self.fighters));
                events.push(FightEvent::PowerReleased {
                    player: release.caster,
                    power: release.power,
                });
            }
        }
        self.advance_powers(centiticks, events);
        for (player, health_milli) in health_before_milli.into_iter().enumerate() {
            self.fighters[1 - player].damage_dealt_milli +=
                health_milli - self.fighters[player].health_milli;
        }
    }

    fn advance_powers(&mut self, centiticks: i32, events: &mut Vec<FightEvent>) {
        let mut hits = Vec::new();
        let mut dropped_boulders = Vec::new();
        let mut scene = PowerScene {
            fighters: &mut self.fighters,
            random: &mut self.random,
            hits: &mut hits,
            dropped_boulders: &mut dropped_boulders,
            events,
        };
        self.powers
            .retain_mut(|power| power.advance(centiticks, &mut scene));
        self.powers.append(&mut dropped_boulders);
        self.land_hits(&hits, events);
    }

    fn land_hits(&mut self, hits: &[Hit], events: &mut Vec<FightEvent>) {
        if self.phase != MatchPhase::Fight {
            return;
        }
        for hit in hits {
            if let Some(hit_stop_centiticks) = hit.land(&mut self.fighters, events) {
                self.hit_stop_centiticks = hit_stop_centiticks;
            }
        }
    }

    fn end_round(&mut self, events: &mut Vec<FightEvent>) {
        let [first, second] = &self.fighters;
        let outcome = RoundOutcome {
            winner: match share_of_health(first, second).cmp(&share_of_health(second, first)) {
                std::cmp::Ordering::Greater => Some(0),
                std::cmp::Ordering::Less => Some(1),
                std::cmp::Ordering::Equal => None,
            },
            is_knockout: first.is_defeated() || second.is_defeated(),
        };
        if let Some(winner) = outcome.winner {
            self.fighters[winner].wins += 1;
        }
        if outcome.is_knockout {
            self.slow_motion_centiticks = KNOCKOUT_SLOW_MOTION_CENTITICKS;
        }
        self.phase = MatchPhase::RoundOver(outcome);
        self.phase_ticks = 0;
        events.push(FightEvent::RoundEnded(outcome));
    }

    fn finish_round(&mut self, outcome: RoundOutcome, events: &mut Vec<FightEvent>) {
        self.powers.clear();
        self.phase_ticks = 0;
        self.hit_stop_centiticks = 0;
        self.slow_motion_centiticks = 0;
        self.super_pause_centiticks = 0;
        if let Some(winner) = outcome.winner {
            if self.fighters[winner].wins >= WINS_NEEDED {
                return self.end_match(winner, MatchDecider::Wins, events);
            }
        } else if self.is_sudden_death() {
            let [first, second] =
                [0, 1].map(|player: usize| self.fighters[player].damage_dealt_milli);
            return if first == second {
                let winner = self.random.between(0, 1) as usize;
                self.end_match(winner, MatchDecider::CoinToss, events)
            } else {
                self.end_match(
                    usize::from(second > first),
                    MatchDecider::DamageDealt,
                    events,
                )
            };
        } else {
            self.drawn_rounds += 1;
        }
        self.round += 1;
        self.phase = MatchPhase::Intro;
        self.clock_centiticks = ROUND_CENTITICKS;
        let start_health_percent = if self.is_sudden_death() {
            SUDDEN_DEATH_HEALTH_PERCENT
        } else {
            100
        };
        self.fighters = [0, 1].map(|player| {
            self.fighters[player].ready_for_next_round(START_X_UM[player], start_health_percent)
        });
    }

    fn end_match(&mut self, winner: usize, decided_by: MatchDecider, events: &mut Vec<FightEvent>) {
        self.phase = MatchPhase::MatchOver { winner };
        events.push(FightEvent::MatchEnded { winner, decided_by });
    }
}

// Compares health as a share of each fighter's own full health without dividing.
fn share_of_health(fighter: &Fighter, opponent: &Fighter) -> i64 {
    i64::from(fighter.health_milli) * i64::from(opponent.full_health_milli())
}
