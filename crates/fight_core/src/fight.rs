use crate::checksum::checksum_of;
use crate::events::FightEvent;
use crate::fighter::{Fighter, FighterActions, FighterState, SUPER_CHARGE_CENTITICKS, push_apart};
use crate::ground::Ground;
use crate::hits::{Hit, HitOutcome, HitSource};
use crate::input::{Buttons, Controls, InputReader, PlayerInput};
use crate::players::{PLAYERS_MAXIMUM, TEAM_COUNT, are_opponents, first_target, team_of};
use crate::powers::{ActivePower, PowerScene};
use crate::protection::{Protection, TEAM_PROTECTION_REACH_UM};
use crate::random::SeededRandom;
use crate::roster::{FighterName, Weapon};
use crate::throws::resolve_throws;
use crate::tools::FlyingTool;
use crate::units::{CENTITICKS_PER_TICK, amount_over, centiticks_from_ms, um_from_mm};

pub const ROUND_CENTITICKS: i32 = centiticks_from_ms(60_000);
pub const TEAM_ROUND_CENTITICKS: i32 = centiticks_from_ms(120_000);
pub const WINS_NEEDED: u32 = 2;
const LOWEST_HEALTH_PERCENT: i32 = 10;
const HIGHEST_HEALTH_PERCENT: i32 = 1000;
pub const SUDDEN_DEATH_HEALTH_PERCENT: i32 = 25;
const DRAWS_BEFORE_SUDDEN_DEATH: u32 = 2;

const ENERGY_PER_SECOND_MILLI: i32 = 1300;
const DUEL_START: Ground = Ground::new(um_from_mm(-1500), 0);
const TEAM_START: Ground = Ground::new(um_from_mm(-2100), um_from_mm(950));
const TIME_TO_ANSWER_A_SUPER_CENTITICKS: i32 = centiticks_from_ms(170);
const TELEPORTED_BEYOND_UM: i32 = um_from_mm(350);
const ROAR_STUN_CENTITICKS: i32 = centiticks_from_ms(520);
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

/// Players 0 and 2 are one team, players 1 and 3 the other.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct MatchSetup {
    pub choices: Vec<FighterChoice>,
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
    slow_motion_centiticks: i32,
    super_pause_centiticks: i32,
    super_pause_casters: Vec<usize>,
    wins: [u32; TEAM_COUNT],
    pub(crate) damage_dealt_milli: [i32; TEAM_COUNT],
    pub(crate) fighters: Vec<Fighter>,
    powers: Vec<ActivePower>,
    flying_tools: Vec<FlyingTool>,
    input_readers: Vec<InputReader>,
    random: SeededRandom,
}

fn start_spot(player: usize, player_count: usize) -> Ground {
    let place = if player_count <= TEAM_COUNT {
        DUEL_START
    } else {
        TEAM_START
    };
    let row = if player < TEAM_COUNT { 1 } else { -1 };
    if team_of(player) == 0 {
        Ground::new(place.x_um, place.z_um * row)
    } else {
        Ground::new(-place.x_um, place.z_um * row)
    }
}

impl Match {
    pub fn new(setup: &MatchSetup) -> Self {
        let player_count = setup.choices.len();
        assert!((TEAM_COUNT..=PLAYERS_MAXIMUM).contains(&player_count));
        let mut fight = Self {
            tick: 0,
            round: 1,
            drawn_rounds: 0,
            phase: MatchPhase::Intro,
            phase_ticks: 0,
            clock_centiticks: 0,
            slow_motion_centiticks: 0,
            super_pause_centiticks: 0,
            super_pause_casters: Vec::new(),
            wins: [0; TEAM_COUNT],
            damage_dealt_milli: [0; TEAM_COUNT],
            fighters: setup
                .choices
                .iter()
                .enumerate()
                .map(|(player, choice)| {
                    Fighter::new(
                        player,
                        *choice,
                        first_target(player, player_count),
                        start_spot(player, player_count),
                    )
                })
                .collect(),
            powers: Vec::new(),
            flying_tools: Vec::new(),
            input_readers: vec![InputReader::default(); player_count],
            random: SeededRandom::new(setup.seed),
        };
        fight.clock_centiticks = fight.round_centiticks();
        fight
    }

