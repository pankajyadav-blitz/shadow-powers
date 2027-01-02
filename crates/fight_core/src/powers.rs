use crate::events::FightEvent;
use crate::fighter::{CHARGE_RUN_CENTITICKS, Fighter, FighterState, MINIMUM_GAP_UM, within_arena};
use crate::ground::{Ground, Heading};
use crate::hits::{Hit, HitSource, pair_of};
use crate::players::{PlayerSet, are_opponents};
use crate::random::SeededRandom;
use crate::units::{amount_over, centiticks_from_ms, um_from_mm};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum PowerKind {
    Fireball,
    FireBeam,
    LightningStrike,
    LightningStorm,
    IceTrail,
    IceEruption,
    Shockwave,
    FallingBoulders,
    WindBlade,
    Tornado,
    ShadowStep,
    ShadowClones,
    PoisonCloud,
    VenomRain,
    IronCharge,
    IronStorm,
    SunFlare,
    SolarRain,
    SpiritTrident,
    TridentRain,
    TideWave,
    Maelstrom,
    VoidPull,
    Eclipse,
    SandBlast,
    Sandstorm,
    TigerPounce,
    TigerHunt,
    BloodDrain,
    CrimsonBloom,
    TimeBomb,
    BombRain,
    BlossomRing,
    PetalStorm,
    WarDrum,
    ThunderDrums,
    FallingStar,
    MeteorShower,
    Shackle,
    IronCage,
    CrowFlock,
    CrowStorm,
    Stampede,
    Earthquake,
    FlameWave,
    WishingFire,
    VenomSpit,
    SnakePit,
    MoonArc,
    MoonFall,
    SpiritPalm,
    ThousandPalms,
}

impl PowerKind {
    /// How far away a power can still catch somebody who stands still.
    pub fn reach_um(self) -> i32 {
        match self {
            Self::SunFlare => um_from_mm(3300),
            Self::IronCharge => um_from_mm(4500),
            Self::VoidPull => um_from_mm(5500),
            Self::SandBlast => um_from_mm(3800),
            Self::TigerPounce => um_from_mm(5200),
            Self::BloodDrain => um_from_mm(BLOOD_DRAIN_REACH_MM),
            Self::BlossomRing => um_from_mm(2500),
            Self::WarDrum => um_from_mm(3000),
            Self::Stampede => um_from_mm(4300),
            Self::SpiritPalm => um_from_mm(5200),
            Self::FallingStar | Self::FlameWave | Self::Shackle => um_from_mm(7000),
            Self::MoonArc => um_from_mm(5400),
            _ => um_from_mm(8000),
        }
    }

    pub fn is_super(self) -> bool {
        use PowerKind::*;
        matches!(
            self,
            FireBeam
                | LightningStorm
                | IceEruption
                | FallingBoulders
                | Tornado
                | ShadowClones
                | VenomRain
                | IronStorm
                | SolarRain
                | TridentRain
                | Maelstrom
                | Eclipse
                | Sandstorm
                | TigerHunt
                | CrimsonBloom
                | BombRain
                | PetalStorm
                | ThunderDrums
                | MeteorShower
                | IronCage
                | CrowStorm
                | Earthquake
                | WishingFire
                | SnakePit
                | MoonFall
                | ThousandPalms
        )
    }
}

