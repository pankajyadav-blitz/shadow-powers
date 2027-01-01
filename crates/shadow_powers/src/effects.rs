use crate::arena::ArenaStage;
use crate::canvas::{Canvas, light, paint};
use crate::figures::{draw_cage, draw_chain, draw_crescent, draw_crow, draw_hand, draw_petal, draw_snake, draw_star};
use crate::particles::{Burst, Particles};
use crate::session::FightRoom;
use crate::sounds::{Sound, SoundBoard, power_sound};
use crate::view::View;
use crate::ward_effects::{draw_tool, draw_ward, show_ward_rising};
use crate::warriors::WarriorStage;
use bevy::prelude::*;
use fight_core::fighter::{CAST_CHARGE_CENTITICKS, SUPER_CHARGE_CENTITICKS};
use fight_core::powers::{BEAM_LENGTH_UM, STAR_FALLS_MS};
use fight_core::{ActivePower, FightEvent, Fighter, FighterState, Ground, Heading, HitSource, PowerKind, StrikeKind, ProtectionKind, Weapon};
use std::f32::consts::TAU;

pub const DUST: LinearRgba = LinearRgba::rgb(0.07, 0.035, 0.022);
pub const ICE: LinearRgba = LinearRgba::rgb(0.3, 0.72, 1.0);
pub const SPARKS: LinearRgba = LinearRgba::rgb(1.0, 0.74, 0.42);
pub const FIRE: LinearRgba = LinearRgba::rgb(1.0, 0.2, 0.02);
pub const SAND: LinearRgba = LinearRgba::rgb(0.62, 0.34, 0.12);
/// Dark enough that fighters stay visible in it.
pub const SAND_DUST: LinearRgba = LinearRgba::rgb(0.13, 0.065, 0.022);
pub const BLOOD: LinearRgba = LinearRgba::rgb(0.75, 0.005, 0.02);
const HEAVY_DAMAGE: f32 = 11.0;

pub enum Shape {
    /// Grows on the floor.
    FloorRing { reach: f32 },
    Bolt { seed: f32 },
    Spike { height: f32, tilt: Vec3 },
    Ring { reach: f32 },
    Pillar { width: f32 },
    Trident { from_height: f32 },
    Rock { velocity: Vec3, radius: f32 },
    Slash { tilt: f32 },
    /// Three cuts side by side.
    ClawMarks { tilt: f32 },
    /// Splinters of light that shoot away from a heavy blow.
    Splinters { push: Vec3, seed: f32, reach: f32 },
    Petals { seed: f32, reach: f32 },
    Crows { seed: f32 },
    /// Strikes up from the floor at the middle of a fighter.
    Snake { root: Vec3 },
    Moon { reach: f32, turn: f32 },
    Palm { reach: f32, tilt: f32 },
    Star { from: Vec3 },
    /// Jagged lines that run over the floor.
    Cracks { seed: f32, reach: f32 },
}

struct Lingering {
    shape: Shape,
    place: Vec3,
    color: LinearRgba,
    age_seconds: f32,
    lifetime_seconds: f32,
}

#[derive(Resource, Default)]
pub struct Effects {
    lingering: Vec<Lingering>,
}

impl Effects {
    pub fn add(&mut self, shape: Shape, place: Vec3, color: LinearRgba, lifetime_seconds: f32) {
        self.lingering.push(Lingering {
            shape,
            place,
            color,
            age_seconds: 0.0,
            lifetime_seconds,
        });
    }

    pub fn clear(&mut self) {
        self.lingering.clear();
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Effects>().add_systems(
        Update,
        (react_to_moments, show_fighter_states, draw_effects).chain().after(crate::session::SessionSystems),
    );
}

pub fn metres(micrometres: i32) -> f32 {
    micrometres as f32 / 1_000_000.0
}

fn seconds_of(centiticks: i32) -> f32 {
    centiticks as f32 / 6000.0
}

pub fn place_of(spot: Ground, height_um: i32) -> Vec3 {
    Vec3::new(metres(spot.x_um), metres(height_um), metres(spot.z_um))
}

pub fn direction_of(heading: Heading) -> Vec3 {
    place_of(heading.times(1_000_000), 0)
}

struct Reaction<'a> {
    effects: &'a mut Effects,
    particles: &'a mut Particles,
    arena: &'a mut ArenaStage,
    sounds: &'a mut SoundBoard,
    shake: f32,
}

