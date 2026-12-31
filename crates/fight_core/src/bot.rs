use crate::fight::{Match, MatchPhase};
use crate::fighter::{ARENA_RADIUS_UM, FULL_ENERGY_MILLI, Fighter, FighterState, POWER_COST_MILLI};
use crate::input::{Buttons, PlayerInput};
use crate::players::are_opponents;
use crate::protection::PROTECTION_COST_MILLI;
use crate::random::SeededRandom;
use crate::roster::Weapon;
use crate::strikes::StrikeKind;
use crate::units::um_from_mm;

const FIRST_THOUGHT_TICKS: i32 = 36;
const BLOCK_TICKS: i32 = 24;
const PARRY_LEAD_TICKS: i32 = 4;
const PARRY_BLOCK_TICKS: i32 = 8;
const THROW_TRIED_WITHIN_UM: i32 = um_from_mm(900);
const DUCK_AFTER_CONTACT_TICKS: i32 = 6;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum BotLevel {
    Beginner,
    Easy,
    Normal,
    Hard,
    Master,
}

struct BotHabits {
    think_ms: i32,
    block_percent: i32,
    attack_percent: i32,
    combo_percent: i32,
    power_percent: i32,
    parry_percent: i32,
    counter_percent: i32,
    duck_percent: i32,
    throw_percent: i32,
    throw_escape_percent: i32,
    dodge_percent: i32,
    protect_percent: i32,
    tool_percent: i32,
}

impl BotLevel {
    pub const ALL: [Self; 5] = [
        Self::Beginner,
        Self::Easy,
        Self::Normal,
        Self::Hard,
        Self::Master,
    ];

