use crate::events::FightEvent;
use crate::fight::FighterChoice;
use crate::ground::{Ground, Heading};
use crate::hits::{Hit, HitSource};
use crate::input::{Buttons, Controls};
use crate::move_timings::GET_UP_LAST_FRAME;
use crate::players::{PlayerSet, are_opponents};
use crate::powers::{PowerKind, PowerRelease};
use crate::protection::{
    PROTECTING_CENTITICKS, PROTECTION_COST_MILLI, PROTECTION_STARTS_CENTITICKS, Protection,
};
use crate::roster::{FighterName, Weapon};
use crate::strikes::{StrikeKind, StrikeSpec};
use crate::throws::THROW_MISSED_CENTITICKS;
use crate::tools::{
    TOSS_RELEASE_CENTITICKS, TOSS_TOTAL_CENTITICKS, ToolBelt, slowed_while_tossing,
};
use crate::units::{amount_over, approach, centiticks_from_ms, um_from_mm};
use crate::zones::{HitZone, LIMPING_CENTITICKS, LIMPING_SPEED_PERCENT};

pub const FULL_HEALTH_MILLI: i32 = 100_000;
pub const FULL_ENERGY_MILLI: i32 = 100_000;
pub const POWER_COST_MILLI: i32 = 35_000;
pub const START_ENERGY_MILLI: i32 = 30_000;
pub const ARENA_RADIUS_UM: i32 = um_from_mm(9000);
pub const MINIMUM_GAP_UM: i32 = um_from_mm(620);
pub const SUPER_CHARGE_CENTITICKS: i32 = centiticks_from_ms(950);
pub const SUPER_TOTAL_CENTITICKS: i32 = centiticks_from_ms(2500);
pub const CAST_CHARGE_CENTITICKS: i32 = centiticks_from_ms(300);
pub const CAST_TOTAL_CENTITICKS: i32 = centiticks_from_ms(720);
pub const CHARGE_RUN_CENTITICKS: i32 = centiticks_from_ms(480);
pub const DODGE_CENTITICKS: i32 = centiticks_from_ms(430);
pub const CLIP_UNITS_PER_FRAME: i32 = 10_000;

const PASSABLE_HEIGHT_UM: i32 = um_from_mm(1000);
const PUSH_APART_UM_PER_S: i32 = um_from_mm(2400);
const NEAR_UM: i32 = um_from_mm(2600);
const FAR_UM: i32 = um_from_mm(4200);
const NEAR_PACE: Pace = Pace {
    ahead_um_per_s: um_from_mm(2300),
    aside_um_per_s: um_from_mm(2100),
    back_um_per_s: um_from_mm(1900),
};
const FAR_PACE: Pace = Pace {
    ahead_um_per_s: um_from_mm(5200),
    aside_um_per_s: um_from_mm(3800),
    back_um_per_s: um_from_mm(2700),
};
const GUARDED_PACE_PERCENT: i32 = 42;
const HIDDEN_PACE_PERCENT: i32 = 125;
const DIAGONAL_PERCENT: i32 = 71;
const CIRCLING_TURNS_LATE_BY_CENTITICKS: i32 = 560;
const TURN_PERCENT_PER_TICK: i32 = 30;
const STRIKE_TURN_PERCENT_PER_TICK: i32 = 14;
const THRUST_ANGLE_ABOVE_PERCENT: i32 = 60;
const SWING_ANGLE_ABOVE_PERCENT: i32 = 25;
const TOUCHING_UM: i32 = um_from_mm(700);
const OTHER_TARGET_WITHIN_UM: i32 = um_from_mm(2000);
const TARGET_TOO_FAR_UM: i32 = um_from_mm(2500);
const DODGE_UM_PER_S: i32 = um_from_mm(7200);
const DODGE_SLOWS_AFTER_CENTITICKS: i32 = centiticks_from_ms(230);
const DODGE_INVINCIBLE_FROM_CENTITICKS: i32 = centiticks_from_ms(30);
const DODGE_INVINCIBLE_UNTIL_CENTITICKS: i32 = centiticks_from_ms(310);
const DODGE_REST_CENTITICKS: i32 = centiticks_from_ms(600);
const PERFECT_DODGE_ENERGY_MILLI: i32 = 9000;
const EMPOWERED_CENTITICKS: i32 = centiticks_from_ms(1500);
const BLINK_UM: i32 = um_from_mm(3200);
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
const BLEED_MILLI_PER_S: i32 = 3000;
pub(crate) const SLOWED_PACE_PERCENT: i32 = 55;
const HASTENED_PACE_PERCENT: i32 = 130;
const LIFT_UM_PER_S: i32 = um_from_mm(3200);
const LIFTED_HEIGHT_UM: i32 = um_from_mm(1250);
const LIFTED_MAXIMUM_CENTITICKS: i32 = centiticks_from_ms(1800);
const LYING_CENTITICKS: i32 = centiticks_from_ms(1250);
const LYING_AFTER_LANDING_CENTITICKS: i32 = centiticks_from_ms(200);
const GET_UP_SPEED_PERCENT: i32 = 135;
const ARMOUR_DAMAGE_PERCENT: i32 = 60;
const LYING_DAMAGE_PERCENT: i32 = 60;