fn react_to_moments(
    room: Res<FightRoom>,
    mut effects: ResMut<Effects>,
    mut particles: ResMut<Particles>,
    mut arena: ResMut<ArenaStage>,
    mut sounds: ResMut<SoundBoard>,
    mut view: ResMut<View>,
    mut warriors: ResMut<WarriorStage>,
) {
    let Some(session) = &room.session else { return };
    let fighters = session.after.fighters();
    let colors: Vec<LinearRgba> = (0..fighters.len()).map(|player| warriors.color_of(player)).collect();
    let color_of = |player: usize| colors[player];
    let toward_eye = |place: Vec3| (view.place - place).normalize_or_zero();
    let own_team = |player: usize| fight_core::team_of(player) == fight_core::team_of(session.local_player);
    let mut reaction = Reaction {
        effects: &mut effects,
        particles: &mut particles,
        arena: &mut arena,
        sounds: &mut sounds,
        shake: 0.0,
    };
    for moment in &room.moments {
        match *moment {
            FightEvent::RoundStarted { .. } => {
                reaction.effects.clear();
                reaction.particles.clear();
                reaction.sounds.play(Sound::Gong);
            }
            FightEvent::RoundEnded(_) => reaction.sounds.play(Sound::Gong),
            FightEvent::Jumped { .. } => reaction.sounds.play(Sound::Jump),
            FightEvent::Landed { player } => {
                reaction.particles.smoke(place_of(fighters[player].spot, 50_000), DUST, 0.22, 5);
            }
            FightEvent::StrikeStarted { strike, .. } => reaction.sounds.play(if matches!(strike, StrikeKind::HeavyAttack) {
                Sound::HeavySwing
            } else {
                Sound::Swing
            }),
            FightEvent::ThrowStarted { .. } => reaction.sounds.play(Sound::Swing),
            FightEvent::Grabbed { .. } | FightEvent::ThrowEscaped { .. } => reaction.sounds.play(Sound::Grab),
            FightEvent::PowerStarted { power, .. } => reaction.sounds.play(if power.is_super() { Sound::SuperCharge } else { Sound::Charge }),
            FightEvent::PowerReleased { power, player } => {
                reaction.sounds.play(power_sound(power));
                if matches!(power, PowerKind::Shockwave | PowerKind::TideWave | PowerKind::SunFlare | PowerKind::SandBlast | PowerKind::TigerHunt | PowerKind::FlameWave | PowerKind::SpiritPalm | PowerKind::Earthquake) {
                    reaction.shake(0.9);
                }
                if power == PowerKind::SandBlast {
                    let ahead = direction_of(fighters[player].facing);
                    let hands = place_of(fighters[player].spot, 900_000) + ahead * 0.6;
                    for distance in [0.0, 0.9, 1.8, 2.7] {
                        reaction.particles.smoke(hands + ahead * distance, SAND_DUST, 0.45 + distance * 0.18, 9);
                    }
                    reaction.particles.burst(
                        hands,
                        color_of(player),
                        Burst {
                            count: 120,
                            speed: 2.6,
                            gravity: 3.0,
                            radius: 0.022,
                            lifetime_seconds: 0.6,
                            push: ahead * 12.0,
                            ..default()
                        },
                    );
                    reaction.arena.shine(hands, color_of(player), 14.0);
                }
                if power == PowerKind::SunFlare {
                    let ahead = direction_of(fighters[player].facing);
                    let hands = place_of(fighters[player].spot, 1_160_000) + ahead * 0.8;
                    for (distance, reach) in [(0.0, 1.0), (1.1, 1.6), (2.2, 2.1)] {
                        reaction.effects.add(Shape::Ring { reach }, hands + ahead * distance, color_of(player), 0.45);
                    }
                    reaction.particles.burst(
                        hands,
                        color_of(player),
                        Burst {
                            count: 90,
                            speed: 7.0,
                            gravity: 0.0,
                            push: ahead * 13.0,
                            ..default()
                        },
                    );
                    reaction.arena.shine(hands, color_of(player), 30.0);
                }
            }
            FightEvent::PowerImpact { player, power, spot, height_um } => reaction.show_impact(power, place_of(spot, height_um), color_of(player)),
            FightEvent::ShadowStepped { from, to, player } => {
                for spot in [from, to] {
                    reaction.particles.smoke(place_of(spot, 700_000), LinearRgba::BLACK, 0.7, 16);
                    reaction.particles.burst(
                        place_of(spot, 900_000),
                        color_of(player),
                        Burst {
                            count: 24,
                            speed: 2.4,
                            gravity: -1.0,
                            ..default()
                        },
                    );
                }
            }
            FightEvent::Hit {
                attacker,
                source,
                damage_milli,
                spot,
                height_um,
                victim,
                zone,
                is_blocked,
                is_parried,
                is_blade,
                is_weapon_clash,
                ..
            } => {
                let place = place_of(spot, height_um);
                let place = place + toward_eye(place) * 0.25;
                let damage = damage_milli as f32 / 1000.0;
                if is_blocked || is_parried {
                    reaction.sounds.play(if is_parried {
                        Sound::Parry
                    } else if is_weapon_clash {
                        Sound::Clash
                    } else {
                        Sound::Block
                    });
                    let count = if is_parried {
                        60
                    } else if is_weapon_clash {
                        26
                    } else {
                        12
                    };
                    reaction.particles.burst(
                        place,
                        SPARKS,
                        Burst {
                            count,
                            speed: if is_parried { 5.5 } else { 3.2 },
                            radius: 0.02,
                            lifetime_seconds: 0.35,
                            ..default()
                        },
                    );
                    if is_parried {
                        reaction.effects.add(Shape::Ring { reach: 0.6 }, place, SPARKS, 0.25);
                    }
                    continue;
                }
                let push = direction_of(fighters[attacker].spot.heading_to(fighters[victim].spot).unwrap_or(fighters[attacker].facing));
                warriors.feel_hit(victim, zone, push);
                reaction.sounds.play(if damage >= 11.0 { Sound::HeavyHit } else { Sound::Hit });
                if is_blade {
                    reaction.sounds.play(Sound::Slash);
                }
                let color = color_of(attacker);
                reaction.show_wound(place, push, damage, is_blade, height_um);
                reaction.effects.add(Shape::Ring { reach: 0.16 + damage * 0.012 }, place, LinearRgba::WHITE, 0.14);
                reaction.particles.burst(
                    place,
                    color,
                    Burst {
                        count: 14 + damage as usize * 2,
                        speed: 2.0 + damage * 0.18,
                        push: push * damage * 0.3,
                        ..default()
                    },
                );
                if is_blade || matches!(source, HitSource::Weapon(_)) {
                    let tilt = reaction.particles.spread() * 0.7;
                    let shape = if matches!(source, HitSource::Weapon(Weapon::Claws)) {
                        Shape::ClawMarks { tilt }
                    } else {
                        Shape::Slash { tilt }
                    };
                    reaction.effects.add(shape, place, color, 0.16);
                }
                reaction.arena.shine(place, color, 5.0 + damage);
                let is_mine = attacker == session.local_player || victim == session.local_player;
                reaction.shake(damage * if is_mine { 0.045 } else { 0.015 });
            }
            FightEvent::ToolThrown { .. } => reaction.sounds.play(Sound::Toss),
            FightEvent::ToolExploded { spot, height_um, .. } => reaction.explode(place_of(spot, height_um), 1.5),
            FightEvent::Protected { player, protection } => {
                reaction.sounds.play(if protection == ProtectionKind::TigerRoar { Sound::Roar } else { Sound::Shield });
                if protection == ProtectionKind::TigerRoar {
                    reaction.shake(0.6);
                }
                let feet = place_of(fighters[player].spot, 0);
                show_ward_rising(protection, feet, color_of(player), reaction.effects, reaction.particles);
                reaction.arena.shine(feet + Vec3::Y, color_of(player), 16.0);
            }
            FightEvent::Reflected { spot, height_um, .. } | FightEvent::Absorbed { spot, height_um, .. } => {
                let place = place_of(spot, height_um);
                reaction.sounds.play(Sound::Reflect);
                reaction.effects.add(Shape::Ring { reach: 0.9 }, place, SPARKS, 0.3);
                reaction.particles.burst(
                    place,
                    SPARKS,
                    Burst {
                        count: 36,
                        speed: 4.5,
                        gravity: 0.0,
                        ..default()
                    },
                );
                reaction.arena.shine(place, SPARKS, 14.0);
            }
            FightEvent::PaidBack { player, attacker } => {
                let place = place_of(fighters[attacker].spot, fighters[attacker].height_um + 1_050_000);
                if fighters[player].name.protection() == ProtectionKind::BlastVest {
                    reaction.explode(place, 1.0);
                }
                let push = direction_of(fighters[player].spot.heading_to(fighters[attacker].spot).unwrap_or(fighters[player].facing));
                warriors.feel_hit(attacker, fight_core::HitZone::Body, push);
                reaction.sounds.play(Sound::Reflect);
                reaction.effects.add(Shape::Ring { reach: 0.7 }, place, color_of(player), 0.3);
                reaction.particles.burst(place, color_of(player), Burst { count: 26, ..default() });
            }
            FightEvent::Dodged { player } => {
                reaction.sounds.play(Sound::Dodge);
                reaction.particles.smoke(place_of(fighters[player].spot, 60_000), DUST, 0.3, 6);
            }
            FightEvent::DodgedPerfectly { player } => {
                reaction.sounds.play(Sound::Parry);
                let chest = place_of(fighters[player].spot, 1_000_000);
                reaction.effects.add(Shape::Ring { reach: 1.1 }, chest, LinearRgba::rgb(0.5, 0.9, 1.0), 0.35);
                reaction.arena.shine(chest, LinearRgba::rgb(0.5, 0.9, 1.0), 12.0);
            }
            FightEvent::Defeated { player } => {
                reaction.sounds.play(if own_team(player) { Sound::Defeat } else { Sound::Fall });
            }
            FightEvent::Thawed { player } => {
                reaction.particles.burst(
                    place_of(fighters[player].spot, 1_000_000),
                    ICE,
                    Burst {
                        count: 60,
                        speed: 3.6,
                        lifetime_seconds: 0.7,
                        ..default()
                    },
                );
                reaction.sounds.play(Sound::Ice);
            }
            FightEvent::HitTheGround { player } => {
                reaction.particles.smoke(place_of(fighters[player].spot, 80_000), DUST, 0.42, 14);
                reaction.sounds.play(Sound::Fall);
                reaction.shake(0.45);
            }
            FightEvent::FightStarted | FightEvent::MatchEnded { .. } | FightEvent::KnockedDown { .. } | FightEvent::GotUp { .. } => {}
        }
    }
    let shake = reaction.shake;
    view.shake(shake);
}

