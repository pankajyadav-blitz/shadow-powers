use crate::arena::ArenaStage;
use crate::canvas::{Canvas, light, paint};
use crate::cast::slot_colors;
use crate::particles::{Burst, Particles};
use crate::session::FightRoom;
use crate::sounds::{Sound, SoundBoard, power_sound};
use crate::view::View;
use crate::warriors::{WarriorStage, flash};
use bevy::prelude::*;
use fight_core::{ActivePower, FightEvent, FighterState, HitSource, PowerKind, StrikeKind};
use std::f32::consts::TAU;

const DUST: LinearRgba = LinearRgba::rgb(0.07, 0.035, 0.022);
const ICE: LinearRgba = LinearRgba::rgb(0.3, 0.72, 1.0);
const SPARKS: LinearRgba = LinearRgba::rgb(1.0, 0.74, 0.42);
const FIRE: LinearRgba = LinearRgba::rgb(1.0, 0.2, 0.02);

enum Shape {
    Bolt { seed: f32 },
    Spike { height: f32, tilt: f32 },
    Ring { reach: f32 },
    Pillar { width: f32 },
    Trident { from_height: f32 },
    Rock { velocity: Vec3, radius: f32 },
    Slash { tilt: f32 },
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
    fn add(&mut self, shape: Shape, place: Vec3, color: LinearRgba, lifetime_seconds: f32) {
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

fn place_of(x_um: i32, height_um: i32) -> Vec3 {
    Vec3::new(metres(x_um), metres(height_um), 0.0)
}

struct Reaction<'a> {
    effects: &'a mut Effects,
    particles: &'a mut Particles,
    arena: &'a mut ArenaStage,
    sounds: &'a mut SoundBoard,
    view: &'a mut View,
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
    let colors = slot_colors([fighters[0].name, fighters[1].name]);
    let color_of = |player: usize| colors[player];
    let mut reaction = Reaction {
        effects: &mut effects,
        particles: &mut particles,
        arena: &mut arena,
        sounds: &mut sounds,
        view: &mut view,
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
                reaction.particles.smoke(place_of(fighters[player].x_um, 50_000), DUST, 0.22, 5);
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
                if matches!(power, PowerKind::Shockwave | PowerKind::TideWave | PowerKind::SunFlare) {
                    reaction.view.shake(0.9);
                }
                if power == PowerKind::SunFlare {
                    let hands = place_of(fighters[player].x_um + fighters[player].facing * 800_000, 1_160_000);
                    reaction.effects.add(Shape::Ring { reach: 1.7 }, hands, color_of(player), 0.45);
                    reaction.particles.burst(
                        hands,
                        color_of(player),
                        Burst {
                            count: 90,
                            speed: 7.0,
                            gravity: 0.0,
                            push: Vec3::X * fighters[player].facing as f32 * 6.0,
                            ..default()
                        },
                    );
                    reaction.arena.shine(hands, color_of(player), 30.0);
                }
            }
            FightEvent::PowerImpact { player, power, x_um, height_um } => reaction.show_impact(power, place_of(x_um, height_um), color_of(player)),
            FightEvent::ShadowStepped { from_x_um, to_x_um, player } => {
                for x_um in [from_x_um, to_x_um] {
                    reaction.particles.smoke(place_of(x_um, 700_000), LinearRgba::BLACK, 0.7, 16);
                    reaction.particles.burst(
                        place_of(x_um, 900_000),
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
                x_um,
                height_um,
                is_blocked,
                is_parried,
                is_blade,
                is_weapon_clash,
                ..
            } => {
                let place = place_of(x_um, height_um) + Vec3::Z * 0.15;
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
                flash(&mut warriors, 1 - attacker);
                reaction.sounds.play(if damage >= 11.0 { Sound::HeavyHit } else { Sound::Hit });
                if is_blade {
                    reaction.sounds.play(Sound::Slash);
                }
                let toward = fighters[attacker].facing as f32;
                let color = color_of(attacker);
                reaction.effects.add(Shape::Ring { reach: 0.16 + damage * 0.012 }, place, LinearRgba::WHITE, 0.14);
                reaction.particles.burst(
                    place,
                    color,
                    Burst {
                        count: 14 + damage as usize * 2,
                        speed: 2.0 + damage * 0.18,
                        push: Vec3::X * toward * damage * 0.3,
                        ..default()
                    },
                );
                if is_blade || matches!(source, HitSource::Weapon(_)) {
                    let tilt = reaction.particles.spread() * 0.7;
                    reaction.effects.add(Shape::Slash { tilt }, place, color, 0.16);
                }
                reaction.arena.shine(place, color, 5.0 + damage);
                reaction.view.shake(damage * 0.045);
            }
            FightEvent::Thawed { player } => {
                reaction.particles.burst(
                    place_of(fighters[player].x_um, 1_000_000),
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
                reaction.particles.smoke(place_of(fighters[player].x_um, 80_000), DUST, 0.42, 14);
                reaction.sounds.play(Sound::Fall);
                reaction.view.shake(0.45);
            }
            FightEvent::FightStarted | FightEvent::MatchEnded { .. } | FightEvent::KnockedDown { .. } | FightEvent::GotUp { .. } => {}
        }
    }
}

impl Reaction<'_> {
    fn show_impact(&mut self, power: PowerKind, place: Vec3, color: LinearRgba) {
        let floor = Vec3::new(place.x, 0.03, 0.0);
        let chest = Vec3::new(place.x, 1.0, 0.0);
        self.sounds.play(power_sound(power));
        self.view.shake(if power.is_super() { 0.8 } else { 0.5 });
        self.arena.shine(chest, color, 26.0);
        match power {
            PowerKind::LightningStrike | PowerKind::LightningStorm => {
                let seed = self.particles.chance() * 100.0;
                self.effects.add(Shape::Bolt { seed }, floor, color, 0.3);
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
                self.effects.add(Shape::Ring { reach: 0.9 }, floor + Vec3::Y * 0.1, color, 0.35);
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
                self.effects.add(Shape::Ring { reach: 1.4 }, floor + Vec3::Y * 0.15, color, 0.4);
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
                self.effects.add(Shape::Slash { tilt }, chest + Vec3::Z * 0.2, color, 0.22);
            }
            _ => {
                let tilt = self.particles.spread();
                self.effects.add(Shape::Slash { tilt }, chest + Vec3::Z * 0.2, color, 0.2);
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
            let offset = Vec3::new(self.particles.spread(), 0.0, self.particles.spread() * 0.5) * spread;
            let shape = Shape::Spike {
                height: tallest * (0.5 + self.particles.chance() * 0.6),
                tilt: self.particles.spread() * 0.4,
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
            let velocity = Vec3::new(self.particles.spread() * 2.2, 2.6 + self.particles.chance() * 1.8, self.particles.spread());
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
    let colors = slot_colors([0, 1].map(|slot: usize| session.after.fighters()[slot].name));
    let puffs = usize::from(particles.chance() < time.delta_secs() * 60.0);
    for (slot, fighter) in session.after.fighters().iter().enumerate() {
        let Some(points) = warriors.frames[slot].as_ref().map(|frame| frame.points) else {
            continue;
        };
        let color = colors[slot];
        let hands = (points.hands[0] + points.hands[1]) / 2.0;
        let is_charging_up = fighter.state_centiticks < if fighter.state == FighterState::Super { 5700 } else { 1800 };
        match fighter.state {
            FighterState::Super => {
                darkness = darkness.max(0.72);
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
                    let around = Vec3::new(particles.spread() * 0.5, particles.chance() * 0.4, 0.0);
                    particles.flame(Vec3::new(points.hips.x, 0.0, 0.0) + around, color, 0.22, puffs * 2);
                    arena.shine(hands, color, 20.0);
                }
            }
            FighterState::Cast => {
                darkness = darkness.max(0.4);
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
            FighterState::Charging => particles.smoke(Vec3::new(points.hips.x, 0.05, 0.0), DUST, 0.4, puffs * 2),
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
) {
    if !room.is_paused() {
        let speed = room.session.as_ref().map_or(1.0, |session| {
            if session.after.is_in_hit_stop() {
                0.15
            } else if session.after.is_in_slow_motion() {
                0.35
            } else {
                1.0
            }
        });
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
            for power in session.after.powers() {
                let target = &session.after.fighters()[1 - power.caster];
                let color = slot_colors([0, 1].map(|slot: usize| session.after.fighters()[slot].name))[power.caster];
                let puffs = usize::from(particles.chance() < seconds * 60.0);
                draw_power(
                    power,
                    metres(target.x_um),
                    metres(target.height_um),
                    target.can_be_hit(),
                    color,
                    puffs,
                    &mut canvas,
                    &mut particles,
                    &mut arena,
                );
            }
        }
    }
    for lingering in &effects.lingering {
        lingering.draw(&mut canvas);
    }
    particles.draw(&mut canvas);
}

#[expect(clippy::too_many_arguments)]
fn draw_power(
    power: &ActivePower,
    target_x: f32,
    target_height: f32,
    is_target_open: bool,
    color: LinearRgba,
    puffs: usize,
    canvas: &mut Canvas,
    particles: &mut Particles,
    arena: &mut ArenaStage,
) {
    let place = place_of(power.x_um, power.height_um);
    let facing = power.facing as f32;
    let age = seconds_of(power.age_centiticks);
    let floor = Vec3::new(place.x, 0.0, 0.0);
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
            let gap = if is_target_open && target_height < 1.0 {
                (target_x - place.x).abs() + 0.1
            } else {
                9.0
            };
            let end = place + Vec3::X * facing * gap.min(age * 26.0);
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
            canvas.streak(floor, floor + Vec3::Y * 0.7, 0.34, light(color, 0.6));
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
                    let point = place + Vec3::new(facing * (angle.cos() * 0.55 - 0.3), angle.sin() * 0.75, 0.0);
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
                        let front = 0.35 + 0.65 * (angle.sin() * 0.5 + 0.5);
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
            draw_trident(canvas, place, Vec3::X * facing, color, 1.0);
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
                let foot = floor - Vec3::X * facing * back;
                let bend = Vec3::X * facing * 0.22 * height;
                let tint = if crest == 0 { LinearRgba::rgb(0.7, 1.0, 1.0) } else { color };
                canvas.ribbon(&[
                    (foot, 0.17, light(tint, 0.35)),
                    (foot + Vec3::Y * height * 0.6 - bend * 0.3, 0.13, light(tint, 0.5)),
                    (foot + Vec3::Y * height + bend, 0.06, light(tint, 0.8)),
                ]);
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
            let target = Vec3::new(target_x, target_height + 1.1, 0.0);
            let hand = Vec3::new(place.x, 1.15, 0.0);
            for strand in 0..5 {
                let points: Vec<_> = (0..=12)
                    .map(|step| {
                        let share = step as f32 / 12.0;
                        let wave = (share * 9.0 - age * 24.0 + strand as f32 * 1.3).sin() * 0.13 * (share * std::f32::consts::PI).sin();
                        (hand.lerp(target, share) + Vec3::new(0.0, wave, wave * 0.6), 0.035, light(color, 0.8))
                    })
                    .collect();
                canvas.ribbon(&points);
            }
            canvas.disc(hand, 0.34, light(color, 0.8));
            canvas.disc(hand, 0.24, paint(LinearRgba::BLACK, 1.0));
        }
        PowerKind::Eclipse => {
            let sun = Vec3::new(target_x, 2.75, -0.6);
            canvas.disc(sun, 1.35, light(color, 0.8));
            canvas.disc(sun, 0.8, light(LinearRgba::rgb(1.3, 0.5, 0.2), 0.8));
            canvas.disc(sun, 0.86, paint(LinearRgba::BLACK, 1.0));
            arena.shine(sun, color, 16.0);
        }
        PowerKind::IronStorm | PowerKind::IronCharge => arena.shine(floor + Vec3::Y, SPARKS, 6.0),
        _ => {}
    }
}

fn draw_trident(canvas: &mut Canvas, tip: Vec3, direction: Vec3, color: LinearRgba, strength: f32) {
    let side = Vec3::new(-direction.y, direction.x, 0.0);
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
                        self.place + Vec3::new(wander(77) * 1.2, 0.6 + wander(78).abs(), 0.0)
                    };
                    let top = self.place + Vec3::new(wander(99) * 1.0, 6.5, -0.4);
                    let points: Vec<_> = (0..=13)
                        .map(|step| {
                            let share = step as f32 / 13.0;
                            let aside = wander(step) * 0.42 * (share * std::f32::consts::PI).sin();
                            top.lerp(end, share) + Vec3::X * aside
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
                let tip = self.place + Vec3::new(tilt * height, height, 0.0) * grown;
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
