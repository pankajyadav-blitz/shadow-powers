use crate::events::FightEvent;
use crate::fighter::{
    ARENA_HALF_WIDTH_UM, CHARGE_RUN_CENTITICKS, Fighter, FighterState, within_arena,
};
use crate::hits::{Hit, HitSource};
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
}

impl PowerKind {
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
    pub facing: i32,
    pub x_um: i32,
    pub height_um: i32,
    pub age_centiticks: i32,
    pub strikes_done: i32,
    pub has_hit: bool,
    pub fall_um_per_s: i32,
    pub is_last_boulder: bool,
}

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
}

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
};
const IRON_STORM: Barrage = Barrage {
    strikes: 8,
    interval_ms: 160,
    damage_milli: 3600,
    last_damage_milli: 11_000,
    push_mm_per_s: 300,
    last_push_mm_per_s: 5500,
    stun_ms: 420,
    poison_ms: 0,
    spread_mm: 0,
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
};

pub(crate) struct PowerScene<'a> {
    pub fighters: &'a mut [Fighter; 2],
    pub random: &'a mut SeededRandom,
    pub hits: &'a mut Vec<Hit>,
    pub dropped_boulders: &'a mut Vec<ActivePower>,
    pub events: &'a mut Vec<FightEvent>,
}

impl ActivePower {
    pub(crate) fn release(release: &PowerRelease, fighters: &mut [Fighter; 2]) -> Self {
        let target_x_um = fighters[1 - release.caster].x_um;
        let caster = &mut fighters[release.caster];
        let (x_um, height_um) = match release.power {
            PowerKind::LightningStrike | PowerKind::PoisonCloud => (target_x_um, 0),
            PowerKind::IceTrail => (caster.x_um + caster.facing * um_from_mm(600), 0),
            PowerKind::Shockwave | PowerKind::TideWave => {
                (caster.x_um + caster.facing * um_from_mm(500), 0)
            }
            PowerKind::Fireball
            | PowerKind::FireBeam
            | PowerKind::WindBlade
            | PowerKind::SpiritTrident
            | PowerKind::SunFlare => (caster.x_um + caster.facing * HAND_REACH_UM, HAND_HEIGHT_UM),
            _ => (caster.x_um, 0),
        };
        if release.power == PowerKind::IronCharge {
            caster.enter(FighterState::Charging);
        }
        Self {
            kind: release.power,
            caster: release.caster,
            facing: caster.facing,
            x_um,
            height_um,
            age_centiticks: 0,
            strikes_done: 0,
            has_hit: false,
            fall_um_per_s: 0,
            is_last_boulder: false,
        }
    }

    pub(crate) fn advance(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.age_centiticks += centiticks;
        match self.kind {
            PowerKind::Fireball => self.fly_fireball(centiticks, scene),
            PowerKind::FireBeam => self.burn_with_beam(scene),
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
            PowerKind::IronCharge => self.rush_with_iron(scene),
            PowerKind::IronStorm => self.continue_barrage(&IRON_STORM, scene),
            PowerKind::SunFlare => self.burst_with_light(scene),
            PowerKind::SolarRain => self.continue_barrage(&SOLAR_RAIN, scene),
            PowerKind::SpiritTrident => self.fly_spirit_trident(centiticks, scene),
            PowerKind::TridentRain => self.continue_barrage(&TRIDENT_RAIN, scene),
            PowerKind::TideWave => self.roll_tide_wave(centiticks, scene),
            PowerKind::Maelstrom => self.continue_barrage(&MAELSTROM, scene),
            PowerKind::VoidPull => self.pull_through_the_void(scene),
            PowerKind::Eclipse => self.continue_barrage(&ECLIPSE, scene),
        }
    }

    fn hit(&self, damage_milli: i32, push_mm_per_s: i32, stun_ms: i32) -> Hit {
        Hit {
            source: HitSource::Power(self.kind),
            stun_centiticks: centiticks_from_ms(stun_ms),
            ..Hit::new(
                self.caster,
                damage_milli,
                um_from_mm(push_mm_per_s),
                self.x_um,
                self.height_um,
            )
        }
    }

    fn hit_chest(
        &self,
        target: &Fighter,
        damage_milli: i32,
        push_mm_per_s: i32,
        stun_ms: i32,
    ) -> Hit {
        Hit {
            x_um: target.x_um,
            height_um: target.height_um + CHEST_HEIGHT_UM,
            ..self.hit(damage_milli, push_mm_per_s, stun_ms)
        }
    }