impl Reaction<'_> {
    fn shake(&mut self, strength: f32) {
        self.shake = self.shake.max(strength);
    }

    /// Dark drops fly on in the direction of the blow; heavy blows also splinter and raise dust.
    fn show_wound(&mut self, place: Vec3, push: Vec3, damage: f32, is_blade: bool, height_um: i32) {
        let strength = (damage / 20.0).min(1.0);
        self.particles.spray(
            place,
            if is_blade { BLOOD } else { LinearRgba::rgb(0.05, 0.004, 0.008) },
            Burst {
                count: 6 + (damage * if is_blade { 1.6 } else { 0.8 }) as usize,
                speed: 1.6 + strength * 1.6,
                radius: 0.02 + strength * 0.014,
                lifetime_seconds: 0.55,
                gravity: 9.0,
                upward: 1.1,
                push: push * (2.5 + strength * 5.0),
            },
        );
        if damage < HEAVY_DAMAGE {
            return;
        }
        let seed = self.particles.chance() * 100.0;
        self.effects.add(Shape::Splinters { push, seed, reach: 0.55 + strength * 0.6 }, place, LinearRgba::WHITE, 0.2);
        self.effects.add(Shape::Ring { reach: 0.5 + strength * 0.5 }, place, SPARKS, 0.22);
        if height_um < 1_400_000 {
            self.effects.add(Shape::FloorRing { reach: 0.8 + strength }, place.with_y(0.03), DUST, 0.35);
            self.particles.smoke(place.with_y(0.08), DUST, 0.35, 6);
        }
    }

    fn explode(&mut self, place: Vec3, reach: f32) {
        let floor = place.with_y(0.03);
        self.sounds.play(Sound::Explosion);
        self.shake(0.9);
        self.arena.shine(place, FIRE, 40.0);
        self.effects.add(Shape::Ring { reach }, place, LinearRgba::rgb(1.6, 1.0, 0.5), 0.22);
        self.effects.add(Shape::FloorRing { reach: reach * 1.3 }, floor, FIRE, 0.4);
        let seed = self.particles.chance() * 100.0;
        self.effects.add(Shape::Splinters { push: Vec3::ZERO, seed, reach: reach * 1.1 }, place, SPARKS, 0.25);
        self.particles.flame(place, FIRE, 0.5 * reach, 26);
        self.particles.smoke(place, LinearRgba::rgb(0.02, 0.016, 0.015), 0.55 * reach, 16);
        self.particles.burst(
            place,
            FIRE,
            Burst {
                count: 60,
                speed: 7.0,
                upward: 1.5,
                gravity: 8.0,
                radius: 0.035,
                ..default()
            },
        );
        self.throw_rocks(floor, 4);
    }

    fn show_impact(&mut self, power: PowerKind, place: Vec3, color: LinearRgba) {
        let floor = place.with_y(0.03);
        let chest = place.with_y(1.0);
        self.sounds.play(power_sound(power));
        self.shake(if power.is_super() { 0.8 } else { 0.5 });
        self.arena.shine(chest, color, 26.0);
        match power {
            PowerKind::LightningStrike | PowerKind::LightningStorm => {
                let seed = self.particles.chance() * 100.0;
                self.effects.add(Shape::Bolt { seed }, floor, color, 0.3);
                self.effects.add(Shape::FloorRing { reach: 1.5 }, floor, color, 0.35);
                self.particles.burst(
                    floor,
                    color,
                    Burst {
                        count: 46,
                        speed: 5.0,
                        upward: 1.2,
                        radius: 0.025,
                        ..default()
                    },
                );
                self.particles.smoke(floor, DUST, 0.3, 5);
            }
            PowerKind::TimeBomb | PowerKind::BombRain => self.explode(place.with_y(place.y.max(0.5)), 1.7),
            PowerKind::Sandstorm => {
                self.particles.smoke(floor + Vec3::Y * 0.5, SAND_DUST, 0.8, 14);
                let tilt = self.particles.spread();
                self.effects.add(Shape::Slash { tilt }, chest, color, 0.2);
                self.effects.add(Shape::FloorRing { reach: 1.8 }, floor, SAND, 0.4);
                self.particles.burst(
                    chest,
                    color,
                    Burst {
                        count: 50,
                        speed: 5.5,
                        gravity: 1.0,
                        radius: 0.022,
                        ..default()
                    },
                );
            }
            PowerKind::TigerPounce | PowerKind::TigerHunt => {
                let tilt = self.particles.spread();
                self.effects.add(Shape::ClawMarks { tilt }, chest, color, 0.28);
                self.effects.add(Shape::ClawMarks { tilt: -tilt - 0.4 }, chest, LinearRgba::WHITE, 0.2);
                self.particles.smoke(chest, LinearRgba::BLACK, 0.5, 8);
                self.particles.flame(chest, color, 0.3, 12);
            }
            PowerKind::CrimsonBloom | PowerKind::BloodDrain => {
                for petal in 0..7 {
                    let (sine, cosine) = (petal as f32 / 7.0 * TAU).sin_cos();
                    let shape = Shape::Splinters {
                        push: Vec3::new(cosine, 0.7, sine),
                        seed: petal as f32,
                        reach: 1.0,
                    };
                    self.effects.add(shape, floor + Vec3::Y * 0.2, BLOOD, 0.4);
                }
                self.effects.add(Shape::FloorRing { reach: 1.5 }, floor, BLOOD, 0.45);
                self.particles.burst(
                    floor,
                    color,
                    Burst {
                        count: 60,
                        speed: 2.6,
                        upward: 3.4,
                        gravity: 6.0,
                        ..default()
                    },
                );
            }
            PowerKind::IceTrail => self.grow_spikes(floor, 2, 0.6, 0.2),
            PowerKind::IceEruption => self.grow_spikes(floor, 14, 1.3, 0.8),
            PowerKind::FallingBoulders => {
                self.particles.burst(
                    place,
                    FIRE,
                    Burst {
                        count: 34,
                        speed: 4.4,
                        gravity: 7.0,
                        radius: 0.045,
                        ..default()
                    },
                );
                self.particles.smoke(floor, DUST, 0.5, 9);
                self.throw_rocks(place, 6);
            }
            PowerKind::SolarRain => {
                self.effects.add(Shape::Pillar { width: 0.34 }, floor, color, 0.35);
                self.effects.add(Shape::FloorRing { reach: 1.4 }, floor, color, 0.4);
                self.particles.burst(
                    floor,
                    color,
                    Burst {
                        count: 40,
                        speed: 4.0,
                        upward: 2.5,
                        gravity: 2.0,
                        ..default()
                    },
                );
            }
            PowerKind::TridentRain => {
                self.effects.add(Shape::Trident { from_height: 4.0 }, floor, color, 0.45);
                self.particles.burst(
                    floor,
                    color,
                    Burst {
                        count: 36,
                        speed: 4.0,
                        upward: 1.6,
                        ..default()
                    },
                );
            }
            PowerKind::VenomRain | PowerKind::PoisonCloud => {
                self.effects.add(Shape::Pillar { width: 0.12 }, floor, color, 0.3);
                self.particles.smoke(floor + Vec3::Y * 0.5, LinearRgba::rgb(0.05, 0.22, 0.01), 0.6, 12);
                self.particles.burst(
                    floor,
                    color,
                    Burst {
                        count: 30,
                        speed: 3.0,
                        upward: 2.0,
                        ..default()
                    },
                );
            }
            PowerKind::Maelstrom => {
                self.effects.add(Shape::FloorRing { reach: 2.0 }, floor, color, 0.45);
                self.particles.burst(
                    floor,
                    LinearRgba::rgb(0.6, 0.95, 0.95),
                    Burst {
                        count: 70,
                        speed: 3.0,
                        upward: 4.5,
                        gravity: 9.0,
                        ..default()
                    },
                );
            }
            PowerKind::ShadowClones | PowerKind::Eclipse | PowerKind::VoidPull => {
                self.particles.smoke(chest, LinearRgba::BLACK, 0.8, 14);
                self.effects.add(Shape::Ring { reach: 1.3 }, chest, color, 0.35);
                let tilt = self.particles.spread();
                self.effects.add(Shape::Slash { tilt }, chest, color, 0.22);
            }
            PowerKind::BlossomRing | PowerKind::PetalStorm => {
                let seed = self.particles.chance() * 100.0;
                let reach = if power == PowerKind::BlossomRing { 2.6 } else { 1.5 };
                self.effects.add(Shape::Petals { seed, reach }, chest, color, 0.75);
                self.effects.add(Shape::FloorRing { reach }, floor, color, 0.5);
                let tilt = self.particles.spread();
                self.effects.add(Shape::Slash { tilt }, chest, color, 0.2);
            }
            PowerKind::WarDrum | PowerKind::ThunderDrums => {
                let reach = if power == PowerKind::WarDrum { 3.3 } else { 1.9 };
                for (share, seconds) in [(1.0, 0.42), (0.72, 0.34), (0.45, 0.26)] {
                    self.effects.add(Shape::FloorRing { reach: reach * share }, floor, color, seconds);
                }
                self.effects.add(Shape::Ring { reach: 1.1 }, chest, color, 0.25);
                for side in 0..8 {
                    let (sine, cosine) = (side as f32 / 8.0 * TAU).sin_cos();
                    self.particles.smoke(floor + Vec3::new(cosine, 0.08, sine) * reach * 0.6, DUST, 0.35, 2);
                }
            }
            PowerKind::FallingStar | PowerKind::MeteorShower => {
                if power == PowerKind::MeteorShower {
                    let from = Vec3::new(self.particles.spread() * 2.0, 6.0, self.particles.spread() * 2.0);
                    self.effects.add(Shape::Star { from }, floor, color, 0.28);
                }
                let seed = self.particles.chance() * 100.0;
                self.effects.add(Shape::Splinters { push: Vec3::Y, seed, reach: 1.5 }, floor, color, 0.35);
                self.effects.add(Shape::Cracks { seed, reach: 1.1 }, floor, color, 0.9);
                self.effects.add(Shape::FloorRing { reach: 1.7 }, floor, color, 0.45);
                self.particles.flame(floor + Vec3::Y * 0.2, color, 0.4, 16);
                self.particles.burst(
                    floor,
                    color,
                    Burst {
                        count: 60,
                        speed: 5.5,
                        upward: 2.6,
                        gravity: 6.0,
                        ..default()
                    },
                );
                self.particles.smoke(floor, DUST, 0.5, 8);
            }
            PowerKind::IronCage => {
                self.effects.add(Shape::Ring { reach: 0.9 }, chest, SPARKS, 0.25);
                self.particles.burst(
                    chest,
                    SPARKS,
                    Burst {
                        count: 44,
                        speed: 5.0,
                        ..default()
                    },
                );
            }
            PowerKind::CrowFlock | PowerKind::CrowStorm => {
                let seed = self.particles.chance() * 100.0;
                self.effects.add(Shape::Crows { seed }, chest, color, 0.5);
                self.particles.smoke(chest, LinearRgba::BLACK, 0.45, 7);
                let tilt = self.particles.spread();
                self.effects.add(Shape::ClawMarks { tilt }, chest, color, 0.2);
            }
            PowerKind::Earthquake => {
                let seed = self.particles.chance() * 100.0;
                self.effects.add(Shape::Cracks { seed, reach: 2.3 }, floor, color, 1.1);
                self.effects.add(Shape::FloorRing { reach: 2.6 }, floor, DUST, 0.5);
                self.particles.smoke(floor + Vec3::Y * 0.1, DUST, 0.7, 16);
                self.throw_rocks(floor, 9);
            }
            PowerKind::WishingFire | PowerKind::FlameWave => {
                self.effects.add(Shape::Pillar { width: 0.3 }, floor, color, 0.3);
                self.effects.add(Shape::FloorRing { reach: 1.5 }, floor, color, 0.4);
                self.particles.flame(floor + Vec3::Y * 0.4, color, 0.5, 26);
                self.particles.flame(chest, FIRE, 0.35, 10);
            }
            PowerKind::SnakePit | PowerKind::VenomSpit => {
                for _ in 0..2 {
                    let (sine, cosine) = (self.particles.chance() * TAU).sin_cos();
                    let root = floor + Vec3::new(cosine, 0.0, sine) * 1.15;
                    self.effects.add(Shape::Snake { root }, chest, color, 0.42);
                }
                self.particles.smoke(floor + Vec3::Y * 0.4, LinearRgba::rgb(0.03, 0.16, 0.02), 0.5, 7);
            }
            PowerKind::MoonArc | PowerKind::MoonFall => {
                let turn = self.particles.chance() * TAU;
                self.effects.add(Shape::Moon { reach: 0.95, turn }, chest, color, 0.35);
                self.effects.add(Shape::Pillar { width: 0.2 }, floor, color, 0.3);
                self.effects.add(Shape::FloorRing { reach: 1.5 }, floor, color, 0.4);
            }
            PowerKind::SpiritPalm | PowerKind::ThousandPalms => {
                let tilt = self.particles.spread() * 0.7;
                let aside = Vec3::new(self.particles.spread(), self.particles.spread(), self.particles.spread()) * 0.3;
                self.effects.add(Shape::Palm { reach: 0.62, tilt }, chest + aside, color, 0.24);
                self.effects.add(Shape::Ring { reach: 0.7 }, chest + aside, color, 0.22);
            }
            _ => {
                let tilt = self.particles.spread();
                self.effects.add(Shape::Slash { tilt }, chest, color, 0.2);
                self.effects.add(Shape::Ring { reach: 0.9 }, chest, color, 0.3);
                self.particles.burst(
                    chest,
                    color,
                    Burst {
                        count: 40,
                        speed: 5.0,
                        ..default()
                    },
                );
            }
        }
    }

    fn grow_spikes(&mut self, floor: Vec3, count: usize, tallest: f32, spread: f32) {
        for _ in 0..count {
            let offset = Vec3::new(self.particles.spread(), 0.0, self.particles.spread()) * spread;
            let shape = Shape::Spike {
                height: tallest * (0.5 + self.particles.chance() * 0.6),
                tilt: Vec3::new(self.particles.spread(), 0.0, self.particles.spread()) * 0.4,
            };
            self.effects.add(shape, floor + offset, ICE, 1.3);
        }
        self.particles.burst(
            floor,
            ICE,
            Burst {
                count: 8 + count * 2,
                speed: 2.4,
                upward: 1.4,
                radius: 0.025,
                ..default()
            },
        );
    }

    fn throw_rocks(&mut self, place: Vec3, count: usize) {
        for _ in 0..count {
            let velocity = Vec3::new(self.particles.spread() * 2.2, 2.6 + self.particles.chance() * 1.8, self.particles.spread() * 2.2);
            let shape = Shape::Rock {
                velocity,
                radius: 0.05 + self.particles.chance() * 0.07,
            };
            self.effects.add(shape, place, FIRE, 0.9);
        }
    }
}

