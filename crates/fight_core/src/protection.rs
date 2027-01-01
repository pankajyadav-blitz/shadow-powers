use crate::roster::FighterName;
use crate::units::{centiticks_from_ms, um_from_mm};

pub const PROTECTION_COST_MILLI: i32 = 25_000;
pub const PROTECTING_CENTITICKS: i32 = centiticks_from_ms(320);
pub const PROTECTION_STARTS_CENTITICKS: i32 = centiticks_from_ms(60);
pub const TEAM_PROTECTION_REACH_UM: i32 = um_from_mm(4500);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ProtectionKind {
    FlameShield,
    StormBlink,
    IceArmour,
    StoneSkin,
    WindWall,
    SmokeBomb,
    VenomSkin,
    IronSkin,
    SunMirror,
    LotusBlessing,
    TideBubble,
    VoidCloak,
    SandVeil,
    TigerRoar,
    BloodPact,
    BlastVest,
    PetalVeil,
    WarCry,
    StarWard,
    IronCell,
    FeatherCloak,
    ThickHide,
    SmokeForm,
    ScaleSkin,
    MoonVeil,
    InnerPeace,
}

/// What a close attacker gets back for hitting a protected fighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Payback {
    pub damage_percent: i32,
    pub burn_ms: i32,
    pub freeze_ms: i32,
    pub poison_ms: i32,
    pub stagger_ms: i32,
    pub push_mm_per_s: i32,
}

pub struct ProtectionSpec {
    pub lasts_ms: i32,
    pub body_damage_percent: i32,
    pub power_damage_percent: i32,
    pub reflects: bool,
    pub keeps_footing: bool,
    pub hides: bool,
    pub blinks: bool,
    pub covers_team: bool,
    pub cleanses: bool,
    pub heal_percent: i32,
    pub heal_from_hits_percent: i32,
    pub hastens: bool,
    pub roar_reach_mm: i32,
    pub energy_from_powers_percent: i32,
    pub payback: Payback,
}

impl Payback {
    pub const NOTHING: Self = NO_PAYBACK;
}

const NO_PAYBACK: Payback = Payback {
    damage_percent: 0,
    burn_ms: 0,
    freeze_ms: 0,
    poison_ms: 0,
    stagger_ms: 0,
    push_mm_per_s: 0,
};

const SHIELD: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2400,
    body_damage_percent: 45,
    power_damage_percent: 30,
    reflects: false,
    keeps_footing: false,
    hides: false,
    blinks: false,
    covers_team: false,
    cleanses: false,
    heal_percent: 0,
    heal_from_hits_percent: 0,
    hastens: false,
    roar_reach_mm: 0,
    energy_from_powers_percent: 0,
    payback: NO_PAYBACK,
};

