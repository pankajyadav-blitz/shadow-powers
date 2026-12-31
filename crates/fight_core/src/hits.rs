use crate::events::FightEvent;
use crate::fighter::{FULL_ENERGY_MILLI, Fighter};
use crate::powers::PowerKind;
use crate::roster::Weapon;
use crate::units::centiticks_from_ms;

const COMBO_HITS_CENTITICKS: i32 = centiticks_from_ms(1200);
const BLOCKED_HIT_STOP_CENTITICKS: i32 = centiticks_from_ms(40);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum HitSource {
    Body,
    Weapon(Weapon),
    Throw,
    Power(PowerKind),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub attacker: usize,
    pub source: HitSource,
    pub damage_milli: i32,
    pub push_um_per_s: i32,
    pub x_um: i32,
    pub height_um: i32,
    pub stun_centiticks: i32,
    pub lift_um_per_s: i32,
    pub burn_centiticks: i32,
    pub freeze_centiticks: i32,
    pub poison_centiticks: i32,
    pub knocks_down: bool,
    pub breaks_block: bool,
    pub lifts: bool,
    pub is_light: bool,
}

fn stagger_of_blocked_attacker(weapon: Weapon, is_parried: bool) -> Option<i32> {
    match (weapon, is_parried) {
        (Weapon::Sai, true) => Some(centiticks_from_ms(430)),
        (_, true) => Some(centiticks_from_ms(370)),
        (Weapon::Sai, false) => Some(centiticks_from_ms(150)),
        (_, false) => None,
    }
}

impl Hit {
    pub fn new(
        attacker: usize,
        damage_milli: i32,
        push_um_per_s: i32,
        x_um: i32,
        height_um: i32,
    ) -> Self {
        Self {
            attacker,
            source: HitSource::Body,
            damage_milli,
            push_um_per_s,
            x_um,
            height_um,
            stun_centiticks: 0,
            lift_um_per_s: 0,
            burn_centiticks: 0,
            freeze_centiticks: 0,
            poison_centiticks: 0,
            knocks_down: false,
            breaks_block: false,
            lifts: false,
            is_light: false,
        }
    }

    pub fn land(&self, fighters: &mut [Fighter; 2], events: &mut Vec<FightEvent>) -> Option<i32> {
        let [first, second] = fighters;
        let (attacker, victim) = if self.attacker == 0 {
            (first, second)
        } else {
            (second, first)
        };
        if !victim.can_be_hit() {
            return None;
        }
        let direction = if victim.x_um == attacker.x_um {
            attacker.facing
        } else {
            (victim.x_um - attacker.x_um).signum()
        };
        let is_power = matches!(self.source, HitSource::Power(_));
        let is_weapon = matches!(self.source, HitSource::Weapon(_));
        let is_blocked = victim.is_blocking && !self.breaks_block;
        let is_parried = is_blocked && victim.is_parrying();
        if is_blocked {
            victim.block_hit(self, direction, is_parried);
            if let (false, Some(stagger_centiticks)) = (
                is_power,
                stagger_of_blocked_attacker(victim.weapon, is_parried),
            ) {
                attacker.stagger(stagger_centiticks);
            }
        } else {
            attacker.combo_hits += 1;
            attacker.combo_hits_centiticks = COMBO_HITS_CENTITICKS;
            if !is_power {
                attacker.energy_milli =
                    (attacker.energy_milli + self.damage_milli / 10 * 15).min(FULL_ENERGY_MILLI);
            }
        }
        events.push(FightEvent::Hit {
            attacker: self.attacker,
            source: self.source,
            damage_milli: self.damage_milli,
            x_um: self.x_um,
            height_um: self.height_um,
            is_blocked,
            is_parried,
            is_blade: is_weapon && !is_blocked && attacker.weapon.is_blade(),
            is_weapon_clash: is_weapon && is_blocked && victim.weapon != Weapon::Fists,
            combo_hits: attacker.combo_hits,
        });
        if is_blocked {
            return Some(BLOCKED_HIT_STOP_CENTITICKS);
        }
        victim.suffer_hit(self, direction, events);
        Some((centiticks_from_ms(30) + self.damage_milli * 3 / 100).min(centiticks_from_ms(110)))
    }
}