fn show_fighter_states(time: Res<Time>, room: Res<FightRoom>, warriors: Res<WarriorStage>, mut arena: ResMut<ArenaStage>, mut particles: ResMut<Particles>) {
    let Some(session) = room.session.as_ref().filter(|session| !session.is_paused) else {
        arena.wanted_darkness = 0.0;
        return;
    };
    let mut darkness = 0.0f32;
    let super_darkness = if session.after.is_team_fight() { 0.3 } else { 0.72 };
    let puffs = usize::from(particles.chance() < time.delta_secs() * 60.0);
    for (slot, fighter) in session.after.fighters().iter().enumerate() {
        let Some(points) = warriors.frames[slot].as_ref().map(|frame| frame.points) else {
            continue;
        };
        let color = warriors.color_of(slot);
        let hands = (points.hands[0] + points.hands[1]) / 2.0;
        let is_charging_up = fighter.state_centiticks < if fighter.state == FighterState::Super {
                SUPER_CHARGE_CENTITICKS
            } else {
                CAST_CHARGE_CENTITICKS
            };
        match fighter.state {
            FighterState::Super => {
                darkness = darkness.max(super_darkness);
                if is_charging_up {
                    particles.burst(
                        hands,
                        color,
                        Burst {
                            count: puffs * 6,
                            speed: 1.8,
                            gravity: -1.5,
                            lifetime_seconds: 0.35,
                            ..default()
                        },
                    );
                    let around = Vec3::new(particles.spread() * 0.5, particles.chance() * 0.4, particles.spread() * 0.5);
                    particles.flame(points.hips.with_y(0.0) + around, color, 0.22, puffs * 2);
                    arena.shine(hands, color, 20.0);
                }
            }
            FighterState::Cast => {
                darkness = darkness.max(super_darkness * 0.55);
                if is_charging_up {
                    particles.burst(
                        hands,
                        color,
                        Burst {
                            count: puffs * 3,
                            speed: 0.9,
                            gravity: -1.5,
                            lifetime_seconds: 0.3,
                            ..default()
                        },
                    );
                    arena.shine(hands, color, 7.0);
                }
            }
            FighterState::Charging => particles.smoke(points.hips.with_y(0.05), DUST, 0.4, puffs * 2),
            _ => {}
        }
        let random_joint = [
            points.head,
            points.chest,
            points.hips,
            points.hands[0],
            points.hands[1],
            points.feet[0],
            points.feet[1],
        ][(particles.chance() * 6.99) as usize];
        if fighter.burning_centiticks > 0 {
            particles.flame(random_joint, FIRE, 0.15, puffs);
        }
        if fighter.poisoned_centiticks > 0 {
            particles.smoke(random_joint, LinearRgba::rgb(0.05, 0.25, 0.01), 0.16, puffs);
        }
        if fighter.bleeding_centiticks > 0 {
            let drops = usize::from(particles.chance() < 0.45) * puffs;
            particles.spray(
                random_joint,
                BLOOD,
                Burst {
                    count: drops,
                    speed: 0.5,
                    radius: 0.022,
                    lifetime_seconds: 0.6,
                    gravity: 9.0,
                    ..default()
                },
            );
        }
        if fighter.slowed_centiticks > 0 {
            let foot = points.feet[usize::from(particles.chance() > 0.5)].with_y(0.1);
            let grains = usize::from(particles.chance() < 0.5) * puffs;
            particles.smoke(foot, SAND_DUST, 0.22, grains);
        }
        if fighter.empowered_centiticks > 0 {
            let hand = usize::from(particles.chance() > 0.5);
            particles.flame(points.hands[hand], SPARKS, 0.13, puffs);
        }
        if fighter.limping_centiticks > 0 {
            let grains = usize::from(particles.chance() < 0.1);
            particles.smoke(points.feet[0].with_y(0.04), DUST, 0.14, grains);
        }
    }
    arena.wanted_darkness = darkness;
}

fn draw_effects(
    time: Res<Time>,
    room: Res<FightRoom>,
    mut effects: ResMut<Effects>,
    mut particles: ResMut<Particles>,
    mut arena: ResMut<ArenaStage>,
    mut canvas: ResMut<Canvas>,
    warriors: Res<WarriorStage>,
) {
    if !room.is_paused() {
        let speed = if room.session.as_ref().is_some_and(|session| session.after.is_in_slow_motion()) {
            0.35
        } else {
            1.0
        };
        let seconds = time.delta_secs() * speed;
        particles.advance(seconds);
        for lingering in &mut effects.lingering {
            lingering.age_seconds += seconds;
            if let Shape::Rock { velocity, .. } = &mut lingering.shape {
                velocity.y -= 9.8 * seconds;
                lingering.place += *velocity * seconds;
            }
        }
        effects.lingering.retain(|lingering| lingering.age_seconds < lingering.lifetime_seconds);
        if let Some(session) = &room.session {
            let fighters = session.after.fighters();
            let puffs = usize::from(particles.chance() < seconds * 60.0);
            for power in session.after.powers() {
                let hand = warriors.frames[power.caster].as_ref().map_or_else(|| place_of(power.spot, 1_160_000), |frame| frame.points.hands[0]);
                let scene = PowerScene {
                    power,
                    hand,
                    target: &fighters[power.target],
                    color: warriors.color_of(power.caster),
                    puffs,
                };
                scene.draw(&mut canvas, &mut particles, &mut arena);
            }
            let ahead_seconds = (session.share - 1.0) / 60.0;
            for tool in session.after.flying_tools() {
                draw_tool(tool, ahead_seconds, warriors.color_of(tool.owner), &mut canvas, &mut particles, &mut arena, puffs);
            }
            for fighter in fighters {
                if let (Some(protection), Some(frame)) = (&fighter.protection, &warriors.frames[fighter.player]) {
                    draw_ward(
                        protection,
                        frame.points.hips,
                        warriors.color_of(fighter.player),
                        time.elapsed_secs(),
                        &mut canvas,
                        &mut particles,
                        &mut arena,
                        puffs,
                    );
                }
            }
        }
    }
    for lingering in &effects.lingering {
        lingering.draw(&mut canvas);
    }
    particles.draw(&mut canvas);
}

struct PowerScene<'a> {
    power: &'a ActivePower,
    hand: Vec3,
    target: &'a Fighter,
    color: LinearRgba,
    puffs: usize,
}