pub(crate) struct PowerRelease {
    pub caster: usize,
    pub power: PowerKind,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct ActivePower {
    pub kind: PowerKind,
    pub caster: usize,
    pub target: usize,
    pub heading: Heading,
    pub spot: Ground,
    pub height_um: i32,
    pub age_centiticks: i32,
    pub strikes_done: i32,
    pub has_hit: bool,
    pub fall_um_per_s: i32,
    pub is_last_boulder: bool,
    struck: PlayerSet,
}

pub const BEAM_LENGTH_UM: i32 = um_from_mm(12_000);
const SPLASH_MM: i32 = 1300;
const HAND_REACH_UM: i32 = um_from_mm(570);
const HAND_HEIGHT_UM: i32 = um_from_mm(1160);
const CHEST_HEIGHT_UM: i32 = um_from_mm(1150);

struct Barrage {
    strikes: i32,
    interval_ms: i32,
    damage_milli: i32,
    last_damage_milli: i32,
    push_mm_per_s: i32,
    last_push_mm_per_s: i32,
    stun_ms: i32,
    poison_ms: i32,
    spread_mm: i32,
    after_effect: AfterEffect,
}

#[derive(Clone, Copy)]
struct AfterEffect {
    burn_ms: i32,
    bleed_ms: i32,
    slow_ms: i32,
    heal_percent: i32,
}

const NO_AFTER_EFFECT: AfterEffect = AfterEffect {
    burn_ms: 0,
    bleed_ms: 0,
    slow_ms: 0,
    heal_percent: 0,
};

const LIGHTNING_STORM: Barrage = Barrage {
    strikes: 7,
    interval_ms: 200,
    damage_milli: 4200,
    last_damage_milli: 11_000,
    push_mm_per_s: 300,
    last_push_mm_per_s: 5000,
    stun_ms: 450,
    poison_ms: 0,
    spread_mm: 250,
    after_effect: NO_AFTER_EFFECT,
};
const ICE_ERUPTION: Barrage = Barrage {
    strikes: 5,
    interval_ms: 240,
    damage_milli: 5600,
    last_damage_milli: 12_000,
    push_mm_per_s: 0,
    last_push_mm_per_s: 5000,
    stun_ms: 500,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: NO_AFTER_EFFECT,
};
const SHADOW_CLONES: Barrage = Barrage {
    strikes: 6,
    interval_ms: 190,
    damage_milli: 4800,
    last_damage_milli: 12_000,
    push_mm_per_s: 200,
    last_push_mm_per_s: 5000,
    stun_ms: 450,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: NO_AFTER_EFFECT,
};
const VENOM_RAIN: Barrage = Barrage {
    strikes: 7,
    interval_ms: 200,
    damage_milli: 3600,
    last_damage_milli: 9000,
    push_mm_per_s: 200,
    last_push_mm_per_s: 4500,
    stun_ms: 450,
    poison_ms: 1500,
    spread_mm: 350,
    after_effect: NO_AFTER_EFFECT,
};
const IRON_STORM: Barrage = Barrage {
    strikes: 8,
    interval_ms: 160,
    damage_milli: 3400,
    last_damage_milli: 11_000,
    push_mm_per_s: 300,
    last_push_mm_per_s: 5500,
    stun_ms: 420,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: NO_AFTER_EFFECT,
};

const SOLAR_RAIN: Barrage = Barrage {
    strikes: 7,
    interval_ms: 190,
    damage_milli: 4200,
    last_damage_milli: 11000,
    push_mm_per_s: 200,
    last_push_mm_per_s: 5500,
    stun_ms: 450,
    poison_ms: 0,
    spread_mm: 350,
    after_effect: NO_AFTER_EFFECT,
};
const TRIDENT_RAIN: Barrage = Barrage {
    strikes: 6,
    interval_ms: 210,
    damage_milli: 4900,
    last_damage_milli: 12000,
    push_mm_per_s: 200,
    last_push_mm_per_s: 5000,
    stun_ms: 450,
    poison_ms: 0,
    spread_mm: 250,
    after_effect: NO_AFTER_EFFECT,
};
const MAELSTROM: Barrage = Barrage {
    strikes: 6,
    interval_ms: 220,
    damage_milli: 5000,
    last_damage_milli: 11000,
    push_mm_per_s: 0,
    last_push_mm_per_s: 5000,
    stun_ms: 480,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: NO_AFTER_EFFECT,
};
const ECLIPSE: Barrage = Barrage {
    strikes: 5,
    interval_ms: 260,
    damage_milli: 5600,
    last_damage_milli: 13000,
    push_mm_per_s: 0,
    last_push_mm_per_s: 5000,
    stun_ms: 520,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: NO_AFTER_EFFECT,
};

const SANDSTORM: Barrage = Barrage {
    strikes: 8,
    interval_ms: 170,
    damage_milli: 3700,
    last_damage_milli: 9500,
    push_mm_per_s: 100,
    last_push_mm_per_s: 5000,
    stun_ms: 430,
    poison_ms: 0,
    spread_mm: 300,
    after_effect: AfterEffect {
        slow_ms: 3000,
        ..NO_AFTER_EFFECT
    },
};
const TIGER_HUNT: Barrage = Barrage {
    strikes: 5,
    interval_ms: 250,
    damage_milli: 5500,
    last_damage_milli: 11000,
    push_mm_per_s: 500,
    last_push_mm_per_s: 5200,
    stun_ms: 480,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: AfterEffect {
        bleed_ms: 2200,
        ..NO_AFTER_EFFECT
    },
};
const CRIMSON_BLOOM: Barrage = Barrage {
    strikes: 6,
    interval_ms: 210,
    damage_milli: 4800,
    last_damage_milli: 11000,
    push_mm_per_s: 0,
    last_push_mm_per_s: 4600,
    stun_ms: 450,
    poison_ms: 0,
    spread_mm: 200,
    after_effect: AfterEffect {
        heal_percent: 20,
        ..NO_AFTER_EFFECT
    },
};
const BOMB_RAIN: Barrage = Barrage {
    strikes: 6,
    interval_ms: 220,
    damage_milli: 4700,
    last_damage_milli: 12000,
    push_mm_per_s: 300,
    last_push_mm_per_s: 5600,
    stun_ms: 460,
    poison_ms: 0,
    spread_mm: 450,
    after_effect: AfterEffect {
        burn_ms: 1200,
        ..NO_AFTER_EFFECT
    },
};
const PETAL_STORM: Barrage = Barrage {
    strikes: 8,
    interval_ms: 160,
    damage_milli: 3600,
    last_damage_milli: 10000,
    push_mm_per_s: 100,
    last_push_mm_per_s: 4800,
    stun_ms: 430,
    poison_ms: 0,
    spread_mm: 250,
    after_effect: AfterEffect {
        bleed_ms: 1200,
        ..NO_AFTER_EFFECT
    },
};
const THUNDER_DRUMS: Barrage = Barrage {
    strikes: 5,
    interval_ms: 260,
    damage_milli: 5600,
    last_damage_milli: 13000,
    push_mm_per_s: 900,
    last_push_mm_per_s: 6000,
    stun_ms: 520,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: NO_AFTER_EFFECT,
};
const METEOR_SHOWER: Barrage = Barrage {
    strikes: 6,
    interval_ms: 230,
    damage_milli: 4800,
    last_damage_milli: 12500,
    push_mm_per_s: 200,
    last_push_mm_per_s: 5200,
    stun_ms: 460,
    poison_ms: 0,
    spread_mm: 450,
    after_effect: AfterEffect {
        burn_ms: 1000,
        ..NO_AFTER_EFFECT
    },
};
const IRON_CAGE: Barrage = Barrage {
    strikes: 6,
    interval_ms: 220,
    damage_milli: 5400,
    last_damage_milli: 13000,
    push_mm_per_s: 0,
    last_push_mm_per_s: 4200,
    stun_ms: 520,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: AfterEffect {
        slow_ms: 2600,
        ..NO_AFTER_EFFECT
    },
};
const CROW_STORM: Barrage = Barrage {
    strikes: 9,
    interval_ms: 140,
    damage_milli: 3300,
    last_damage_milli: 9500,
    push_mm_per_s: 200,
    last_push_mm_per_s: 4600,
    stun_ms: 420,
    poison_ms: 0,
    spread_mm: 300,
    after_effect: AfterEffect {
        bleed_ms: 1000,
        ..NO_AFTER_EFFECT
    },
};
const EARTHQUAKE: Barrage = Barrage {
    strikes: 5,
    interval_ms: 270,
    damage_milli: 5800,
    last_damage_milli: 13500,
    push_mm_per_s: 300,
    last_push_mm_per_s: 5600,
    stun_ms: 540,
    poison_ms: 0,
    spread_mm: 200,
    after_effect: NO_AFTER_EFFECT,
};
const WISHING_FIRE: Barrage = Barrage {
    strikes: 6,
    interval_ms: 210,
    damage_milli: 4700,
    last_damage_milli: 11500,
    push_mm_per_s: 200,
    last_push_mm_per_s: 5200,
    stun_ms: 450,
    poison_ms: 0,
    spread_mm: 200,
    after_effect: AfterEffect {
        burn_ms: 1400,
        ..NO_AFTER_EFFECT
    },
};
const SNAKE_PIT: Barrage = Barrage {
    strikes: 7,
    interval_ms: 190,
    damage_milli: 3900,
    last_damage_milli: 9800,
    push_mm_per_s: 0,
    last_push_mm_per_s: 4400,
    stun_ms: 450,
    poison_ms: 1300,
    spread_mm: 250,
    after_effect: NO_AFTER_EFFECT,
};
const MOON_FALL: Barrage = Barrage {
    strikes: 6,
    interval_ms: 220,
    damage_milli: 4700,
    last_damage_milli: 11500,
    push_mm_per_s: 0,
    last_push_mm_per_s: 4800,
    stun_ms: 460,
    poison_ms: 0,
    spread_mm: 150,
    after_effect: AfterEffect {
        heal_percent: 14,
        ..NO_AFTER_EFFECT
    },
};
const THOUSAND_PALMS: Barrage = Barrage {
    strikes: 10,
    interval_ms: 120,
    damage_milli: 2900,
    last_damage_milli: 12000,
    push_mm_per_s: 100,
    last_push_mm_per_s: 6200,
    stun_ms: 420,
    poison_ms: 0,
    spread_mm: 0,
    after_effect: NO_AFTER_EFFECT,
};
const STAMPEDE_RUSH: Rush = Rush {
    mm_per_s: 7800,
    damage_milli: 17_500,
    bleed_ms: 0,
};

/// Flies ahead, leans toward its target and hurts the first opponent it meets.
struct Bolt {
    mm_per_s: i32,
    follow_percent: i32,
    lasts_ms: i32,
    damage_milli: i32,
    push_mm_per_s: i32,
    stun_ms: i32,
    poison_ms: i32,
    after_effect: AfterEffect,
}

const SHACKLE: Bolt = Bolt {
    mm_per_s: 11_000,
    follow_percent: 3,
    lasts_ms: 800,
    damage_milli: 15_500,
    push_mm_per_s: 0,
    stun_ms: 900,
    poison_ms: 0,
    after_effect: AfterEffect {
        slow_ms: 4000,
        ..NO_AFTER_EFFECT
    },
};
const CROW_FLOCK: Bolt = Bolt {
    mm_per_s: 6600,
    follow_percent: 9,
    lasts_ms: 2100,
    damage_milli: 12_000,
    push_mm_per_s: 1600,
    stun_ms: 550,
    poison_ms: 0,
    after_effect: AfterEffect {
        bleed_ms: 2200,
        ..NO_AFTER_EFFECT
    },
};
const VENOM_SPIT: Bolt = Bolt {
    mm_per_s: 9600,
    follow_percent: 2,
    lasts_ms: 1000,
    damage_milli: 8500,
    push_mm_per_s: 1200,
    stun_ms: 480,
    poison_ms: 3200,
    after_effect: NO_AFTER_EFFECT,
};

/// Spreads from the caster to every side, once or several times.
struct Pulse {
    beats: i32,
    interval_ms: i32,
    reach_mm: i32,
    damage_milli: i32,
    push_mm_per_s: i32,
    stun_ms: i32,
    bleed_ms: i32,
}

const BLOSSOM_RING: Pulse = Pulse {
    beats: 1,
    interval_ms: 120,
    reach_mm: 2500,
    damage_milli: 11_000,
    push_mm_per_s: 3800,
    stun_ms: 520,
    bleed_ms: 1400,
};
const WAR_DRUM: Pulse = Pulse {
    beats: 3,
    interval_ms: 170,
    reach_mm: 3300,
    damage_milli: 5400,
    push_mm_per_s: 1400,
    stun_ms: 460,
    bleed_ms: 0,
};

struct Rush {
    mm_per_s: i32,
    damage_milli: i32,
    bleed_ms: i32,
}

const IRON_RUSH: Rush = Rush {
    mm_per_s: 8500,
    damage_milli: 14_200,
    bleed_ms: 0,
};
const TIGER_RUSH: Rush = Rush {
    mm_per_s: 9_400,
    damage_milli: 14_000,
    bleed_ms: 2600,
};
const BLOOD_DRAIN_REACH_MM: i32 = 4800;
pub const STAR_FALLS_MS: i32 = 620;

pub(crate) struct PowerScene<'a> {
    pub fighters: &'a mut [Fighter],
    pub random: &'a mut SeededRandom,
    pub hits: &'a mut Vec<Hit>,
    pub dropped_boulders: &'a mut Vec<ActivePower>,
    pub events: &'a mut Vec<FightEvent>,
}