    pub fn is_team_fight(&self) -> bool {
        self.fighters.len() > TEAM_COUNT
    }

    fn round_centiticks(&self) -> i32 {
        if self.is_team_fight() {
            TEAM_ROUND_CENTITICKS
        } else {
            ROUND_CENTITICKS
        }
    }

    pub fn wins(&self, team: usize) -> u32 {
        self.wins[team]
    }

    pub fn flying_tools(&self) -> &[FlyingTool] {
        &self.flying_tools
    }

    fn is_team_defeated(&self, team: usize) -> bool {
        self.team(team).all(Fighter::is_defeated)
    }

    fn team(&self, team: usize) -> impl Iterator<Item = &Fighter> {
        self.fighters
            .iter()
            .filter(move |fighter| team_of(fighter.player) == team)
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

    pub fn fighters(&self) -> &[Fighter] {
        &self.fighters
    }

    pub fn powers(&self) -> &[ActivePower] {
        &self.powers
    }

    pub fn is_in_slow_motion(&self) -> bool {
        self.slow_motion_centiticks > 0
    }

    pub fn is_paused_for_super(&self) -> bool {
        self.super_pause_centiticks > 0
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

    pub fn advance(&mut self, inputs: &[PlayerInput], events: &mut Vec<FightEvent>) {
        self.tick += 1;
        self.phase_ticks += 1;
        let nobody_moves = vec![Controls::default(); self.fighters.len()];
        if self.winner().is_some() {
            return self.advance_world(CENTITICKS_PER_TICK, &nobody_moves, events);
        }
        let controls: Vec<Controls> = self
            .input_readers
            .iter_mut()
            .zip(inputs)
            .map(|(reader, input)| reader.read(*input))
            .collect();
        self.slow_motion_centiticks = (self.slow_motion_centiticks - CENTITICKS_PER_TICK).max(0);
        self.advance_phase(events);
        if self.phase_ticks == 0 || self.winner().is_some() {
            return;
        }
        let centiticks = self.next_time_step();
        if self.phase == MatchPhase::Fight {
            self.advance_world(centiticks, &controls, events);
            if self.clock_centiticks == 0 || (0..TEAM_COUNT).any(|team| self.is_team_defeated(team))
            {
                self.end_round(events);
            }
        } else {
            self.advance_world(centiticks, &nobody_moves, events);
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
            }) if self.phase_ticks > VICTORY_POSE_TICKS => self.pose_winners(winner),
            _ => {}
        }
    }

    fn pose_winners(&mut self, winner: usize) {
        for fighter in &mut self.fighters {
            if team_of(fighter.player) == winner
                && fighter.state == FighterState::Stand
                && fighter.is_grounded()
            {
                fighter.enter(FighterState::Victory);
            }
        }
    }

    fn next_time_step(&self) -> i32 {
        if self.slow_motion_centiticks > 0 {
            SLOW_MOTION_CENTITICKS_PER_TICK
        } else {
            CENTITICKS_PER_TICK
        }
    }

