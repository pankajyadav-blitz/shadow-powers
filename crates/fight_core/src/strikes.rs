use crate::move_timings::*;
use crate::roster::Weapon;
use crate::units::{centiticks_from_ms, um_from_mm};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum StrikeKind {
    Attack { step: u8 },
    HeavyAttack,
    Kick { step: u8 },
    FrontKick,
}

pub struct StrikeSpec {
    pub timing: &'static MoveTiming,
    pub damage_milli: i32,
    pub reach_um: i32,
    pub ideal_gap_um: i32,
    pub speed_percent: i32,
    pub stun_centiticks: i32,
    pub push_um_per_s: i32,
    pub hit_height_um: i32,
    pub uses_weapon: bool,
    pub knocks_down: bool,
    pub breaks_block: bool,
    pub is_high: bool,
}

impl StrikeSpec {
    const fn with_weapon(self) -> Self {
        Self {
            uses_weapon: true,
            ..self
        }
    }

    const fn knocking_down(self) -> Self {
        Self {
            knocks_down: true,
            ..self
        }
    }

    const fn breaking_block(self) -> Self {
        Self {
            breaks_block: true,
            ..self
        }
    }

    const fn passing_over_a_duck(self) -> Self {
        Self {
            is_high: true,
            ..self
        }
    }
}

const fn strike(
    timing: &'static MoveTiming,
    damage_milli: i32,
    reach_mm: i32,
    ideal_gap_mm: i32,
    speed_percent: i32,
    stun_ms: i32,
    push_mm_per_s: i32,
    hit_height_mm: i32,
) -> StrikeSpec {
    StrikeSpec {
        timing,
        damage_milli,
        reach_um: um_from_mm(reach_mm),
        ideal_gap_um: um_from_mm(ideal_gap_mm),
        speed_percent,
        stun_centiticks: centiticks_from_ms(stun_ms),
        push_um_per_s: um_from_mm(push_mm_per_s),
        hit_height_um: um_from_mm(hit_height_mm),
        uses_weapon: false,
        knocks_down: false,
        breaks_block: false,
        is_high: false,
    }
}

struct WeaponStrikes {
    combo: [StrikeSpec; 3],
    heavy: StrikeSpec,
}

static FISTS: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 5200, 1240, 900, 130, 290, 1500, 1560).passing_over_a_duck(),
        strike(&CROSS, 6200, 1240, 900, 130, 320, 1700, 1560).passing_over_a_duck(),
        strike(&HOOK, 11_000, 1280, 940, 122, 530, 4000, 1560).passing_over_a_duck(),
    ],
    heavy: strike(&HEAVY_PUNCH, 15_000, 1320, 950, 112, 600, 4000, 1320)
        .knocking_down()
        .breaking_block(),
};

