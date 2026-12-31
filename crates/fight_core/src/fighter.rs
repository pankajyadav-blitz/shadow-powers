use crate::events::FightEvent;
use crate::fight::FighterChoice;
use crate::hits::{Hit, HitSource};
use crate::input::{Buttons, Controls};
use crate::move_timings::GET_UP_LAST_FRAME;
use crate::powers::{PowerKind, PowerRelease};
use crate::roster::{FighterName, Weapon};
use crate::strikes::{StrikeKind, StrikeSpec};
use crate::throws::THROW_MISSED_CENTITICKS;
use crate::units::{amount_over, approach, centiticks_from_ms, um_from_mm};

pub const FULL_HEALTH_MILLI: i32 = 100_000;
pub const FULL_ENERGY_MILLI: i32 = 100_000;
pub const POWER_COST_MILLI: i32 = 35_000;
pub const START_ENERGY_MILLI: i32 = 30_000;
pub const ARENA_HALF_WIDTH_UM: i32 = um_from_mm(4300);
pub const MINIMUM_GAP_UM: i32 = um_from_mm(620);
pub const SUPER_CHARGE_CENTITICKS: i32 = centiticks_from_ms(950);
pub const SUPER_TOTAL_CENTITICKS: i32 = centiticks_from_ms(2500);
pub const CAST_CHARGE_CENTITICKS: i32 = centiticks_from_ms(300);
pub const CAST_TOTAL_CENTITICKS: i32 = centiticks_from_ms(720);
pub const CHARGE_RUN_CENTITICKS: i32 = centiticks_from_ms(480);
pub const CLIP_UNITS_PER_FRAME: i32 = 10_000;

const PASSABLE_HEIGHT_UM: i32 = um_from_mm(1000);
const PUSH_APART_UM_PER_S: i32 = um_from_mm(2400);
const WALK_UM_PER_S: i32 = um_from_mm(2300);
const BACK_UM_PER_S: i32 = um_from_mm(1800);
const JUMP_UM_PER_S: i32 = um_from_mm(4700);
const JUMP_GRAVITY_UM_PER_S2: i32 = um_from_mm(12_800);
const FALL_GRAVITY_UM_PER_S2: i32 = um_from_mm(9810);
const JUMP_RUN_UP_PERCENT: i32 = 115;
const STEP_IN_MAXIMUM_UM_PER_S: i32 = um_from_mm(3400);
const STEP_IN_DISTANCE_UM: i32 = um_from_mm(750);
const STEP_IN_RATE: i32 = 9;
const CLIP_TRAVEL_PERCENT: i32 = 60;
const STRIKE_HEIGHT_GAP_UM: i32 = um_from_mm(850);
const HIT_OPENS_BEFORE_IMPACT: i32 = 21_000;
const HIT_CLOSES_AFTER_IMPACT: i32 = 48_000;
const COMBO_OPENS_AFTER_IMPACT: i32 = 60_000;
const INPUT_MEMORY_CENTITICKS: i32 = centiticks_from_ms(200);
const COMBO_WINDOW_CENTITICKS: i32 = centiticks_from_ms(320);
const BURN_MILLI_PER_S: i32 = 2600;
const POISON_MILLI_PER_S: i32 = 3400;
const LIFT_UM_PER_S: i32 = um_from_mm(3200);
const LIFTED_HEIGHT_UM: i32 = um_from_mm(1250);
const LIFTED_MAXIMUM_CENTITICKS: i32 = centiticks_from_ms(1800);
const LYING_CENTITICKS: i32 = centiticks_from_ms(1250);
const LYING_AFTER_LANDING_CENTITICKS: i32 = centiticks_from_ms(200);
const GET_UP_SPEED_PERCENT: i32 = 135;
const ARMOUR_DAMAGE_PERCENT: i32 = 60;

const WALK_RATE: i32 = 26;
const FLINCH_CENTITICKS: i32 = 700;
const PARRY_WINDOW_CENTITICKS: i32 = 600;
const PARRY_REARM_CENTITICKS: i32 = 1800;
const ATTACK_LOCK_AFTER_CANCEL_CENTITICKS: i32 = 800;
const LATE_CANCEL_AFTER_IMPACT: i32 = 140_000;
const STUN_SHARE_PERCENT_BY_HIT: [i32; 4] = [100, 85, 70, 45];
const PUSH_GROWTH_PERCENT_PER_HIT: i32 = 25;
const PUSH_MAXIMUM_UM_PER_S: i32 = um_from_mm(6000);
const HITS_BEFORE_PROTECTION: usize = 4;
const LOCKED_BEFORE_PROTECTION_CENTITICKS: i32 = 9000;
const FREE_TIME_ENDING_HIT_STRING_CENTITICKS: i32 = 3000;
const PROTECTED_AFTER_HIT_STRING_CENTITICKS: i32 = 2400;
const PROTECTED_AFTER_GETTING_UP_CENTITICKS: i32 = 2000;