    fn advance_world(
        &mut self,
        centiticks: i32,
        controls: &[Controls],
        events: &mut Vec<FightEvent>,
    ) {
        let mut actions = FighterActions::default();
        let everyone: Vec<_> = self.fighters.iter().map(Fighter::sighting).collect();
        let mut spots_before: Vec<Ground> =
            self.fighters.iter().map(|fighter| fighter.spot).collect();
        let could_be_passed: Vec<bool> = self.fighters.iter().map(Fighter::can_be_passed).collect();
        let health_before_milli: Vec<i32> = self
            .fighters
            .iter()
            .map(|fighter| fighter.health_milli)
            .collect();
        let is_paused_for_super = self.is_paused_for_super();
        let is_fighting = self.phase == MatchPhase::Fight;
        for (fighter, controls) in self.fighters.iter_mut().zip(controls) {
            let mut controls = *controls;
            if is_paused_for_super {
                fighter.note_presses(controls.pressed);
                if !self.super_pause_casters.contains(&fighter.player) {
                    continue;
                }
                controls = Controls::default();
            } else if is_fighting && !fighter.is_defeated() {
                fighter.gain_energy(amount_over(ENERGY_PER_SECOND_MILLI, centiticks));
                fighter.belt.refill(fighter.name.tool(), centiticks);
            }
            let own_centiticks = if fighter.hit_stop_centiticks > 0 {
                fighter.hit_stop_centiticks = (fighter.hit_stop_centiticks - centiticks).max(0);
                let own_centiticks = centiticks.min(HIT_STOP_CENTITICKS_PER_TICK);
                fighter.stay_locked(centiticks - own_centiticks);
                own_centiticks
            } else {
                centiticks
            };
            fighter.update(own_centiticks, controls, &everyone, &mut actions, events);
        }
        if is_paused_for_super {
            self.super_pause_centiticks = (self.super_pause_centiticks - centiticks).max(0);
        } else if is_fighting {
            self.clock_centiticks = (self.clock_centiticks - centiticks).max(0);
        }
        if !actions.super_casters.is_empty() && !self.is_team_fight() {
            self.super_pause_centiticks =
                SUPER_CHARGE_CENTITICKS - TIME_TO_ANSWER_A_SUPER_CENTITICKS;
            self.super_pause_casters = std::mem::take(&mut actions.super_casters);
        }
        self.land_hits(&actions.hits, events);
        if !is_paused_for_super {
            let pressed: Vec<Buttons> = controls.iter().map(|controls| controls.pressed).collect();
            let slams = resolve_throws(&mut self.fighters, &pressed, is_fighting, events);
            self.land_hits(&slams, events);
        }
        self.begin_protections(&actions.protections, events);
        self.release_powers(&actions, events);
        self.advance_powers(centiticks, events);
        self.advance_tools(centiticks, events);
        for ((fighter, spot_before), could_be_passed) in self
            .fighters
            .iter()
            .zip(&mut spots_before)
            .zip(could_be_passed)
        {
            let has_teleported = fighter.spot.distance_um(*spot_before) > TELEPORTED_BEYOND_UM;
            if has_teleported || could_be_passed {
                *spot_before = fighter.spot;
            }
        }
        push_apart(&mut self.fighters, &spots_before, centiticks);
        for (fighter, health_milli) in self.fighters.iter().zip(health_before_milli) {
            self.damage_dealt_milli[1 - team_of(fighter.player)] +=
                (health_milli - fighter.health_milli).max(0);
        }
    }

    fn begin_protections(
        &mut self,
        protections: &[(usize, Buttons)],
        events: &mut Vec<FightEvent>,
    ) {
        let mut roars = Vec::new();
        for &(player, held) in protections {
            let kind = self.fighters[player].name.protection();
            let from = self.fighters[player].spot;
            if self.fighters[player].state != FighterState::Protecting {
                continue;
            }
            for fighter in &mut self.fighters {
                let is_covered = fighter.player == player
                    || kind.spec().covers_team
                        && !are_opponents(fighter.player, player)
                        && !fighter.is_defeated()
                        && fighter.spot.distance_um(from) < TEAM_PROTECTION_REACH_UM;
                if is_covered {
                    fighter.begin_protection(Protection::begin(kind));
                }
            }
            events.push(FightEvent::Protected {
                player,
                protection: kind,
            });
            roars.push((player, kind.spec().roar_reach_mm));
            if kind.spec().blinks {
                self.fighters[player].blink(held);
                events.push(FightEvent::ShadowStepped {
                    player,
                    from,
                    to: self.fighters[player].spot,
                });
            }
        }
        for (player, reach_mm) in roars {
            self.roar(player, reach_mm);
        }
    }

    /// Everybody close to a roar loses what they were doing for a moment.
    fn roar(&mut self, player: usize, reach_mm: i32) {
        let from = self.fighters[player].spot;
        for fighter in &mut self.fighters {
            if are_opponents(fighter.player, player)
                && fighter.can_be_hit()
                && fighter.is_grounded()
                && fighter.spot.distance_um(from) < um_from_mm(reach_mm)
            {
                fighter.stun_completely(ROAR_STUN_CENTITICKS);
            }
        }
    }