const WALK_RATE: i32 = 26;
const FLINCH_CENTITICKS: i32 = 700;
const PARRY_WINDOW_CENTITICKS: i32 = 800;
const PARRY_REARM_CENTITICKS: i32 = 1800;
const ATTACK_LOCK_AFTER_CANCEL_CENTITICKS: i32 = 800;
const LATE_CANCEL_AFTER_IMPACT: i32 = 140_000;
const STUN_SHARE_PERCENT_BY_HIT: [i32; 4] = [100, 85, 70, 45];
const PUSH_GROWTH_PERCENT_PER_HIT: i32 = 25;
const PUSH_MAXIMUM_UM_PER_S: i32 = um_from_mm(6000);
const HITS_BEFORE_PROTECTION: usize = 4;
const LOCKED_BEFORE_PROTECTION_CENTITICKS: i32 = 8000;
const FREE_TIME_ENDING_HIT_STRING_CENTITICKS: i32 = 3000;
const PROTECTED_AFTER_HIT_STRING_CENTITICKS: i32 = 2400;
const PROTECTED_AFTER_GETTING_UP_CENTITICKS: i32 = 2000;

const REMEMBERED_BUTTONS: [Buttons; 7] = [
    Buttons::DODGE,
    Buttons::PROTECT,
    Buttons::TOOL,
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
    Dodging,
    Tossing,
    Protecting,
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
    struck: PlayerSet,
}

struct Pace {
    ahead_um_per_s: i32,
    aside_um_per_s: i32,
    back_um_per_s: i32,
}

/// What everybody can see of a fighter while the tick is worked out.
#[derive(Clone, Copy)]
pub(crate) struct Sighting {
    pub player: usize,
    pub spot: Ground,
    pub height_um: i32,
    pub can_be_hit: bool,
    pub is_ducking: bool,
    pub is_defeated: bool,
    pub is_hidden: bool,
    pub is_dodging: bool,
}

#[derive(Default)]
pub(crate) struct FighterActions {
    pub hits: Vec<Hit>,
    pub releases: Vec<PowerRelease>,
    pub tosses: Vec<usize>,
    pub protections: Vec<(usize, Buttons)>,
    pub super_casters: Vec<usize>,
}