impl ActivePower {
    pub(crate) fn release(release: &PowerRelease, fighters: &mut [Fighter]) -> Self {
        let target = fighters[release.caster].target;
        let target_spot = fighters[target].spot;
        let is_target_hidden = fighters[target].is_hidden();
        let caster = &mut fighters[release.caster];
        if let Some(way) = caster.spot.heading_to(target_spot)
            && !is_target_hidden
        {
            caster.facing = way;
        }
        let ahead = |distance_um: i32| caster.spot + caster.facing.times(distance_um);
        let (spot, height_um) = match release.power {
            PowerKind::LightningStrike
            | PowerKind::PoisonCloud
            | PowerKind::TimeBomb
            | PowerKind::FallingStar => (target_spot, 0),
            PowerKind::IceTrail => (ahead(um_from_mm(600)), 0),
            PowerKind::Shockwave | PowerKind::TideWave | PowerKind::FlameWave => {
                (ahead(um_from_mm(500)), 0)
            }
            PowerKind::Fireball
            | PowerKind::FireBeam
            | PowerKind::WindBlade
            | PowerKind::SpiritTrident
            | PowerKind::SandBlast
            | PowerKind::Shackle
            | PowerKind::CrowFlock
            | PowerKind::VenomSpit
            | PowerKind::MoonArc
            | PowerKind::SpiritPalm
            | PowerKind::SunFlare => (ahead(HAND_REACH_UM), HAND_HEIGHT_UM),
            _ => (caster.spot, 0),
        };
        if matches!(
            release.power,
            PowerKind::IronCharge | PowerKind::TigerPounce | PowerKind::Stampede
        ) {
            caster.enter(FighterState::Charging);
        }
        Self {
            kind: release.power,
            caster: release.caster,
            target,
            heading: caster.facing,
            spot,
            height_um,
            age_centiticks: 0,
            strikes_done: 0,
            has_hit: false,
            fall_um_per_s: 0,
            is_last_boulder: false,
            struck: PlayerSet::NOBODY,
        }
    }

    /// A shield that throws powers back sends this one to its caster.
    pub(crate) fn reflected(hit: &Hit, kind: PowerKind, fighters: &[Fighter]) -> Self {
        let spot = fighters[hit.victim].spot;
        Self {
            kind,
            caster: hit.victim,
            target: hit.attacker,
            heading: spot
                .heading_to(fighters[hit.attacker].spot)
                .unwrap_or(-hit.heading),
            spot,
            height_um: hit.height_um,
            age_centiticks: 0,
            strikes_done: 0,
            has_hit: false,
            fall_um_per_s: 0,
            is_last_boulder: false,
            struck: PlayerSet::NOBODY,
        }
    }

