use crate::arena::ArenaStage;
use crate::canvas::{Canvas, light, paint};
use crate::effects::{BLOOD, DUST, Effects, FIRE, ICE, SAND, SAND_DUST, SPARKS, Shape, direction_of, draw_bomb, place_of};
use crate::particles::{Burst, Particles};
use bevy::prelude::*;
use fight_core::{FlyingTool, Protection, ProtectionKind, ToolKind};
use std::f32::consts::TAU;

const STEEL: LinearRgba = LinearRgba::rgb(0.012, 0.012, 0.016);
const RIM: LinearRgba = LinearRgba::rgb(1.0, 0.92, 0.8);
const VENOM: LinearRgba = LinearRgba::rgb(0.12, 0.6, 0.03);
const WATER: LinearRgba = LinearRgba::rgb(0.1, 0.65, 0.75);
const TRAIL_SECONDS: f32 = 0.07;

/// The plane a thrown weapon turns in: along its way and across it.
struct Flight {
    place: Vec3,
    along: Vec3,
    across: Vec3,
}

impl Flight {
    fn point(&self, reach: f32, turn: f32) -> Vec3 {
        self.place + (self.along * turn.cos() + self.across * turn.sin()) * reach
    }

    /// A flat wheel of blades, cut from dark steel with a bright rim.
    fn draw_wheel(&self, canvas: &mut Canvas, blades: usize, outer: f32, inner: f32, turn: f32, color: LinearRgba) {
        let corners = blades * 2;
        let corner = |index: usize| self.point(if index % 2 == 0 { outer } else { inner }, turn + index as f32 / corners as f32 * TAU);
        for index in 0..corners {
            canvas.sheet(&[(self.place, corner(index), paint(STEEL, 1.0)), (self.place, corner(index + 1), paint(STEEL, 1.0))]);
            canvas.streak(corner(index), corner(index + 1), 0.012, light(RIM, 0.9));
        }
        canvas.disc(self.place, outer * 1.8, light(color, 0.35));
    }

    /// A slim blade that flies point first: half its length and half its width.
    fn draw_blade(&self, canvas: &mut Canvas, half_length: f32, half_width: f32, color: LinearRgba) {
        let (tip, tail) = (self.place + self.along * half_length, self.place - self.along * half_length);
        let middle = self.place + self.along * half_length * 0.25;
        for side in [self.across, Vec3::Y] {
            let (left, right) = (middle + side * half_width, middle - side * half_width);
            canvas.sheet(&[(tail, tail, paint(STEEL, 1.0)), (left, right, paint(STEEL, 1.0)), (tip, tip, paint(STEEL, 1.0))]);
        }
        for (width, shade, strength) in [(0.45, RIM, 0.8), (3.0, color, 0.4)] {
            let shade = light(shade, strength);
            canvas.ribbon(&[(tail, 0.0, shade), (middle, half_width * width, shade), (tip, 0.0, shade)]);
        }
    }

    fn draw_ball(&self, canvas: &mut Canvas, radius: f32, color: LinearRgba) {
        canvas.disc(self.place, radius * 2.4, light(color, 0.4));
        canvas.disc(self.place, radius * 1.35, paint(STEEL, 1.0));
        canvas.disc(self.place + canvas.up * radius * 0.45, radius * 0.5, light(RIM, 0.25));
    }
}