    fn is_touching(&self, target: &Fighter, distance_mm: i32, height_limit_mm: i32) -> bool {
        (target.x_um - self.x_um).abs() < um_from_mm(distance_mm)
            && target.height_um < um_from_mm(height_limit_mm)
            && target.can_be_hit()
    }

    fn report_impact(&self, x_um: i32, scene: &mut PowerScene) {
        scene.events.push(FightEvent::PowerImpact {
            player: self.caster,
            power: self.kind,
            x_um,
            height_um: self.height_um,
        });
    }

    fn fly_fireball(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.x_um += self.facing * amount_over(um_from_mm(7200), centiticks);
        if self.is_touching(&scene.fighters[1 - self.caster], 420, 750) {
            scene.hits.push(Hit {
                burn_centiticks: centiticks_from_ms(2600),
                ..self.hit(11_000, 3200, 450)
            });
            return false;
        }
        self.age_centiticks < centiticks_from_ms(1600)
    }

    fn burn_with_beam(&mut self, scene: &mut PowerScene) -> bool {
        let target = &scene.fighters[1 - self.caster];
        let caster = &scene.fighters[self.caster];
        self.x_um = caster.x_um + self.facing * HAND_REACH_UM;
        let next_hit_at = centiticks_from_ms(80 + 160 * self.strikes_done);
        if self.age_centiticks > next_hit_at
            && self.strikes_done < 7
            && target.height_um < um_from_mm(1000)
            && target.can_be_hit()
        {
            self.strikes_done += 1;
            let is_last = self.strikes_done == 7;
            let (damage_milli, push_mm_per_s, burn_ms) = if is_last {
                (10_000, 6000, 2000)
            } else {
                (4200, 700, 0)
            };
            scene.hits.push(Hit {
                x_um: target.x_um,
                knocks_down: is_last,
                burn_centiticks: centiticks_from_ms(burn_ms),
                ..self.hit(damage_milli, push_mm_per_s, 400)
            });
        }
        self.age_centiticks < centiticks_from_ms(1350)
    }

    fn strike_with_lightning(&mut self, scene: &mut PowerScene) -> bool {
        if self.age_centiticks < centiticks_from_ms(320) {
            return true;
        }
        self.report_impact(self.x_um, scene);
        let target = &scene.fighters[1 - self.caster];
        if self.is_touching(target, 550, i32::MAX / 1000) {
            scene.hits.push(self.hit_chest(target, 12_000, 600, 1000));
        }
        false
    }

    fn continue_barrage(&mut self, barrage: &Barrage, scene: &mut PowerScene) -> bool {
        if self.age_centiticks < centiticks_from_ms(barrage.interval_ms * self.strikes_done) {
            return true;
        }
        self.strikes_done += 1;
        let is_last = self.strikes_done == barrage.strikes;
        let target_x_um = scene.fighters[1 - self.caster].x_um;
        let spread_um = um_from_mm(barrage.spread_mm);
        self.x_um = target_x_um
            + if is_last {
                0
            } else {
                scene.random.between(-spread_um, spread_um)
            };
        self.report_impact(self.x_um, scene);
        let target = &scene.fighters[1 - self.caster];
        if target.can_be_hit() {
            let (damage_milli, push_mm_per_s) = if is_last {
                (barrage.last_damage_milli, barrage.last_push_mm_per_s)
            } else {
                (barrage.damage_milli, barrage.push_mm_per_s)
            };
            scene.hits.push(Hit {
                knocks_down: is_last,
                poison_centiticks: centiticks_from_ms(barrage.poison_ms),
                ..self.hit_chest(target, damage_milli, push_mm_per_s, barrage.stun_ms)
            });
        }
        !is_last
    }

    fn grow_ice_trail(&mut self, scene: &mut PowerScene) -> bool {
        while centiticks_from_ms(35 * self.strikes_done) < self.age_centiticks
            && self.strikes_done < 17
        {
            self.report_impact(self.x_um, scene);
            if !self.has_hit && self.is_touching(&scene.fighters[1 - self.caster], 320, 450) {
                self.has_hit = true;
                scene.hits.push(Hit {
                    height_um: um_from_mm(600),
                    freeze_centiticks: centiticks_from_ms(1350),
                    ..self.hit(9000, 200, 300)
                });
            }
            self.strikes_done += 1;
            self.x_um += self.facing * um_from_mm(300);
        }
        self.strikes_done < 17
    }

    fn roll_shockwave(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.x_um += self.facing * amount_over(um_from_mm(7500), centiticks);
        if !self.has_hit && self.is_touching(&scene.fighters[1 - self.caster], 300, 400) {
            self.has_hit = true;
            scene.hits.push(Hit {
                height_um: um_from_mm(300),
                lift_um_per_s: um_from_mm(3400),
                knocks_down: true,
                ..self.hit(16_500, 2600, 500)
            });
        }
        self.age_centiticks < centiticks_from_ms(680)
    }

