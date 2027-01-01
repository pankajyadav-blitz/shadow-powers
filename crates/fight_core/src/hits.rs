use crate::events::FightEvent;
use crate::fighter::{FULL_ENERGY_MILLI, Fighter, FighterState};
use crate::ground::{Ground, Heading};
use crate::powers::PowerKind;
use crate::protection::Payback;
use crate::roster::Weapon;
use crate::skills::skill_behind;
use crate::tools::ToolKind;
use crate::units::{centiticks_from_ms, um_from_mm};
use crate::zones::HitZone;

const COMBO_HITS_CENTITICKS: i32 = centiticks_from_ms(1200);
const BLOCKED_HIT_STOP_CENTITICKS: i32 = centiticks_from_ms(40);
const ABSORBED_HIT_STOP_CENTITICKS: i32 = centiticks_from_ms(30);
const GUARD_COVERS_ABOVE_PERCENT: i32 = -25;
const COUNTER_DAMAGE_PERCENT: i32 = 130;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum HitSource {
    Body,
    Weapon(Weapon),
    Throw,
    Tool(ToolKind),
    Power(PowerKind),
}

impl HitSource {
    pub(crate) fn is_by_hand(self) -> bool {
        matches!(self, Self::Body | Self::Weapon(_))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub attacker: usize,
    pub victim: usize,
    pub source: HitSource,
    pub damage_milli: i32,
    pub push_um_per_s: i32,
    pub heading: Heading,
    pub spot: Ground,
    pub height_um: i32,
    pub stun_centiticks: i32,
    pub lift_um_per_s: i32,
    pub burn_centiticks: i32,
    pub freeze_centiticks: i32,
    pub poison_centiticks: i32,
    pub bleed_centiticks: i32,
    pub slow_centiticks: i32,
    pub heal_percent: i32,
    pub reach_um: i32,
    pub knocks_down: bool,
    pub breaks_block: bool,
    pub lifts: bool,
    pub is_light: bool,
    pub can_be_reflected: bool,
}

fn stagger_of_blocked_attacker(weapon: Weapon, is_parried: bool) -> Option<i32> {
    match (weapon, is_parried) {
        (Weapon::Sai, true) => Some(centiticks_from_ms(480)),
        (_, true) => Some(centiticks_from_ms(420)),
        (Weapon::Sai, false) => Some(centiticks_from_ms(150)),
        (_, false) => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HitOutcome {
    Missed,
    Landed,
    PaidBack(Payback),
    Reflected,
}

pub(crate) fn pair_of(
    fighters: &mut [Fighter],
    first: usize,
    second: usize,
) -> (&mut Fighter, &mut Fighter) {
    let [first, second] = fighters
        .get_disjoint_mut([first, second])
        .expect("two different fighters");
    (first, second)
}

impl Hit {
    pub fn new(
        attacker: usize,
        victim: usize,
        damage_milli: i32,
        push_um_per_s: i32,
        heading: Heading,
        spot: Ground,
        height_um: i32,
    ) -> Self {
        Self {
            attacker,
            victim,
            source: HitSource::Body,
            damage_milli,
            push_um_per_s,
            heading,
            spot,
            height_um,
            stun_centiticks: 0,
            lift_um_per_s: 0,
            burn_centiticks: 0,
            freeze_centiticks: 0,
            poison_centiticks: 0,
            bleed_centiticks: 0,
            slow_centiticks: 0,
            heal_percent: 0,
            reach_um: 0,
            knocks_down: false,
            breaks_block: false,
            lifts: false,
            is_light: false,
            can_be_reflected: false,
        }
    }

    pub fn land(&self, fighters: &mut [Fighter], events: &mut Vec<FightEvent>) -> HitOutcome {
        let (attacker, victim) = pair_of(fighters, self.attacker, self.victim);
        let is_power = matches!(self.source, HitSource::Power(_));
        let is_within_reach = if is_power {
            victim.can_be_hit_by_powers()
        } else {
            victim.can_be_hit()
        };
        if !is_within_reach {
            victim.notice_dodged_hit(events);
            return HitOutcome::Missed;
        }
        let protection = victim.protection.map(|protection| protection.kind.spec());
        if self.can_be_reflected && protection.is_some_and(|spec| spec.reflects) {
            events.push(FightEvent::Reflected {
                player: self.victim,
                spot: self.spot,
                height_um: self.height_um,
            });
            return HitOutcome::Reflected;
        }
        let is_weapon = matches!(self.source, HitSource::Weapon(_));
        let zone = if self.source.is_by_hand() || matches!(self.source, HitSource::Tool(_)) {
            HitZone::at(self.height_um - victim.height_um, victim.is_ducking)
        } else {
            HitZone::Body
        };
        let is_in_front =
            victim.facing.agreement_percent(-self.heading) > GUARD_COVERS_ABOVE_PERCENT;
        let is_blocked = victim.is_blocking && !self.breaks_block && is_in_front;
        let is_parried = is_blocked && victim.is_parrying();
        let skill = skill_behind(self.source, attacker);
        let skill_percent = skill.map_or(100, |skill| {
            skill.damage_percent(attacker, victim, self.heading, self.reach_um)
        });
        let through_protection_percent = skill.map_or(0, |skill| skill.through_protection_percent);
        let let_through_percent = match (protection, self.source.is_by_hand()) {
            (None, _) => 100,
            (Some(_), _) if self.source == HitSource::Throw => 100,
            (Some(spec), true) if spec.body_damage_percent > 0 => {
                spec.body_damage_percent.max(through_protection_percent)
            }
            (Some(spec), true) => spec.body_damage_percent,
            (Some(spec), false) => spec.power_damage_percent,
        };
        let empowered_percent = if self.source.is_by_hand() && attacker.empowered_centiticks > 0 {
            attacker.empowered_centiticks = 0;
            skill.map_or(COUNTER_DAMAGE_PERCENT, |skill| skill.counter_damage_percent)
        } else {
            100
        };
        let sharpened = skill.map_or(*self, |skill| skill.sharpen(*self));
        let hit = Hit {
            damage_milli: (i64::from(self.damage_milli)
                * i64::from(zone.damage_percent())
                * i64::from(let_through_percent)
                * i64::from(empowered_percent)
                * i64::from(skill_percent)
                / 100_000_000) as i32,
            stun_centiticks: sharpened.stun_centiticks * zone.stun_percent() / 100,
            ..sharpened
        };
        if let Some(spec) = protection {
            let gained_percent = spec.energy_from_powers_percent;
            if !self.source.is_by_hand() && gained_percent > 0 {
                victim.gain_energy(self.damage_milli / 100 * gained_percent);
            }
        }
        let outcome = match protection {
            Some(spec) if self.source.is_by_hand() && spec.payback != Payback::NOTHING => {
                HitOutcome::PaidBack(spec.payback)
            }
            _ => HitOutcome::Landed,
        };
        if let_through_percent == 0 {
            events.push(FightEvent::Absorbed {
                player: self.victim,
                spot: self.spot,
                height_um: self.height_um,
            });
            hold_still(attacker, victim, is_power, ABSORBED_HIT_STOP_CENTITICKS);
            return outcome;
        }
        if is_blocked {
            victim.block_hit(
                &hit,
                is_parried,
                skill.map(|skill| skill.through_block_percent),
            );
            if is_parried {
                victim.become_empowered();
            }
            if self.source.is_by_hand()
                && let Some(stagger_centiticks) =
                    stagger_of_blocked_attacker(victim.weapon, is_parried)
            {
                attacker.stagger(stagger_centiticks);
            }
        } else {
            attacker.combo_hits += 1;
            attacker.combo_hits_centiticks = COMBO_HITS_CENTITICKS;
            if !is_power {
                let energy_percent = skill.map_or(100, |skill| skill.energy_percent);
                attacker.gain_energy(hit.damage_milli / 10 * 15 * energy_percent / 100);
            }
        }
        events.push(FightEvent::Hit {
            attacker: self.attacker,
            victim: self.victim,
            source: self.source,
            zone,
            damage_milli: hit.damage_milli,
            spot: self.spot,
            height_um: self.height_um,
            is_blocked,
            is_parried,
            is_blade: is_weapon && !is_blocked && attacker.weapon.is_blade(),
            is_weapon_clash: is_weapon && is_blocked && victim.weapon != Weapon::Fists,
            combo_hits: attacker.combo_hits,
        });
        let hit_stop_centiticks = if is_blocked {
            BLOCKED_HIT_STOP_CENTITICKS
        } else {
            attacker.gained_health_milli += hit.damage_milli / 100 * hit.heal_percent;
            victim.suffer_hit(&hit, zone, events);
            (centiticks_from_ms(30) + hit.damage_milli * 3 / 100).min(centiticks_from_ms(110))
        };
        hold_still(attacker, victim, is_power, hit_stop_centiticks);
        outcome
    }

    /// Runs after all hits of a tick, so that two fighters who strike each other fare alike.
    pub fn pay_back(
        &self,
        payback: &Payback,
        attacker: &mut Fighter,
        events: &mut Vec<FightEvent>,
    ) {
        attacker.burning_centiticks = attacker
            .burning_centiticks
            .max(centiticks_from_ms(payback.burn_ms));
        attacker.poisoned_centiticks = attacker
            .poisoned_centiticks
            .max(centiticks_from_ms(payback.poison_ms));
        if payback.damage_percent > 0 {
            attacker.lose_health_but_live(self.damage_milli / 100 * payback.damage_percent);
        }
        let held_ms = payback.stagger_ms.max(payback.freeze_ms);
        let is_on_feet = attacker.is_grounded() && attacker.state != FighterState::Fallen;
        if held_ms > 0 && is_on_feet {
            attacker.stun_completely(centiticks_from_ms(held_ms));
            attacker.velocity = (-self.heading).times(um_from_mm(payback.push_mm_per_s));
            attacker.frozen_centiticks = centiticks_from_ms(payback.freeze_ms);
        }
        events.push(FightEvent::PaidBack {
            player: self.victim,
            attacker: self.attacker,
        });
    }
}

fn hold_still(
    attacker: &mut Fighter,
    victim: &mut Fighter,
    is_power: bool,
    hit_stop_centiticks: i32,
) {
    victim.hit_stop_centiticks = hit_stop_centiticks;
    if !is_power {
        attacker.hit_stop_centiticks = attacker.hit_stop_centiticks.max(hit_stop_centiticks);
    }
}

impl Fighter {
    pub(crate) fn gain_energy(&mut self, energy_milli: i32) {
        self.energy_milli = (self.energy_milli + energy_milli).min(FULL_ENERGY_MILLI);
    }
}