#[expect(clippy::too_many_arguments)]
pub fn draw_tool(
    tool: &FlyingTool,
    ahead_seconds: f32,
    color: LinearRgba,
    canvas: &mut Canvas,
    particles: &mut Particles,
    arena: &mut ArenaStage,
    puffs: usize,
) {
    let along = direction_of(tool.heading);
    let speed = tool.kind.spec().speed_mm_per_s as f32 / 1000.0;
    let flight = Flight {
        place: place_of(tool.spot, tool.height_um) + along * speed * ahead_seconds,
        along,
        across: along.cross(Vec3::Y),
    };
    let age = tool.age_centiticks as f32 / 6000.0 + ahead_seconds;
    let tail = flight.place - along * (speed * TRAIL_SECONDS).min(speed * age.max(0.0));
    canvas.ribbon(&[(tail, 0.0, light(color, 0.0)), (flight.place, 0.05, light(color, 0.9))]);
    match tool.kind {
        ToolKind::NinjaStar => flight.draw_wheel(canvas, 4, 0.13, 0.035, age * 34.0, color),
        ToolKind::WindChakram => flight.draw_wheel(canvas, 9, 0.2, 0.15, age * 26.0, color),
        ToolKind::SunDisc => {
            flight.draw_wheel(canvas, 12, 0.21, 0.15, age * 22.0, color);
            particles.flame(flight.place, color, 0.1, puffs);
        }
        ToolKind::ShadowBlade => {
            flight.draw_wheel(canvas, 3, 0.3, 0.06, age * 18.0, color);
            particles.smoke(flight.place, LinearRgba::BLACK, 0.2, puffs);
        }
        ToolKind::FlameDagger => {
            flight.draw_blade(canvas, 0.2, 0.035, FIRE);
            particles.flame(flight.place, FIRE, 0.12, puffs * 2);
        }
        ToolKind::LightningKunai => {
            flight.draw_blade(canvas, 0.17, 0.04, color);
            let jump = |step: f32| jitter(age, step) * 0.12;
            let sparks: Vec<_> = (0..=5)
                .map(|step| (tail.lerp(flight.place, step as f32 / 5.0) + Vec3::Y * jump(step as f32) + flight.across * jump(step as f32 + 9.0), 0.014, light(ICE, 1.2)))
                .collect();
            canvas.ribbon(&sparks);
        }
        ToolKind::IceShard => {
            flight.draw_blade(canvas, 0.16, 0.05, ICE);
            canvas.streak(flight.place - along * 0.14, flight.place + along * 0.16, 0.035, light(ICE, 0.9));
        }
        ToolKind::PoisonDart => {
            flight.draw_blade(canvas, 0.12, 0.018, VENOM);
            particles.smoke(flight.place, LinearRgba::rgb(0.05, 0.25, 0.01), 0.08, puffs);
        }
        ToolKind::LotusArrow => flight.draw_blade(canvas, 0.36, 0.022, color),
        ToolKind::Harpoon => {
            flight.draw_blade(canvas, 0.42, 0.055, color);
            canvas.streak(flight.place - along * 0.42, flight.place - along * (speed * age).clamp(0.42, 4.0), 0.012, paint(STEEL, 0.9));
        }
        ToolKind::SandKnife => {
            flight.draw_blade(canvas, 0.17, 0.032, color);
            particles.smoke(flight.place, SAND_DUST, 0.14, puffs);
        }
        ToolKind::BoneBoomerang => {
            let turn = age * 21.0;
            for (width, shade) in [(0.055, light(color, 0.6)), (0.034, paint(STEEL, 1.0)), (0.01, light(RIM, 0.9))] {
                canvas.ribbon(&[(flight.point(0.27, turn), width * 0.4, shade), (flight.place, width, shade), (flight.point(0.27, turn + 2.0), width * 0.4, shade)]);
            }
        }
        ToolKind::BloodNeedle => {
            flight.draw_blade(canvas, 0.15, 0.012, BLOOD);
            canvas.disc(flight.place - along * 0.12, 0.05, light(BLOOD, 1.0));
        }
        ToolKind::FuseBomb => {
            draw_bomb(canvas, flight.place, 0.11, age, (age * 9.0).sin() > 0.5);
            particles.flame(flight.place + Vec3::Y * 0.15, SPARKS, 0.05, puffs);
        }
        ToolKind::SlingStone => flight.draw_ball(canvas, 0.08, DUST),
        ToolKind::IronBall => {
            flight.draw_ball(canvas, 0.15, color);
            for link in 1..6 {
                canvas.disc(flight.place - along * 0.12 * link as f32, 0.035, paint(STEEL, 1.0));
            }
        }
    }
    arena.shine(flight.place, color, 3.5);
}