    fn drop_boulders(&mut self, scene: &mut PowerScene) -> bool {
        if self.age_centiticks < centiticks_from_ms(200 * self.strikes_done) {
            return true;
        }
        self.strikes_done += 1;
        let is_last_boulder = self.strikes_done == 6;
        let aside_um = if is_last_boulder {
            0
        } else {
            scene.random.between(-um_from_mm(250), um_from_mm(250))
        };
        scene.dropped_boulders.push(Self {
            x_um: scene.fighters[1 - self.caster].x_um + aside_um,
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
        let target = &scene.fighters[1 - self.caster];
        if self.height_um > um_from_mm(1050) && target.height_um < um_from_mm(1000) {
            return true;
        }
        let (damage_milli, push_mm_per_s) = if self.is_last_boulder {
            (13_000, 4500)
        } else {
            (5000, 400)
        };
        if self.is_touching(target, 700, i32::MAX / 1000) {
            scene.hits.push(Hit {
                knocks_down: self.is_last_boulder,
                ..self.hit(damage_milli, push_mm_per_s, 450)
            });
        }
        self.report_impact(self.x_um, scene);
        false
    }

    fn fly_wind_blade(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.x_um += self.facing * amount_over(um_from_mm(9500), centiticks);
        if self.is_touching(&scene.fighters[1 - self.caster], 420, 750) {
            scene.hits.push(self.hit(13_000, 6000, 600));
            return false;
        }
        self.age_centiticks < centiticks_from_ms(1000)
    }

    fn spin_tornado(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        const FIRST_HIT_MS: i32 = 150;
        const HIT_INTERVAL_MS: i32 = 180;
        const HITS_BEFORE_THROW: i32 = 6;
        let target = &scene.fighters[1 - self.caster];
        if !self.has_hit {
            let step_um = amount_over(um_from_mm(9000), centiticks);
            self.x_um += (target.x_um - self.x_um).clamp(-step_um, step_um);
            if self.is_touching(target, 350, i32::MAX / 1000) {
                self.has_hit = true;
                self.age_centiticks = 0;
                scene.hits.push(Hit {
                    lifts: true,
                    ..self.hit_chest(target, 4000, 0, 450)
                });
                return true;
            }
            return self.age_centiticks < centiticks_from_ms(1900);
        }
        self.x_um = target.x_um;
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
                ..self.hit_chest(target, 12_000, 6000, 450)
            }
        } else {
            Hit {
                lifts: true,
                ..self.hit_chest(target, 4200, 0, 450)
            }
        };
        scene.hits.push(throw);
        !is_throw
    }

    fn step_through_shadow(&mut self, scene: &mut PowerScene) -> bool {
        const DISTANCE_BEHIND_UM: i32 = um_from_mm(900);
        let (first, second) = scene.fighters.split_at_mut(1);
        let (caster, target) = if self.caster == 0 {
            (&mut first[0], &second[0])
        } else {
            (&mut second[0], &first[0])
        };
        if caster.state != FighterState::Cast {
            return false;
        }
        if self.strikes_done == 0 {
            self.strikes_done = 1;
            let from_x_um = caster.x_um;
            let far_side = if target.x_um == from_x_um {
                self.facing
            } else {
                (target.x_um - from_x_um).signum()
            };
            let behind_x_um = target.x_um + far_side * DISTANCE_BEHIND_UM;
            let has_room_behind = behind_x_um.abs() <= ARENA_HALF_WIDTH_UM;
            caster.x_um = within_arena(if has_room_behind {
                behind_x_um
            } else {
                target.x_um - far_side * DISTANCE_BEHIND_UM
            });
            caster.facing = (target.x_um - caster.x_um).signum();
            self.facing = caster.facing;
            self.x_um = caster.x_um;
            scene.events.push(FightEvent::ShadowStepped {
                player: self.caster,
                from_x_um,
                to_x_um: caster.x_um,
            });
            return true;
        }
        if self.age_centiticks < centiticks_from_ms(150) {
            return true;
        }
        if self.is_touching(target, 1350, 850) {
            scene.hits.push(self.hit_chest(target, 15_000, 3400, 600));
        }
        false
    }