impl PowerScene<'_> {
fn draw(&self, canvas: &mut Canvas, particles: &mut Particles, arena: &mut ArenaStage) {
    let Self {
        power,
        hand,
        target,
        color,
        puffs,
    } = *self;
    let place = place_of(power.spot, power.height_um);
    let ahead = direction_of(power.heading);
    let across = ahead.cross(Vec3::Y);
    let age = seconds_of(power.age_centiticks);
    let floor = place.with_y(0.0);
    match power.kind {
        PowerKind::Fireball => {
            let flicker = 1.0 + (age * 43.0).sin() * 0.08;
            canvas.disc(place, 0.42 * flicker, light(color, 0.7));
            canvas.disc(place, 0.2 * flicker, light(LinearRgba::rgb(1.6, 1.1, 0.5), 1.0));
            particles.flame(place, color, 0.24, puffs * 3);
            arena.shine(place, color, 14.0);
        }
        PowerKind::FireBeam => {
            let strength = ((1.35 - age) * 4.0).clamp(0.0, 1.0);
            let way = place_of(target.spot, 0) - floor;
            let along = way.dot(ahead);
            let is_in_the_way = target.can_be_hit() && metres(target.height_um) < 1.0 && along > 0.0 && (way - ahead * along).length() < 0.7;
            let gap = if is_in_the_way { along + 0.1 } else { metres(BEAM_LENGTH_UM) };
            let end = place + ahead * gap.min(age * 26.0);
            for (width, shade, brightness) in [
                (0.42, color, 0.6),
                (0.24, LinearRgba::rgb(1.5, 0.7, 0.2), 0.9),
                (0.11, LinearRgba::rgb(2.0, 1.8, 1.4), 1.0),
            ] {
                let width = width * strength * (1.0 + (age * 60.0).sin() * 0.08);
                canvas.streak(place, end, width, light(shade, brightness * strength));
            }
            canvas.disc(place, 0.5 * strength, light(color, 1.0));
            canvas.disc(end, 0.6 * strength, light(color, 1.0));
            particles.burst(
                end,
                color,
                Burst {
                    count: puffs * 4,
                    speed: 4.0,
                    gravity: 0.0,
                    ..default()
                },
            );
            arena.shine(end, color, 34.0 * strength);
        }
        PowerKind::LightningStrike => {
            particles.burst(
                floor,
                color,
                Burst {
                    count: puffs * 3,
                    speed: 1.6,
                    upward: 2.0,
                    radius: 0.02,
                    lifetime_seconds: 0.3,
                    ..default()
                },
            );
            canvas.disc(floor + Vec3::Y * 0.05, 0.5, light(color, 0.35 + (age * 50.0).sin() * 0.15));
        }
        PowerKind::Shockwave => {
            particles.smoke(floor + Vec3::Y * 0.1, DUST, 0.5, puffs * 3);
            particles.burst(
                floor,
                color,
                Burst {
                    count: puffs * 7,
                    speed: 2.4,
                    upward: 3.4,
                    gravity: 9.0,
                    radius: 0.05,
                    ..default()
                },
            );
            for aside in [-0.45, 0.0, 0.45] {
                let foot = floor + across * aside;
                canvas.streak(foot, foot + Vec3::Y * (0.75 - aside.abs() * 0.5), 0.3, light(color, 0.45));
            }
            arena.shine(floor + Vec3::Y * 0.4, color, 16.0);
        }
        PowerKind::FallingBoulders if power.fall_um_per_s > 0 => {
            let radius = if power.is_last_boulder { 0.62 } else { 0.36 };
            canvas.streak(place + Vec3::Y * radius * 3.4, place, radius * 1.1, light(FIRE, 0.4));
            canvas.disc(place, radius * 1.45, light(FIRE, 0.7));
            canvas.disc(place, radius * 1.3, paint(LinearRgba::rgb(0.012, 0.006, 0.004), 1.0));
            particles.flame(place, FIRE, radius * 0.7, puffs * 2);
            arena.shine(place, FIRE, 14.0);
        }
        PowerKind::WindBlade => {
            let blade: Vec<_> = (0..=14)
                .map(|step| {
                    let angle = (step as f32 / 14.0 - 0.5) * 2.5;
                    let point = place + ahead * (angle.cos() * 0.55 - 0.3) + across * angle.sin() * 0.45 + Vec3::Y * angle.sin() * 0.6;
                    (point, 0.1 * angle.cos().max(0.05), light(LinearRgba::rgb(0.8, 1.0, 0.93), 0.95))
                })
                .collect();
            canvas.ribbon(&blade);
            particles.smoke(place, color, 0.2, puffs);
            arena.shine(place, color, 9.0);
        }
        PowerKind::Tornado => {
            for ring in 0..16 {
                let height = ring as f32 * 0.17;
                let reach = 0.2 + height * 0.27;
                let loop_points: Vec<_> = (0..=18)
                    .map(|step| {
                        let angle = step as f32 / 18.0 * TAU + age * 15.0 + ring as f32 * 0.8;
                        let spoke = Vec3::new(angle.cos(), 0.0, angle.sin());
                        let front = 0.35 + 0.65 * (spoke.dot((canvas.eye - floor).with_y(0.0).normalize_or_zero()) * 0.5 + 0.5);
                        let sway = (age * 5.0 + height * 2.0).sin() * 0.08;
                        (
                            floor + Vec3::new(angle.cos() * reach + sway, height, angle.sin() * reach),
                            0.05,
                            light(color, 0.32 * front),
                        )
                    })
                    .collect();
                canvas.ribbon(&loop_points);
            }
            particles.smoke(floor, DUST, 0.5, puffs * 2);
            arena.shine(floor + Vec3::Y, color, 9.0);
        }
        PowerKind::PoisonCloud => {
            let fade = (age * 4.0).min(1.0) * ((3.25 - age) * 2.0).clamp(0.0, 1.0);
            for puff in 0..11 {
                let turn = puff as f32 * 2.4 + age * 0.5;
                let offset = Vec3::new(turn.cos() * 0.62, 0.35 + (puff as f32 * 1.7 + age).sin().abs() * 0.75, turn.sin() * 0.4);
                canvas.disc(floor + offset, 0.52, paint(LinearRgba::rgb(0.05, 0.26, 0.015), 0.2 * fade));
            }
            particles.burst(
                floor + Vec3::Y * 0.4,
                color,
                Burst {
                    count: puffs,
                    speed: 0.8,
                    gravity: -0.8,
                    radius: 0.02,
                    lifetime_seconds: 0.9,
                    ..default()
                },
            );
            arena.shine(floor + Vec3::Y * 0.6, color, 5.0 * fade);
        }
        PowerKind::SpiritTrident => {
            draw_trident(canvas, place, ahead, color, 1.0);
            particles.burst(
                place,
                color,
                Burst {
                    count: puffs * 2,
                    speed: 0.7,
                    gravity: 0.0,
                    radius: 0.02,
                    ..default()
                },
            );
            arena.shine(place, color, 11.0);
        }
        PowerKind::TideWave => {
            for crest in 0..7 {
                let back = crest as f32 * 0.13;
                let height = 0.85 * (1.0 - crest as f32 / 8.0);
                let foot = floor - ahead * back;
                let bend = ahead * 0.22 * height;
                let tint = if crest == 0 { LinearRgba::rgb(0.7, 1.0, 1.0) } else { color };
                let crest_line: Vec<_> = (-4..=4)
                    .map(|step| {
                        let share = step as f32 / 4.0;
                        let lower = 1.0 - share * share * 0.55;
                        (foot + across * share * 0.95 + Vec3::Y * height * lower + bend * lower, 0.09, light(tint, 0.5))
                    })
                    .collect();
                canvas.ribbon(&crest_line);
                for share in [-0.7f32, -0.35, 0.0, 0.35, 0.7] {
                    let root = foot + across * share * 0.95;
                    let lower = 1.0 - share * share * 0.55;
                    canvas.ribbon(&[
                        (root, 0.2, light(tint, 0.16)),
                        (root + Vec3::Y * height * 0.6 * lower - bend * 0.3, 0.17, light(tint, 0.22)),
                        (root + Vec3::Y * height * lower + bend, 0.08, light(tint, 0.3)),
                    ]);
                }
            }
            particles.burst(
                floor + Vec3::Y * 0.7,
                LinearRgba::rgb(0.6, 0.95, 0.95),
                Burst {
                    count: puffs * 5,
                    speed: 1.5,
                    upward: 1.6,
                    gravity: 9.0,
                    radius: 0.025,
                    ..default()
                },
            );
            arena.shine(floor + Vec3::Y * 0.5, color, 11.0);
        }
        PowerKind::VoidPull => {
            let target = place_of(target.spot, target.height_um) + Vec3::Y * 1.1;
            let hand = floor + ahead * 0.5 + Vec3::Y * 1.15;
            for strand in 0..5 {
                let points: Vec<_> = (0..=12)
                    .map(|step| {
                        let share = step as f32 / 12.0;
                        let wave = (share * 9.0 - age * 24.0 + strand as f32 * 1.3).sin() * 0.13 * (share * std::f32::consts::PI).sin();
                        (hand.lerp(target, share) + Vec3::Y * wave + across * wave * 0.6, 0.035, light(color, 0.8))
                    })
                    .collect();
                canvas.ribbon(&points);
            }
            canvas.disc(hand, 0.34, light(color, 0.8));
            canvas.disc(hand, 0.24, paint(LinearRgba::BLACK, 1.0));
        }
        PowerKind::Eclipse => {
            let sun = place_of(target.spot, 2_900_000);
            canvas.disc(sun, 1.35, light(color, 0.8));
            canvas.disc(sun, 0.8, light(LinearRgba::rgb(1.3, 0.5, 0.2), 0.8));
            canvas.disc(sun, 0.86, paint(LinearRgba::BLACK, 1.0));
            arena.shine(sun, color, 16.0);
        }
        PowerKind::IronStorm | PowerKind::IronCharge => arena.shine(floor + Vec3::Y, SPARKS, 6.0),
        PowerKind::SandBlast => {
            let front = floor + Vec3::Y * 0.9 + ahead * (age * 11.0).min(3.6);
            particles.smoke(front, SAND_DUST, 0.55, puffs * 3);
        }
        PowerKind::Sandstorm => {
            let eye = place_of(target.spot, 0);
            for ring in 0..9 {
                let height = ring as f32 * 0.26 + 0.1;
                let reach = 1.15 + height * 0.16;
                let swirl: Vec<_> = (0..=14)
                    .map(|step| {
                        let share = step as f32 / 14.0;
                        let (sine, cosine) = (share * 4.4 + age * 10.0 + ring as f32 * 1.3).sin_cos();
                        let width = 0.11 * (share * std::f32::consts::PI).sin();
                        (eye + Vec3::new(cosine * reach, height, sine * reach), width, light(SAND, 0.55))
                    })
                    .collect();
                canvas.ribbon(&swirl);
            }
            let (sine, cosine) = (age * 9.0).sin_cos();
            particles.smoke(eye + Vec3::new(cosine, 0.3, sine), SAND_DUST, 0.5, puffs * 2);
            arena.shine(eye + Vec3::Y, color, 7.0);
        }
        PowerKind::TigerPounce => {
            let head = floor + Vec3::Y * 1.15 + ahead * 0.55;
            for side in [-1.0, 1.0] {
                for claw in 0..3 {
                    let tip = head + across * side * (0.22 + claw as f32 * 0.11) - Vec3::Y * 0.15;
                    canvas.ribbon(&[(tip - ahead * 1.3 + Vec3::Y * 0.25, 0.0, light(color, 0.0)), (tip - ahead * 0.3, 0.045, light(color, 0.8)), (tip + ahead * 0.25, 0.0, light(LinearRgba::WHITE, 1.0))]);
                }
            }
            particles.flame(head, color, 0.2, puffs * 2);
            arena.shine(head, color, 11.0);
        }
        PowerKind::TigerHunt => arena.shine(floor + Vec3::Y, color, 9.0),
        PowerKind::BloodDrain => {
            for strand in 0..6 {
                let points: Vec<_> = (0..=14)
                    .map(|step| {
                        let share = step as f32 / 14.0;
                        let bulge = (share * std::f32::consts::PI).sin();
                        let wave = (share * 8.0 + age * 20.0 + strand as f32 * 1.05).sin() * 0.16 * bulge;
                        let turn = (strand as f32 * 1.05 + age * 3.0).sin_cos();
                        let point = hand.lerp(place, share) + Vec3::Y * (wave + turn.0 * 0.12 * bulge) + across * (wave * 0.6 + turn.1 * 0.12 * bulge);
                        (point, 0.03 + 0.012 * bulge, light(if strand % 2 == 0 { BLOOD } else { color }, 1.0))
                    })
                    .collect();
                canvas.ribbon(&points);
            }
            for drop in 0..5 {
                let share = 1.0 - (age * 2.2 + drop as f32 * 0.2).fract();
                canvas.disc(hand.lerp(place, share), 0.09, light(BLOOD, 1.2));
            }
            canvas.disc(hand, 0.3, light(color, 0.9));
            canvas.disc(place, 0.4, light(BLOOD, 0.7));
            arena.shine(hand, color, 12.0);
        }
        PowerKind::CrimsonBloom => {
            let ground = place_of(target.spot, 40_000);
            canvas.floor_ring(ground, 1.2 + (age * 8.0).sin() * 0.06, 0.09, light(BLOOD, 0.9));
            arena.shine(ground + Vec3::Y * 0.5, color, 9.0);
        }
        PowerKind::TimeBomb => {
            let blink = (age * (6.0 + age * 14.0) * TAU * 0.5).sin() > 0.0;
            let bomb_place = if power.has_hit {
                floor + Vec3::Y * 0.15
            } else {
                place + (canvas.eye - place).normalize_or_zero() * 0.4
            };
            draw_bomb(canvas, bomb_place, 0.13, age, blink);
            particles.burst(
                bomb_place + Vec3::Y * 0.2,
                SPARKS,
                Burst {
                    count: puffs * 2,
                    speed: 1.4,
                    radius: 0.014,
                    lifetime_seconds: 0.25,
                    ..default()
                },
            );
            canvas.floor_ring(floor + Vec3::Y * 0.035, 1.7, 0.05, light(FIRE, if blink { 1.0 } else { 0.4 }));
            arena.shine(bomb_place, FIRE, if blink { 10.0 } else { 4.0 });
        }
        PowerKind::BombRain => {
            let sky = place_of(target.spot, 3_600_000);
            for bomb in 0..3 {
                let fall = (age * 3.0 + bomb as f32 * 0.33).fract();
                let (sine, cosine) = (bomb as f32 * 2.1 + (age * 3.0 + bomb as f32 * 0.33).floor() * 1.9).sin_cos();
                let bomb_place = sky + Vec3::new(cosine * 0.7, -3.4 * fall * fall, sine * 0.7);
                canvas.streak(bomb_place + Vec3::Y * 0.5, bomb_place, 0.05, light(FIRE, 0.6));
                draw_bomb(canvas, bomb_place, 0.13, age, fall > 0.7);
            }
        }
        PowerKind::PetalStorm => {
            let eye = place_of(target.spot, 0);
            for petal in 0..46 {
                let share = petal as f32 / 46.0;
                let (sine, cosine) = (share * TAU * 5.0 + age * (5.0 + share * 3.0)).sin_cos();
                let reach = 0.85 + 0.35 * (petal as f32 * 2.3).sin();
                let petal_place = eye + Vec3::new(cosine * reach, 0.15 + share * 2.1, sine * reach);
                draw_petal(canvas, petal_place, age * 7.0 + petal as f32, 0.085, color, 0.9);
            }
            arena.shine(eye + Vec3::Y, color, 9.0);
        }
        PowerKind::FallingStar => {
            let share = (age / (STAR_FALLS_MS as f32 / 1000.0)).min(1.0);
            canvas.floor_ring(floor + Vec3::Y * 0.035, 1.25, 0.05, light(color, 0.35 + share * 0.9));
            canvas.floor_ring(floor + Vec3::Y * 0.035, 1.25 * (1.0 - share).max(0.05), 0.035, light(color, 0.9));
            let sky = floor + Vec3::new(1.6, 7.5, -1.2);
            let star = sky.lerp(floor, share * share);
            canvas.ribbon(&[(star + (sky - floor).normalize() * 1.9 * share, 0.0, light(color, 0.0)), (star, 0.2, light(color, 0.9))]);
            draw_star(canvas, star, 0.5, age * 5.0, color, 1.0);
            arena.shine(star, color, 22.0 * share);
        }
        PowerKind::MeteorShower => {
            let sky = place_of(target.spot, 3_200_000);
            for star in 0..6 {
                let (sine, cosine) = (star as f32 * 1.05 + age * 0.8).sin_cos();
                draw_star(canvas, sky + Vec3::new(cosine * 1.5, sine * 0.3, sine * 1.5), 0.16, age * 4.0 + star as f32, color, 0.8);
            }
        }
        PowerKind::Shackle => {
            draw_chain(canvas, hand, place, 0.12, color);
            for cuff in [-1.0f32, 1.0] {
                let middle = place + across * cuff * 0.1;
                let ring: Vec<_> = (0..=14)
                    .map(|step| {
                        let (sine, cosine) = (step as f32 / 14.0 * TAU).sin_cos();
                        (middle + (canvas.right * cosine + canvas.up * sine) * 0.095, 0.026, paint(LinearRgba::rgb(0.01, 0.01, 0.012), 1.0))
                    })
                    .collect();
                canvas.ribbon(&ring);
            }
            canvas.disc(place, 0.34, light(color, 0.5));
            particles.burst(place, SPARKS, Burst { count: puffs, speed: 1.2, radius: 0.014, lifetime_seconds: 0.25, ..default() });
            arena.shine(place, color, 7.0);
        }
        PowerKind::IronCage => {
            let eye = place_of(target.spot, 0);
            draw_cage(canvas, eye, 0.95, (age * 5.0).min(1.0), color, 1.0);
            arena.shine(eye + Vec3::Y, SPARKS, 6.0);
        }
        PowerKind::CrowFlock => {
            for crow in 0..9 {
                let phase = crow as f32 * 2.1;
                let offset = across * (phase + age * 3.0).sin() * 0.42 + Vec3::Y * (phase * 1.7 + age * 4.0).sin() * 0.34 - ahead * (crow as f32 * 0.11);
                draw_crow(canvas, place + offset, ahead, age * 24.0 + phase, 0.25, color, 1.0);
            }
            particles.smoke(place, LinearRgba::BLACK, 0.2, puffs);
            arena.shine(place, color, 7.0);
        }
        PowerKind::CrowStorm => {
            let eye = place_of(target.spot, 0);
            for crow in 0..18 {
                let turn = age * 5.5 + crow as f32 * TAU / 18.0;
                let (sine, cosine) = turn.sin_cos();
                let reach = 1.05 + 0.3 * (crow as f32 * 1.9).sin();
                let way = Vec3::new(-sine, 0.0, cosine);
                let perch = eye + Vec3::new(cosine * reach, 0.5 + 1.5 * (crow as f32 * 0.37).fract(), sine * reach);
                draw_crow(canvas, perch, way, age * 26.0 + crow as f32, 0.27, color, 1.0);
            }
            arena.shine(eye + Vec3::Y, color, 8.0);
        }
        PowerKind::Stampede => {
            let head = floor + Vec3::Y * 1.05 + ahead * 0.5;
            for side in [-1.0, 1.0] {
                let root = head + across * side * 0.3 - Vec3::Y * 0.1;
                for (width, shade) in [(0.14, light(color, 0.5)), (0.065, light(LinearRgba::rgb(1.3, 1.25, 1.0), 0.8))] {
                    canvas.ribbon(&[(root, width, shade), (root + ahead * 0.5 + across * side * 0.16 - Vec3::Y * 0.1, width * 0.7, shade), (root + ahead * 0.85 + Vec3::Y * 0.22, 0.0, shade)]);
                }
            }
            particles.smoke(floor + Vec3::Y * 0.15, DUST, 0.6, puffs * 4);
            arena.shine(head, color, 8.0);
        }
        PowerKind::FlameWave => {
            for tongue in -4..=4 {
                let share = tongue as f32 / 4.0;
                let root = floor + across * share * 1.05 - ahead * share * share * 0.35;
                let height = (0.95 - share * share * 0.35) * (1.0 + 0.2 * (age * 31.0 + tongue as f32 * 1.9).sin());
                let bend = ahead * 0.3 + across * (age * 17.0 + tongue as f32).sin() * 0.08;
                for (width, shade) in [(0.26, light(color, 0.5)), (0.13, light(FIRE, 0.9)), (0.05, light(LinearRgba::rgb(1.6, 1.2, 0.6), 0.9))] {
                    canvas.ribbon(&[(root, width, shade), (root + Vec3::Y * height * 0.55 - bend * 0.3, width * 0.8, shade), (root + Vec3::Y * height + bend, 0.0, shade)]);
                }
                particles.flame(root + Vec3::Y * 0.2, color, 0.14, usize::from(tongue % 2 == 0) * puffs);
            }
            arena.shine(floor + Vec3::Y * 0.5, color, 18.0);
        }
        PowerKind::WishingFire => {
            let eye = place_of(target.spot, 0);
            let spirit = eye + Vec3::Y * 3.0;
            let tail: Vec<_> = (0..=12)
                .map(|step| {
                    let share = step as f32 / 12.0;
                    let sway = (share * 6.0 - age * 6.0).sin() * 0.3 * (1.0 - share);
                    (eye + Vec3::Y * (0.2 + share * 2.6) + canvas.right * sway, 0.06 + share * 0.34, light(color, 0.2 + share * 0.3))
                })
                .collect();
            canvas.ribbon(&tail);
            canvas.disc(spirit, 0.75, light(color, 0.6));
            canvas.disc(spirit + Vec3::Y * 0.1, 0.3, paint(LinearRgba::rgb(0.004, 0.012, 0.03), 1.0));
            for eye_side in [-0.09, 0.09] {
                canvas.disc(spirit + canvas.right * eye_side + canvas.up * 0.15, 0.05, light(LinearRgba::rgb(1.6, 1.4, 0.7), 1.2));
            }
            particles.flame(eye, color, 0.4, puffs * 2);
            arena.shine(spirit, color, 14.0);
        }
        PowerKind::VenomSpit => {
            draw_snake(canvas, place - ahead * 1.1 - Vec3::Y * 0.1, place + ahead * 0.15, age * 24.0, color, 0.9);
            canvas.disc(place, 0.26, light(color, 0.9));
            canvas.disc(place, 0.12, light(LinearRgba::rgb(0.9, 1.5, 0.7), 1.0));
            particles.spray(place, color, Burst { count: puffs * 2, speed: 0.8, gravity: 7.0, radius: 0.03, lifetime_seconds: 0.5, ..default() });
            arena.shine(place, color, 9.0);
        }
        PowerKind::SnakePit => {
            let eye = place_of(target.spot, 30_000);
            for snake in 0..6 {
                let turn = snake as f32 / 6.0 * TAU + age * 0.9;
                let (sine, cosine) = turn.sin_cos();
                let root = eye + Vec3::new(cosine, 0.0, sine) * 1.35;
                let sway = Vec3::new(-sine, 0.0, cosine) * (age * 6.0 + snake as f32).sin() * 0.18;
                draw_snake(canvas, root, root + Vec3::Y * 0.75 - Vec3::new(cosine, 0.0, sine) * 0.3 + sway, age * 7.0 + snake as f32, color, 0.9);
            }
            canvas.floor_ring(eye, 1.35, 0.06, light(color, 0.7));
            arena.shine(eye + Vec3::Y * 0.5, color, 8.0);
        }
        PowerKind::MoonArc => {
            let (sine, cosine) = (age * 17.0).sin_cos();
            let (inward, upward) = (ahead * cosine + across * sine, across * cosine - ahead * sine);
            draw_crescent(canvas, place, inward, upward, 0.55, color, 1.0);
            particles.burst(place, color, Burst { count: puffs * 2, speed: 0.8, gravity: 0.0, radius: 0.018, ..default() });
            arena.shine(place, color, 14.0);
        }
        PowerKind::MoonFall => {
            let sky = place_of(target.spot, 3_000_000);
            let strength = (age * 3.0).min(1.0);
            canvas.disc(sky, 1.5, light(color, 0.5 * strength));
            canvas.disc(sky, 0.95, light(LinearRgba::rgb(1.0, 1.05, 1.2), 0.9 * strength));
            canvas.disc(sky + canvas.right * 0.22 + canvas.up * 0.1, 0.22, paint(LinearRgba::rgb(0.45, 0.5, 0.62), 0.35 * strength));
            canvas.streak(sky, place_of(target.spot, 0), 0.9, light(color, 0.12 * strength));
            arena.shine(sky, color, 20.0 * strength);
        }
        PowerKind::SpiritPalm => {
            let strength = (1.3 - age * 2.2).clamp(0.2, 1.0);
            let side = across * if across.dot(canvas.right) < 0.0 { -1.0 } else { 1.0 };
            for (behind, share) in [(0.5, 0.25), (0.25, 0.5), (0.0, 1.0)] {
                draw_hand(canvas, place - ahead * behind, side, Vec3::Y, 0.85, color, strength * share);
            }
            particles.smoke(floor + Vec3::Y * 0.1, DUST, 0.3, puffs);
            arena.shine(place, color, 20.0 * strength);
        }
        PowerKind::ThousandPalms => {
            let eye = place_of(target.spot, 1_050_000);
            for palm in 0..8 {
                let (sine, cosine) = (palm as f32 / 8.0 * TAU + age * 1.5).sin_cos();
                let palm_place = eye + (canvas.right * cosine + canvas.up * sine * 0.9) * 1.25;
                draw_hand(canvas, palm_place, canvas.right, canvas.up, 0.34, color, 0.5);
            }
            arena.shine(eye, color, 12.0);
        }
        PowerKind::ThunderDrums | PowerKind::Earthquake => arena.shine(place_of(target.spot, 600_000), color, 9.0),
        _ => {}
    }
}
}