    fn habits(self) -> BotHabits {
        match self {
            Self::Beginner => BotHabits {
                think_ms: 620,
                block_percent: 5,
                attack_percent: 30,
                combo_percent: 12,
                power_percent: 10,
                parry_percent: 0,
                counter_percent: 5,
                duck_percent: 0,
                throw_percent: 3,
                throw_escape_percent: 0,
                dodge_percent: 3,
                protect_percent: 4,
                tool_percent: 10,
            },
            Self::Easy => BotHabits {
                think_ms: 420,
                block_percent: 15,
                attack_percent: 42,
                combo_percent: 30,
                power_percent: 20,
                parry_percent: 3,
                counter_percent: 15,
                duck_percent: 5,
                throw_percent: 6,
                throw_escape_percent: 8,
                dodge_percent: 10,
                protect_percent: 10,
                tool_percent: 18,
            },
            Self::Normal => BotHabits {
                think_ms: 250,
                block_percent: 42,
                attack_percent: 62,
                combo_percent: 65,
                power_percent: 35,
                parry_percent: 12,
                counter_percent: 40,
                duck_percent: 15,
                throw_percent: 12,
                throw_escape_percent: 25,
                dodge_percent: 26,
                protect_percent: 28,
                tool_percent: 28,
            },
            Self::Hard => BotHabits {
                think_ms: 130,
                block_percent: 72,
                attack_percent: 80,
                combo_percent: 92,
                power_percent: 50,
                parry_percent: 28,
                counter_percent: 70,
                duck_percent: 30,
                throw_percent: 20,
                throw_escape_percent: 50,
                dodge_percent: 46,
                protect_percent: 50,
                tool_percent: 36,
            },
            Self::Master => BotHabits {
                think_ms: 100,
                block_percent: 82,
                attack_percent: 88,
                combo_percent: 96,
                power_percent: 60,
                parry_percent: 45,
                counter_percent: 85,
                duck_percent: 42,
                throw_percent: 26,
                throw_escape_percent: 75,
                dodge_percent: 60,
                protect_percent: 68,
                tool_percent: 42,
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bot {
    player: usize,
    habits_level: BotLevel,
    random: SeededRandom,
    held: Buttons,
    ticks_to_next_thought: i32,
    block_ticks: i32,
    round: u32,
    opponent_strike_position: i32,
    will_parry: bool,
    was_stunned: bool,
    was_opponent_stunned: bool,
    duck_ticks: i32,
    was_held: bool,
    noticed_danger: bool,
    circling: Buttons,
    circling_ticks: i32,
}

impl Bot {
    pub fn new(player: usize, level: BotLevel, seed: u64) -> Self {
        Self {
            player,
            habits_level: level,
            random: SeededRandom::new(seed),
            held: Buttons::NONE,
            ticks_to_next_thought: FIRST_THOUGHT_TICKS,
            block_ticks: 0,
            round: 1,
            opponent_strike_position: i32::MAX,
            will_parry: false,
            was_stunned: false,
            was_opponent_stunned: false,
            duck_ticks: 0,
            was_held: false,
            noticed_danger: false,
            circling: Buttons::NONE,
            circling_ticks: 0,
        }
    }

    pub fn next_input(&mut self, fight: &Match) -> PlayerInput {
        if self.round != fight.round() {
            self.round = fight.round();
            self.held = Buttons::NONE;
            self.ticks_to_next_thought = FIRST_THOUGHT_TICKS;
            self.block_ticks = 0;
        }
        if fight.phase() != MatchPhase::Fight
            || fight.is_paused_for_super()
            || fight.fighters()[self.player].hit_stop_centiticks > 0
        {
            return PlayerInput::holding(self.held);
        }
        let reflex = self.react(fight);
        self.ticks_to_next_thought -= 1;
        self.block_ticks -= 1;
        self.duck_ticks -= 1;
        if self.duck_ticks <= 0 {
            self.held = self.held.without(Buttons::DUCK);
        }
        if self.block_ticks <= 0 {
            self.held = self.held.without(Buttons::BLOCK);
        }
        if reflex != Buttons::NONE || self.ticks_to_next_thought > 0 {
            return PlayerInput {
                held: self.held,
                pressed_since_last_tick: reflex,
            };
        }
        let think_ms = self.habits_level.habits().think_ms;
        self.ticks_to_next_thought = (think_ms * self.random.between(70, 130) * 6 / 10_000).max(1);
        self.held = Buttons::NONE;
        let pressed = self.think(fight);
        PlayerInput {
            held: self.held,
            pressed_since_last_tick: pressed,
        }
    }

    fn react(&mut self, fight: &Match) -> Buttons {
        let habits = self.habits_level.habits();
        let fighter = &fight.fighters()[self.player];
        let opponent = &fight.fighters()[fighter.target];
        let gap_um = fighter.spot.distance_um(opponent.spot);
        if let Some(escape) = self.avoid_danger(fight, fighter) {
            return escape;
        }
        if let (Some(strike), Some(spec)) = (opponent.strike, opponent.strike_spec()) {
            if strike.clip_position < self.opponent_strike_position {
                self.will_parry = self.random.happens(habits.parry_percent);
                if !self.will_parry
                    && spec.is_high
                    && gap_um < spec.reach_um + um_from_mm(250)
                    && self.random.happens(habits.duck_percent)
                {
                    self.opponent_strike_position = strike.clip_position;
                    self.duck_for(
                        opponent.ticks_to_contact().unwrap_or(0) + DUCK_AFTER_CONTACT_TICKS,
                    );
                    return Buttons::DUCK;
                }
            }
            self.opponent_strike_position = strike.clip_position;
            let ticks_to_contact = opponent.ticks_to_contact().unwrap_or(i32::MAX);
            if self.will_parry
                && !strike.has_hit
                && ticks_to_contact <= PARRY_LEAD_TICKS
                && gap_um < spec.reach_um
            {
                self.will_parry = false;
                self.guard_for(PARRY_BLOCK_TICKS);
                return Buttons::BLOCK;
            }
        } else {
            self.opponent_strike_position = i32::MAX;
        }
        let is_held = fighter.state == FighterState::Held;
        if is_held
            && !std::mem::replace(&mut self.was_held, is_held)
            && self.random.happens(habits.throw_escape_percent)
        {
            return Buttons::THROW;
        }
        self.was_held = is_held;
        let is_stunned = fighter.state == FighterState::Stunned;
        let has_just_been_stunned =
            is_stunned && !std::mem::replace(&mut self.was_stunned, is_stunned);
        self.was_stunned = is_stunned;
        let is_opponent_stunned = opponent.state == FighterState::Stunned;
        let has_opening =
            is_opponent_stunned && !self.was_opponent_stunned && fighter.strike.is_none();
        self.was_opponent_stunned = is_opponent_stunned;
        if has_just_been_stunned {
            if self.random.happens(habits.block_percent) {
                self.guard_for(BLOCK_TICKS);
            } else if self.random.happens(habits.counter_percent) {
                return Buttons::ATTACK;
            }
        } else if has_opening
            && gap_um < fighter.attack_reach_um()
            && self.random.happens(habits.counter_percent)
        {
            self.held = Buttons::NONE;
            return Buttons::ATTACK;
        }
        Buttons::NONE
    }

    /// Dodges or shields when something is about to arrive, once for every new danger.
    fn avoid_danger(&mut self, fight: &Match, fighter: &Fighter) -> Option<Buttons> {
        const TOOL_NEAR_UM: i32 = um_from_mm(3200);
        let is_tool_coming = fight.flying_tools().iter().any(|tool| {
            are_opponents(tool.owner, self.player)
                && tool.spot.distance_um(fighter.spot) < TOOL_NEAR_UM
                && tool.heading.along(fighter.spot - tool.spot) > 0
        });
        let is_power_coming = fight.powers().iter().any(|power| {
            are_opponents(power.caster, self.player)
                && (power.target == self.player
                    || power.spot.distance_um(fighter.spot) < TOOL_NEAR_UM)
        }) || fight.fighters().iter().any(|other| {
            are_opponents(other.player, self.player)
                && other.target == self.player
                && other.state == FighterState::Super
        });
        let is_in_danger = is_tool_coming || is_power_coming;
        let is_new = is_in_danger && !std::mem::replace(&mut self.noticed_danger, is_in_danger);
        self.noticed_danger = is_in_danger;
        if !is_new || fighter.state != FighterState::Stand {
            return None;
        }
        let habits = self.habits_level.habits();
        if is_power_coming
            && fighter.energy_milli >= PROTECTION_COST_MILLI
            && fighter.protection.is_none()
            && self.random.happens(habits.protect_percent)
        {
            return Some(Buttons::PROTECT);
        }
        if fighter.dodge_rest_centiticks == 0 && self.random.happens(habits.dodge_percent) {
            self.held = self.some_side();
            return Some(Buttons::DODGE);
        }
        if self.random.happens(habits.block_percent) {
            self.guard_for(BLOCK_TICKS);
            return Some(Buttons::BLOCK);
        }
        None
    }

    fn some_side(&mut self) -> Buttons {
        if self.random.happens(50) {
            Buttons::LEFT
        } else {
            Buttons::RIGHT
        }
    }

    fn duck_for(&mut self, ticks: i32) {
        self.held = Buttons::DUCK;
        self.duck_ticks = ticks;
        self.ticks_to_next_thought = self.ticks_to_next_thought.max(ticks);
    }

    fn guard_for(&mut self, ticks: i32) {
        self.held = Buttons::BLOCK;
        self.block_ticks = ticks;
        self.ticks_to_next_thought = self.ticks_to_next_thought.max(ticks);
    }

    fn think(&mut self, fight: &Match) -> Buttons {
        const NOTHING: Buttons = Buttons::NONE;
        let habits = self.habits_level.habits();
        let fighter = &fight.fighters()[self.player];
        let opponent = &fight.fighters()[fighter.target];
        let gap_um = fighter.spot.distance_um(opponent.spot);
        let (toward, away) = (Buttons::FORWARD, Buttons::BACK);
        self.keep_circling();
        if self.should_change_target(fight, fighter, gap_um) {
            return Buttons::TARGET;
        }
        let is_threatened = match (opponent.state, opponent.strike, opponent.strike_spec()) {
            (_, Some(strike), Some(spec)) => {
                !strike.has_hit && gap_um < spec.reach_um + um_from_mm(250)
            }
            (FighterState::Cast | FighterState::Super | FighterState::Charging, ..) => true,
            _ => false,
        };
        if is_threatened && self.random.happens(habits.block_percent) {
            if gap_um < um_from_mm(2200)
                && fighter.dodge_rest_centiticks == 0
                && self.random.happens(habits.dodge_percent / 2)
            {
                self.held = self.some_side();
                return Buttons::DODGE;
            }
            self.held = Buttons::BLOCK;
            self.block_ticks = BLOCK_TICKS;
            return NOTHING;
        }
        if let Some(strike) = fighter.strike
            && strike.has_hit
            && self.random.happens(habits.combo_percent)
        {
            return match strike.kind {
                StrikeKind::Attack { .. } => Buttons::ATTACK,
                StrikeKind::Kick { .. } => Buttons::KICK,
                StrikeKind::HeavyAttack | StrikeKind::FrontKick => NOTHING,
            };
        }
        if !opponent.can_be_hit() {
            self.held = if gap_um < um_from_mm(1600) {
                away
            } else {
                self.circling
            };
            return NOTHING;
        }
        if fighter.health_milli < fighter.full_health_milli() / 3
            && fighter.energy_milli >= PROTECTION_COST_MILLI
            && fighter.protection.is_none()
            && gap_um < um_from_mm(2500)
            && self.random.happens(habits.protect_percent / 6)
        {
            return Buttons::PROTECT;
        }
        if gap_um > um_from_mm(2300)
            && fighter.belt.carried > 0
            && !opponent.is_hidden()
            && self.random.happens(habits.tool_percent)
        {
            self.held = self.circling;
            return Buttons::TOOL;
        }
        if fighter.energy_milli >= FULL_ENERGY_MILLI
            && gap_um < um_from_mm(6000)
            && self.random.happens(60)
        {
            return Buttons::POWER;
        }
        if fighter.energy_milli >= POWER_COST_MILLI
            && (um_from_mm(1300)..fighter.name.power().reach_um()).contains(&gap_um)
            && self.random.happens(habits.power_percent / 2)
        {
            return Buttons::POWER;
        }
        if gap_um < THROW_TRIED_WITHIN_UM {
            let throw_percent = if opponent.is_blocking {
                habits.throw_percent * 3
            } else {
                habits.throw_percent
            };
            if self.random.happens(throw_percent) {
                return Buttons::THROW;
            }
        }
        if gap_um > fighter.attack_reach_um().max(um_from_mm(1350)) {
            if self.random.happens(88) {
                self.held |= toward;
            }
            if gap_um < um_from_mm(4500) && self.random.happens(45) {
                self.held |= self.circling;
            }
            if gap_um < um_from_mm(2400) && self.random.happens(7) {
                self.held |= Buttons::JUMP;
            }
            return NOTHING;
        }
        let is_at_the_edge = fighter.spot.length_um() > ARENA_RADIUS_UM - um_from_mm(600);
        if is_at_the_edge && self.random.happens(30) {
            self.held |= self.circling;
            return NOTHING;
        }
        if self.random.happens(habits.attack_percent) {
            if self.random.happens(30) {
                self.held |= toward;
            }
            let kick_percent = if fighter.weapon == Weapon::Fists {
                40
            } else {
                25
            };
            let is_kick = gap_um > fighter.attack_reach_um()
                || (gap_um < um_from_mm(1350) && self.random.happens(kick_percent));
            return if is_kick {
                Buttons::KICK
            } else {
                Buttons::ATTACK
            };
        }
        if self.random.happens(25) {
            self.held |= away;
        }
        self.held |= self.circling;
        NOTHING
    }

    fn keep_circling(&mut self) {
        self.circling_ticks -= 1;
        if self.circling_ticks <= 0 {
            self.circling = self.some_side();
            self.circling_ticks = self.random.between(3, 12);
        }
    }

    fn should_change_target(&mut self, fight: &Match, fighter: &Fighter, gap_um: i32) -> bool {
        let is_somebody_much_nearer = fight.fighters().iter().any(|other| {
            other.player != fighter.target
                && are_opponents(other.player, self.player)
                && !other.is_defeated()
                && other.spot.distance_um(fighter.spot) + um_from_mm(1500) < gap_um
        });
        is_somebody_much_nearer && self.random.happens(35)
    }
}
