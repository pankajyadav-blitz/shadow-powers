use crate::events::FightEvent;
use crate::fighter::{ARENA_RADIUS_UM, Fighter};
use crate::ground::{Ground, Heading};
use crate::hits::{Hit, HitSource};
use crate::players::{PlayerSet, are_opponents};
use crate::roster::FighterName;
use crate::units::{amount_over, approach, centiticks_from_ms, um_from_mm};

pub const TOSS_RELEASE_CENTITICKS: i32 = centiticks_from_ms(170);
pub const TOSS_TOTAL_CENTITICKS: i32 = centiticks_from_ms(400);
const TOOL_REFILL_CENTITICKS: i32 = centiticks_from_ms(3200);
const HAND_REACH_UM: i32 = um_from_mm(450);
const FLIGHT_HEIGHT_UM: i32 = um_from_mm(1250);
const CHEST_HEIGHT_UM: i32 = um_from_mm(1250);
const TALLEST_DUCKED_UM: i32 = um_from_mm(1080);
const STANDING_UM: i32 = um_from_mm(1850);
const FLIES_PAST_ARENA_UM: i32 = um_from_mm(3500);
const RETURNS_AFTER_CENTITICKS: i32 = centiticks_from_ms(620);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ToolKind {
    FlameDagger,
    LightningKunai,
    IceShard,
    SlingStone,
    WindChakram,
    NinjaStar,
    PoisonDart,
    IronBall,
    SunDisc,
    LotusArrow,
    Harpoon,
    ShadowBlade,
    SandKnife,
    BoneBoomerang,
    BloodNeedle,
    FuseBomb,
    HairPin,
    BronzeDisc,
    StarShard,
    Manacle,
    Feather,
    Javelin,
    OilLamp,
    FangDart,
    MoonBlade,
    PrayerBead,
}

pub struct ToolSpec {
    pub count: i32,
    pub spread_per_mille: i32,
    pub speed_mm_per_s: i32,
    pub damage_milli: i32,
    pub push_mm_per_s: i32,
    pub stun_ms: i32,
    pub burn_ms: i32,
    pub freeze_ms: i32,
    pub poison_ms: i32,
    pub bleed_ms: i32,
    pub slow_ms: i32,
    pub heal_percent: i32,
    pub blast_mm: i32,
    pub fuse_ms: i32,
    pub carried: i32,
    pub returns: bool,
    pub follows: bool,
    pub knocks_down: bool,
}

const TOOL: ToolSpec = ToolSpec {
    count: 1,
    spread_per_mille: 0,
    speed_mm_per_s: 13_000,
    damage_milli: 6000,
    push_mm_per_s: 900,
    stun_ms: 260,
    burn_ms: 0,
    freeze_ms: 0,
    poison_ms: 0,
    bleed_ms: 0,
    slow_ms: 0,
    heal_percent: 0,
    blast_mm: 0,
    fuse_ms: 0,
    carried: 3,
    returns: false,
    follows: false,
    knocks_down: false,
};

