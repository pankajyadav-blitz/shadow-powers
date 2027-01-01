use crate::canvas::{Canvas, light, paint};
use crate::painted_textures::Sprite;
use crate::quality::{PictureQuality, QualityLevel};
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
    /// Chooses the sprite and how it turns, so no two puffs look alike.
    variety: f32,
}

#[derive(Resource)]
pub struct Particles {
    active: Vec<Particle>,
    count_share: f32,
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
        count_share: 1.0,
        random: SeededRandom::new(7),
    })
    .add_systems(Update, limit_count);
}

fn limit_count(quality: Res<PictureQuality>, mut particles: ResMut<Particles>) {
    if quality.is_changed() {
        particles.count_share = match quality.level {
            QualityLevel::Low => 0.5,
            QualityLevel::Medium => 1.0,
            QualityLevel::High => 1.3,
        };
    }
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
        for _ in 0..(burst.count as f32 * self.count_share).ceil() as usize {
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
                variety: self.chance(),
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
                variety: self.chance(),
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
                variety: self.chance(),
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
                    let (fade, radius) = (1.0 - age, particle.radius * (1.0 - age * 0.6));
                    let tail = particle.place - particle.velocity * 0.03;
                    let hot = particle.color + LinearRgba::rgb(0.5, 0.45, 0.4) * fade;
                    canvas.ribbon(&[(tail, 0.0, light(particle.color, 0.0)), (particle.place, radius * 0.75, light(hot, 2.2 * fade))]);
                    canvas.sprite(Sprite::Ember, particle.place, radius * 2.4, 0.0, light(particle.color, 1.1 * fade));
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
                    let sprite = Sprite::Flame((particle.variety * 2.0) as usize);
                    let lean = (particle.variety - 0.5) * 0.9;
                    canvas.sprite(sprite, particle.place, particle.radius * (1.75 - age * 0.75), lean, light(core, 0.95 * heat));
                    canvas.disc(particle.place, particle.radius * (1.0 - age * 0.55), light(core, 0.14 * heat));
                }
                ParticleKind::Smoke => {
                    let opacity = 0.3 * (1.0 - age) * (age * 6.0).min(1.0);
                    let sprite = Sprite::Smoke((particle.variety * 2.0) as usize);
                    let turn = particle.variety * 40.0 + age * (particle.variety - 0.5) * 2.5;
                    canvas.sprite(sprite, particle.place, particle.radius * (0.95 + age * 1.3), turn, paint(particle.color, opacity * 1.9));
                }
            }
        }
    }
}
