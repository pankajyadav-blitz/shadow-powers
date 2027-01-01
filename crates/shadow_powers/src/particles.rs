use crate::canvas::{Canvas, light, paint};
use bevy::prelude::*;
use fight_core::random::SeededRandom;

const PARTICLE_COUNT_MAXIMUM: usize = 1600;

#[derive(Clone, Copy, PartialEq)]
enum ParticleKind {
    Spark,
    Drop,
    Flame,
    Smoke,
}

struct Particle {
    kind: ParticleKind,
    place: Vec3,
    velocity: Vec3,
    color: LinearRgba,
    radius: f32,
    age_seconds: f32,
    lifetime_seconds: f32,
    gravity: f32,
}

#[derive(Resource)]
pub struct Particles {
    active: Vec<Particle>,
    random: SeededRandom,
}

pub struct Burst {
    pub count: usize,
    pub speed: f32,
    pub radius: f32,
    pub lifetime_seconds: f32,
    pub gravity: f32,
    pub upward: f32,
    pub push: Vec3,
}

impl Default for Burst {
    fn default() -> Self {
        Self {
            count: 20,
            speed: 3.0,
            radius: 0.035,
            lifetime_seconds: 0.45,
            gravity: 6.0,
            upward: 0.0,
            push: Vec3::ZERO,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Particles {
        active: Vec::new(),
        random: SeededRandom::new(7),
    });
}

impl Particles {
    pub fn chance(&mut self) -> f32 {
        self.random.between(0, 10_000) as f32 / 10_000.0
    }

    pub fn spread(&mut self) -> f32 {
        self.chance() * 2.0 - 1.0
    }

    pub fn direction(&mut self) -> Vec3 {
        Vec3::new(self.spread(), self.spread(), self.spread()).normalize_or(Vec3::Y)
    }

    pub fn clear(&mut self) {
        self.active.clear();
    }

    fn add(&mut self, particle: Particle) {
        if self.active.len() < PARTICLE_COUNT_MAXIMUM {
            self.active.push(particle);
        }
    }

    pub fn burst(&mut self, place: Vec3, color: LinearRgba, burst: Burst) {
        self.scatter(ParticleKind::Spark, place, color, burst);
    }

    /// Dark drops that cover the picture instead of lighting it.
    pub fn spray(&mut self, place: Vec3, color: LinearRgba, burst: Burst) {
        self.scatter(ParticleKind::Drop, place, color, burst);
    }

    fn scatter(&mut self, kind: ParticleKind, place: Vec3, color: LinearRgba, burst: Burst) {
        for _ in 0..burst.count {
            let velocity = self.direction() * burst.speed * (0.3 + self.chance() * 0.7) + Vec3::Y * burst.upward + burst.push * self.chance();
            let particle = Particle {
                kind,
                place,
                velocity,
                color,
                radius: burst.radius * (0.5 + self.chance() * 0.7),
                age_seconds: 0.0,
                lifetime_seconds: burst.lifetime_seconds * (0.5 + self.chance() * 0.6),
                gravity: burst.gravity,
            };
            self.add(particle);
        }
    }

    pub fn flame(&mut self, place: Vec3, color: LinearRgba, radius: f32, count: usize) {
        for _ in 0..count {
            let offset = Vec3::new(self.spread(), self.spread() * 0.4, self.spread()) * radius * 0.4;
            let particle = Particle {
                kind: ParticleKind::Flame,
                place: place + offset,
                velocity: Vec3::new(self.spread() * 0.25, 0.9 + self.chance() * 0.8, self.spread() * 0.2),
                color,
                radius: radius * (0.5 + self.chance() * 0.5),
                age_seconds: 0.0,
                lifetime_seconds: 0.35 + self.chance() * 0.35,
                gravity: -1.0,
            };
            self.add(particle);
        }
    }

    pub fn smoke(&mut self, place: Vec3, color: LinearRgba, radius: f32, count: usize) {
        for _ in 0..count {
            let particle = Particle {
                kind: ParticleKind::Smoke,
                place: place + Vec3::new(self.spread(), 0.0, self.spread()) * radius * 0.4,
                velocity: Vec3::new(self.spread() * 1.3, 0.3 + self.chance() * 0.5, self.spread() * 0.6),
                color,
                radius: radius * (0.5 + self.chance() * 0.5),
                age_seconds: 0.0,
                lifetime_seconds: 0.7 + self.chance() * 0.7,
                gravity: -0.2,
            };
            self.add(particle);
        }
    }

    pub fn advance(&mut self, seconds: f32) {
        for particle in &mut self.active {
            particle.age_seconds += seconds;
            particle.velocity.y -= particle.gravity * seconds;
            let drag = if particle.kind == ParticleKind::Smoke { 2.4 } else { 1.2 };
            particle.velocity *= (-drag * seconds).exp();
            particle.place += particle.velocity * seconds;
            if particle.place.y < 0.01 && particle.gravity > 0.0 {
                particle.place.y = 0.01;
                particle.velocity.y *= -0.35;
            }
        }
        self.active.retain(|particle| particle.age_seconds < particle.lifetime_seconds);
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        for particle in &self.active {
            let age = particle.age_seconds / particle.lifetime_seconds;
            match particle.kind {
                ParticleKind::Spark => {
                    let tail = particle.place - particle.velocity * 0.018;
                    canvas.streak(tail, particle.place, particle.radius * (1.0 - age * 0.6), light(particle.color, 1.5 * (1.0 - age)));
                    canvas.disc(particle.place, particle.radius * 1.3 * (1.0 - age * 0.6), light(particle.color, 1.2 * (1.0 - age)));
                }
                ParticleKind::Drop => {
                    let tail = particle.place - particle.velocity * 0.03;
                    let radius = particle.radius * (1.0 - age * 0.5);
                    canvas.ribbon(&[(tail, 0.0, paint(particle.color, 0.0)), (particle.place, radius, paint(particle.color, 0.95))]);
                    canvas.disc(particle.place, radius * 1.4, paint(particle.color, 0.95));
                }
                ParticleKind::Flame => {
                    let heat = (1.0 - age) * (age * 8.0).min(1.0);
                    let core = LinearRgba::rgb(particle.color.red + 0.25 * heat, particle.color.green + 0.2 * heat, particle.color.blue + 0.05 * heat);
                    canvas.disc(particle.place, particle.radius * (1.0 - age * 0.55), light(core, 0.55 * heat));
                }
                ParticleKind::Smoke => {
                    let opacity = 0.3 * (1.0 - age) * (age * 6.0).min(1.0);
                    canvas.disc(particle.place, particle.radius * (0.6 + age), paint(particle.color, opacity));
                }
            }
        }
    }
}