static FLAME_SHIELD: ProtectionSpec = ProtectionSpec {
    payback: Payback {
        burn_ms: 1600,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static STORM_BLINK: ProtectionSpec = ProtectionSpec {
    lasts_ms: 1100,
    body_damage_percent: 0,
    power_damage_percent: 0,
    blinks: true,
    payback: Payback {
        stagger_ms: 550,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static ICE_ARMOUR: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2200,
    payback: Payback {
        freeze_ms: 480,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static STONE_SKIN: ProtectionSpec = ProtectionSpec {
    body_damage_percent: 50,
    lasts_ms: 2300,
    keeps_footing: true,
    ..SHIELD
};
static WIND_WALL: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2700,
    body_damage_percent: 42,
    power_damage_percent: 45,
    reflects: true,
    payback: Payback {
        stagger_ms: 420,
        push_mm_per_s: 3800,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static SMOKE_BOMB: ProtectionSpec = ProtectionSpec {
    lasts_ms: 1000,
    body_damage_percent: 0,
    power_damage_percent: 0,
    hides: true,
    ..SHIELD
};
static VENOM_SKIN: ProtectionSpec = ProtectionSpec {
    payback: Payback {
        poison_ms: 1500,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static IRON_SKIN: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2200,
    body_damage_percent: 48,
    power_damage_percent: 35,
    keeps_footing: true,
    ..SHIELD
};
static SUN_MIRROR: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2100,
    body_damage_percent: 42,
    power_damage_percent: 25,
    reflects: true,
    payback: Payback {
        damage_percent: 45,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static LOTUS_BLESSING: ProtectionSpec = ProtectionSpec {
    body_damage_percent: 54,
    power_damage_percent: 45,
    covers_team: true,
    heal_percent: 9,
    ..SHIELD
};
static TIDE_BUBBLE: ProtectionSpec = ProtectionSpec {
    body_damage_percent: 55,
    cleanses: true,
    heal_percent: 6,
    ..SHIELD
};
static VOID_CLOAK: ProtectionSpec = ProtectionSpec {
    lasts_ms: 1800,
    body_damage_percent: 65,
    power_damage_percent: 0,
    energy_from_powers_percent: 150,
    ..SHIELD
};

static SAND_VEIL: ProtectionSpec = ProtectionSpec {
    lasts_ms: 3200,
    body_damage_percent: 42,
    power_damage_percent: 30,
    hastens: true,
    ..SHIELD
};
static TIGER_ROAR: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2200,
    body_damage_percent: 36,
    power_damage_percent: 35,
    roar_reach_mm: 2600,
    ..SHIELD
};
static BLOOD_PACT: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2400,
    body_damage_percent: 60,
    power_damage_percent: 50,
    heal_from_hits_percent: 45,
    ..SHIELD
};
static BLAST_VEST: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2300,
    body_damage_percent: 42,
    power_damage_percent: 30,
    payback: Payback {
        damage_percent: 50,
        burn_ms: 900,
        stagger_ms: 380,
        push_mm_per_s: 4600,
        ..NO_PAYBACK
    },
    ..SHIELD
};

static PETAL_VEIL: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2200,
    body_damage_percent: 60,
    power_damage_percent: 45,
    hastens: true,
    cleanses: true,
    heal_percent: 3,
    ..SHIELD
};
static WAR_CRY: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2200,
    body_damage_percent: 55,
    power_damage_percent: 45,
    keeps_footing: true,
    covers_team: true,
    ..SHIELD
};
static STAR_WARD: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2200,
    body_damage_percent: 50,
    power_damage_percent: 20,
    reflects: true,
    energy_from_powers_percent: 90,
    ..SHIELD
};
static IRON_CELL: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2100,
    body_damage_percent: 32,
    power_damage_percent: 40,
    payback: Payback {
        stagger_ms: 460,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static FEATHER_CLOAK: ProtectionSpec = ProtectionSpec {
    lasts_ms: 950,
    body_damage_percent: 0,
    power_damage_percent: 0,
    hides: true,
    hastens: true,
    ..SHIELD
};
static THICK_HIDE: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2900,
    body_damage_percent: 50,
    power_damage_percent: 42,
    keeps_footing: true,
    heal_percent: 3,
    ..SHIELD
};
static SMOKE_FORM: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2300,
    body_damage_percent: 46,
    power_damage_percent: 35,
    hastens: true,
    payback: Payback {
        burn_ms: 1100,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static SCALE_SKIN: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2500,
    body_damage_percent: 48,
    power_damage_percent: 35,
    cleanses: true,
    payback: Payback {
        poison_ms: 1300,
        ..NO_PAYBACK
    },
    ..SHIELD
};
static MOON_VEIL: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2100,
    body_damage_percent: 52,
    power_damage_percent: 20,
    heal_percent: 4,
    energy_from_powers_percent: 80,
    ..SHIELD
};
static INNER_PEACE: ProtectionSpec = ProtectionSpec {
    lasts_ms: 2300,
    body_damage_percent: 50,
    power_damage_percent: 40,
    heal_percent: 9,
    cleanses: true,
    ..SHIELD
};

impl ProtectionKind {
    pub fn spec(self) -> &'static ProtectionSpec {
        match self {
            Self::FlameShield => &FLAME_SHIELD,
            Self::StormBlink => &STORM_BLINK,
            Self::IceArmour => &ICE_ARMOUR,
            Self::StoneSkin => &STONE_SKIN,
            Self::WindWall => &WIND_WALL,
            Self::SmokeBomb => &SMOKE_BOMB,
            Self::VenomSkin => &VENOM_SKIN,
            Self::IronSkin => &IRON_SKIN,
            Self::SunMirror => &SUN_MIRROR,
            Self::LotusBlessing => &LOTUS_BLESSING,
            Self::TideBubble => &TIDE_BUBBLE,
            Self::VoidCloak => &VOID_CLOAK,
            Self::SandVeil => &SAND_VEIL,
            Self::TigerRoar => &TIGER_ROAR,
            Self::BloodPact => &BLOOD_PACT,
            Self::BlastVest => &BLAST_VEST,
            Self::PetalVeil => &PETAL_VEIL,
            Self::WarCry => &WAR_CRY,
            Self::StarWard => &STAR_WARD,
            Self::IronCell => &IRON_CELL,
            Self::FeatherCloak => &FEATHER_CLOAK,
            Self::ThickHide => &THICK_HIDE,
            Self::SmokeForm => &SMOKE_FORM,
            Self::ScaleSkin => &SCALE_SKIN,
            Self::MoonVeil => &MOON_VEIL,
            Self::InnerPeace => &INNER_PEACE,
        }
    }
}

impl FighterName {
    pub fn protection(self) -> ProtectionKind {
        match self {
            Self::Leo => ProtectionKind::FlameShield,
            Self::Kai => ProtectionKind::StormBlink,
            Self::Axel => ProtectionKind::IceArmour,
            Self::Jonah => ProtectionKind::StoneSkin,
            Self::Mira => ProtectionKind::WindWall,
            Self::Kenji => ProtectionKind::SmokeBomb,
            Self::Tara => ProtectionKind::VenomSkin,
            Self::Brutus => ProtectionKind::IronSkin,
            Self::Veer => ProtectionKind::SunMirror,
            Self::Ishani => ProtectionKind::LotusBlessing,
            Self::Morgan => ProtectionKind::TideBubble,
            Self::Kaal => ProtectionKind::VoidCloak,
            Self::Zara => ProtectionKind::SandVeil,
            Self::Bagha => ProtectionKind::TigerRoar,
            Self::Nyra => ProtectionKind::BloodPact,
            Self::Otto => ProtectionKind::BlastVest,
            Self::Hana => ProtectionKind::PetalVeil,
            Self::Vikram => ProtectionKind::WarCry,
            Self::Dhruv => ProtectionKind::StarWard,
            Self::Rook => ProtectionKind::IronCell,
            Self::Raven => ProtectionKind::FeatherCloak,
            Self::Tusk => ProtectionKind::ThickHide,
            Self::Djinn => ProtectionKind::SmokeForm,
            Self::Naga => ProtectionKind::ScaleSkin,
            Self::Luna => ProtectionKind::MoonVeil,
            Self::Tenzin => ProtectionKind::InnerPeace,
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Protection {
    pub kind: ProtectionKind,
    pub left_centiticks: i32,
}

impl Protection {
    pub(crate) fn begin(kind: ProtectionKind) -> Self {
        Self {
            kind,
            left_centiticks: centiticks_from_ms(kind.spec().lasts_ms),
        }
    }
}