    fn spread_poison(&mut self, scene: &mut PowerScene) -> bool {
        if self.age_centiticks < centiticks_from_ms(250) {
            return true;
        }
        if self.strikes_done == 0 {
            self.strikes_done = 1;
            self.report_impact(self.x_um, scene);
            let target = &scene.fighters[1 - self.caster];
            if self.is_touching(target, 800, 1000) {
                scene.hits.push(self.hit_chest(target, 7000, 400, 450));
            }
        }
        let target = &mut scene.fighters[1 - self.caster];
        if self.is_touching(target, 800, 1200) {
            target.poisoned_centiticks = target.poisoned_centiticks.max(centiticks_from_ms(600));
        }
        self.age_centiticks < centiticks_from_ms(3250)
    }

    fn rush_with_iron(&mut self, scene: &mut PowerScene) -> bool {
        const CONTACT_MM: i32 = 950;
        let (first, second) = scene.fighters.split_at_mut(1);
        let (caster, target) = if self.caster == 0 {
            (&mut first[0], &second[0])
        } else {
            (&mut second[0], &first[0])
        };
        self.x_um = caster.x_um;
        if caster.state != FighterState::Charging
            || caster.state_centiticks >= CHARGE_RUN_CENTITICKS
        {
            return false;
        }
        let distance_ahead_um = (target.x_um - caster.x_um) * self.facing;
        if (0..um_from_mm(CONTACT_MM)).contains(&distance_ahead_um) && !target.can_be_passed() {
            if self.is_touching(target, CONTACT_MM, 700) {
                scene.hits.push(Hit {
                    knocks_down: true,
                    ..self.hit_chest(target, 13_000, 3600, 500)
                });
            }
            caster.speed_um_per_s = 0;
            caster.state_centiticks = CHARGE_RUN_CENTITICKS;
            return false;
        }
        caster.speed_um_per_s = self.facing * um_from_mm(6500);
        true
    }

    fn burst_with_light(&mut self, scene: &mut PowerScene) -> bool {
        const REACH_AHEAD_OF_HANDS_MM: i32 = 1500;
        let target = &scene.fighters[1 - self.caster];
        let distance_ahead_um = (target.x_um - self.x_um) * self.facing;
        if !self.has_hit
            && self.age_centiticks <= centiticks_from_ms(120)
            && distance_ahead_um > -HAND_REACH_UM
            && self.is_touching(target, REACH_AHEAD_OF_HANDS_MM, 1200)
        {
            self.has_hit = true;
            scene.hits.push(self.hit_chest(target, 15_000, 6000, 650));
        }
        self.age_centiticks < centiticks_from_ms(300)
    }

    fn fly_spirit_trident(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.x_um += self.facing * amount_over(um_from_mm(11_000), centiticks);
        if self.is_touching(&scene.fighters[1 - self.caster], 420, 750) {
            scene.hits.push(self.hit(13_000, 3000, 550));
            return false;
        }
        self.age_centiticks < centiticks_from_ms(900)
    }

    fn roll_tide_wave(&mut self, centiticks: i32, scene: &mut PowerScene) -> bool {
        self.x_um += self.facing * amount_over(um_from_mm(5500), centiticks);
        if !self.has_hit && self.is_touching(&scene.fighters[1 - self.caster], 350, 400) {
            self.has_hit = true;
            scene.hits.push(Hit {
                height_um: um_from_mm(400),
                ..self.hit(14_000, 4000, 600)
            });
        }
        self.age_centiticks < centiticks_from_ms(1100)
    }

    fn pull_through_the_void(&mut self, scene: &mut PowerScene) -> bool {
        const PULL_REACH_MM: i32 = 5000;
        const PULLED_TO_UM: i32 = um_from_mm(900);
        let caster = &scene.fighters[self.caster];
        let (caster_x_um, is_caster_stopped) = (caster.x_um, caster.is_unable_to_act());
        self.x_um = caster_x_um;
        let target = &mut scene.fighters[1 - self.caster];
        if !self.has_hit {
            if self.age_centiticks > centiticks_from_ms(150) {
                return false;
            }
            if self.is_touching(target, PULL_REACH_MM, 1000) {
                self.has_hit = true;
                scene.hits.push(self.hit_chest(target, 6000, 0, 900));
            }
            return true;
        }
        let is_pulled = target.state == FighterState::Stunned && target.frozen_centiticks == 0;
        if !is_pulled || is_caster_stopped {
            return false;
        }
        let toward_caster_um = caster_x_um - target.x_um;
        if toward_caster_um.abs() > PULLED_TO_UM {
            target.speed_um_per_s = toward_caster_um.signum() * um_from_mm(8500);
            return self.age_centiticks < centiticks_from_ms(900);
        }
        target.speed_um_per_s = 0;
        scene.hits.push(self.hit_chest(target, 8000, 0, 500));
        false
    }
}