#[derive(Clone, Debug, Hash)]
pub struct Fighter {
    pub player: usize,
    pub name: FighterName,
    pub weapon: Weapon,
    pub target: usize,
    pub spot: Ground,
    pub height_um: i32,
    pub velocity: Ground,
    pub lift_speed_um_per_s: i32,
    pub facing: Heading,
    pub health_milli: i32,
    pub energy_milli: i32,
    pub state: FighterState,
    pub state_centiticks: i32,
    pub strike: Option<Strike>,
    pub is_blocking: bool,
    pub is_ducking: bool,
    pub holding: Option<usize>,
    pub held_by: Option<usize>,
    pub is_invincible: bool,
    pub stun_centiticks: i32,
    pub flinch_centiticks: i32,
    pub protected_centiticks: i32,
    pub frozen_centiticks: i32,
    pub burning_centiticks: i32,
    pub poisoned_centiticks: i32,
    pub bleeding_centiticks: i32,
    pub slowed_centiticks: i32,
    pub(crate) gained_health_milli: i32,
    pub combo_hits: u32,
    pub combo_hits_centiticks: i32,
    pub belt: ToolBelt,
    pub protection: Option<Protection>,
    pub hit_stop_centiticks: i32,
    pub limping_centiticks: i32,
    pub empowered_centiticks: i32,
    pub dodge_rest_centiticks: i32,
    dodge_heading: Heading,
    has_dodged_perfectly: bool,
    pub health_percent: i32,
    pub(crate) grab_gap_um: i32,
    combo_follow_up: Option<StrikeKind>,
    combo_window_centiticks: i32,
    remembered_centiticks: [i32; 7],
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
    pub(crate) fn new(player: usize, choice: FighterChoice, target: usize, spot: Ground) -> Self {
        let health_percent = choice.allowed_health_percent();
        let facing = if spot.x_um < 0 {
            Heading::EAST
        } else {
            -Heading::EAST
        };
        Self {
            player,
            name: choice.fighter,
            weapon: choice.weapon,
            target,
            spot,
            height_um: 0,
            velocity: Ground::CENTRE,
            lift_speed_um_per_s: 0,
            facing,
            health_milli: FULL_HEALTH_MILLI / 100 * health_percent,
            energy_milli: START_ENERGY_MILLI,
            state: FighterState::Stand,
            state_centiticks: 0,
            strike: None,
            is_blocking: false,
            is_ducking: false,
            holding: None,
            held_by: None,
            is_invincible: false,
            stun_centiticks: 0,
            flinch_centiticks: 0,
            protected_centiticks: 0,
            frozen_centiticks: 0,
            burning_centiticks: 0,
            poisoned_centiticks: 0,
            bleeding_centiticks: 0,
            slowed_centiticks: 0,
            gained_health_milli: 0,
            combo_hits: 0,
            combo_hits_centiticks: 0,
            belt: ToolBelt::full(choice.fighter.tool()),
            protection: None,
            hit_stop_centiticks: 0,
            limping_centiticks: 0,
            empowered_centiticks: 0,
            dodge_rest_centiticks: 0,
            dodge_heading: facing,
            has_dodged_perfectly: false,
            health_percent,
            grab_gap_um: 0,
            combo_follow_up: None,
            combo_window_centiticks: 0,
            remembered_centiticks: [0; 7],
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

    pub(crate) fn ready_for_next_round(
        &self,
        target: usize,
        spot: Ground,
        start_health_percent: i32,
    ) -> Self {
        let choice = FighterChoice {
            fighter: self.name,
            weapon: self.weapon,
            health_percent: self.health_percent,
        };
        Self {
            health_milli: self.full_health_milli() * start_health_percent / 100,
            energy_milli: self.energy_milli,
            ..Self::new(self.player, choice, target, spot)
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
            && !self.is_hidden()
            && self.protected_centiticks == 0
    }

    pub fn is_lying(&self) -> bool {
        self.state == FighterState::GettingUp
            || (self.state == FighterState::Fallen && self.landed_centiticks > 0)
    }

    /// Fists and weapons miss a fighter on the ground, powers do not.
    pub fn can_be_hit_by_powers(&self) -> bool {
        let is_open_on_the_ground = self.is_lying()
            && !self.is_defeated()
            && !self.is_invincible
            && !self.is_hidden()
            && self.protected_centiticks == 0;
        self.can_be_hit() || is_open_on_the_ground
    }

    pub fn is_hidden(&self) -> bool {
        self.protection
            .is_some_and(|protection| protection.kind.spec().hides)
    }

    fn is_hastened(&self) -> bool {
        self.protection
            .is_some_and(|protection| protection.kind.spec().hastens)
    }

    pub(crate) fn is_in_hit_string(&self) -> bool {
        self.hits_in_string > 0
    }

    pub(crate) fn heal(&mut self, healed_milli: i32) {
        if !self.is_defeated() {
            self.health_milli = (self.health_milli + healed_milli).min(self.full_health_milli());
        }
    }

    pub(crate) fn is_dodging(&self) -> bool {
        self.state == FighterState::Dodging && self.is_invincible
    }

    /// The fighter this one is dealing with: held, holding, or the target.
    pub fn partner(&self) -> usize {
        self.holding.or(self.held_by).unwrap_or(self.target)
    }

    pub fn is_holding_opponent(&self) -> bool {
        self.holding.is_some()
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
            FighterState::Held
                | FighterState::Fallen
                | FighterState::Lifted
                | FighterState::Dodging
        ) || self.height_um > PASSABLE_HEIGHT_UM
    }

    pub fn is_armoured(&self) -> bool {
        self.name.power() == PowerKind::IronCharge && self.state == FighterState::Charging
            || (self.state == FighterState::Cast && self.name.power() == PowerKind::IronCharge)
    }

    fn is_steady(&self, hit: &Hit) -> bool {
        self.weapon.skill().is_steady_in_heavy_attacks
            && hit.source.is_by_hand()
            && !hit.knocks_down
            && self
                .strike
                .is_some_and(|strike| strike.kind == StrikeKind::HeavyAttack)
    }

    fn keeps_footing(&self) -> bool {
        self.is_armoured()
            || self
                .protection
                .is_some_and(|protection| protection.kind.spec().keeps_footing)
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

    pub(crate) fn sighting(&self) -> Sighting {
        Sighting {
            player: self.player,
            spot: self.spot,
            height_um: self.height_um,
            can_be_hit: self.can_be_hit(),
            is_ducking: self.is_ducking,
            is_defeated: self.is_defeated(),
            is_hidden: self.is_hidden(),
            is_dodging: self.is_dodging(),
        }
    }

    pub(crate) fn enter(&mut self, state: FighterState) {
        self.state = state;
        self.state_centiticks = 0;
        self.is_blocking = false;
        self.is_ducking = false;
        self.holding = None;
        self.held_by = None;
        self.is_invincible = false;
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
        for left_centiticks in [
            &mut self.attack_lock_centiticks,
            &mut self.limping_centiticks,
            &mut self.slowed_centiticks,
            &mut self.empowered_centiticks,
            &mut self.dodge_rest_centiticks,
        ] {
            *left_centiticks = (*left_centiticks - centiticks).max(0);
        }
        if let Some(protection) = &mut self.protection {
            protection.left_centiticks -= centiticks;
            if protection.left_centiticks <= 0 {
                self.protection = None;
            }
        }
        self.protected_centiticks = (self.protected_centiticks - centiticks).max(0);
        let is_waiting_to_act = self.state == FighterState::Stunned || self.is_lying();
        if !is_waiting_to_act {
            for remembered in &mut self.remembered_centiticks {
                *remembered = (*remembered - centiticks).max(0);
            }
        }
        if matches!(self.state, FighterState::Stunned | FighterState::Held) {
            self.stay_locked(centiticks);
            self.free_centiticks = 0;
        } else {
            self.free_centiticks += centiticks;
            if self.free_centiticks >= FREE_TIME_ENDING_HIT_STRING_CENTITICKS {
                self.end_hit_string();
            }
        }
    }

    /// The moment in which a blow stands still holds its victim too.
    pub(crate) fn stay_locked(&mut self, centiticks: i32) {
        if matches!(self.state, FighterState::Stunned | FighterState::Held) {
            self.locked_centiticks += centiticks;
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
        everyone: &[Sighting],
        actions: &mut FighterActions,
        events: &mut Vec<FightEvent>,
    ) {
        self.choose_target(controls.pressed, everyone);
        self.combo_window_centiticks = (self.combo_window_centiticks - centiticks).max(0);
        self.combo_hits_centiticks = (self.combo_hits_centiticks - centiticks).max(0);
        if self.combo_hits_centiticks == 0 {
            self.combo_hits = 0;
        }
        self.suffer_lasting_wounds(centiticks);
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
            FighterState::Stand => self.stand(centiticks, held, everyone, actions, events),
            FighterState::Strike => {
                self.continue_strike(centiticks, held, everyone, actions, events)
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
            FighterState::Dodging => self.continue_dodge(centiticks, held),
            FighterState::Tossing => self.continue_toss(centiticks, held, everyone, actions),
            FighterState::Protecting => self.continue_protecting(held, actions),
            FighterState::Stunned => self.recover_from_stun(centiticks, held),
            FighterState::Throwing => self.continue_throw(held),
            FighterState::Held => self.velocity = Ground::CENTRE,
            FighterState::Lifted => self.hang_in_the_air(centiticks, events),
            FighterState::Fallen => self.fall_and_lie(centiticks, events),
            FighterState::GettingUp => self.get_up(held, events),
            FighterState::Victory => self.velocity = Ground::CENTRE,
        }
        if !matches!(
            self.state,
            FighterState::Held | FighterState::Fallen | FighterState::Lifted
        ) {
            self.fly(centiticks, events);
        }
        self.spot =
            within_arena(self.spot + self.velocity.each(|speed| amount_over(speed, centiticks)));
    }

    fn suffer_lasting_wounds(&mut self, centiticks: i32) {
        for (remaining_centiticks, damage_milli_per_s) in [
            (&mut self.burning_centiticks, BURN_MILLI_PER_S),
            (&mut self.poisoned_centiticks, POISON_MILLI_PER_S),
            (&mut self.bleeding_centiticks, BLEED_MILLI_PER_S),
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

    fn choose_target(&mut self, pressed: Buttons, everyone: &[Sighting]) {
        let is_alive_opponent =
            |other: &&Sighting| are_opponents(other.player, self.player) && !other.is_defeated;
        if pressed.contains(Buttons::TARGET) {
            let others = everyone.iter().filter(is_alive_opponent);
            let next = others
                .clone()
                .find(|other| other.player > self.target)
                .or(others.clone().next());
            self.target = next.map_or(self.target, |other| other.player);
        } else if everyone[self.target].is_defeated {
            let nearest = everyone
                .iter()
                .filter(is_alive_opponent)
                .min_by_key(|other| self.spot.distance_um(other.spot));
            self.target = nearest.map_or(self.target, |other| other.player);
        }
    }

    fn way_to_target(&self, everyone: &[Sighting]) -> Option<Heading> {
        let target = &everyone[self.target];
        (!target.is_hidden)
            .then(|| self.spot.heading_to(target.spot))
            .flatten()
    }

    fn turn_to_target(&mut self, everyone: &[Sighting], percent_per_tick: i32, centiticks: i32) {
        if let Some(way) = self.way_to_target(everyone) {
            self.facing = self
                .facing
                .turned_toward(way, (percent_per_tick * centiticks / 100).max(1));
        }
    }

    fn wanted_heading(&self, held: Buttons) -> Option<Heading> {
        let step = |first: Buttons, second: Buttons| {
            i32::from(held.contains(first)) - i32::from(held.contains(second))
        };
        let ahead = step(Buttons::FORWARD, Buttons::BACK);
        let left = step(Buttons::LEFT, Buttons::RIGHT);
        (self.facing.times(ahead * 1_000_000) + self.facing.left().times(left * 1_000_000))
            .heading()
    }

    fn wanted_velocity(&self, held: Buttons, gap_um: i32) -> Ground {
        let pace = |near_um_per_s: i32, far_um_per_s: i32| {
            let farness = (gap_um.clamp(NEAR_UM, FAR_UM) - NEAR_UM) / 1000;
            let um_per_s = near_um_per_s
                + (far_um_per_s - near_um_per_s) / 1000 * farness / ((FAR_UM - NEAR_UM) / 1000)
                    * 1000;
            um_per_s / 100 * self.weapon.skill().walking_pace_percent
        };
        let (near, far) = (NEAR_PACE, FAR_PACE);
        let ahead_um_per_s = if held.contains(Buttons::FORWARD) {
            pace(near.ahead_um_per_s, far.ahead_um_per_s)
        } else if held.contains(Buttons::BACK) {
            -pace(near.back_um_per_s, far.back_um_per_s)
        } else {
            0
        };
        let aside = pace(near.aside_um_per_s, far.aside_um_per_s);
        let left_um_per_s = if held.contains(Buttons::LEFT) {
            aside
        } else if held.contains(Buttons::RIGHT) {
            -aside
        } else {
            0
        };
        let is_diagonal = ahead_um_per_s != 0 && left_um_per_s != 0;
        let drift_um_per_s = i64::from(left_um_per_s) * i64::from(left_um_per_s)
            / i64::from(gap_um.max(MINIMUM_GAP_UM))
            * i64::from(CIRCLING_TURNS_LATE_BY_CENTITICKS)
            / 6000;
        let ahead_um_per_s = if ahead_um_per_s == 0 {
            drift_um_per_s as i32
        } else {
            ahead_um_per_s
        };
        let mut percent = if is_diagonal { DIAGONAL_PERCENT } else { 100 };
        if self.is_blocking {
            percent = percent * GUARDED_PACE_PERCENT / 100;
        }
        if self.is_ducking {
            percent = 0;
        }
        if self.limping_centiticks > 0 {
            percent = percent * LIMPING_SPEED_PERCENT / 100;
        }
        if self.slowed_centiticks > 0 {
            percent = percent * SLOWED_PACE_PERCENT / 100;
        }
        if self.is_hidden() {
            percent = percent * HIDDEN_PACE_PERCENT / 100;
        }
        if self.is_hastened() {
            percent = percent * HASTENED_PACE_PERCENT / 100;
        }
        (self.facing.times(ahead_um_per_s) + self.facing.left().times(left_um_per_s))
            .scaled(percent, 100)
    }

    fn stand(
        &mut self,
        centiticks: i32,
        held: Buttons,
        everyone: &[Sighting],
        actions: &mut FighterActions,
        events: &mut Vec<FightEvent>,
    ) {
        let wants_forward = held.contains(Buttons::FORWARD);
        let is_grounded = self.is_grounded();
        self.guard_or_duck(held);
        let gap_um = self.spot.distance_um(everyone[self.target].spot);
        let wanted_velocity = self.wanted_velocity(held, gap_um);
        if is_grounded {
            self.turn_to_target(everyone, TURN_PERCENT_PER_TICK, centiticks);
            self.velocity = self.velocity_toward(wanted_velocity, WALK_RATE, centiticks);
            if self.try_to_dodge(held, events) {
                return;
            }
        }
        if self.attack_lock_centiticks > 0 {
            return;
        }
        if is_grounded
            && self.energy_milli >= PROTECTION_COST_MILLI
            && self.protection.is_none()
            && self.take_press(Buttons::PROTECT)
        {
            self.energy_milli -= PROTECTION_COST_MILLI;
            self.velocity = Ground::CENTRE;
            return self.enter(FighterState::Protecting);
        }
        if is_grounded && self.energy_milli >= POWER_COST_MILLI && self.take_press(Buttons::POWER) {
            return self.start_strongest_power(actions, events);
        }
        if is_grounded && self.take_press(Buttons::THROW) {
            self.velocity = Ground::CENTRE;
            self.show_oneself();
            self.enter(FighterState::Throwing);
            events.push(FightEvent::ThrowStarted {
                player: self.player,
            });
            return;
        }
        if self.belt.carried > 0 && self.take_press(Buttons::TOOL) {
            self.belt.carried -= 1;
            self.show_oneself();
            self.has_released_power = false;
            return self.enter(FighterState::Tossing);
        }
        if held.contains(Buttons::JUMP) && is_grounded && !self.is_blocking && !self.is_ducking {
            self.lift_speed_um_per_s = JUMP_UM_PER_S;
            self.velocity = wanted_velocity.scaled(JUMP_RUN_UP_PERCENT, 100);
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
            self.aim_at_nearer_opponent(everyone);
            return self.start_strike(strike, events);
        }
        if self.take_press(Buttons::ATTACK) {
            let strike = if wants_forward && is_grounded {
                StrikeKind::HeavyAttack
            } else {
                self.combo_strike(StrikeKind::Attack { step: 0 })
            };
            self.aim_at_nearer_opponent(everyone);
            self.start_strike(strike, events);
        }
    }

    fn velocity_toward(&self, wanted: Ground, rate: i32, centiticks: i32) -> Ground {
        Ground::new(
            approach(self.velocity.x_um, wanted.x_um, rate, centiticks),
            approach(self.velocity.z_um, wanted.z_um, rate, centiticks),
        )
    }

    fn show_oneself(&mut self) {
        self.protected_centiticks = 0;
        if self.is_hidden() {
            self.protection = None;
        }
    }

    fn aim_at_nearer_opponent(&mut self, everyone: &[Sighting]) {
        if self.spot.distance_um(everyone[self.target].spot) < TARGET_TOO_FAR_UM {
            return;
        }
        let nearest = everyone
            .iter()
            .filter(|other| are_opponents(other.player, self.player) && other.can_be_hit)
            .map(|other| (self.spot.distance_um(other.spot), other.player))
            .min();
        if let Some((gap_um, player)) = nearest
            && gap_um < OTHER_TARGET_WITHIN_UM
        {
            self.target = player;
        }
    }

    fn try_to_dodge(&mut self, held: Buttons, events: &mut Vec<FightEvent>) -> bool {
        if self.dodge_rest_centiticks > 0 || !self.take_press(Buttons::DODGE) {
            return false;
        }
        self.dodge_heading = self.wanted_heading(held).unwrap_or(-self.facing);
        self.velocity = self.dodge_heading.times(DODGE_UM_PER_S);
        self.has_dodged_perfectly = false;
        self.enter(FighterState::Dodging);
        events.push(FightEvent::Dodged {
            player: self.player,
        });
        true
    }

    fn continue_dodge(&mut self, centiticks: i32, held: Buttons) {
        self.is_invincible = (DODGE_INVINCIBLE_FROM_CENTITICKS..DODGE_INVINCIBLE_UNTIL_CENTITICKS)
            .contains(&self.state_centiticks);
        if self.state_centiticks > DODGE_SLOWS_AFTER_CENTITICKS {
            self.velocity = self.velocity_toward(Ground::CENTRE, 9, centiticks);
        }
        if self.state_centiticks >= DODGE_CENTITICKS {
            self.dodge_rest_centiticks =
                DODGE_REST_CENTITICKS * self.weapon.skill().dodge_rest_percent / 100;
            self.become_free(held);
        }
    }

    pub(crate) fn notice_dodged_hit(&mut self, events: &mut Vec<FightEvent>) {
        if self.is_dodging() && !self.has_dodged_perfectly {
            self.has_dodged_perfectly = true;
            self.gain_energy(PERFECT_DODGE_ENERGY_MILLI);
            self.become_empowered();
            events.push(FightEvent::DodgedPerfectly {
                player: self.player,
            });
        }
    }

    pub(crate) fn become_empowered(&mut self) {
        self.empowered_centiticks = EMPOWERED_CENTITICKS;
    }

    fn continue_toss(
        &mut self,
        centiticks: i32,
        held: Buttons,
        everyone: &[Sighting],
        actions: &mut FighterActions,
    ) {
        self.turn_to_target(everyone, TURN_PERCENT_PER_TICK, centiticks);
        if self.is_grounded() {
            self.velocity = slowed_while_tossing(self.velocity, centiticks);
        }
        if self.state_centiticks >= TOSS_RELEASE_CENTITICKS && !self.has_released_power {
            self.has_released_power = true;
            actions.tosses.push(self.player);
        }
        if self.state_centiticks >= TOSS_TOTAL_CENTITICKS {
            self.become_free(held);
        }
    }

    fn continue_protecting(&mut self, held: Buttons, actions: &mut FighterActions) {
        self.velocity = Ground::CENTRE;
        if self.state_centiticks >= PROTECTION_STARTS_CENTITICKS && self.protection.is_none() {
            actions.protections.push((self.player, held));
        }
        if self.state_centiticks >= PROTECTING_CENTITICKS {
            self.become_free(held);
        }
    }

    pub(crate) fn begin_protection(&mut self, protection: Protection) {
        let spec = protection.kind.spec();
        if spec.cleanses {
            self.burning_centiticks = 0;
            self.poisoned_centiticks = 0;
            self.bleeding_centiticks = 0;
            self.slowed_centiticks = 0;
            self.limping_centiticks = 0;
        }
        self.heal(self.full_health_milli() / 100 * spec.heal_percent);
        self.protection = Some(protection);
    }

    pub(crate) fn blink(&mut self, held: Buttons) {
        let heading = self.wanted_heading(held).unwrap_or(-self.facing);
        self.spot = within_arena(self.spot + heading.times(BLINK_UM));
    }

    pub(crate) fn lose_health_but_live(&mut self, damage_milli: i32) {
        self.health_milli = (self.health_milli - damage_milli)
            .max(1000)
            .min(self.health_milli);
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
        actions.super_casters.push(self.player);
        self.start_power(FighterState::Super, self.name.super_power(), events);
        self.is_invincible = true;
    }

    fn start_power(&mut self, state: FighterState, power: PowerKind, events: &mut Vec<FightEvent>) {
        self.has_released_power = false;
        self.show_oneself();
        self.velocity = Ground::CENTRE;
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
        self.show_oneself();
        self.strike = Some(Strike {
            kind,
            clip_position: 0,
            has_hit: false,
            struck: PlayerSet::NOBODY,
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
        everyone: &[Sighting],
        actions: &mut FighterActions,
        events: &mut Vec<FightEvent>,
    ) {
        let Some(mut strike) = self.strike else {
            return self.become_free(held);
        };
        let spec = strike.kind.spec(self.weapon);
        let impact = spec.timing.impact_frame * CLIP_UNITS_PER_FRAME;
        let travel_before_um = clip_travel_um(spec, strike.clip_position);
        let has_missed = spec.uses_weapon
            && strike.struck == PlayerSet::NOBODY
            && strike.clip_position >= impact + HIT_CLOSES_AFTER_IMPACT;
        let pace_percent = if has_missed {
            self.weapon.skill().pace_after_a_miss_percent
        } else {
            100
        };
        strike.clip_position += centiticks * spec.speed_percent * pace_percent / 100;
        let gap_um = self.spot.distance_um(everyone[self.target].spot);
        if strike.clip_position < impact {
            self.turn_to_target(everyone, STRIKE_TURN_PERCENT_PER_TICK, centiticks);
        }
        if self.is_grounded() {
            let is_stepping_in =
                strike.clip_position < impact && gap_um < spec.ideal_gap_um + STEP_IN_DISTANCE_UM;
            let step_in_speed = if is_stepping_in {
                ((gap_um - spec.ideal_gap_um) * STEP_IN_RATE).clamp(0, STEP_IN_MAXIMUM_UM_PER_S)
            } else {
                0
            };
            self.velocity = self.velocity_toward(self.facing.times(step_in_speed), 22, centiticks);
            if gap_um > spec.ideal_gap_um {
                let travelled_um =
                    (clip_travel_um(spec, strike.clip_position) - travel_before_um).max(0);
                self.spot += self.facing.times(travelled_um * CLIP_TRAVEL_PERCENT / 100);
            }
        }
        let is_open_to_hit = (impact - HIT_OPENS_BEFORE_IMPACT..impact + HIT_CLOSES_AFTER_IMPACT)
            .contains(&strike.clip_position);
        if is_open_to_hit {
            for victim in everyone {
                if !strike.struck.contains(victim.player) && self.is_striking(spec, victim) {
                    strike.has_hit |= victim.can_be_hit;
                    strike.struck.add(victim.player);
                    actions
                        .hits
                        .push(self.strike_hit(strike.kind, spec, victim));
                }
            }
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
        let cancel_opens_after_impact = if spec.knocks_down {
            LATE_CANCEL_AFTER_IMPACT
        } else {
            HIT_CLOSES_AFTER_IMPACT
        };
        let can_cancel =
            strike.clip_position >= impact + cancel_opens_after_impact && self.is_grounded();
        if can_cancel && self.try_to_dodge(held, events) {
            return;
        }
        if can_cancel && held.overlaps(Buttons::BLOCK | Buttons::BACK) {
            self.attack_lock_centiticks = ATTACK_LOCK_AFTER_CANCEL_CENTITICKS;
            self.become_free(held);
        }
    }

    fn is_striking(&self, spec: &StrikeSpec, victim: &Sighting) -> bool {
        let gap_um = self.spot.distance_um(victim.spot);
        let angle_above_percent = match gap_um {
            gap_um if gap_um < TOUCHING_UM => 0,
            _ if spec.is_high && spec.uses_weapon => SWING_ANGLE_ABOVE_PERCENT,
            _ => THRUST_ANGLE_ABOVE_PERCENT,
        };
        let is_ahead = self
            .spot
            .heading_to(victim.spot)
            .is_none_or(|way| self.facing.agreement_percent(way) >= angle_above_percent);
        are_opponents(victim.player, self.player)
            && gap_um < spec.reach_um
            && is_ahead
            && (victim.height_um - self.height_um).abs() < STRIKE_HEIGHT_GAP_UM
            && (victim.can_be_hit || victim.is_dodging)
            && !(spec.is_high && victim.is_ducking)
    }

    fn strike_hit(&self, kind: StrikeKind, spec: &StrikeSpec, victim: &Sighting) -> Hit {
        const CONTACT_BEFORE_MIDDLE_UM: i32 = um_from_mm(100);
        let gap_um = self.spot.distance_um(victim.spot);
        let heading = self.spot.heading_to(victim.spot).unwrap_or(self.facing);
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
            reach_um: spec.reach_um,
            ..Hit::new(
                self.player,
                victim.player,
                spec.damage_milli,
                spec.push_um_per_s,
                heading,
                self.spot + heading.times((gap_um - CONTACT_BEFORE_MIDDLE_UM).max(0)),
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
        self.velocity = Ground::CENTRE;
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
            self.velocity = Ground::CENTRE;
        }
        if self.state_centiticks >= CHARGE_RUN_CENTITICKS + centiticks_from_ms(150) {
            self.become_free(held);
        }
    }

    fn recover_from_stun(&mut self, centiticks: i32, held: Buttons) {
        self.stun_centiticks = (self.stun_centiticks - centiticks).max(0);
        self.flinch_centiticks = (self.flinch_centiticks - centiticks).max(0);
        self.velocity = self.velocity_toward(Ground::CENTRE, 6, centiticks);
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
        self.velocity = Ground::CENTRE;
        if self.holding.is_none() && self.state_centiticks >= THROW_MISSED_CENTITICKS {
            self.become_free(held);
        }
    }

    pub(crate) fn forget_throw_press(&mut self) {
        self.take_press(Buttons::THROW);
    }

    fn hang_in_the_air(&mut self, centiticks: i32, events: &mut Vec<FightEvent>) {
        self.velocity = Ground::CENTRE;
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
        self.velocity = self.velocity_toward(Ground::CENTRE, 6, centiticks);
        if self.state_centiticks >= LYING_CENTITICKS
            && self.landed_centiticks >= LYING_AFTER_LANDING_CENTITICKS
            && !self.is_defeated()
        {
            self.velocity = Ground::CENTRE;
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
        heading: Heading,
        push_um_per_s: i32,
        lift_um_per_s: i32,
        events: &mut Vec<FightEvent>,
    ) {
        self.velocity = heading.times(um_from_mm(700) + push_um_per_s / 100 * 27);
        self.lift_speed_um_per_s =
            um_from_mm(1500) + push_um_per_s.max(0) / 100 * 24 + lift_um_per_s;
        self.landed_centiticks = 0;
        self.stun_centiticks = 0;
        self.enter(FighterState::Fallen);
        events.push(FightEvent::KnockedDown {
            player: self.player,
        });
    }

    pub(crate) fn block_hit(
        &mut self,
        hit: &Hit,
        is_parried: bool,
        weapon_through_block_percent: Option<i32>,
    ) {
        let skill = self.weapon.skill();
        self.gain_energy(hit.damage_milli / 100 * skill.energy_from_blocking_percent);
        if is_parried {
            return;
        }
        let share_percent = if matches!(hit.source, HitSource::Power(_)) {
            30
        } else {
            weapon_through_block_percent.unwrap_or(12)
        };
        let suffered_percent = share_percent * skill.suffered_when_blocking_percent / 100;
        self.lose_health_but_live(hit.damage_milli / 100 * suffered_percent);
        self.velocity = hit.heading.times(hit.push_um_per_s / 100 * 70);
    }

    pub(crate) fn stagger(&mut self, centiticks: i32) {
        if self.state == FighterState::Strike {
            self.stun_completely(centiticks);
        }
    }

    pub(crate) fn stun_completely(&mut self, centiticks: i32) {
        self.stun_centiticks = centiticks;
        self.flinch_centiticks = centiticks;
        self.velocity = Ground::CENTRE;
        self.enter(FighterState::Stunned);
    }

    pub(crate) fn suffer_hit(&mut self, hit: &Hit, zone: HitZone, events: &mut Vec<FightEvent>) {
        let damage_milli = if self.is_armoured() {
            hit.damage_milli * ARMOUR_DAMAGE_PERCENT / 100
        } else if self.is_lying() {
            hit.damage_milli * LYING_DAMAGE_PERCENT / 100
        } else {
            hit.damage_milli
        };
        self.health_milli = (self.health_milli - damage_milli).max(0);
        self.gain_energy(hit.damage_milli / 10 * 9);
        self.burning_centiticks = self.burning_centiticks.max(hit.burn_centiticks);
        self.poisoned_centiticks = self.poisoned_centiticks.max(hit.poison_centiticks);
        self.bleeding_centiticks = self.bleeding_centiticks.max(hit.bleed_centiticks);
        self.slowed_centiticks = self.slowed_centiticks.max(hit.slow_centiticks);
        if let Some(protection) = self.protection {
            self.heal(damage_milli / 100 * protection.kind.spec().heal_from_hits_percent);
        }
        if zone == HitZone::Legs {
            self.limping_centiticks = LIMPING_CENTITICKS;
        }
        let stays_as_is = self.keeps_footing() || self.is_steady(hit) || self.is_lying();
        if stays_as_is && !self.is_defeated() {
            return;
        }
        if self.is_defeated() {
            self.protection = None;
            events.push(FightEvent::Defeated {
                player: self.player,
            });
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
            return self.fall_down(hit.heading, hit.push_um_per_s, hit.lift_um_per_s, events);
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
        self.velocity = hit
            .heading
            .times((hit.push_um_per_s / 100 * push_percent).min(PUSH_MAXIMUM_UM_PER_S));
        // A string of hits that has lasted long enough does not hold its victim any longer.
        let longest_stun_centiticks = if is_super {
            i32::MAX
        } else {
            (LOCKED_BEFORE_PROTECTION_CENTITICKS - self.locked_centiticks).max(FLINCH_CENTITICKS)
        };
        self.stun_centiticks =
            (hit.stun_centiticks * stun_percent / 100).min(longest_stun_centiticks);
        self.flinch_centiticks = if hit.is_light {
            self.stun_centiticks.min(FLINCH_CENTITICKS)
        } else {
            self.stun_centiticks
        };
        self.enter(FighterState::Stunned);
        self.frozen_centiticks = hit.freeze_centiticks * stun_percent / 100;
    }
}

pub fn within_arena(spot: Ground) -> Ground {
    spot.no_longer_than(ARENA_RADIUS_UM)
}

fn clip_travel_um(spec: &StrikeSpec, clip_position: i32) -> i32 {
    let frame = ((clip_position + CLIP_UNITS_PER_FRAME / 2) / CLIP_UNITS_PER_FRAME) as usize;
    spec.timing.travel_um[frame.min(spec.timing.travel_um.len() - 1)]
}

/// Two standing bodies never share a place. Whoever walked into the other one is moved back.
pub(crate) fn push_apart(fighters: &mut [Fighter], spots_before: &[Ground], centiticks: i32) {
    const PASSES: usize = 3;
    let most_um = amount_over(PUSH_APART_UM_PER_S, centiticks);
    for _ in 0..PASSES {
        for first in 0..fighters.len() {
            for second in first + 1..fighters.len() {
                push_pair_apart(fighters, spots_before, first, second, most_um);
            }
        }
    }
}

fn push_pair_apart(
    fighters: &mut [Fighter],
    spots_before: &[Ground],
    first: usize,
    second: usize,
    most_um: i32,
) {
    if fighters[first].can_be_passed() || fighters[second].can_be_passed() {
        return;
    }
    let gap_um = fighters[first].spot.distance_um(fighters[second].spot);
    if gap_um >= MINIMUM_GAP_UM {
        return;
    }
    let gap_before = spots_before[second] - spots_before[first];
    let apart = fighters[first]
        .spot
        .heading_to(fighters[second].spot)
        .or(gap_before.heading())
        .unwrap_or(fighters[first].facing);
    let deepened_um = (gap_before.length_um().min(MINIMUM_GAP_UM) - gap_um).max(0);
    let still_missing_um = (MINIMUM_GAP_UM - gap_um - deepened_um).min(most_um);
    let advance_um = |fighter: usize, toward: Heading| {
        toward
            .along(fighters[fighter].spot - spots_before[fighter])
            .max(0)
    };
    let (first_advance_um, second_advance_um) =
        (advance_um(first, apart), advance_um(second, -apart));
    let advances_um = i64::from(first_advance_um) + i64::from(second_advance_um);
    let first_deepened_um = if advances_um > 0 {
        (i64::from(deepened_um) * i64::from(first_advance_um) / advances_um) as i32
    } else {
        deepened_um / 2
    };
    let half_um = still_missing_um / 2 + 1;
    for (fighter, away, um) in [
        (first, -apart, first_deepened_um + half_um),
        (second, apart, deepened_um - first_deepened_um + half_um),
    ] {
        fighters[fighter].spot = within_arena(fighters[fighter].spot + away.times(um));
    }
}