/// A dark ball with a burning fuse; it glows red while it blinks.
pub fn draw_bomb(canvas: &mut Canvas, place: Vec3, radius: f32, age: f32, is_blinking: bool) {
    if is_blinking {
        canvas.disc(place, radius * 2.6, light(FIRE, 0.8));
    }
    canvas.disc(place, radius * 1.5, light(SPARKS, 0.5));
    let shell = if is_blinking { LinearRgba::rgb(0.5, 0.03, 0.01) } else { LinearRgba::rgb(0.012, 0.012, 0.016) };
    canvas.disc(place, radius * 1.3, paint(shell, 1.0));
    let fuse = place + canvas.up * radius * 1.5 + canvas.right * radius * 0.5;
    canvas.streak(place + canvas.up * radius * 0.9, fuse, 0.012, paint(DUST, 1.0));
    canvas.disc(fuse, radius * (0.5 + (age * 50.0).sin() * 0.15), light(LinearRgba::rgb(1.6, 0.9, 0.3), 0.9));
}

fn draw_trident(canvas: &mut Canvas, tip: Vec3, direction: Vec3, color: LinearRgba, strength: f32) {
    let side = direction.cross(canvas.eye - tip).normalize_or(Vec3::X);
    let neck = tip - direction * 0.34;
    let core = LinearRgba::rgb(color.red * 0.5 + 0.7, color.green * 0.5 + 0.7, color.blue * 0.5 + 0.7);
    for (width, shade, brightness) in [(0.11, color, 0.5), (0.035, core, 1.0)] {
        let shade = light(shade, brightness * strength);
        canvas.streak(neck - direction * 1.05, tip, width, shade);
        for prong in [-1.0, 1.0] {
            canvas.ribbon(&[
                (neck, width, shade),
                (neck + side * prong * 0.15 + direction * 0.05, width, shade),
                (tip + side * prong * 0.12 - direction * 0.06, width * 0.6, shade),
            ]);
        }
    }
}