static FLAME_DAGGER: ToolSpec = ToolSpec {
    burn_ms: 1200,
    damage_milli: 7000,
    ..TOOL
};
static LIGHTNING_KUNAI: ToolSpec = ToolSpec {
    speed_mm_per_s: 17_000,
    damage_milli: 7000,
    stun_ms: 420,
    ..TOOL
};
static ICE_SHARD: ToolSpec = ToolSpec {
    count: 2,
    spread_per_mille: 90,
    damage_milli: 3800,
    freeze_ms: 300,
    ..TOOL
};
static SLING_STONE: ToolSpec = ToolSpec {
    speed_mm_per_s: 11_000,
    damage_milli: 9000,
    push_mm_per_s: 2200,
    stun_ms: 420,
    carried: 2,
    ..TOOL
};
static WIND_CHAKRAM: ToolSpec = ToolSpec {
    speed_mm_per_s: 10_500,
    damage_milli: 7600,
    carried: 2,
    returns: true,
    ..TOOL
};
static NINJA_STAR: ToolSpec = ToolSpec {
    count: 3,
    spread_per_mille: 110,
    speed_mm_per_s: 14_500,
    damage_milli: 3600,
    stun_ms: 240,
    carried: 4,
    ..TOOL
};
static POISON_DART: ToolSpec = ToolSpec {
    count: 2,
    spread_per_mille: 60,
    speed_mm_per_s: 15_000,
    damage_milli: 2800,
    poison_ms: 900,
    ..TOOL
};
static IRON_BALL: ToolSpec = ToolSpec {
    speed_mm_per_s: 9000,
    damage_milli: 10_500,
    push_mm_per_s: 3200,
    stun_ms: 520,
    carried: 2,
    knocks_down: true,
    ..TOOL
};
static SUN_DISC: ToolSpec = ToolSpec {
    speed_mm_per_s: 11_500,
    damage_milli: 5800,
    burn_ms: 500,
    carried: 2,
    returns: true,
    ..TOOL
};
static LOTUS_ARROW: ToolSpec = ToolSpec {
    count: 3,
    spread_per_mille: 50,
    speed_mm_per_s: 14_000,
    damage_milli: 3300,
    ..TOOL
};
static HARPOON: ToolSpec = ToolSpec {
    speed_mm_per_s: 13_500,
    damage_milli: 7500,
    push_mm_per_s: -4200,
    stun_ms: 420,
    carried: 2,
    ..TOOL
};
static SHADOW_BLADE: ToolSpec = ToolSpec {
    speed_mm_per_s: 7500,
    damage_milli: 7000,
    stun_ms: 340,
    carried: 2,
    follows: true,
    ..TOOL
};

static SAND_KNIFE: ToolSpec = ToolSpec {
    count: 2,
    spread_per_mille: 70,
    speed_mm_per_s: 15_500,
    damage_milli: 4200,
    slow_ms: 1800,
    ..TOOL
};
static BONE_BOOMERANG: ToolSpec = ToolSpec {
    speed_mm_per_s: 10_000,
    damage_milli: 7600,
    bleed_ms: 1000,
    carried: 2,
    returns: true,
    ..TOOL
};
static BLOOD_NEEDLE: ToolSpec = ToolSpec {
    count: 3,
    spread_per_mille: 45,
    speed_mm_per_s: 16_500,
    damage_milli: 2300,
    heal_percent: 25,
    ..TOOL
};
static FUSE_BOMB: ToolSpec = ToolSpec {
    speed_mm_per_s: 9_500,
    damage_milli: 11_500,
    push_mm_per_s: 3800,
    stun_ms: 480,
    burn_ms: 600,
    blast_mm: 1500,
    fuse_ms: 750,
    carried: 2,
    knocks_down: true,
    ..TOOL
};

static HAIR_PIN: ToolSpec = ToolSpec {
    count: 3,
    spread_per_mille: 55,
    speed_mm_per_s: 16_000,
    damage_milli: 2400,
    bleed_ms: 700,
    ..TOOL
};
static BRONZE_DISC: ToolSpec = ToolSpec {
    speed_mm_per_s: 10_500,
    damage_milli: 8800,
    push_mm_per_s: 3000,
    stun_ms: 440,
    carried: 2,
    ..TOOL
};
static STAR_SHARD: ToolSpec = ToolSpec {
    count: 2,
    spread_per_mille: 120,
    speed_mm_per_s: 8_500,
    damage_milli: 3900,
    follows: true,
    ..TOOL
};
static MANACLE: ToolSpec = ToolSpec {
    speed_mm_per_s: 11_500,
    damage_milli: 8200,
    stun_ms: 380,
    slow_ms: 2600,
    carried: 2,
    ..TOOL
};
static FEATHER: ToolSpec = ToolSpec {
    count: 4,
    spread_per_mille: 80,
    speed_mm_per_s: 15_000,
    damage_milli: 2300,
    ..TOOL
};
static JAVELIN: ToolSpec = ToolSpec {
    speed_mm_per_s: 18_500,
    damage_milli: 9800,
    push_mm_per_s: 2000,
    stun_ms: 400,
    carried: 2,
    ..TOOL
};
static OIL_LAMP: ToolSpec = ToolSpec {
    speed_mm_per_s: 10_000,
    damage_milli: 6800,
    push_mm_per_s: 2400,
    stun_ms: 380,
    burn_ms: 1300,
    blast_mm: 1300,
    fuse_ms: 700,
    carried: 2,
    ..TOOL
};
static FANG_DART: ToolSpec = ToolSpec {
    speed_mm_per_s: 16_000,
    damage_milli: 5200,
    poison_ms: 1600,
    ..TOOL
};
static MOON_BLADE: ToolSpec = ToolSpec {
    speed_mm_per_s: 11_000,
    damage_milli: 6400,
    carried: 2,
    returns: true,
    stun_ms: 300,
    ..TOOL
};
static PRAYER_BEAD: ToolSpec = ToolSpec {
    count: 3,
    spread_per_mille: 40,
    speed_mm_per_s: 14_500,
    damage_milli: 2900,
    stun_ms: 300,
    ..TOOL
};