fn jitter(age: f32, step: f32) -> f32 {
    ((step * 12.9898 + (age / 0.03).floor() * 7.31).sin() * 43_758.547).fract()
}

pub fn show_ward_rising(protection: ProtectionKind, feet: Vec3, color: LinearRgba, effects: &mut Effects, particles: &mut Particles) {
    effects.add(Shape::FloorRing { reach: 1.5 }, feet, color, 0.45);
    match protection {
        ProtectionKind::SmokeBomb => {
            particles.smoke(feet + Vec3::Y * 0.6, LinearRgba::rgb(0.035, 0.03, 0.04), 1.1, 60);
            particles.smoke(feet + Vec3::Y * 1.3, LinearRgba::rgb(0.05, 0.045, 0.06), 0.8, 30);
        }
        ProtectionKind::StormBlink => effects.add(Shape::Bolt { seed: feet.x * 7.0 + feet.z }, feet, color, 0.25),
        ProtectionKind::StoneSkin | ProtectionKind::IronSkin => particles.smoke(feet, DUST, 0.7, 14),
        ProtectionKind::LotusBlessing => effects.add(Shape::FloorRing { reach: 4.5 }, feet, color, 0.8),
        ProtectionKind::SandVeil => particles.smoke(feet + Vec3::Y * 0.4, SAND_DUST, 0.8, 22),
        ProtectionKind::TigerRoar => {
            for (reach, seconds) in [(1.4, 0.3), (2.6, 0.5), (3.4, 0.65)] {
                effects.add(Shape::FloorRing { reach }, feet, color, seconds);
                effects.add(Shape::Ring { reach: reach * 0.6 }, feet + Vec3::Y * 1.4, color, seconds);
            }
        }
        ProtectionKind::BloodPact => effects.add(Shape::Pillar { width: 0.3 }, feet, BLOOD, 0.4),
        _ => {}
    }
    particles.burst(
        feet + Vec3::Y * 0.1,
        color,
        Burst {
            count: 30,
            speed: 1.6,
            upward: 3.2,
            gravity: 3.0,
            lifetime_seconds: 0.6,
            ..default()
        },
    );
}

/// A see-through ball around the fighter, drawn as a bright edge, because only the edge of a bubble is seen.
fn draw_bubble(canvas: &mut Canvas, middle: Vec3, radius: f32, color: LinearRgba, strength: f32) {
    let edge: Vec<_> = (0..=36)
        .map(|step| {
            let (sine, cosine) = (step as f32 / 36.0 * TAU).sin_cos();
            (middle + (canvas.right * cosine * 0.82 + canvas.up * sine) * radius, 0.055, light(color, 0.75 * strength))
        })
        .collect();
    canvas.ribbon(&edge);
    canvas.disc(middle, radius * 1.15, light(color, 0.13 * strength));
}

fn draw_orbit(canvas: &mut Canvas, middle: Vec3, radius: f32, turn: f32, lean: f32, length: f32, width: f32, color: [f32; 4]) {
    let arc: Vec<_> = (0..=14)
        .map(|step| {
            let share = step as f32 / 14.0;
            let (sine, cosine) = (turn + share * length).sin_cos();
            let place = middle + Vec3::new(cosine, sine * lean, sine) * radius;
            (place, width * (share * std::f32::consts::PI).sin().max(0.05), color)
        })
        .collect();
    canvas.ribbon(&arc);
}