    pub(crate) fn advance(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.age_centiticks += centiticks;
        match self.kind {
            PowerKind::Fireball => self.fly_fireball(centiticks, scene),
            PowerKind::FireBeam => self.burn_with_beam(centiticks, scene),
            PowerKind::LightningStrike => self.strike_with_lightning(scene),
            PowerKind::LightningStorm => self.continue_barrage(&LIGHTNING_STORM, scene),
            PowerKind::IceTrail => self.grow_ice_trail(scene),
            PowerKind::IceEruption => self.continue_barrage(&ICE_ERUPTION, scene),
            PowerKind::Shockwave => self.roll_shockwave(centiticks, scene),
            PowerKind::FallingBoulders if self.fall_um_per_s > 0 => {
                self.fall_as_boulder(centiticks, scene)
            }
            PowerKind::FallingBoulders => self.drop_boulders(scene),
            PowerKind::WindBlade => self.fly_wind_blade(centiticks, scene),
            PowerKind::Tornado => self.spin_tornado(centiticks, scene),
            PowerKind::ShadowStep => self.step_through_shadow(scene),
            PowerKind::ShadowClones => self.continue_barrage(&SHADOW_CLONES, scene),
            PowerKind::PoisonCloud => self.spread_poison(scene),
            PowerKind::VenomRain => self.continue_barrage(&VENOM_RAIN, scene),
            PowerKind::IronCharge => self.rush_ahead(&IRON_RUSH, scene),
            PowerKind::IronStorm => self.continue_barrage(&IRON_STORM, scene),
            PowerKind::SunFlare => self.burst_with_light(scene),
            PowerKind::SolarRain => self.continue_barrage(&SOLAR_RAIN, scene),
            PowerKind::SpiritTrident => self.fly_spirit_trident(centiticks, scene),
            PowerKind::TridentRain => self.continue_barrage(&TRIDENT_RAIN, scene),
            PowerKind::TideWave => self.roll_tide_wave(centiticks, scene),
            PowerKind::Maelstrom => self.continue_barrage(&MAELSTROM, scene),
            PowerKind::VoidPull => self.pull_through_the_void(scene),
            PowerKind::Eclipse => self.continue_barrage(&ECLIPSE, scene),
            PowerKind::SandBlast => self.blow_sand(scene),
            PowerKind::Sandstorm => self.continue_barrage(&SANDSTORM, scene),
            PowerKind::TigerPounce => self.rush_ahead(&TIGER_RUSH, scene),
            PowerKind::TigerHunt => self.continue_barrage(&TIGER_HUNT, scene),
            PowerKind::BloodDrain => self.drain_blood(scene),
            PowerKind::CrimsonBloom => self.continue_barrage(&CRIMSON_BLOOM, scene),
            PowerKind::TimeBomb => self.tick_down(scene),
            PowerKind::BombRain => self.continue_barrage(&BOMB_RAIN, scene),
            PowerKind::BlossomRing => self.spread_pulse(&BLOSSOM_RING, scene),
            PowerKind::PetalStorm => self.continue_barrage(&PETAL_STORM, scene),
            PowerKind::WarDrum => self.spread_pulse(&WAR_DRUM, scene),
            PowerKind::ThunderDrums => self.continue_barrage(&THUNDER_DRUMS, scene),
            PowerKind::FallingStar => self.fall_as_star(scene),
            PowerKind::MeteorShower => self.continue_barrage(&METEOR_SHOWER, scene),
            PowerKind::Shackle => self.fly_as_bolt(&SHACKLE, centiticks, scene),
            PowerKind::IronCage => self.continue_barrage(&IRON_CAGE, scene),
            PowerKind::CrowFlock => self.fly_as_bolt(&CROW_FLOCK, centiticks, scene),
            PowerKind::CrowStorm => self.continue_barrage(&CROW_STORM, scene),
            PowerKind::Stampede => self.rush_ahead(&STAMPEDE_RUSH, scene),
            PowerKind::Earthquake => self.continue_barrage(&EARTHQUAKE, scene),
            PowerKind::FlameWave => self.roll_flame_wave(centiticks, scene),
            PowerKind::WishingFire => self.continue_barrage(&WISHING_FIRE, scene),
            PowerKind::VenomSpit => self.fly_as_bolt(&VENOM_SPIT, centiticks, scene),
            PowerKind::SnakePit => self.continue_barrage(&SNAKE_PIT, scene),
            PowerKind::MoonArc => self.fly_moon_arc(centiticks, scene),
            PowerKind::MoonFall => self.continue_barrage(&MOON_FALL, scene),
            PowerKind::SpiritPalm => self.push_with_palm(centiticks, scene),
            PowerKind::ThousandPalms => self.continue_barrage(&THOUSAND_PALMS, scene),
        }
    }

    fn hit(&self, victim: &Fighter, damage_milli: i32, push_mm_per_s: i32, stun_ms: i32) -> Hit {
        Hit {
            source: HitSource::Power(self.kind),
            stun_centiticks: centiticks_from_ms(stun_ms),
            ..Hit::new(
                self.caster,
                victim.player,
                damage_milli,
                um_from_mm(push_mm_per_s),
                self.heading,
                self.spot,
                self.height_um,
            )
        }
    }

    fn hit_chest(
        &self,
        victim: &Fighter,
        damage_milli: i32,
        push_mm_per_s: i32,
        stun_ms: i32,
        caster_spot: Ground,
    ) -> Hit {
        Hit {
            heading: caster_spot.heading_to(victim.spot).unwrap_or(self.heading),
            spot: victim.spot,
            height_um: victim.height_um + CHEST_HEIGHT_UM,
            ..self.hit(victim, damage_milli, push_mm_per_s, stun_ms)
        }
    }

    fn is_opponent(&self, fighter: &Fighter) -> bool {
        are_opponents(fighter.player, self.caster)
            && !self.struck.contains(fighter.player)
            && (fighter.can_be_hit_by_powers() || fighter.is_dodging())
    }

    fn is_touching(&self, victim: &Fighter, distance_mm: i32, height_limit_mm: i32) -> bool {
        victim.spot.distance_um(self.spot) < um_from_mm(distance_mm)
            && victim.height_um < um_from_mm(height_limit_mm)
    }

    /// Lies in a strip ahead of the power: this far along its way and this far to each side.
    fn is_in_strip(
        &self,
        victim: &Fighter,
        along_mm: std::ops::Range<i32>,
        aside_mm: i32,
        height_limit_mm: i32,
    ) -> bool {
        let way = victim.spot - self.spot;
        (um_from_mm(along_mm.start)..um_from_mm(along_mm.end)).contains(&self.heading.along(way))
            && self.heading.left().along(way).abs() < um_from_mm(aside_mm)
            && victim.height_um < um_from_mm(height_limit_mm)
    }