impl ToolKind {
    pub fn spec(self) -> &'static ToolSpec {
        match self {
            Self::FlameDagger => &FLAME_DAGGER,
            Self::LightningKunai => &LIGHTNING_KUNAI,
            Self::IceShard => &ICE_SHARD,
            Self::SlingStone => &SLING_STONE,
            Self::WindChakram => &WIND_CHAKRAM,
            Self::NinjaStar => &NINJA_STAR,
            Self::PoisonDart => &POISON_DART,
            Self::IronBall => &IRON_BALL,
            Self::SunDisc => &SUN_DISC,
            Self::LotusArrow => &LOTUS_ARROW,
            Self::Harpoon => &HARPOON,
            Self::ShadowBlade => &SHADOW_BLADE,
            Self::SandKnife => &SAND_KNIFE,
            Self::BoneBoomerang => &BONE_BOOMERANG,
            Self::BloodNeedle => &BLOOD_NEEDLE,
            Self::FuseBomb => &FUSE_BOMB,
            Self::HairPin => &HAIR_PIN,
            Self::BronzeDisc => &BRONZE_DISC,
            Self::StarShard => &STAR_SHARD,
            Self::Manacle => &MANACLE,
            Self::Feather => &FEATHER,
            Self::Javelin => &JAVELIN,
            Self::OilLamp => &OIL_LAMP,
            Self::FangDart => &FANG_DART,
            Self::MoonBlade => &MOON_BLADE,
            Self::PrayerBead => &PRAYER_BEAD,
        }
    }
}

impl FighterName {
    pub fn tool(self) -> ToolKind {
        match self {
            Self::Leo => ToolKind::FlameDagger,
            Self::Kai => ToolKind::LightningKunai,
            Self::Axel => ToolKind::IceShard,
            Self::Jonah => ToolKind::SlingStone,
            Self::Mira => ToolKind::WindChakram,
            Self::Kenji => ToolKind::NinjaStar,
            Self::Tara => ToolKind::PoisonDart,
            Self::Brutus => ToolKind::IronBall,
            Self::Veer => ToolKind::SunDisc,
            Self::Ishani => ToolKind::LotusArrow,
            Self::Morgan => ToolKind::Harpoon,
            Self::Kaal => ToolKind::ShadowBlade,
            Self::Zara => ToolKind::SandKnife,
            Self::Bagha => ToolKind::BoneBoomerang,
            Self::Nyra => ToolKind::BloodNeedle,
            Self::Otto => ToolKind::FuseBomb,
            Self::Hana => ToolKind::HairPin,
            Self::Vikram => ToolKind::BronzeDisc,
            Self::Dhruv => ToolKind::StarShard,
            Self::Rook => ToolKind::Manacle,
            Self::Raven => ToolKind::Feather,
            Self::Tusk => ToolKind::Javelin,
            Self::Djinn => ToolKind::OilLamp,
            Self::Naga => ToolKind::FangDart,
            Self::Luna => ToolKind::MoonBlade,
            Self::Tenzin => ToolKind::PrayerBead,
        }
    }
}

/// The thrown tools a fighter still carries; they come back one by one.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct ToolBelt {
    pub carried: i32,
    refill_centiticks: i32,
}

impl ToolBelt {
    pub fn full(kind: ToolKind) -> Self {
        Self {
            carried: kind.spec().carried,
            refill_centiticks: 0,
        }
    }