static SWORD: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 7500, 1700, 1300, 133, 360, 1800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 7500, 1700, 1300, 138, 380, 1900, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&RISING_SLASH, 11500, 1720, 1300, 155, 600, 4400, 1180).with_weapon(),
    ],
    heavy: strike(&CHOP, 15500, 1720, 1300, 103, 600, 3600, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static DAGGERS: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 7000, 1380, 1040, 155, 300, 1400, 1150).with_weapon(),
        strike(&CROSS, 7000, 1380, 1040, 155, 320, 1500, 1150).with_weapon(),
        strike(&HOOK, 12500, 1420, 1060, 145, 550, 4000, 1150).with_weapon(),
    ],
    heavy: strike(&RISING_SLASH, 15500, 1460, 1080, 160, 600, 3600, 1180)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static STAFF: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 5500, 1800, 1420, 125, 340, 2400, 1150).with_weapon(),
        strike(&SWING, 6500, 1780, 1380, 130, 380, 2000, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 10000, 1780, 1380, 130, 600, 4800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
    ],
    heavy: strike(&CHOP, 13000, 1800, 1380, 105, 600, 3800, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static HAMMER: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 12000, 1620, 1220, 105, 500, 3000, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 13000, 1620, 1220, 105, 520, 3200, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 16000, 1620, 1200, 100, 600, 4200, 1560)
            .with_weapon()
            .knocking_down(),
    ],
    heavy: strike(&CHOP, 20000, 1640, 1200, 85, 700, 5000, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static NUNCHAKU: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 6500, 1520, 1130, 172, 300, 1500, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 7000, 1520, 1130, 172, 340, 1600, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 11000, 1520, 1130, 145, 550, 4000, 1560).with_weapon(),
    ],
    heavy: strike(&RISING_SLASH, 14000, 1540, 1130, 165, 600, 3800, 1180)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static SPEAR: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 5500, 2000, 1580, 118, 350, 1800, 1150).with_weapon(),
        strike(&CROSS, 6000, 2000, 1580, 118, 370, 2000, 1150).with_weapon(),
        strike(&HEAVY_PUNCH, 9500, 2040, 1600, 125, 550, 4200, 1150).with_weapon(),
    ],
    heavy: strike(&CHOP, 12500, 2000, 1580, 90, 600, 3800, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static AXES: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 9000, 1460, 1100, 135, 360, 1800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 9000, 1460, 1100, 135, 380, 2000, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 14000, 1480, 1100, 125, 600, 4000, 1560).with_weapon(),
    ],
    heavy: strike(&CHOP, 18000, 1500, 1120, 100, 650, 4200, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static SAI: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 7200, 1360, 1000, 150, 300, 1300, 1150).with_weapon(),
        strike(&CROSS, 7200, 1360, 1000, 150, 320, 1400, 1150).with_weapon(),
        strike(&HOOK, 13500, 1400, 1030, 140, 550, 3800, 1150).with_weapon(),
    ],
    heavy: strike(&HEAVY_PUNCH, 15500, 1440, 1050, 130, 600, 3800, 1150)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static SCYTHE: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 8000, 1660, 1320, 112, 420, 2200, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 9000, 1660, 1320, 112, 450, 2400, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&RISING_SLASH, 12000, 1680, 1320, 138, 600, 4400, 1180).with_weapon(),
    ],
    heavy: strike(&CHOP, 16500, 1680, 1320, 92, 700, 4200, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static MACE: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 11000, 1520, 1160, 112, 460, 2800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 12000, 1520, 1160, 112, 480, 3000, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 15000, 1540, 1160, 105, 600, 4200, 1560)
            .with_weapon()
            .knocking_down(),
    ],
    heavy: strike(&CHOP, 19000, 1560, 1160, 90, 700, 4600, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static TRIDENT: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 5500, 1900, 1500, 115, 350, 1900, 1150).with_weapon(),
        strike(&CROSS, 6000, 1900, 1500, 115, 370, 2000, 1150).with_weapon(),
        strike(&HEAVY_PUNCH, 10000, 1940, 1520, 125, 550, 4200, 1150).with_weapon(),
    ],
    heavy: strike(&CHOP, 13000, 1900, 1500, 95, 600, 3800, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static SABRES: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 7500, 1480, 1100, 160, 320, 1500, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 7500, 1480, 1100, 160, 340, 1600, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&RISING_SLASH, 11500, 1500, 1120, 165, 550, 4000, 1180).with_weapon(),
    ],
    heavy: strike(&CHOP, 15500, 1520, 1120, 110, 600, 3800, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static GREATSWORD: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 8700, 1780, 1380, 105, 440, 2400, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 9500, 1780, 1380, 105, 460, 2600, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 13800, 1800, 1380, 110, 600, 4400, 1560).with_weapon(),
    ],
    heavy: strike(&CHOP, 18000, 1800, 1380, 88, 700, 4400, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static GLAIVE: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 7000, 1860, 1460, 112, 380, 2000, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 7500, 1860, 1460, 115, 400, 2200, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&RISING_SLASH, 11000, 1880, 1460, 138, 580, 4400, 1180).with_weapon(),
    ],
    heavy: strike(&CHOP, 14000, 1880, 1460, 93, 600, 3800, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static CLAWS: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 5500, 1340, 980, 160, 290, 1200, 1150).with_weapon(),
        strike(&CROSS, 5500, 1340, 980, 160, 310, 1300, 1150).with_weapon(),
        strike(&HOOK, 10500, 1380, 1000, 150, 520, 3600, 1150).with_weapon(),
    ],
    heavy: strike(&RISING_SLASH, 13500, 1420, 1040, 162, 580, 3600, 1180)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static KATANA: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&RISING_SLASH, 7500, 1700, 1300, 155, 360, 1700, 1180).with_weapon(),
        strike(&SWING, 6800, 1700, 1300, 138, 360, 1800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 10000, 1700, 1300, 138, 560, 4200, 1220)
            .with_weapon()
            .passing_over_a_duck(),
    ],
    heavy: strike(&CHOP, 15000, 1720, 1300, 112, 600, 3600, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static TONFAS: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 6500, 1320, 970, 145, 310, 1600, 1150).with_weapon(),
        strike(&CROSS, 7000, 1320, 970, 145, 330, 1700, 1150).with_weapon(),
        strike(&HOOK, 12500, 1360, 1000, 138, 560, 4200, 1150).with_weapon(),
    ],
    heavy: strike(&HEAVY_PUNCH, 16000, 1400, 1020, 128, 620, 4200, 1150)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static FANS: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 6500, 1420, 1050, 168, 300, 1400, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 6500, 1420, 1050, 168, 320, 1500, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&RISING_SLASH, 11000, 1440, 1060, 168, 540, 4000, 1180).with_weapon(),
    ],
    heavy: strike(&RISING_SLASH, 14500, 1460, 1080, 158, 600, 3800, 1180)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static GADA: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 11000, 1560, 1180, 108, 480, 2800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 12500, 1560, 1180, 110, 500, 3000, 1560).with_weapon(),
        strike(&BACK_SWING, 14500, 1580, 1180, 102, 620, 4600, 1220)
            .with_weapon()
            .passing_over_a_duck()
            .knocking_down(),
    ],
    heavy: strike(&CHOP, 19500, 1580, 1180, 88, 700, 4800, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static RAPIER: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 6800, 1600, 1230, 124, 310, 1400, 1150).with_weapon(),
        strike(&CROSS, 7000, 1600, 1230, 124, 330, 1500, 1150).with_weapon(),
        strike(&HEAVY_PUNCH, 10500, 1640, 1250, 126, 550, 3800, 1150).with_weapon(),
    ],
    heavy: strike(&HEAVY_PUNCH, 14500, 1660, 1250, 112, 600, 3600, 1150)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static CHAIN: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 6800, 1820, 1420, 118, 380, 1800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 7400, 1820, 1420, 118, 400, 1900, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 11000, 1840, 1420, 118, 580, 3600, 1560).with_weapon(),
    ],
    heavy: strike(&CHOP, 14000, 1840, 1420, 95, 620, 3600, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static SICKLES: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 6500, 1440, 1070, 158, 310, 1400, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 6500, 1440, 1070, 158, 330, 1500, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 11500, 1460, 1080, 142, 560, 3900, 1560).with_weapon(),
    ],
    heavy: strike(&CHOP, 15000, 1480, 1090, 112, 600, 3800, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static HALBERD: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 8000, 1880, 1480, 104, 420, 2300, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&JAB, 7000, 1900, 1490, 112, 400, 2200, 1150).with_weapon(),
        strike(&CHOP, 12500, 1900, 1480, 106, 600, 4400, 1560).with_weapon(),
    ],
    heavy: strike(&CHOP, 16000, 1900, 1480, 86, 680, 4300, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static SCIMITAR: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 7600, 1640, 1250, 138, 360, 1800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 7600, 1640, 1250, 140, 370, 1900, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&RISING_SLASH, 11500, 1660, 1260, 152, 590, 4200, 1180).with_weapon(),
    ],
    heavy: strike(&CHOP, 15500, 1660, 1260, 104, 600, 3700, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static WHIP: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&SWING, 5800, 2020, 1600, 120, 350, 1700, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&BACK_SWING, 6200, 2020, 1600, 120, 370, 1800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&CHOP, 9800, 2040, 1600, 122, 560, 4000, 1560).with_weapon(),
    ],
    heavy: strike(&CHOP, 12500, 2040, 1600, 94, 600, 3700, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static CRESCENT: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&BACK_SWING, 7200, 1560, 1180, 148, 340, 1700, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&SWING, 7200, 1560, 1180, 148, 360, 1800, 1220)
            .with_weapon()
            .passing_over_a_duck(),
        strike(&RISING_SLASH, 11000, 1580, 1190, 160, 560, 4100, 1180).with_weapon(),
    ],
    heavy: strike(&CHOP, 15000, 1600, 1200, 108, 600, 3700, 1560)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static GAUNTLETS: WeaponStrikes = WeaponStrikes {
    combo: [
        strike(&JAB, 8200, 1300, 950, 128, 360, 2000, 1150).with_weapon(),
        strike(&CROSS, 9000, 1300, 950, 128, 400, 2200, 1150).with_weapon(),
        strike(&HOOK, 14000, 1340, 980, 124, 600, 4600, 1150).with_weapon(),
    ],
    heavy: strike(&HEAVY_PUNCH, 18500, 1380, 1000, 112, 660, 4800, 1150)
        .with_weapon()
        .knocking_down()
        .breaking_block(),
};