    /// Another opponent in the way of a power that was meant for the target is hurt once.
    fn hurt_others_in_the_way(
        &mut self,
        scene: &mut PowerScene,
        damage_milli: i32,
        push_mm_per_s: i32,
        is_in_the_way: impl Fn(&Self, &Fighter) -> bool,
    ) {
        let caster_spot = scene.fighters[self.caster].spot;
        for victim in scene.fighters.iter() {
            if victim.player != self.target
                && self.is_opponent(victim)
                && is_in_the_way(self, victim)
            {
                self.struck.add(victim.player);
                scene.hits.push(self.hit_chest(
                    victim,
                    damage_milli,
                    push_mm_per_s,
                    400,
                    caster_spot,
                ));
            }
        }
    }

    fn report_impact(&self, scene: &mut PowerScene) {
        scene.events.push(FightEvent::PowerImpact {
            player: self.caster,
            power: self.kind,
            spot: self.spot,
            height_um: self.height_um,
        });
    }

    fn move_ahead(&mut self, mm_per_s: i32, centiticks: i32) {
        self.spot += self
            .heading
            .times(amount_over(um_from_mm(mm_per_s), centiticks));
    }

    fn follow_target(&mut self, percent_per_tick: i32, centiticks: i32, scene: &PowerScene) {
        let target = &scene.fighters[self.target];
        if target.is_hidden() {
            return;
        }
        if let Some(way) = self.spot.heading_to(target.spot)
            && self.heading.agreement_percent(way) > 0
        {
            let percent = (percent_per_tick * centiticks / 100).max(1);
            self.heading = self.heading.turned_toward(way, percent);
        }
    }

    /// Flies until it meets somebody. A dodging fighter lets it pass.
    fn strike_first_met(
        &mut self,
        scene: &mut PowerScene,
        hit: impl Fn(&Self, &Fighter) -> Hit,
    ) -> bool {
        let met = scene
            .fighters
            .iter()
            .find(|fighter| self.is_opponent(fighter) && self.is_touching(fighter, 520, 750));
        let Some(victim) = met else { return false };
        scene.hits.push(Hit {
            can_be_reflected: true,
            ..hit(self, victim)
        });
        self.struck.add(victim.player);
        !victim.is_dodging()
    }

    fn fly_fireball(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.follow_target(3, centiticks, scene);
        self.move_ahead(8200, centiticks);
        let has_hit = self.strike_first_met(scene, |fireball, victim| Hit {
            burn_centiticks: centiticks_from_ms(2600),
            ..fireball.hit(victim, 11_000, 3200, 450)
        });
        !has_hit && self.age_centiticks < centiticks_from_ms(1900)
    }

    fn burn_with_beam(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.follow_target(4, centiticks, scene);
        let caster = &mut scene.fighters[self.caster];
        if caster.state == FighterState::Super {
            caster.facing = self.heading;
        }
        self.spot = caster.spot + self.heading.times(HAND_REACH_UM);
        let next_hit_at = centiticks_from_ms(80 + 160 * self.strikes_done);
        if self.age_centiticks > next_hit_at && self.strikes_done < 7 {
            self.strikes_done += 1;
            let is_last = self.strikes_done == 7;
            let (damage_milli, push_mm_per_s, burn_ms) = if is_last {
                (10_000, 6000, 2000)
            } else {
                (4200, 500, 0)
            };
            for victim in scene.fighters.iter() {
                if self.is_opponent(victim)
                    && self.is_in_strip(victim, -500..BEAM_LENGTH_UM / 1000, 650, 1000)
                {
                    scene.hits.push(Hit {
                        spot: victim.spot,
                        knocks_down: is_last,
                        burn_centiticks: centiticks_from_ms(burn_ms),
                        ..self.hit(victim, damage_milli, push_mm_per_s, 400)
                    });
                }
            }
        }
        self.age_centiticks < centiticks_from_ms(1350)
    }

    fn strike_with_lightning(&mut self, scene: &mut PowerScene) -> bool {
        if self.age_centiticks < centiticks_from_ms(320) {
            return true;
        }
        self.report_impact(scene);
        let caster_spot = scene.fighters[self.caster].spot;
        for victim in scene.fighters.iter() {
            if self.is_opponent(victim) && self.is_touching(victim, 800, i32::MAX / 1000) {
                scene
                    .hits
                    .push(self.hit_chest(victim, 15_000, 600, 1000, caster_spot));
            }
        }
        false
    }

    fn continue_barrage(&mut self, barrage: &Barrage, scene: &mut PowerScene) -> bool {
        if self.age_centiticks < centiticks_from_ms(barrage.interval_ms * self.strikes_done) {
            return true;
        }
        self.strikes_done += 1;
        let after_effect = barrage.after_effect;
        let is_last = self.strikes_done == barrage.strikes;
        self.aim_at_somebody_standing(scene);
        let target_spot = scene.fighters[self.target].spot;
        self.spot = target_spot
            + if is_last {
                Ground::CENTRE
            } else {
                random_step(scene.random, um_from_mm(barrage.spread_mm))
            };
        self.report_impact(scene);
        let caster_spot = scene.fighters[self.caster].spot;
        let (damage_milli, push_mm_per_s) = if is_last {
            (barrage.last_damage_milli, barrage.last_push_mm_per_s)
        } else {
            (barrage.damage_milli, barrage.push_mm_per_s)
        };
        for victim in scene.fighters.iter() {
            let is_near = victim.player == self.target || self.is_touching(victim, SPLASH_MM, 2500);
            if self.is_opponent(victim) && is_near {
                scene.hits.push(Hit {
                    knocks_down: is_last,
                    poison_centiticks: centiticks_from_ms(barrage.poison_ms),
                    burn_centiticks: centiticks_from_ms(after_effect.burn_ms),
                    bleed_centiticks: centiticks_from_ms(after_effect.bleed_ms),
                    slow_centiticks: centiticks_from_ms(after_effect.slow_ms),
                    heal_percent: after_effect.heal_percent,
                    ..self.hit_chest(
                        victim,
                        damage_milli,
                        push_mm_per_s,
                        barrage.stun_ms,
                        caster_spot,
                    )
                });
            }
        }
        !is_last
    }

    fn aim_at_somebody_standing(&mut self, scene: &PowerScene) {
        if scene.fighters[self.target].is_defeated() {
            self.target = scene.fighters[self.caster].target;
        }
    }

    fn grow_ice_trail(&mut self, scene: &mut PowerScene) -> bool {
        const LENGTH_IN_SPIKES: i32 = 24;
        while centiticks_from_ms(32 * self.strikes_done) < self.age_centiticks
            && self.strikes_done < LENGTH_IN_SPIKES
        {
            self.report_impact(scene);
            for victim in scene.fighters.iter() {
                if self.is_opponent(victim) && self.is_touching(victim, 520, 450) {
                    self.struck.add(victim.player);
                    scene.hits.push(Hit {
                        height_um: um_from_mm(600),
                        freeze_centiticks: centiticks_from_ms(1350),
                        ..self.hit(victim, 9600, 200, 300)
                    });
                }
            }
            self.strikes_done += 1;
            self.spot += self.heading.times(um_from_mm(320));
        }
        self.strikes_done < LENGTH_IN_SPIKES
    }