#[expect(clippy::too_many_arguments)]
pub fn draw_ward(
    protection: &Protection,
    hips: Vec3,
    color: LinearRgba,
    clock: f32,
    canvas: &mut Canvas,
    particles: &mut Particles,
    arena: &mut ArenaStage,
    puffs: usize,
) {
    let strength = (protection.left_centiticks as f32 / 1800.0).clamp(0.0, 1.0);
    let middle = hips + Vec3::Y * 0.05;
    let feet = hips.with_y(0.04);
    let around = |particles: &mut Particles, reach: f32| {
        let turn = particles.chance() * TAU;
        middle + Vec3::new(turn.cos() * reach, particles.spread() * 0.8, turn.sin() * reach)
    };
    match protection.kind {
        ProtectionKind::FlameShield => {
            for ring in 0..3 {
                let turn = clock * 5.0 + ring as f32 * 2.1;
                draw_orbit(canvas, middle, 0.72, turn, 0.4 - ring as f32 * 0.4, 3.6, 0.07, light(FIRE, 0.8 * strength));
            }
            let place = around(particles, 0.65);
            particles.flame(place, FIRE, 0.17, puffs * 2);
        }
        ProtectionKind::IceArmour => {
            for shard in 0..6 {
                let turn = shard as f32 / 6.0 * TAU + clock * 0.9;
                let foot = middle + Vec3::new(turn.cos() * 0.68, -0.35 + (shard % 2) as f32 * 0.35, turn.sin() * 0.68);
                let side = canvas.right * 0.07;
                let glass = [0.05 * strength, 0.32 * strength, 0.55 * strength, 0.6 * strength];
                let (low, high) = (foot - Vec3::Y * 0.12, foot + Vec3::Y * 0.38);
                canvas.sheet(&[(low, low, glass), (foot - side, foot + side, glass), (high, high, light(ICE, strength))]);
            }
            draw_bubble(canvas, middle, 1.02, ICE, 0.6 * strength);
        }
        ProtectionKind::StoneSkin | ProtectionKind::IronSkin => {
            let shade = if protection.kind == ProtectionKind::StoneSkin { SPARKS } else { color };
            for plate in 0..7 {
                let turn = plate as f32 / 7.0 * TAU - clock * 1.3;
                let place = middle + Vec3::new(turn.cos() * 0.7, (plate as f32 * 2.4 + clock).sin() * 0.55, turn.sin() * 0.7);
                let across = Vec3::new(-turn.sin(), 0.0, turn.cos()) * 0.15;
                let up = Vec3::Y * 0.17;
                let dark = paint(STEEL, 0.92 * strength);
                canvas.sheet(&[(place - across - up, place - across + up, dark), (place + across - up, place + across + up, dark)]);
                canvas.streak(place - across + up, place + across + up, 0.022, light(shade, strength));
                canvas.streak(place - across - up, place + across - up, 0.014, light(shade, 0.5 * strength));
            }
        }
        ProtectionKind::WindWall => {
            for ring in 0..7 {
                let height = ring as f32 * 0.28 + 0.05;
                let turn = clock * 11.0 + ring as f32 * 1.1;
                draw_orbit(canvas, feet + Vec3::Y * height, 0.85, turn, 0.0, 4.2, 0.045, light(color, 0.55 * strength));
            }
            particles.smoke(feet, DUST, 0.3, puffs);
        }
        ProtectionKind::VenomSkin => {
            draw_bubble(canvas, middle, 0.98, VENOM, 0.8 * strength);
            let place = around(particles, 0.55);
            particles.smoke(place, LinearRgba::rgb(0.05, 0.25, 0.01), 0.22, puffs);
        }
        ProtectionKind::SunMirror => {
            draw_bubble(canvas, middle, 1.05, color, 1.3 * strength);
            for ray in 0..8 {
                let (sine, cosine) = (ray as f32 / 8.0 * TAU + clock * 0.8).sin_cos();
                let way = canvas.right * cosine * 0.82 + canvas.up * sine;
                canvas.streak(middle + way * 1.08, middle + way * 1.3, 0.035, light(color, 0.9 * strength));
            }
        }
        ProtectionKind::LotusBlessing => {
            for petal in 0..8 {
                let turn = petal as f32 / 8.0 * TAU + clock * 0.5;
                let way = Vec3::new(turn.cos(), 0.0, turn.sin());
                let across = Vec3::new(-turn.sin(), 0.0, turn.cos()) * 0.17;
                let shade = light(color, 0.5 * strength);
                let (root, belly, tip) = (feet + way * 0.25, feet + way * 0.62 + Vec3::Y * 0.12, feet + way * 0.95 + Vec3::Y * 0.42);
                canvas.sheet(&[(root, root, shade), (belly - across, belly + across, shade), (tip, tip, light(color, strength))]);
            }
            let place = around(particles, 0.5);
            particles.burst(
                place,
                color,
                Burst {
                    count: puffs,
                    speed: 0.3,
                    gravity: -1.2,
                    radius: 0.025,
                    lifetime_seconds: 0.9,
                    ..default()
                },
            );
        }
        ProtectionKind::TideBubble => {
            draw_bubble(canvas, middle, 1.05, WATER, 1.1 * strength);
            for wave in 0..3 {
                let lean = 0.5 - wave as f32 * 0.5;
                draw_orbit(canvas, middle, 0.9, clock * 3.2 + wave as f32 * 2.0, lean, 2.8, 0.06, light(WATER, 0.7 * strength));
            }
        }
        ProtectionKind::VoidCloak => {
            for veil in 0..4 {
                let turn = -clock * 3.0 + veil as f32 * TAU / 4.0;
                draw_orbit(canvas, middle, 0.75, turn, 0.5, 2.2, 0.16, paint(LinearRgba::BLACK, 0.75 * strength));
                draw_orbit(canvas, middle, 0.82, turn, 0.5, 2.2, 0.03, light(color, 0.9 * strength));
            }
            let place = around(particles, 0.7);
            particles.smoke(place, LinearRgba::BLACK, 0.2, puffs);
        }
        ProtectionKind::SandVeil => {
            for ring in 0..6 {
                let height = ring as f32 * 0.3 + 0.1;
                let turn = clock * 8.0 + ring as f32 * 1.7;
                draw_orbit(canvas, feet + Vec3::Y * height, 0.72, turn, 0.15, 3.2, 0.09, light(SAND, 0.6 * strength));
            }
            let place = around(particles, 0.6);
            particles.smoke(place, SAND_DUST, 0.24, puffs);
        }
        ProtectionKind::TigerRoar => {
            for stripe in 0..5 {
                let turn = stripe as f32 / 5.0 * TAU + clock * 1.6;
                draw_orbit(canvas, middle, 0.74, turn, 0.9, 0.9, 0.05, light(color, 0.9 * strength));
            }
            let place = around(particles, 0.5);
            particles.flame(place, color, 0.12, puffs);
        }
        ProtectionKind::BloodPact => {
            for vein in 0..5 {
                let turn = clock * 2.4 + vein as f32 * TAU / 5.0;
                let (sine, cosine) = turn.sin_cos();
                let foot = feet + Vec3::new(cosine, 0.0, sine) * 0.7;
                let (sine, cosine) = (turn + 1.2).sin_cos();
                let knee = middle + Vec3::new(cosine, 0.1, sine) * 0.62;
                canvas.ribbon(&[(foot, 0.0, light(BLOOD, strength)), (knee, 0.05, light(BLOOD, 1.1 * strength)), (middle + Vec3::Y * 0.5, 0.0, light(color, strength))]);
            }
            draw_bubble(canvas, middle, 1.0, BLOOD, 0.7 * strength);
        }
        ProtectionKind::BlastVest => {
            for charge in 0..4 {
                let (sine, cosine) = (charge as f32 / 4.0 * TAU + clock * 1.1).sin_cos();
                let place = middle + Vec3::new(cosine * 0.55, 0.25, sine * 0.55);
                draw_bomb(canvas, place, 0.065, clock, (clock * 5.0 + charge as f32).sin() > 0.4);
            }
        }
        ProtectionKind::SmokeBomb => {
            let place = around(particles, 0.4);
            particles.smoke(place.with_y(place.y * 0.8), LinearRgba::rgb(0.03, 0.026, 0.036), 0.6, puffs * 2);
        }
        ProtectionKind::StormBlink => {
            let place = around(particles, 0.4);
            particles.burst(
                place,
                color,
                Burst {
                    count: puffs * 2,
                    speed: 1.5,
                    radius: 0.02,
                    lifetime_seconds: 0.2,
                    ..default()
                },
            );
        }
    }
    if protection.kind != ProtectionKind::SmokeBomb {
        arena.shine(middle, color, 5.0 * strength);
    }
}