    fn release_powers(&mut self, actions: &FighterActions, events: &mut Vec<FightEvent>) {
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
        for &player in &actions.tosses {
            if self.fighters[player].state == FighterState::Tossing {
                FlyingTool::thrown_by(&self.fighters, player, &mut self.flying_tools, events);
            }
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

    fn advance_tools(&mut self, centiticks: i32, events: &mut Vec<FightEvent>) {
        let mut hits = Vec::new();
        let fighters = &self.fighters;
        self.flying_tools
            .retain_mut(|tool| tool.advance(centiticks, fighters, &mut hits, events));
        self.land_hits(&hits, events);
    }

    fn land_hits(&mut self, hits: &[Hit], events: &mut Vec<FightEvent>) {
        if self.phase != MatchPhase::Fight {
            return;
        }
        let mut paybacks = Vec::new();
        for hit in hits {
            match hit.land(&mut self.fighters, events) {
                HitOutcome::PaidBack(payback) => paybacks.push((hit, payback)),
                HitOutcome::Reflected => self.send_back(hit),
                HitOutcome::Missed | HitOutcome::Landed => {}
            }
        }
        for (hit, payback) in paybacks {
            hit.pay_back(&payback, &mut self.fighters[hit.attacker], events);
        }
        // Health comes back after all hits, so that two fighters who strike each other fare alike.
        for fighter in &mut self.fighters {
            let gained_health_milli = std::mem::take(&mut fighter.gained_health_milli);
            fighter.heal(gained_health_milli);
        }
    }

    fn send_back(&mut self, hit: &Hit) {
        match hit.source {
            HitSource::Tool(kind) => {
                self.flying_tools
                    .push(FlyingTool::reflected(hit, kind, &self.fighters));
            }
            HitSource::Power(kind) => {
                self.powers
                    .push(ActivePower::reflected(hit, kind, &self.fighters));
            }
            _ => {}
        }
    }

    fn end_round(&mut self, events: &mut Vec<FightEvent>) {
        let [first, second] = [0, 1].map(|team| self.share_of_health(team));
        let outcome = RoundOutcome {
            winner: match first.cmp(&second) {
                std::cmp::Ordering::Greater => Some(0),
                std::cmp::Ordering::Less => Some(1),
                std::cmp::Ordering::Equal => None,
            },
            is_knockout: (0..TEAM_COUNT).any(|team| self.is_team_defeated(team)),
        };
        if let Some(winner) = outcome.winner {
            self.wins[winner] += 1;
        }
        if outcome.is_knockout {
            self.slow_motion_centiticks = KNOCKOUT_SLOW_MOTION_CENTITICKS;
        }
        self.phase = MatchPhase::RoundOver(outcome);
        self.phase_ticks = 0;
        events.push(FightEvent::RoundEnded(outcome));
    }

    // Millionths of the team's full health, so handicaps count the same on both sides.
    fn share_of_health(&self, team: usize) -> i64 {
        let total = |health: fn(&Fighter) -> i32| -> i64 {
            self.team(team)
                .map(|fighter| i64::from(health(fighter)))
                .sum()
        };
        total(|fighter| fighter.health_milli) * 1_000_000 / total(Fighter::full_health_milli)
    }

    fn finish_round(&mut self, outcome: RoundOutcome, events: &mut Vec<FightEvent>) {
        self.powers.clear();
        self.flying_tools.clear();
        self.phase_ticks = 0;
        self.slow_motion_centiticks = 0;
        self.super_pause_centiticks = 0;
        if let Some(winner) = outcome.winner {
            if self.wins[winner] >= WINS_NEEDED {
                return self.end_match(winner, MatchDecider::Wins, events);
            }
        } else if self.is_sudden_death() {
            let [first, second] = self.damage_dealt_milli;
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
        self.clock_centiticks = self.round_centiticks();
        let start_health_percent = if self.is_sudden_death() {
            SUDDEN_DEATH_HEALTH_PERCENT
        } else {
            100
        };
        let player_count = self.fighters.len();
        for fighter in &mut self.fighters {
            *fighter = fighter.ready_for_next_round(
                first_target(fighter.player, player_count),
                start_spot(fighter.player, player_count),
                start_health_percent,
            );
        }
    }

    fn end_match(&mut self, winner: usize, decided_by: MatchDecider, events: &mut Vec<FightEvent>) {
        self.phase = MatchPhase::MatchOver { winner };
        events.push(FightEvent::MatchEnded { winner, decided_by });
    }
}