    fn sweep_wave(
        &mut self,
        scene: &mut PowerScene,
        half_width_mm: i32,
        wave_hit: impl Fn(&Self, &Fighter) -> Hit,
    ) {
        for victim in scene.fighters.iter() {
            if self.is_opponent(victim) && self.is_in_strip(victim, -350..350, half_width_mm, 400) {
                self.struck.add(victim.player);
                scene.hits.push(wave_hit(self, victim));
            }
        }
    }

    fn roll_shockwave(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.move_ahead(7800, centiticks);
        self.sweep_wave(scene, 750, |wave, victim| Hit {
            height_um: um_from_mm(300),
            lift_um_per_s: um_from_mm(3400),
            knocks_down: true,
            ..wave.hit(victim, 16_500, 2600, 500)
        });
        self.age_centiticks < centiticks_from_ms(950)
    }

    fn drop_boulders(&mut self, scene: &mut PowerScene) -> bool {
        if self.age_centiticks < centiticks_from_ms(200 * self.strikes_done) {
            return true;
        }
        self.strikes_done += 1;
        self.aim_at_somebody_standing(scene);
        let is_last_boulder = self.strikes_done == 6;
        let aside = if is_last_boulder {
            Ground::CENTRE
        } else {
            random_step(scene.random, um_from_mm(300))
        };
        scene.dropped_boulders.push(Self {
            spot: scene.fighters[self.target].spot + aside,
            height_um: um_from_mm(6000),
            age_centiticks: 0,
            fall_um_per_s: um_from_mm(5000),
            is_last_boulder,
            ..*self
        });
        !is_last_boulder
    }

    fn fall_as_boulder(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.fall_um_per_s += amount_over(um_from_mm(26_000), centiticks);
        self.height_um -= amount_over(self.fall_um_per_s, centiticks);
        if self.height_um > um_from_mm(1050) {
            return true;
        }
        let (damage_milli, push_mm_per_s) = if self.is_last_boulder {
            (13_000, 4500)
        } else {
            (5000, 400)
        };
        for victim in scene.fighters.iter() {
            if self.is_opponent(victim) && self.is_touching(victim, 850, i32::MAX / 1000) {
                scene.hits.push(Hit {
                    knocks_down: self.is_last_boulder,
                    ..self.hit(victim, damage_milli, push_mm_per_s, 450)
                });
            }
        }
        self.report_impact(scene);
        false
    }

    fn fly_wind_blade(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.move_ahead(10_500, centiticks);
        let has_hit =
            self.strike_first_met(scene, |blade, victim| blade.hit(victim, 16_000, 6000, 700));
        !has_hit && self.age_centiticks < centiticks_from_ms(1300)
    }

    fn spin_tornado(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        const FIRST_HIT_MS: i32 = 150;
        const HIT_INTERVAL_MS: i32 = 180;
        const HITS_BEFORE_THROW: i32 = 6;
        self.hurt_others_in_the_way(scene, 7000, 3600, |tornado, victim| {
            tornado.is_touching(victim, 800, 2500)
        });
        let caster_spot = scene.fighters[self.caster].spot;
        let target = &scene.fighters[self.target];
        let can_be_hit = target.can_be_hit_by_powers();
        if !self.has_hit {
            let step =
                (target.spot - self.spot).no_longer_than(amount_over(um_from_mm(9000), centiticks));
            self.spot += step;
            if can_be_hit && self.is_touching(target, 450, i32::MAX / 1000) {
                self.has_hit = true;
                self.age_centiticks = 0;
                scene.hits.push(Hit {
                    lifts: true,
                    ..self.hit_chest(target, 4000, 0, 450, caster_spot)
                });
                return true;
            }
            return self.age_centiticks < centiticks_from_ms(2300);
        }
        self.spot = target.spot;
        if self.age_centiticks
            < centiticks_from_ms(FIRST_HIT_MS + HIT_INTERVAL_MS * self.strikes_done)
        {
            return true;
        }
        self.strikes_done += 1;
        let is_throw = self.strikes_done == HITS_BEFORE_THROW;
        let throw = if is_throw {
            Hit {
                knocks_down: true,
                lift_um_per_s: um_from_mm(1500),
                ..self.hit_chest(target, 12_000, 6000, 450, caster_spot)
            }
        } else {
            Hit {
                lifts: true,
                ..self.hit_chest(target, 4200, 0, 450, caster_spot)
            }
        };
        scene.hits.push(throw);
        !is_throw
    }

    fn step_through_shadow(&mut self, scene: &mut PowerScene) -> bool {
        const DISTANCE_BEHIND_UM: i32 = um_from_mm(900);
        let (caster, target) = pair_of(scene.fighters, self.caster, self.target);
        if caster.state != FighterState::Cast {
            return false;
        }
        if self.strikes_done == 0 {
            self.strikes_done = 1;
            let from = caster.spot;
            let behind = within_arena(target.spot - target.facing.times(DISTANCE_BEHIND_UM));
            caster.spot = if behind.distance_um(target.spot) >= MINIMUM_GAP_UM {
                behind
            } else {
                within_arena(target.spot + target.facing.times(DISTANCE_BEHIND_UM))
            };
            caster.facing = caster.spot.heading_to(target.spot).unwrap_or(target.facing);
            self.heading = caster.facing;
            self.spot = caster.spot;
            scene.events.push(FightEvent::ShadowStepped {
                player: self.caster,
                from,
                to: caster.spot,
            });
            return true;
        }
        if self.age_centiticks < centiticks_from_ms(150) {
            return true;
        }
        let caster_spot = caster.spot;
        self.hurt_others_in_the_way(scene, 9000, 3400, |step, victim| {
            step.is_in_strip(victim, -200..1500, 700, 850)
        });
        let target = &scene.fighters[self.target];
        if self.is_opponent(target) && self.is_touching(target, 1500, 850) {
            scene
                .hits
                .push(self.hit_chest(target, 15_000, 3400, 600, caster_spot));
        }
        false
    }