static KICK_COMBO: [StrikeSpec; 2] = [
    strike(&LOW_KICK, 7000, 1360, 1080, 130, 340, 2000, 480),
    strike(&ROUNDHOUSE, 13000, 1340, 1020, 130, 600, 4400, 1560)
        .knocking_down()
        .passing_over_a_duck(),
];

static FRONT_KICK_STRIKE: StrikeSpec = strike(&FRONT_KICK, 10000, 1380, 1050, 140, 500, 5000, 1050);

fn strikes_with(weapon: Weapon) -> &'static WeaponStrikes {
    match weapon {
        Weapon::Fists => &FISTS,
        Weapon::Sword => &SWORD,
        Weapon::Daggers => &DAGGERS,
        Weapon::Staff => &STAFF,
        Weapon::Hammer => &HAMMER,
        Weapon::Nunchaku => &NUNCHAKU,
        Weapon::Spear => &SPEAR,
        Weapon::Axes => &AXES,
        Weapon::Sai => &SAI,
        Weapon::Scythe => &SCYTHE,
        Weapon::Mace => &MACE,
        Weapon::Trident => &TRIDENT,
        Weapon::Sabres => &SABRES,
        Weapon::Greatsword => &GREATSWORD,
        Weapon::Glaive => &GLAIVE,
        Weapon::Claws => &CLAWS,
        Weapon::Katana => &KATANA,
        Weapon::Tonfas => &TONFAS,
        Weapon::Fans => &FANS,
        Weapon::Gada => &GADA,
        Weapon::Rapier => &RAPIER,
        Weapon::Chain => &CHAIN,
        Weapon::Sickles => &SICKLES,
        Weapon::Halberd => &HALBERD,
        Weapon::Scimitar => &SCIMITAR,
        Weapon::Whip => &WHIP,
        Weapon::Crescent => &CRESCENT,
        Weapon::Gauntlets => &GAUNTLETS,
    }
}

impl StrikeKind {
    pub fn spec(self, weapon: Weapon) -> &'static StrikeSpec {
        match self {
            Self::Attack { step } => &strikes_with(weapon).combo[step as usize],
            Self::HeavyAttack => &strikes_with(weapon).heavy,
            Self::Kick { step } => &KICK_COMBO[step as usize],
            Self::FrontKick => &FRONT_KICK_STRIKE,
        }
    }

    pub fn is_light(self) -> bool {
        matches!(self, Self::Attack { step: 0 | 1 } | Self::Kick { step: 0 })
    }

    pub fn next_in_combo(self) -> Option<Self> {
        match self {
            Self::Attack { step } if step < 2 => Some(Self::Attack { step: step + 1 }),
            Self::Kick { step: 0 } => Some(Self::Kick { step: 1 }),
            _ => None,
        }
    }
}