    pub(crate) fn refill(&mut self, kind: ToolKind, centiticks: i32) {
        if self.carried >= kind.spec().carried {
            self.refill_centiticks = 0;
            return;
        }
        self.refill_centiticks += centiticks;
        if self.refill_centiticks >= TOOL_REFILL_CENTITICKS {
            self.refill_centiticks -= TOOL_REFILL_CENTITICKS;
            self.carried += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct FlyingTool {
    pub kind: ToolKind,
    pub owner: usize,
    pub spot: Ground,
    pub height_um: i32,
    pub heading: Heading,
    pub age_centiticks: i32,
    pub is_returning: bool,
    target: usize,
    climb_um_per_s: i32,
    struck: PlayerSet,
}

impl FlyingTool {
    pub(crate) fn thrown_by(
        fighters: &[Fighter],
        owner: usize,
        flying: &mut Vec<Self>,
        events: &mut Vec<FightEvent>,
    ) {
        let thrower = &fighters[owner];
        let target = &fighters[thrower.target];
        let kind = thrower.name.tool();
        let spec = kind.spec();
        let speed_um_per_s = um_from_mm(spec.speed_mm_per_s);
        let distance_um = thrower.spot.distance_um(target.spot);
        let flight_share = i64::from(distance_um) * 60 / i64::from(speed_um_per_s);
        let aimed_at = target.spot + target.velocity.scaled(flight_share as i32, 100);
        let straight = thrower.spot.heading_to(aimed_at).unwrap_or(thrower.facing);
        let height_um = thrower.height_um + FLIGHT_HEIGHT_UM;
        let flight_centiticks =
            (i64::from(distance_um.max(um_from_mm(500))) * 6000 / i64::from(speed_um_per_s)) as i32;
        let rise_um = if target.is_grounded() && thrower.is_grounded() {
            0
        } else {
            target.height_um + CHEST_HEIGHT_UM - height_um
        };
        for index in 0..spec.count {
            let aside = (index * 2 - (spec.count - 1)) * spec.spread_per_mille / 2;
            let heading = straight.leaning_left(aside);
            flying.push(Self {
                kind,
                owner,
                spot: thrower.spot + heading.times(HAND_REACH_UM),
                height_um,
                heading,
                age_centiticks: 0,
                is_returning: false,
                target: thrower.target,
                climb_um_per_s: (i64::from(rise_um) * 6000 / i64::from(flight_centiticks)) as i32,
                struck: PlayerSet::NOBODY,
            });
        }
        events.push(FightEvent::ToolThrown {
            player: owner,
            tool: kind,
        });
    }

    pub(crate) fn advance(
        &mut self,
        centiticks: i32,
        fighters: &[Fighter],
        hits: &mut Vec<Hit>,
        events: &mut Vec<FightEvent>,
    ) -> bool {
        let spec = self.kind.spec();
        self.age_centiticks += centiticks;
        self.steer(spec, centiticks, fighters);
        let step_um = amount_over(um_from_mm(spec.speed_mm_per_s), centiticks);
        let before = self.spot;
        self.spot += self.heading.times(step_um);
        self.height_um += amount_over(self.climb_um_per_s, centiticks);
        if self.height_um < um_from_mm(60) {
            return false;
        }
        if spec.blast_mm > 0 {
            let meets_somebody = fighters.iter().any(|victim| {
                are_opponents(victim.player, self.owner)
                    && victim.can_be_hit()
                    && self.passes_through(before, step_um, victim)
            });
            if !meets_somebody && self.age_centiticks < centiticks_from_ms(spec.fuse_ms) {
                return true;
            }
            self.explode(spec, fighters, hits, events);
            return false;
        }
        for victim in fighters {
            if !are_opponents(victim.player, self.owner)
                || self.struck.contains(victim.player)
                || !(victim.can_be_hit() || victim.is_dodging())
                || !self.passes_through(before, step_um, victim)
            {
                continue;
            }
            self.struck.add(victim.player);
            hits.push(self.hit_on(victim, spec));
            if !spec.returns && !victim.is_dodging() {
                return false;
            }
        }
        if self.is_returning {
            return self.spot.distance_um(fighters[self.owner].spot) > um_from_mm(500)
                && self.age_centiticks < centiticks_from_ms(2600);
        }
        self.spot.length_um() < ARENA_RADIUS_UM + FLIES_PAST_ARENA_UM
    }

    fn explode(
        &self,
        spec: &ToolSpec,
        fighters: &[Fighter],
        hits: &mut Vec<Hit>,
        events: &mut Vec<FightEvent>,
    ) {
        events.push(FightEvent::ToolExploded {
            player: self.owner,
            tool: self.kind,
            spot: self.spot,
            height_um: self.height_um,
        });
        for victim in fighters {
            let is_caught = are_opponents(victim.player, self.owner)
                && (victim.can_be_hit() || victim.is_dodging())
                && victim.spot.distance_um(self.spot) < um_from_mm(spec.blast_mm);
            if is_caught {
                hits.push(Hit {
                    heading: self.spot.heading_to(victim.spot).unwrap_or(self.heading),
                    can_be_reflected: false,
                    height_um: victim.height_um + CHEST_HEIGHT_UM,
                    ..self.hit_on(victim, spec)
                });
            }
        }
    }

    fn steer(&mut self, spec: &ToolSpec, centiticks: i32, fighters: &[Fighter]) {
        if spec.returns && !self.is_returning && self.age_centiticks >= RETURNS_AFTER_CENTITICKS {
            self.is_returning = true;
            self.struck = PlayerSet::NOBODY;
            self.climb_um_per_s = 0;
        }
        let steers_to = if self.is_returning {
            Some(&fighters[self.owner])
        } else if spec.follows && self.age_centiticks < centiticks_from_ms(1400) {
            Some(&fighters[self.target]).filter(|target| !target.is_hidden())
        } else {
            None
        };
        if let Some(wanted) = steers_to.and_then(|goal| self.spot.heading_to(goal.spot)) {
            let share_percent = if self.is_returning { 18 } else { 5 };
            self.heading = self
                .heading
                .turned_toward(wanted, share_percent * centiticks / 100);
        }
    }

    fn passes_through(&self, before: Ground, step_um: i32, victim: &Fighter) -> bool {
        const BODY_RADIUS_UM: i32 = um_from_mm(380);
        let to_victim = victim.spot - before;
        let along_um = self.heading.along(to_victim).clamp(0, step_um);
        let nearest = before + self.heading.times(along_um);
        let height_on_body_um = self.height_um - victim.height_um;
        let tallest_um = if victim.is_ducking {
            TALLEST_DUCKED_UM
        } else {
            STANDING_UM
        };
        nearest.distance_um(victim.spot) < BODY_RADIUS_UM
            && (0..tallest_um).contains(&height_on_body_um)
    }

    fn hit_on(&self, victim: &Fighter, spec: &ToolSpec) -> Hit {
        Hit {
            source: HitSource::Tool(self.kind),
            stun_centiticks: centiticks_from_ms(spec.stun_ms),
            burn_centiticks: centiticks_from_ms(spec.burn_ms),
            freeze_centiticks: centiticks_from_ms(spec.freeze_ms),
            poison_centiticks: centiticks_from_ms(spec.poison_ms),
            bleed_centiticks: centiticks_from_ms(spec.bleed_ms),
            slow_centiticks: centiticks_from_ms(spec.slow_ms),
            heal_percent: spec.heal_percent,
            knocks_down: spec.knocks_down,
            is_light: spec.stun_ms < 300,
            can_be_reflected: true,
            ..Hit::new(
                self.owner,
                victim.player,
                spec.damage_milli,
                um_from_mm(spec.push_mm_per_s),
                self.heading,
                victim.spot,
                self.height_um,
            )
        }
    }

    /// A shield that throws things back sends the tool to the one who threw it.
    pub(crate) fn reflected(hit: &Hit, kind: ToolKind, fighters: &[Fighter]) -> Self {
        let (owner, target) = (hit.victim, hit.attacker);
        Self {
            kind,
            owner,
            spot: fighters[owner].spot,
            height_um: hit.height_um,
            heading: fighters[owner]
                .spot
                .heading_to(fighters[target].spot)
                .unwrap_or(-hit.heading),
            age_centiticks: 0,
            is_returning: false,
            target,
            climb_um_per_s: 0,
            struck: PlayerSet::NOBODY,
        }
    }
}

pub(crate) fn slowed_while_tossing(velocity: Ground, centiticks: i32) -> Ground {
    velocity.each(|speed| approach(speed, 0, 5, centiticks))
}