    fn spread_poison(&mut self, scene: &mut PowerScene) -> bool {
        const CLOUD_MM: i32 = 1200;
        if self.age_centiticks < centiticks_from_ms(250) {
            return true;
        }
        let is_bursting = self.strikes_done == 0;
        if is_bursting {
            self.strikes_done = 1;
            self.report_impact(scene);
        }
        let caster_spot = scene.fighters[self.caster].spot;
        for victim in scene.fighters.iter_mut() {
            if !self.is_opponent(victim) || !self.is_touching(victim, CLOUD_MM, 1200) {
                continue;
            }
            if is_bursting {
                scene
                    .hits
                    .push(self.hit_chest(victim, 7000, 400, 450, caster_spot));
            }
            if victim.can_be_hit_by_powers() && victim.protection.is_none() {
                victim.poisoned_centiticks =
                    victim.poisoned_centiticks.max(centiticks_from_ms(600));
            }
        }
        self.age_centiticks < centiticks_from_ms(3250)
    }

    fn rush_ahead(&mut self, rush: &Rush, scene: &mut PowerScene) -> bool {
        const CONTACT_MM: i32 = 950;
        self.spot = scene.fighters[self.caster].spot;
        self.follow_target(5, 100, scene);
        let caster = &scene.fighters[self.caster];
        if caster.state != FighterState::Charging
            || caster.state_centiticks >= CHARGE_RUN_CENTITICKS
        {
            return false;
        }
        let caster_spot = caster.spot;
        let met = scene.fighters.iter().find(|fighter| {
            are_opponents(fighter.player, self.caster)
                && !fighter.can_be_passed()
                && self.is_touching(fighter, CONTACT_MM, 700)
                && self.heading.along(fighter.spot - self.spot) >= 0
        });
        let has_met = met.is_some();
        if let Some(victim) = met.filter(|victim| self.is_opponent(victim)) {
            scene.hits.push(Hit {
                knocks_down: true,
                bleed_centiticks: centiticks_from_ms(rush.bleed_ms),
                ..self.hit_chest(victim, rush.damage_milli, 3600, 500, caster_spot)
            });
        }
        let caster = &mut scene.fighters[self.caster];
        caster.facing = self.heading;
        if has_met {
            caster.velocity = Ground::CENTRE;
            caster.state_centiticks = CHARGE_RUN_CENTITICKS;
            return false;
        }
        caster.velocity = self.heading.times(um_from_mm(rush.mm_per_s));
        true
    }

    fn burst_with_light(&mut self, scene: &mut PowerScene) -> bool {
        const REACH_AHEAD_OF_HANDS_MM: i32 = 2800;
        let caster_spot = scene.fighters[self.caster].spot;
        if self.age_centiticks <= centiticks_from_ms(120) {
            for victim in scene.fighters.iter() {
                if self.is_opponent(victim)
                    && self.is_in_strip(victim, -600..REACH_AHEAD_OF_HANDS_MM, 1600, 1800)
                {
                    self.struck.add(victim.player);
                    scene
                        .hits
                        .push(self.hit_chest(victim, 14_000, 6000, 700, caster_spot));
                }
            }
        }
        self.age_centiticks < centiticks_from_ms(300)
    }

    fn blow_sand(&mut self, scene: &mut PowerScene) -> bool {
        const REACH_AHEAD_OF_HANDS_MM: i32 = 3300;
        let caster_spot = scene.fighters[self.caster].spot;
        if self.age_centiticks <= centiticks_from_ms(200) {
            for victim in scene.fighters.iter() {
                if self.is_opponent(victim)
                    && self.is_in_strip(victim, -600..REACH_AHEAD_OF_HANDS_MM, 1200, 1200)
                {
                    self.struck.add(victim.player);
                    scene.hits.push(Hit {
                        slow_centiticks: centiticks_from_ms(3500),
                        ..self.hit_chest(victim, 14_500, 2600, 700, caster_spot)
                    });
                }
            }
        }
        self.age_centiticks < centiticks_from_ms(450)
    }

    /// A thread of blood runs from the target to the caster; walking out of reach tears it.
    fn drain_blood(&mut self, scene: &mut PowerScene) -> bool {
        const SIPS: i32 = 3;
        const SIP_INTERVAL_MS: i32 = 150;
        let caster = &scene.fighters[self.caster];
        if caster.state != FighterState::Cast {
            return false;
        }
        let caster_spot = caster.spot;
        let target_spot = scene.fighters[self.target].spot;
        if target_spot.distance_um(caster_spot) < um_from_mm(BLOOD_DRAIN_REACH_MM) {
            self.hurt_others_in_the_way(scene, 5000, 1200, |_, victim| {
                is_between(victim, caster_spot, target_spot)
            });
        }
        let target = &scene.fighters[self.target];
        self.spot = target.spot;
        self.height_um = target.height_um + CHEST_HEIGHT_UM;
        if self.age_centiticks < centiticks_from_ms(60 + SIP_INTERVAL_MS * self.strikes_done) {
            return true;
        }
        let is_in_reach = target.spot.distance_um(caster_spot) < um_from_mm(BLOOD_DRAIN_REACH_MM);
        if !is_in_reach || !self.is_opponent(target) {
            return false;
        }
        self.strikes_done += 1;
        scene.hits.push(Hit {
            heal_percent: 35,
            ..self.hit_chest(target, 3300, 0, 420, caster_spot)
        });
        self.strikes_done < SIPS
    }

    /// The bomb clings to its target, so its friends should keep away from it.
    fn tick_down(&mut self, scene: &mut PowerScene) -> bool {
        const FUSE_MS: i32 = 1150;
        const BLAST_MM: i32 = 1700;
        let target = &scene.fighters[self.target];
        if !self.has_hit {
            if target.is_dodging() || target.is_hidden() {
                self.has_hit = true;
            } else {
                self.spot = target.spot;
                self.height_um = target.height_um + CHEST_HEIGHT_UM;
            }
        }
        if self.age_centiticks < centiticks_from_ms(FUSE_MS) {
            return true;
        }
        self.report_impact(scene);
        for victim in scene.fighters.iter() {
            if self.is_opponent(victim) && self.is_touching(victim, BLAST_MM, 1800) {
                let from = if victim.spot == self.spot {
                    scene.fighters[self.caster].spot
                } else {
                    self.spot
                };
                scene.hits.push(Hit {
                    knocks_down: true,
                    burn_centiticks: centiticks_from_ms(900),
                    ..self.hit_chest(victim, 15_600, 4200, 500, from)
                });
            }
        }
        false
    }

    fn fly_spirit_trident(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.move_ahead(12_500, centiticks);
        let has_hit = self.strike_first_met(scene, |trident, victim| {
            trident.hit(victim, 13_000, 3000, 550)
        });
        !has_hit && self.age_centiticks < centiticks_from_ms(1100)
    }

    fn roll_tide_wave(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.move_ahead(6200, centiticks);
        self.sweep_wave(scene, 1500, |wave, victim| Hit {
            height_um: um_from_mm(400),
            ..wave.hit(victim, 14_000, 4000, 600)
        });
        self.age_centiticks < centiticks_from_ms(1300)
    }

