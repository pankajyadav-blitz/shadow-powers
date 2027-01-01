use crate::fighter::Fighter;
use crate::ground::Heading;
use crate::hits::{Hit, HitSource};
use crate::roster::Weapon;
use crate::units::centiticks_from_ms;

const FROM_BEHIND_ABOVE_PERCENT: i32 = 20;
const TIP_STARTS_AT_PERCENT: i32 = 74;
const CLOSE_BELOW_PERCENT: i32 = 62;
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
    /// Light weapons leave the feet quick, long and heavy ones do not.
    pub walking_pace_percent: i32,
    /// Somebody who got inside the reach of a long weapon is only hit by its shaft.
    pub close_blow_percent: i32,
    pub pace_after_a_miss_percent: i32,
    /// A light poke with a long weapon hurts, but hardly holds anybody up.
    pub light_hold_percent: i32,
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
    walking_pace_percent: 100,
    close_blow_percent: 100,
    pace_after_a_miss_percent: 100,
    light_hold_percent: 100,
};

const LIGHT: WeaponSkill = WeaponSkill {
    walking_pace_percent: 106,
    ..PLAIN
};

const HEAVY: WeaponSkill = WeaponSkill {
    walking_pace_percent: 95,
    ..PLAIN
};

const LONG: WeaponSkill = WeaponSkill {
    walking_pace_percent: 98,
    close_blow_percent: 92,
    pace_after_a_miss_percent: 90,
    light_hold_percent: 94,
    ..PLAIN
};

static FISTS: WeaponSkill = WeaponSkill {
    growth_per_combo_hit_percent: 6,
    ..PLAIN
};
static SWORD: WeaponSkill = WeaponSkill {
    counter_damage_percent: 180,
    ..PLAIN
};
static DAGGERS: WeaponSkill = WeaponSkill {
    behind_damage_percent: 160,
    ..LIGHT
};
static STAFF: WeaponSkill = WeaponSkill {
    push_percent: 150,
    light_hold_percent: 56,
    ..LONG
};
static HAMMER: WeaponSkill = WeaponSkill {
    through_block_percent: 40,
    ..HEAVY
};
static NUNCHAKU: WeaponSkill = WeaponSkill {
    stun_percent: 118,
    ..LIGHT
};
static SPEAR: WeaponSkill = WeaponSkill {
    tip_damage_percent: 130,
    light_hold_percent: 66,
    ..LONG
};
static AXES: WeaponSkill = WeaponSkill {
    weak_victim_damage_percent: 140,
    ..PLAIN
};
// Its skill is the stagger of a blocked attacker, see `stagger_of_blocked_attacker`.
static SAI: WeaponSkill = LIGHT;
static SCYTHE: WeaponSkill = WeaponSkill {
    heal_percent: 20,
    ..LONG
};
static MACE: WeaponSkill = WeaponSkill {
    through_protection_percent: 85,
    ..HEAVY
};
static TRIDENT: WeaponSkill = WeaponSkill {
    energy_percent: 165,
    light_hold_percent: 76,
    ..LONG
};
static SABRES: WeaponSkill = WeaponSkill {
    dodge_rest_percent: 15,
    ..PLAIN
};
static GREATSWORD: WeaponSkill = WeaponSkill {
    is_steady_in_heavy_attacks: true,
    ..LONG
};
static GLAIVE: WeaponSkill = WeaponSkill {
    slow_ms: 1400,
    ..LONG
};
static CLAWS: WeaponSkill = WeaponSkill {
    bleed_ms: 1300,
    ..LIGHT
};
static KATANA: WeaponSkill = WeaponSkill {
    first_blow_damage_percent: 130,
    close_blow_percent: 75,
    ..PLAIN
};
static TONFAS: WeaponSkill = WeaponSkill {
    suffered_when_blocking_percent: 40,
    energy_from_blocking_percent: 60,
    ..LIGHT
};

static FANS: WeaponSkill = WeaponSkill {
    dodge_rest_percent: 30,
    suffered_when_blocking_percent: 40,
    ..LIGHT
};
static GADA: WeaponSkill = WeaponSkill {
    stun_percent: 114,
    ..HEAVY
};
static RAPIER: WeaponSkill = WeaponSkill {
    tip_damage_percent: 122,
    counter_damage_percent: 150,
    walking_pace_percent: 103,
    light_hold_percent: 60,
    ..LONG
};
static CHAIN: WeaponSkill = WeaponSkill {
    push_percent: 40,
    slow_ms: 700,
    ..LONG
};
static SICKLES: WeaponSkill = WeaponSkill {
    bleed_ms: 700,
    weak_victim_damage_percent: 122,
    ..LIGHT
};
static HALBERD: WeaponSkill = WeaponSkill {
    through_block_percent: 30,
    ..LONG
};
static SCIMITAR: WeaponSkill = WeaponSkill {
    growth_per_combo_hit_percent: 8,
    ..PLAIN
};
static WHIP: WeaponSkill = WeaponSkill {
    tip_damage_percent: 126,
    light_hold_percent: 70,
    ..LONG
};
static CRESCENT: WeaponSkill = WeaponSkill {
    energy_percent: 150,
    heal_percent: 6,
    ..PLAIN
};
static GAUNTLETS: WeaponSkill = WeaponSkill {
    through_protection_percent: 78,
    through_block_percent: 26,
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
            Self::Fans => &FANS,
            Self::Gada => &GADA,
            Self::Rapier => &RAPIER,
            Self::Chain => &CHAIN,
            Self::Sickles => &SICKLES,
            Self::Halberd => &HALBERD,
            Self::Scimitar => &SCIMITAR,
            Self::Whip => &WHIP,
            Self::Crescent => &CRESCENT,
            Self::Gauntlets => &GAUNTLETS,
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
        let is_close = gap_um < reach_um / 100 * CLOSE_BELOW_PERCENT;
        let is_weak = victim.health_milli < victim.full_health_milli() / 100 * WEAK_BELOW_PERCENT;
        let bonus = |applies: bool, percent: i32| if applies { percent - 100 } else { 0 };
        100 + self.growth_per_combo_hit_percent * hits_before
            + bonus(is_behind, self.behind_damage_percent)
            + bonus(is_at_tip, self.tip_damage_percent)
            + bonus(is_close, self.close_blow_percent)
            + bonus(is_weak, self.weak_victim_damage_percent)
            + bonus(
                hits_before == 0 && !victim.is_in_hit_string(),
                self.first_blow_damage_percent,
            )
    }

    pub(crate) fn sharpen(&self, hit: Hit) -> Hit {
        let hold_percent = if hit.is_light {
            self.light_hold_percent
        } else {
            100
        };
        Hit {
            push_um_per_s: hit.push_um_per_s / 100 * self.push_percent / 100 * hold_percent,
            stun_centiticks: hit.stun_centiticks * self.stun_percent / 100 * hold_percent / 100,
            bleed_centiticks: hit.bleed_centiticks.max(centiticks_from_ms(self.bleed_ms)),
            slow_centiticks: hit.slow_centiticks.max(centiticks_from_ms(self.slow_ms)),
            heal_percent: hit.heal_percent.max(self.heal_percent),
            ..hit
        }
    }
}