/// Every star stands a little differently.
fn turn_by_place(place: Vec3) -> f32 {
    place.x * 7.0 + place.z * 3.0
}

impl Lingering {
    fn draw(&self, canvas: &mut Canvas) {
        let age = self.age_seconds / self.lifetime_seconds;
        let fade = 1.0 - age;
        match self.shape {
            Shape::Bolt { seed } => {
                let flicker = seed + (self.age_seconds / 0.035).floor() * 7.31;
                for (branch, width) in [0.05, 0.022, 0.018].into_iter().enumerate() {
                    let wander = |step: usize| ((step as f32 * 12.9898 + flicker + branch as f32 * 31.7).sin() * 43_758.547).fract();
                    let end = if branch == 0 {
                        self.place
                    } else {
                        self.place + Vec3::new(wander(77) * 1.2, 0.6 + wander(78).abs(), wander(79) * 1.2)
                    };
                    let top = self.place + Vec3::new(wander(99), 6.5, wander(98));
                    let points: Vec<_> = (0..=13)
                        .map(|step| {
                            let share = step as f32 / 13.0;
                            let aside = wander(step) * 0.42 * (share * std::f32::consts::PI).sin();
                            top.lerp(end, share) + canvas.right * aside
                        })
                        .collect();
                    for (wider, shade, brightness) in [(4.5, self.color, 0.35), (1.0, LinearRgba::rgb(1.6, 1.8, 2.2), 1.0)] {
                        let line: Vec<_> = points.iter().map(|point| (*point, width * wider, light(shade, brightness * fade))).collect();
                        canvas.ribbon(&line);
                    }
                }
                canvas.disc(self.place + Vec3::Y * 0.1, 0.8, light(self.color, fade));
            }
            Shape::Spike { height, tilt } => {
                let grown = (self.age_seconds / 0.09).min(1.0) * (1.0 - ((age - 0.7) / 0.3).clamp(0.0, 1.0));
                let tip = self.place + (tilt + Vec3::Y) * height * grown;
                let half_width = height * 0.12;
                let side = canvas.right * half_width;
                let deep = paint(LinearRgba::rgb(0.01, 0.09, 0.2), 0.95);
                let bright = [0.35, 0.8, 1.0, 0.95];
                canvas.sheet(&[(self.place - side, self.place, deep), (tip, tip, bright)]);
                canvas.sheet(&[(self.place, self.place + side, [0.05, 0.3, 0.5, 0.95]), (tip, tip, bright)]);
                canvas.streak(self.place, tip, half_width * 1.8, light(self.color, 0.14 * grown));
            }
            Shape::Ring { reach } => {
                let radius = reach * (0.35 + 0.65 * (1.0 - fade * fade));
                let ring: Vec<_> = (0..=28)
                    .map(|step| {
                        let angle = step as f32 / 28.0 * TAU;
                        (
                            self.place + (canvas.right * angle.cos() + canvas.up * angle.sin()) * radius,
                            0.05 * reach.max(0.4),
                            light(self.color, 0.8 * fade),
                        )
                    })
                    .collect();
                canvas.ribbon(&ring);
                canvas.disc(self.place, radius * 0.9, light(self.color, 0.45 * fade * fade));
            }
            Shape::FloorRing { reach } => {
                let radius = reach * (1.0 - fade * fade);
                canvas.floor_ring(self.place + Vec3::Y * 0.03, radius, 0.12 * reach.max(0.8), light(self.color, 0.9 * fade));
            }
            Shape::Pillar { width } => {
                let top = self.place + Vec3::Y * 6.5;
                canvas.streak(top, self.place, width * 2.2 * fade, light(self.color, 0.5 * fade));
                canvas.streak(top, self.place, width * 0.7 * fade, light(LinearRgba::rgb(1.6, 1.4, 1.0), fade));
            }
            Shape::Trident { from_height } => {
                let fall = (self.age_seconds / 0.08).min(1.0);
                let tip = self.place + Vec3::Y * from_height * (1.0 - fall);
                draw_trident(canvas, tip, Vec3::NEG_Y, self.color, fade);
            }
            Shape::Rock { radius, .. } => {
                canvas.disc(self.place, radius * 1.5, light(self.color, 0.4 * fade));
                canvas.disc(self.place, radius * 1.3, paint(LinearRgba::rgb(0.01, 0.006, 0.004), 1.0));
            }
            Shape::ClawMarks { tilt } => {
                let along = (canvas.right + canvas.up * (tilt + 0.9)).normalize() * (0.45 + age * 0.2);
                let aside = along.cross(canvas.right.cross(canvas.up)).normalize_or_zero() * 0.15;
                for claw in [-1.0, 0.0, 1.0] {
                    let middle = self.place + aside * claw + canvas.up * 0.04 * claw;
                    for (width, shade, strength) in [(0.07, self.color, 0.9), (0.025, LinearRgba::WHITE, 1.2)] {
                        canvas.ribbon(&[
                            (middle - along, 0.0, light(shade, fade)),
                            (middle + along * 0.15, width * fade, light(shade, strength * fade)),
                            (middle + along, 0.0, light(shade, fade)),
                        ]);
                    }
                }
            }
            Shape::Splinters { push, seed, reach } => {
                for splinter in 0..11 {
                    let chance = |step: f32| ((splinter as f32 * 12.9898 + seed * 3.7 + step * 41.3).sin() * 43_758.547).fract();
                    let way = (Vec3::new(chance(1.0), chance(2.0), chance(3.0)) + push * 0.9).normalize_or(Vec3::Y);
                    let length = reach * (0.5 + chance(4.0).abs() * 0.5);
                    let (near, far) = (length * (0.15 + age * 0.75), length * (0.45 + age * 0.55));
                    canvas.ribbon(&[
                        (self.place + way * near, 0.022 * fade, light(self.color, 1.3 * fade)),
                        (self.place + way * far, 0.0, light(self.color, 0.6 * fade)),
                    ]);
                }
            }
            Shape::Petals { seed, reach } => {
                for petal in 0..26 {
                    let chance = |step: f32| ((petal as f32 * 12.9898 + seed + step * 41.3).sin() * 43_758.547).fract();
                    let turn = petal as f32 / 26.0 * TAU + age * (1.4 + chance(1.0) * 0.6);
                    let distance = reach * (1.0 - fade * fade) * (0.75 + chance(2.0).abs() * 0.3);
                    let place = self.place + Vec3::new(turn.cos() * distance, chance(3.0) * 0.55 - age * 0.35, turn.sin() * distance);
                    draw_petal(canvas, place, age * 9.0 + petal as f32, 0.095, self.color, fade.sqrt());
                }
            }
            Shape::Crows { seed } => {
                for crow in 0..6 {
                    let (sine, cosine) = (crow as f32 / 6.0 * TAU + seed).sin_cos();
                    let way = Vec3::new(cosine, 0.55, sine).normalize();
                    draw_crow(canvas, self.place + way * (0.2 + age * 1.9), way, age * 22.0 + crow as f32, 0.26, self.color, fade.sqrt());
                }
            }
            Shape::Snake { root } => {
                let reached = (age * 4.0).min(1.0) * (1.0 - ((age - 0.7) / 0.3).clamp(0.0, 1.0));
                draw_snake(canvas, root, root.lerp(self.place, reached.max(0.05)), age * 12.0, self.color, fade.sqrt());
            }
            Shape::Moon { reach, turn } => {
                let (sine, cosine) = (turn + age * 1.6).sin_cos();
                let (right, up) = (canvas.right, canvas.up);
                draw_crescent(canvas, self.place, right * cosine + up * sine, up * cosine - right * sine, reach * (0.7 + age * 0.5), self.color, fade);
            }
            Shape::Palm { reach, tilt } => {
                let (right, up) = ((canvas.right + canvas.up * tilt).normalize(), (canvas.up - canvas.right * tilt).normalize());
                draw_hand(canvas, self.place, right, up, reach * (0.75 + age * 0.5), self.color, fade);
            }
            Shape::Star { from } => {
                let fall = (self.age_seconds / 0.1).min(1.0);
                let star = self.place + from * (1.0 - fall);
                canvas.ribbon(&[(star + from * 0.4, 0.0, light(self.color, 0.0)), (star, 0.16, light(self.color, fade))]);
                draw_star(canvas, star + Vec3::Y * 0.1, 0.45, turn_by_place(self.place), self.color, fade);
            }
            Shape::Cracks { seed, reach } => {
                for crack in 0..9 {
                    let chance = |step: usize| ((crack as f32 * 12.9898 + seed + step as f32 * 7.77).sin() * 43_758.547).fract();
                    let mut turn = crack as f32 / 9.0 * TAU + chance(0) * 0.3;
                    let mut point = self.place;
                    let grown = (self.age_seconds / 0.12).min(1.0);
                    let mut line = vec![(point, 0.06, light(self.color, 1.1 * fade))];
                    for step in 1..=5 {
                        turn += chance(step) * 0.55;
                        point += Vec3::new(turn.cos(), 0.0, turn.sin()) * reach / 5.0 * grown;
                        line.push((point, 0.05 * (1.0 - step as f32 / 5.0), light(self.color, fade)));
                    }
                    canvas.ribbon(&line);
                }
            }
            Shape::Slash { tilt } => {
                let along = (canvas.right + canvas.up * tilt).normalize() * (0.35 + age * 0.35);
                canvas.ribbon(&[
                    (self.place - along, 0.0, light(LinearRgba::WHITE, fade)),
                    (self.place, 0.035 * fade, light(LinearRgba::WHITE, 1.2 * fade)),
                    (self.place + along, 0.0, light(LinearRgba::WHITE, fade)),
                ]);
            }
        }
    }
}