    fn pull_through_the_void(&mut self, scene: &mut PowerScene) -> bool {
        const PULL_REACH_MM: i32 = 6000;
        const PULLED_TO_UM: i32 = um_from_mm(900);
        if self.has_hit {
            let (from, to) = (
                scene.fighters[self.caster].spot,
                scene.fighters[self.target].spot,
            );
            self.hurt_others_in_the_way(scene, 6000, 2000, |_, victim| {
                is_between(victim, from, to)
            });
        }
        let (caster, target) = pair_of(scene.fighters, self.caster, self.target);
        let (caster_spot, is_caster_stopped) = (caster.spot, caster.is_unable_to_act());
        self.spot = caster_spot;
        if !self.has_hit {
            if self.age_centiticks > centiticks_from_ms(150) {
                return false;
            }
            if target.can_be_hit_by_powers() && self.is_touching(target, PULL_REACH_MM, 1000) {
                self.has_hit = true;
                scene
                    .hits
                    .push(self.hit_chest(target, 6000, 0, 900, caster_spot));
            }
            return true;
        }
        let is_pulled = target.state == FighterState::Stunned && target.frozen_centiticks == 0;
        if !is_pulled || is_caster_stopped {
            return false;
        }
        let toward_caster = caster_spot - target.spot;
        if toward_caster.length_um() > PULLED_TO_UM {
            target.velocity = toward_caster
                .heading()
                .map_or(Ground::CENTRE, |way| way.times(um_from_mm(9000)));
            return self.age_centiticks < centiticks_from_ms(950);
        }
        target.velocity = Ground::CENTRE;
        scene
            .hits
            .push(self.hit_chest(target, 8000, 0, 500, caster_spot));
        false
    }
    fn fly_as_bolt(&mut self, bolt: &Bolt, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.follow_target(bolt.follow_percent, centiticks, scene);
        self.move_ahead(bolt.mm_per_s, centiticks);
        let has_hit = self.strike_first_met(scene, |flying, victim| Hit {
            poison_centiticks: centiticks_from_ms(bolt.poison_ms),
            bleed_centiticks: centiticks_from_ms(bolt.after_effect.bleed_ms),
            slow_centiticks: centiticks_from_ms(bolt.after_effect.slow_ms),
            ..flying.hit(victim, bolt.damage_milli, bolt.push_mm_per_s, bolt.stun_ms)
        });
        !has_hit && self.age_centiticks < centiticks_from_ms(bolt.lasts_ms)
    }

    fn spread_pulse(&mut self, pulse: &Pulse, scene: &mut PowerScene) -> bool {
        let caster = &scene.fighters[self.caster];
        if caster.state != FighterState::Cast {
            return false;
        }
        self.spot = caster.spot;
        if self.age_centiticks < centiticks_from_ms(pulse.interval_ms * self.strikes_done) {
            return true;
        }
        self.strikes_done += 1;
        self.report_impact(scene);
        let caster_spot = self.spot;
        for victim in scene.fighters.iter() {
            if self.is_opponent(victim) && self.is_touching(victim, pulse.reach_mm, 900) {
                scene.hits.push(Hit {
                    bleed_centiticks: centiticks_from_ms(pulse.bleed_ms),
                    ..self.hit_chest(
                        victim,
                        pulse.damage_milli,
                        pulse.push_mm_per_s,
                        pulse.stun_ms,
                        caster_spot,
                    )
                });
            }
        }
        self.strikes_done < pulse.beats
    }

    /// Falls on the place where the target stood, so whoever keeps moving is safe.
    fn fall_as_star(&mut self, scene: &mut PowerScene) -> bool {
        const BLAST_MM: i32 = 1250;
        if self.age_centiticks < centiticks_from_ms(STAR_FALLS_MS) {
            return true;
        }
        self.report_impact(scene);
        let caster_spot = scene.fighters[self.caster].spot;
        for victim in scene.fighters.iter() {
            if self.is_opponent(victim) && self.is_touching(victim, BLAST_MM, 2500) {
                scene.hits.push(Hit {
                    knocks_down: true,
                    burn_centiticks: centiticks_from_ms(700),
                    ..self.hit_chest(victim, 18_000, 3000, 600, caster_spot)
                });
            }
        }
        false
    }

    fn roll_flame_wave(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.move_ahead(7000, centiticks);
        self.sweep_wave(scene, 1100, |wave, victim| Hit {
            height_um: um_from_mm(500),
            burn_centiticks: centiticks_from_ms(2000),
            ..wave.hit(victim, 12_500, 2600, 550)
        });
        self.age_centiticks < centiticks_from_ms(1100)
    }

    fn push_with_palm(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.move_ahead(13_000, centiticks);
        self.sweep_wave(scene, 600, |palm, victim| Hit {
            height_um: um_from_mm(1150),
            ..palm.hit(victim, 15_000, 7000, 750)
        });
        self.age_centiticks < centiticks_from_ms(420)
    }

    /// Cuts through everybody on the way out, and once more on the way back.
    fn fly_moon_arc(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        const TURNS_BACK_MS: i32 = 560;
        let is_returning = self.age_centiticks >= centiticks_from_ms(TURNS_BACK_MS);
        if is_returning {
            if self.strikes_done == 0 {
                self.strikes_done = 1;
                self.struck = PlayerSet::NOBODY;
            }
            let caster_spot = scene.fighters[self.caster].spot;
            if self.spot.distance_um(caster_spot) < um_from_mm(500) {
                return false;
            }
            self.heading = self.spot.heading_to(caster_spot).unwrap_or(self.heading);
        }
        self.move_ahead(10_000, centiticks);
        for victim in scene.fighters.iter() {
            if self.is_opponent(victim) && self.is_touching(victim, 620, 800) {
                self.struck.add(victim.player);
                scene.hits.push(self.hit(victim, 7600, 800, 460));
            }
        }
        self.age_centiticks < centiticks_from_ms(2000)
    }
}

fn is_between(victim: &Fighter, from: Ground, to: Ground) -> bool {
    const HALF_WIDTH_UM: i32 = um_from_mm(450);
    const JUMPED_OVER_UM: i32 = um_from_mm(1000);
    let Some(heading) = from.heading_to(to) else {
        return false;
    };
    let way = victim.spot - from;
    (0..from.distance_um(to)).contains(&heading.along(way))
        && heading.left().along(way).abs() < HALF_WIDTH_UM
        && victim.height_um < JUMPED_OVER_UM
}

fn random_step(random: &mut SeededRandom, spread_um: i32) -> Ground {
    Ground::new(
        random.between(-spread_um, spread_um),
        random.between(-spread_um, spread_um),
    )
}
