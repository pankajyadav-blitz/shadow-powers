use crate::fighter::Fighter;
use crate::ground::Heading;
use crate::hits::{Hit, HitSource};
use crate::roster::Weapon;
use crate::units::centiticks_from_ms;

const FROM_BEHIND_ABOVE_PERCENT: i32 = 20;
const TIP_STARTS_AT_PERCENT: i32 = 74;
const WEAK_BELOW_PERCENT: i32 = 35;
const COMBO_HITS_COUNTED: i32 = 4;

/// What makes a weapon worth choosing. Everything neutral is 100 percent or nothing.
pub struct WeaponSkill {
    pub growth_per_combo_hit_percent: i32,
    pub counter_damage_percent: i32,
    pub behind_damage_percent: i32,
    pub tip_damage_percent: i32,
    pub weak_victim_damage_percent: i32,
    pub first_blow_damage_percent: i32,
    pub push_percent: i32,
    pub stun_percent: i32,
    pub through_block_percent: i32,
    pub through_protection_percent: i32,
    pub heal_percent: i32,
    pub energy_percent: i32,
    pub bleed_ms: i32,
    pub slow_ms: i32,
    pub dodge_rest_percent: i32,
    pub suffered_when_blocking_percent: i32,
    pub energy_from_blocking_percent: i32,
    pub is_steady_in_heavy_attacks: bool,
}

const PLAIN: WeaponSkill = WeaponSkill {
    growth_per_combo_hit_percent: 0,
    counter_damage_percent: 130,
    behind_damage_percent: 100,
    tip_damage_percent: 100,
    weak_victim_damage_percent: 100,
    first_blow_damage_percent: 100,
    push_percent: 100,
    stun_percent: 100,
    through_block_percent: 12,
    through_protection_percent: 0,
    heal_percent: 0,
    energy_percent: 100,
    bleed_ms: 0,
    slow_ms: 0,
    dodge_rest_percent: 100,
    suffered_when_blocking_percent: 100,
    energy_from_blocking_percent: 0,
    is_steady_in_heavy_attacks: false,
};

static FISTS: WeaponSkill = WeaponSkill {
    growth_per_combo_hit_percent: 9,
    ..PLAIN
};
static SWORD: WeaponSkill = WeaponSkill {
    counter_damage_percent: 180,
    ..PLAIN
};
static DAGGERS: WeaponSkill = WeaponSkill {
    behind_damage_percent: 160,
    ..PLAIN
};
static STAFF: WeaponSkill = WeaponSkill {
    push_percent: 150,
    ..PLAIN
};
static HAMMER: WeaponSkill = WeaponSkill {
    through_block_percent: 40,
    ..PLAIN
};
static NUNCHAKU: WeaponSkill = WeaponSkill {
    stun_percent: 118,
    ..PLAIN
};
static SPEAR: WeaponSkill = WeaponSkill {
    tip_damage_percent: 130,
    ..PLAIN
};
static AXES: WeaponSkill = WeaponSkill {
    weak_victim_damage_percent: 140,
    ..PLAIN
};
// Its skill is the stagger of a blocked attacker, see `stagger_of_blocked_attacker`.
static SAI: WeaponSkill = PLAIN;
static SCYTHE: WeaponSkill = WeaponSkill {
    heal_percent: 16,
    ..PLAIN
};
static MACE: WeaponSkill = WeaponSkill {
    through_protection_percent: 85,
    ..PLAIN
};
static TRIDENT: WeaponSkill = WeaponSkill {
    energy_percent: 180,
    ..PLAIN
};
static SABRES: WeaponSkill = WeaponSkill {
    dodge_rest_percent: 15,
    ..PLAIN
};
static GREATSWORD: WeaponSkill = WeaponSkill {
    is_steady_in_heavy_attacks: true,
    ..PLAIN
};
static GLAIVE: WeaponSkill = WeaponSkill {
    slow_ms: 1400,
    ..PLAIN
};
static CLAWS: WeaponSkill = WeaponSkill {
    bleed_ms: 1300,
    ..PLAIN
};
static KATANA: WeaponSkill = WeaponSkill {
    first_blow_damage_percent: 130,
    ..PLAIN
};
static TONFAS: WeaponSkill = WeaponSkill {
    suffered_when_blocking_percent: 25,
    energy_from_blocking_percent: 90,
    ..PLAIN
};

impl Weapon {
    pub fn skill(self) -> &'static WeaponSkill {
        match self {
            Self::Fists => &FISTS,
            Self::Sword => &SWORD,
            Self::Daggers => &DAGGERS,
            Self::Staff => &STAFF,
            Self::Hammer => &HAMMER,
            Self::Nunchaku => &NUNCHAKU,
            Self::Spear => &SPEAR,
            Self::Axes => &AXES,
            Self::Sai => &SAI,
            Self::Scythe => &SCYTHE,
            Self::Mace => &MACE,
            Self::Trident => &TRIDENT,
            Self::Sabres => &SABRES,
            Self::Greatsword => &GREATSWORD,
            Self::Glaive => &GLAIVE,
            Self::Claws => &CLAWS,
            Self::Katana => &KATANA,
            Self::Tonfas => &TONFAS,
        }
    }
}

/// The attacker's weapon skill, if this hit was made with the weapon. Bare hands and feet count for the fists.
pub(crate) fn skill_behind(source: HitSource, attacker: &Fighter) -> Option<&'static WeaponSkill> {
    let uses_skill = match source {
        HitSource::Weapon(_) => true,
        HitSource::Body => attacker.weapon == Weapon::Fists,
        _ => false,
    };
    uses_skill.then(|| attacker.weapon.skill())
}

impl WeaponSkill {
    pub(crate) fn damage_percent(
        &self,
        attacker: &Fighter,
        victim: &Fighter,
        heading: Heading,
        reach_um: i32,
    ) -> i32 {
        let hits_before = (attacker.combo_hits as i32).min(COMBO_HITS_COUNTED);
        let gap_um = attacker.spot.distance_um(victim.spot);
        let is_behind = victim.facing.agreement_percent(heading) > FROM_BEHIND_ABOVE_PERCENT;
        let is_at_tip = gap_um > reach_um / 100 * TIP_STARTS_AT_PERCENT;
        let is_weak = victim.health_milli < victim.full_health_milli() / 100 * WEAK_BELOW_PERCENT;
        let bonus = |applies: bool, percent: i32| if applies { percent - 100 } else { 0 };
        100 + self.growth_per_combo_hit_percent * hits_before
            + bonus(is_behind, self.behind_damage_percent)
            + bonus(is_at_tip, self.tip_damage_percent)
            + bonus(is_weak, self.weak_victim_damage_percent)
            + bonus(
                hits_before == 0 && !victim.is_in_hit_string(),
                self.first_blow_damage_percent,
            )
    }

    pub(crate) fn sharpen(&self, hit: Hit) -> Hit {
        Hit {
            push_um_per_s: hit.push_um_per_s / 100 * self.push_percent,
            stun_centiticks: hit.stun_centiticks * self.stun_percent / 100,
            bleed_centiticks: hit.bleed_centiticks.max(centiticks_from_ms(self.bleed_ms)),
            slow_centiticks: hit.slow_centiticks.max(centiticks_from_ms(self.slow_ms)),
            heal_percent: hit.heal_percent.max(self.heal_percent),
            ..hit
        }
    }
}