const REMEMBERED_BUTTONS: [Buttons; 4] = [
    Buttons::POWER,
    Buttons::THROW,
    Buttons::KICK,
    Buttons::ATTACK,
];

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FighterState {
    Stand,
    Strike,
    Cast,
    Super,
    Charging,
    Stunned,
    Throwing,
    Held,
    Lifted,
    Fallen,
    GettingUp,
    Victory,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Strike {
    pub kind: StrikeKind,
    pub clip_position: i32,
    pub has_hit: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct OpponentView {
    x_um: i32,
    height_um: i32,
    can_be_hit: bool,
    is_ducking: bool,
}

#[derive(Default)]
pub(crate) struct FighterActions {
    pub hits: Vec<Hit>,
    pub releases: Vec<PowerRelease>,
    pub has_started_super: [bool; 2],
}

#[derive(Clone, Debug, Hash)]
pub struct Fighter {
    pub player: usize,
    pub name: FighterName,
    pub weapon: Weapon,
    pub x_um: i32,
    pub height_um: i32,
    pub speed_um_per_s: i32,
    pub lift_speed_um_per_s: i32,
    pub facing: i32,
    pub health_milli: i32,
    pub energy_milli: i32,
    pub wins: u32,
    pub state: FighterState,
    pub state_centiticks: i32,
    pub strike: Option<Strike>,
    pub is_blocking: bool,
    pub is_ducking: bool,
    pub is_holding_opponent: bool,
    pub is_invincible: bool,
    pub stun_centiticks: i32,
    pub flinch_centiticks: i32,
    pub protected_centiticks: i32,
    pub frozen_centiticks: i32,
    pub burning_centiticks: i32,
    pub poisoned_centiticks: i32,
    pub combo_hits: u32,
    pub combo_hits_centiticks: i32,
    pub damage_dealt_milli: i32,
    pub health_percent: i32,
    pub(crate) grab_gap_um: i32,
    combo_follow_up: Option<StrikeKind>,
    combo_window_centiticks: i32,
    remembered_centiticks: [i32; 4],
    has_released_power: bool,
    landed_centiticks: i32,
    since_block_press_centiticks: i32,
    is_parry_armed: bool,
    attack_lock_centiticks: i32,
    hits_in_string: usize,
    locked_centiticks: i32,
    free_centiticks: i32,
}

impl Fighter {
    pub(crate) fn new(player: usize, choice: FighterChoice, x_um: i32) -> Self {
        let health_percent = choice.allowed_health_percent();
        Self {
            player,
            name: choice.fighter,
            weapon: choice.weapon,
            x_um,
            height_um: 0,
            speed_um_per_s: 0,
            lift_speed_um_per_s: 0,
            facing: if x_um < 0 { 1 } else { -1 },
            health_milli: FULL_HEALTH_MILLI / 100 * health_percent,
            energy_milli: START_ENERGY_MILLI,
            wins: 0,
            state: FighterState::Stand,
            state_centiticks: 0,
            strike: None,
            is_blocking: false,
            is_ducking: false,
            is_holding_opponent: false,
            is_invincible: false,
            stun_centiticks: 0,
            flinch_centiticks: 0,
            protected_centiticks: 0,
            frozen_centiticks: 0,
            burning_centiticks: 0,
            poisoned_centiticks: 0,
            combo_hits: 0,
            combo_hits_centiticks: 0,
            damage_dealt_milli: 0,
            health_percent,
            grab_gap_um: 0,
            combo_follow_up: None,
            combo_window_centiticks: 0,
            remembered_centiticks: [0; 4],
            has_released_power: false,
            landed_centiticks: 0,
            since_block_press_centiticks: PARRY_REARM_CENTITICKS,
            is_parry_armed: false,
            attack_lock_centiticks: 0,
            hits_in_string: 0,
            locked_centiticks: 0,
            free_centiticks: 0,
        }
    }

    pub(crate) fn ready_for_next_round(&self, x_um: i32, start_health_percent: i32) -> Self {
        let choice = FighterChoice {
            fighter: self.name,
            weapon: self.weapon,
            health_percent: self.health_percent,
        };
        Self {
            health_milli: self.full_health_milli() * start_health_percent / 100,
            energy_milli: self.energy_milli,
            wins: self.wins,
            damage_dealt_milli: self.damage_dealt_milli,
            ..Self::new(self.player, choice, x_um)
        }
    }

    pub fn full_health_milli(&self) -> i32 {
        FULL_HEALTH_MILLI / 100 * self.health_percent
    }

    pub fn is_grounded(&self) -> bool {
        self.height_um <= 0
    }

    pub fn is_defeated(&self) -> bool {
        self.health_milli <= 0
    }

    pub fn can_be_hit(&self) -> bool {
        !matches!(
            self.state,
            FighterState::Held | FighterState::Fallen | FighterState::GettingUp
        ) && !self.is_invincible
            && self.protected_centiticks == 0
    }

    pub fn is_unable_to_act(&self) -> bool {
        match self.state {
            FighterState::Held
            | FighterState::Lifted
            | FighterState::Fallen
            | FighterState::GettingUp => true,
            FighterState::Stunned => self.frozen_centiticks > 0 || self.flinch_centiticks > 0,
            _ => false,
        }
    }

    pub fn is_parrying(&self) -> bool {
        self.is_blocking
            && self.is_parry_armed
            && self.since_block_press_centiticks <= PARRY_WINDOW_CENTITICKS
    }

    pub fn can_be_passed(&self) -> bool {
        matches!(
            self.state,
            FighterState::Held | FighterState::Fallen | FighterState::Lifted
        ) || self.height_um > PASSABLE_HEIGHT_UM
    }

    pub fn is_armoured(&self) -> bool {
        self.state == FighterState::Charging
            || (self.state == FighterState::Cast && self.name.power() == PowerKind::IronCharge)
    }

    pub fn strike_spec(&self) -> Option<&'static StrikeSpec> {
        self.strike.map(|strike| strike.kind.spec(self.weapon))
    }

    pub fn ticks_to_contact(&self) -> Option<i32> {
        let (strike, spec) = (self.strike?, self.strike_spec()?);
        let contact_position =
            spec.timing.impact_frame * CLIP_UNITS_PER_FRAME - HIT_OPENS_BEFORE_IMPACT;
        Some((contact_position - strike.clip_position) / (spec.speed_percent * 100))
    }

    pub fn attack_reach_um(&self) -> i32 {
        StrikeKind::Attack { step: 0 }.spec(self.weapon).reach_um
    }

    pub fn power_total_centiticks(&self) -> i32 {
        if self.state == FighterState::Super {
            SUPER_TOTAL_CENTITICKS
        } else {
            CAST_TOTAL_CENTITICKS
        }
    }

    pub(crate) fn seen_by_opponent(&self) -> OpponentView {
        OpponentView {
            x_um: self.x_um,
            height_um: self.height_um,
            can_be_hit: self.can_be_hit(),
            is_ducking: self.is_ducking,
        }
    }

    pub(crate) fn enter(&mut self, state: FighterState) {
        self.state = state;
        self.state_centiticks = 0;
        self.is_blocking = false;
        self.is_ducking = false;
        self.is_holding_opponent = false;
        if state != FighterState::Strike {
            self.strike = None;
        }
    }

    pub(crate) fn become_free(&mut self, held: Buttons) {
        self.enter(FighterState::Stand);
        self.guard_or_duck(held);
    }

    fn guard_or_duck(&mut self, held: Buttons) {
        self.is_blocking = held.contains(Buttons::BLOCK) && self.is_grounded();
        self.is_ducking = held.contains(Buttons::DUCK) && self.is_grounded() && !self.is_blocking;
    }

    pub(crate) fn note_presses(&mut self, pressed: Buttons) {
        for (button, remembered) in REMEMBERED_BUTTONS
            .into_iter()
            .zip(&mut self.remembered_centiticks)
        {
            if pressed.contains(button) {
                *remembered = INPUT_MEMORY_CENTITICKS;
            }
        }
        if pressed.contains(Buttons::BLOCK) {
            self.is_parry_armed = self.since_block_press_centiticks >= PARRY_REARM_CENTITICKS;
            self.since_block_press_centiticks = 0;
        }
    }

    fn pass_time(&mut self, centiticks: i32) {
        self.since_block_press_centiticks =
            (self.since_block_press_centiticks + centiticks).min(PARRY_REARM_CENTITICKS);
        self.attack_lock_centiticks = (self.attack_lock_centiticks - centiticks).max(0);
        self.protected_centiticks = (self.protected_centiticks - centiticks).max(0);
        let is_waiting_to_act =
            matches!(self.state, FighterState::Stunned | FighterState::GettingUp);
        if !is_waiting_to_act {
            for remembered in &mut self.remembered_centiticks {
                *remembered = (*remembered - centiticks).max(0);
            }
        }
        if matches!(self.state, FighterState::Stunned | FighterState::Held) {
            self.locked_centiticks += centiticks;
            self.free_centiticks = 0;
        } else {
            self.free_centiticks += centiticks;
            if self.free_centiticks >= FREE_TIME_ENDING_HIT_STRING_CENTITICKS {
                self.end_hit_string();
            }
        }
    }

    fn end_hit_string(&mut self) {
        self.hits_in_string = 0;
        self.locked_centiticks = 0;
        self.free_centiticks = 0;
    }

    pub(crate) fn update(
        &mut self,
        centiticks: i32,
        controls: Controls,
        opponent: OpponentView,
        actions: &mut FighterActions,
        events: &mut Vec<FightEvent>,
    ) {
        self.combo_window_centiticks = (self.combo_window_centiticks - centiticks).max(0);
        self.combo_hits_centiticks = (self.combo_hits_centiticks - centiticks).max(0);
        if self.combo_hits_centiticks == 0 {
            self.combo_hits = 0;
        }
        self.suffer_burn_and_poison(centiticks);
        self.pass_time(centiticks);
        self.note_presses(controls.pressed);
        let held = controls.held;
        if self.frozen_centiticks > 0 {
            self.frozen_centiticks = (self.frozen_centiticks - centiticks).max(0);
            if self.frozen_centiticks == 0 {
                events.push(FightEvent::Thawed {
                    player: self.player,
                });
            }
            return;
        }
        self.state_centiticks += centiticks;
        match self.state {
            FighterState::Stand => self.stand(centiticks, held, opponent, actions, events),
            FighterState::Strike => {
                self.continue_strike(centiticks, held, opponent, actions, events)
            }
            FighterState::Cast => {
                self.continue_cast(CAST_CHARGE_CENTITICKS, CAST_TOTAL_CENTITICKS, held, actions)
            }
            FighterState::Super => self.continue_cast(
                SUPER_CHARGE_CENTITICKS,
                SUPER_TOTAL_CENTITICKS,
                held,
                actions,
            ),
            FighterState::Charging => self.continue_charge(held),
            FighterState::Stunned => self.recover_from_stun(centiticks, held),
            FighterState::Throwing => self.continue_throw(held),
            FighterState::Held => self.speed_um_per_s = 0,
            FighterState::Lifted => self.hang_in_the_air(centiticks, events),
            FighterState::Fallen => self.fall_and_lie(centiticks, events),
            FighterState::GettingUp => self.get_up(held, events),
            FighterState::Victory => self.speed_um_per_s = 0,
        }
        if !matches!(
            self.state,
            FighterState::Held | FighterState::Fallen | FighterState::Lifted
        ) {
            self.fly(centiticks, events);
        }
        self.x_um = within_arena(self.x_um + amount_over(self.speed_um_per_s, centiticks));
    }

    fn suffer_burn_and_poison(&mut self, centiticks: i32) {
        for (remaining_centiticks, damage_milli_per_s) in [
            (&mut self.burning_centiticks, BURN_MILLI_PER_S),
            (&mut self.poisoned_centiticks, POISON_MILLI_PER_S),
        ] {
            if *remaining_centiticks == 0 {
                continue;
            }
            *remaining_centiticks = (*remaining_centiticks - centiticks).max(0);
            if self.health_milli > 1000 {
                self.health_milli =
                    (self.health_milli - amount_over(damage_milli_per_s, centiticks)).max(1000);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn remembers(&self, button: Buttons) -> bool {
        REMEMBERED_BUTTONS
            .iter()
            .zip(self.remembered_centiticks)
            .any(|(remembered, centiticks)| *remembered == button && centiticks > 0)
    }

    fn take_press(&mut self, button: Buttons) -> bool {
        REMEMBERED_BUTTONS
            .iter()
            .position(|remembered| *remembered == button)
            .is_some_and(|index| std::mem::take(&mut self.remembered_centiticks[index]) > 0)
    }

    fn stand(
        &mut self,
        centiticks: i32,
        held: Buttons,
        opponent: OpponentView,
        actions: &mut FighterActions,
        events: &mut Vec<FightEvent>,
    ) {
        let (forward, back) = if self.facing > 0 {
            (Buttons::RIGHT, Buttons::LEFT)
        } else {
            (Buttons::LEFT, Buttons::RIGHT)
        };
        let wants_forward = held.contains(forward);
        let is_grounded = self.is_grounded();
        self.guard_or_duck(held);
        let wanted_speed = self.facing
            * match () {
                () if self.is_blocking || self.is_ducking => 0,
                () if wants_forward => WALK_UM_PER_S,
                () if held.contains(back) => -BACK_UM_PER_S,
                () => 0,
            };
        if is_grounded {
            if opponent.x_um != self.x_um {
                self.facing = (opponent.x_um - self.x_um).signum();
            }
            self.speed_um_per_s =
                approach(self.speed_um_per_s, wanted_speed, WALK_RATE, centiticks);
        }
        if self.attack_lock_centiticks > 0 {
            return;
        }
        if is_grounded && self.energy_milli >= POWER_COST_MILLI && self.take_press(Buttons::POWER) {
            return self.start_strongest_power(actions, events);
        }
        if is_grounded && self.take_press(Buttons::THROW) {
            self.speed_um_per_s = 0;
            self.protected_centiticks = 0;
            self.enter(FighterState::Throwing);
            events.push(FightEvent::ThrowStarted {
                player: self.player,
            });
            return;
        }
        if held.contains(Buttons::JUMP) && is_grounded && !self.is_blocking && !self.is_ducking {
            self.lift_speed_um_per_s = JUMP_UM_PER_S;
            self.speed_um_per_s = wanted_speed / 100 * JUMP_RUN_UP_PERCENT;
            events.push(FightEvent::Jumped {
                player: self.player,
            });
            return;
        }
        if self.take_press(Buttons::KICK) {
            let strike = if wants_forward || !is_grounded {
                StrikeKind::FrontKick
            } else {
                self.combo_strike(StrikeKind::Kick { step: 0 })
            };
            return self.start_strike(strike, events);
        }
        if self.take_press(Buttons::ATTACK) {
            let strike = if wants_forward && is_grounded {
                StrikeKind::HeavyAttack
            } else {
                self.combo_strike(StrikeKind::Attack { step: 0 })
            };
            self.start_strike(strike, events);
        }
    }

    fn start_strongest_power(
        &mut self,
        actions: &mut FighterActions,
        events: &mut Vec<FightEvent>,
    ) {
        if self.energy_milli < FULL_ENERGY_MILLI {
            self.energy_milli -= POWER_COST_MILLI;
            return self.start_power(FighterState::Cast, self.name.power(), events);
        }
        self.energy_milli = 0;
        actions.has_started_super[self.player] = true;
        self.start_power(FighterState::Super, self.name.super_power(), events);
        self.is_invincible = true;
    }

    fn start_power(&mut self, state: FighterState, power: PowerKind, events: &mut Vec<FightEvent>) {
        self.has_released_power = false;
        self.protected_centiticks = 0;
        self.speed_um_per_s = 0;
        self.enter(state);
        events.push(FightEvent::PowerStarted {
            player: self.player,
            power,
        });
    }

    fn combo_strike(&self, first: StrikeKind) -> StrikeKind {
        self.combo_follow_up
            .filter(|follow_up| {
                self.combo_window_centiticks > 0
                    && std::mem::discriminant(follow_up) == std::mem::discriminant(&first)
            })
            .unwrap_or(first)
    }

    fn start_strike(&mut self, kind: StrikeKind, events: &mut Vec<FightEvent>) {
        self.enter(FighterState::Strike);
        self.protected_centiticks = 0;
        self.strike = Some(Strike {
            kind,
            clip_position: 0,
            has_hit: false,
        });
        self.combo_window_centiticks = 0;
        events.push(FightEvent::StrikeStarted {
            player: self.player,
            strike: kind,
        });
    }

    fn continue_strike(
        &mut self,
        centiticks: i32,
        held: Buttons,
        opponent: OpponentView,
        actions: &mut FighterActions,
        events: &mut Vec<FightEvent>,
    ) {
        let Some(mut strike) = self.strike else {
            return self.become_free(held);
        };
        let spec = strike.kind.spec(self.weapon);
        let impact = spec.timing.impact_frame * CLIP_UNITS_PER_FRAME;
        let travel_before_um = clip_travel_um(spec, strike.clip_position);
        strike.clip_position += centiticks * spec.speed_percent;
        let gap_um = (opponent.x_um - self.x_um).abs();
        if self.is_grounded() {
            let is_stepping_in =
                strike.clip_position < impact && gap_um < spec.ideal_gap_um + STEP_IN_DISTANCE_UM;
            let step_in_speed = if is_stepping_in {
                ((gap_um - spec.ideal_gap_um) * STEP_IN_RATE).clamp(0, STEP_IN_MAXIMUM_UM_PER_S)
            } else {
                0
            };
            self.speed_um_per_s = approach(
                self.speed_um_per_s,
                self.facing * step_in_speed,
                22,
                centiticks,
            );
            if gap_um > spec.ideal_gap_um {
                self.x_um += self.facing
                    * (clip_travel_um(spec, strike.clip_position) - travel_before_um).max(0)
                    * CLIP_TRAVEL_PERCENT
                    / 100;
            }
        }
        let is_open_to_hit = (impact - HIT_OPENS_BEFORE_IMPACT..impact + HIT_CLOSES_AFTER_IMPACT)
            .contains(&strike.clip_position);
        let is_level = (opponent.height_um - self.height_um).abs() < STRIKE_HEIGHT_GAP_UM;
        if is_open_to_hit
            && !strike.has_hit
            && gap_um < spec.reach_um
            && is_level
            && opponent.can_be_hit
            && !(spec.is_high && opponent.is_ducking)
        {
            strike.has_hit = true;
            actions
                .hits
                .push(self.strike_hit(strike.kind, spec, opponent.x_um));
        }
        self.strike = Some(strike);
        let follow_up = strike.kind.next_in_combo();
        if let Some(next) = follow_up
            && strike.clip_position > impact + COMBO_OPENS_AFTER_IMPACT
            && self.take_press(if matches!(next, StrikeKind::Kick { .. }) {
                Buttons::KICK
            } else {
                Buttons::ATTACK
            })
        {
            return self.start_strike(next, events);
        }
        if strike.clip_position >= spec.timing.last_frame * CLIP_UNITS_PER_FRAME {
            self.combo_follow_up = follow_up;
            self.combo_window_centiticks = COMBO_WINDOW_CENTITICKS;
            return self.become_free(held);
        }
        let back = if self.facing > 0 {
            Buttons::LEFT
        } else {
            Buttons::RIGHT
        };
        let cancel_opens_after_impact = if spec.knocks_down {
            LATE_CANCEL_AFTER_IMPACT
        } else {
            HIT_CLOSES_AFTER_IMPACT
        };
        if strike.clip_position >= impact + cancel_opens_after_impact
            && self.is_grounded()
            && (held.contains(Buttons::BLOCK) || held.contains(back))
        {
            self.attack_lock_centiticks = ATTACK_LOCK_AFTER_CANCEL_CENTITICKS;
            self.become_free(held);
        }
    }

    fn strike_hit(&self, kind: StrikeKind, spec: &StrikeSpec, opponent_x_um: i32) -> Hit {
        let contact_x_um = opponent_x_um - self.facing * um_from_mm(100);
        Hit {
            source: if spec.uses_weapon {
                HitSource::Weapon(self.weapon)
            } else {
                HitSource::Body
            },
            stun_centiticks: spec.stun_centiticks,
            knocks_down: spec.knocks_down,
            breaks_block: spec.breaks_block,
            is_light: kind.is_light(),
            ..Hit::new(
                self.player,
                spec.damage_milli,
                spec.push_um_per_s,
                contact_x_um.clamp(self.x_um.min(opponent_x_um), self.x_um.max(opponent_x_um)),
                self.height_um + spec.hit_height_um,
            )
        }
    }

    fn continue_cast(
        &mut self,
        charge_centiticks: i32,
        total_centiticks: i32,
        held: Buttons,
        actions: &mut FighterActions,
    ) {
        self.speed_um_per_s = 0;
        if self.state_centiticks >= charge_centiticks && !self.has_released_power {
            self.has_released_power = true;
            self.is_invincible = false;
            let power = if self.state == FighterState::Super {
                self.name.super_power()
            } else {
                self.name.power()
            };
            actions.releases.push(PowerRelease {
                caster: self.player,
                power,
            });
        }
        if self.state_centiticks >= total_centiticks {
            self.become_free(held);
        }
    }

    fn continue_charge(&mut self, held: Buttons) {
        if self.state_centiticks >= CHARGE_RUN_CENTITICKS {
            self.speed_um_per_s = 0;
        }
        if self.state_centiticks >= CHARGE_RUN_CENTITICKS + centiticks_from_ms(150) {
            self.become_free(held);
        }
    }

    fn recover_from_stun(&mut self, centiticks: i32, held: Buttons) {
        self.stun_centiticks = (self.stun_centiticks - centiticks).max(0);
        self.flinch_centiticks = (self.flinch_centiticks - centiticks).max(0);
        self.speed_um_per_s = approach(self.speed_um_per_s, 0, 6, centiticks);
        if self.stun_centiticks == 0 {
            if self.hits_in_string >= HITS_BEFORE_PROTECTION
                || self.locked_centiticks >= LOCKED_BEFORE_PROTECTION_CENTITICKS
            {
                self.protected_centiticks = PROTECTED_AFTER_HIT_STRING_CENTITICKS;
                self.end_hit_string();
            }
            return self.become_free(held);
        }
        self.is_blocking =
            self.flinch_centiticks == 0 && held.contains(Buttons::BLOCK) && self.is_grounded();
    }

    fn continue_throw(&mut self, held: Buttons) {
        self.speed_um_per_s = 0;
        if !self.is_holding_opponent && self.state_centiticks >= THROW_MISSED_CENTITICKS {
            self.become_free(held);
        }
    }

    pub(crate) fn forget_throw_press(&mut self) {
        self.take_press(Buttons::THROW);
    }

    fn hang_in_the_air(&mut self, centiticks: i32, events: &mut Vec<FightEvent>) {
        self.speed_um_per_s = 0;
        self.height_um =
            (self.height_um + amount_over(LIFT_UM_PER_S, centiticks)).min(LIFTED_HEIGHT_UM);
        if self.state_centiticks >= LIFTED_MAXIMUM_CENTITICKS {
            self.fall_down(-self.facing, 0, 0, events);
        }
    }

    fn fall_and_lie(&mut self, centiticks: i32, events: &mut Vec<FightEvent>) {
        if self.landed_centiticks == 0 {
            self.lift_speed_um_per_s -= amount_over(FALL_GRAVITY_UM_PER_S2, centiticks);
            self.height_um += amount_over(self.lift_speed_um_per_s, centiticks);
            if self.height_um > 0 {
                return;
            }
            self.height_um = 0;
            self.lift_speed_um_per_s = 0;
            events.push(FightEvent::HitTheGround {
                player: self.player,
            });
        }
        self.landed_centiticks += centiticks;
        self.speed_um_per_s = approach(self.speed_um_per_s, 0, 6, centiticks);
        if self.state_centiticks >= LYING_CENTITICKS
            && self.landed_centiticks >= LYING_AFTER_LANDING_CENTITICKS
            && !self.is_defeated()
        {
            self.speed_um_per_s = 0;
            self.enter(FighterState::GettingUp);
        }
    }

    fn get_up(&mut self, held: Buttons, events: &mut Vec<FightEvent>) {
        if self.state_centiticks * GET_UP_SPEED_PERCENT >= GET_UP_LAST_FRAME * CLIP_UNITS_PER_FRAME
        {
            self.protected_centiticks = PROTECTED_AFTER_GETTING_UP_CENTITICKS;
            self.end_hit_string();
            self.become_free(held);
            events.push(FightEvent::GotUp {
                player: self.player,
            });
        }
    }

    fn fly(&mut self, centiticks: i32, events: &mut Vec<FightEvent>) {
        if self.is_grounded() && self.lift_speed_um_per_s <= 0 {
            return;
        }
        self.lift_speed_um_per_s -= amount_over(JUMP_GRAVITY_UM_PER_S2, centiticks);
        self.height_um =
            (self.height_um + amount_over(self.lift_speed_um_per_s, centiticks)).max(0);
        if self.is_grounded() {
            self.lift_speed_um_per_s = 0;
            events.push(FightEvent::Landed {
                player: self.player,
            });
        }
    }

    pub(crate) fn fall_down(
        &mut self,
        direction: i32,
        push_um_per_s: i32,
        lift_um_per_s: i32,
        events: &mut Vec<FightEvent>,
    ) {
        self.speed_um_per_s = direction * (um_from_mm(700) + push_um_per_s / 100 * 27);
        self.lift_speed_um_per_s = um_from_mm(1500) + push_um_per_s / 100 * 24 + lift_um_per_s;
        self.landed_centiticks = 0;
        self.stun_centiticks = 0;
        self.enter(FighterState::Fallen);
        events.push(FightEvent::KnockedDown {
            player: self.player,
        });
    }

    pub(crate) fn block_hit(&mut self, hit: &Hit, direction: i32, is_parried: bool) {
        if is_parried {
            return;
        }
        let share_percent = if matches!(hit.source, HitSource::Power(_)) {
            30
        } else {
            12
        };
        self.health_milli = (self.health_milli - hit.damage_milli * share_percent / 100)
            .max(1000)
            .min(self.health_milli);
        self.speed_um_per_s = direction * (hit.push_um_per_s / 100 * 70);
    }

    pub(crate) fn stagger(&mut self, centiticks: i32) {
        if self.state == FighterState::Strike {
            self.stun_completely(centiticks);
        }
    }

    pub(crate) fn stun_completely(&mut self, centiticks: i32) {
        self.stun_centiticks = centiticks;
        self.flinch_centiticks = centiticks;
        self.speed_um_per_s = 0;
        self.enter(FighterState::Stunned);
    }

    pub(crate) fn suffer_hit(&mut self, hit: &Hit, direction: i32, events: &mut Vec<FightEvent>) {
        let is_armoured = self.is_armoured();
        let damage_milli = if is_armoured {
            hit.damage_milli * ARMOUR_DAMAGE_PERCENT / 100
        } else {
            hit.damage_milli
        };
        self.health_milli = (self.health_milli - damage_milli).max(0);
        self.energy_milli = (self.energy_milli + hit.damage_milli / 10 * 9).min(FULL_ENERGY_MILLI);
        self.burning_centiticks = self.burning_centiticks.max(hit.burn_centiticks);
        self.poisoned_centiticks = self.poisoned_centiticks.max(hit.poison_centiticks);
        if is_armoured && !self.is_defeated() {
            return;
        }
        self.is_invincible = false;
        self.frozen_centiticks = 0;
        if hit.lifts && !self.is_defeated() {
            if self.state != FighterState::Lifted {
                self.lift_speed_um_per_s = 0;
                self.enter(FighterState::Lifted);
            }
            return;
        }
        if self.is_defeated() || hit.knocks_down || !self.is_grounded() {
            return self.fall_down(direction, hit.push_um_per_s, hit.lift_um_per_s, events);
        }
        let earlier_hits = self.hits_in_string.min(STUN_SHARE_PERCENT_BY_HIT.len() - 1);
        self.hits_in_string += 1;
        let is_super = matches!(hit.source, HitSource::Power(power) if power.is_super());
        let stun_percent = if is_super {
            100
        } else {
            STUN_SHARE_PERCENT_BY_HIT[earlier_hits]
        };
        let push_percent = if is_super {
            100
        } else {
            100 + PUSH_GROWTH_PERCENT_PER_HIT * earlier_hits as i32
        };
        self.speed_um_per_s =
            direction * (hit.push_um_per_s / 100 * push_percent).min(PUSH_MAXIMUM_UM_PER_S);
        self.stun_centiticks = hit.stun_centiticks * stun_percent / 100;
        self.flinch_centiticks = if hit.is_light {
            self.stun_centiticks.min(FLINCH_CENTITICKS)
        } else {
            self.stun_centiticks
        };
        self.enter(FighterState::Stunned);
        self.frozen_centiticks = hit.freeze_centiticks * stun_percent / 100;
    }
}

pub fn within_arena(x_um: i32) -> i32 {
    x_um.clamp(-ARENA_HALF_WIDTH_UM, ARENA_HALF_WIDTH_UM)
}

fn clip_travel_um(spec: &StrikeSpec, clip_position: i32) -> i32 {
    let frame = ((clip_position + CLIP_UNITS_PER_FRAME / 2) / CLIP_UNITS_PER_FRAME) as usize;
    spec.timing.travel_um[frame.min(spec.timing.travel_um.len() - 1)]
}

pub(crate) fn push_apart(fighters: &mut [Fighter; 2], x_before_um: [i32; 2], centiticks: i32) {
    let [first, second] = fighters;
    if first.can_be_passed() || second.can_be_passed() {
        return;
    }
    let gap_before_um = (x_before_um[1] - x_before_um[0]).abs();
    let side_of_second = if gap_before_um > 0 {
        (x_before_um[1] - x_before_um[0]).signum()
    } else {
        first.facing
    };
    let missing_um = MINIMUM_GAP_UM - side_of_second * (second.x_um - first.x_um);
    if missing_um <= 0 {
        return;
    }
    let first_advance_um = (side_of_second * (first.x_um - x_before_um[0])).max(0);
    let second_advance_um = (side_of_second * (x_before_um[1] - second.x_um)).max(0);
    let most_um = amount_over(PUSH_APART_UM_PER_S, centiticks);
    let share_um = (missing_um / 2 + 1).min(most_um);
    let room_first_um = ARENA_HALF_WIDTH_UM + side_of_second * first.x_um;
    let room_second_um = ARENA_HALF_WIDTH_UM - side_of_second * second.x_um;
    let first_um = share_um
        .max((missing_um - room_second_um).min(most_um))
        .min(room_first_um);
    let second_um = share_um
        .max((missing_um - room_first_um).min(most_um))
        .min(room_second_um);
    first.x_um -= side_of_second * first_um;
    second.x_um += side_of_second * second_um;
    let deepened_by_um =
        gap_before_um.min(MINIMUM_GAP_UM) - side_of_second * (second.x_um - first.x_um);
    let advance_um = first_advance_um + second_advance_um;
    if deepened_by_um > 0 && advance_um > 0 {
        let first_share_um = (i64::from(deepened_by_um) * i64::from(first_advance_um)
            / i64::from(advance_um)) as i32;
        let first_back_um = first_share_um
            .max(deepened_by_um - (room_second_um - second_um))
            .min(room_first_um - first_um);
        first.x_um -= side_of_second * first_back_um;
        second.x_um += side_of_second * (deepened_by_um - first_back_um);
    }
}
