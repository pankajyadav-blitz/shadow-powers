use fight_core::FighterName;
use glam::{Vec3, vec3};

use crate::body::Region;

const POINT_COUNT: usize = 8;
const LONGEST_STEP_SECONDS: f32 = 1.0 / 110.0;
const REFERENCE_STEP_SECONDS: f32 = 1.0 / 120.0;
const DRAG_PER_STEP: f32 = 0.975;
const STRETCH_PASSES: usize = 5;
const TELEPORT_DISTANCE: f32 = 0.8;
const LONGEST_STEPPED_SECONDS: f32 = 0.1;

#[derive(Clone, Debug)]
pub struct ClothStrip {
    pub points: [Vec3; POINT_COUNT],
    pub half_width: f32,
}

#[derive(Clone, Copy)]
pub struct TiedAt {
    pub region: Region,
    pub offset: Vec3,
}

pub struct ClothMotion {
    pub tied_at: TiedAt,
    half_width: f32,
    segment: f32,
    points: [Vec3; POINT_COUNT],
    velocities: [Vec3; POINT_COUNT],
    anchor: Option<Vec3>,
    phase: f32,
}

pub fn strips_worn_by(fighter: FighterName) -> Vec<ClothMotion> {
    let headband: [(f32, f32, Region, Vec3); 2] = [
        (0.6, 0.018, Region::Head, vec3(0.02, 0.12, -0.12)),
        (0.48, 0.015, Region::Head, vec3(-0.02, 0.11, -0.12)),
    ];
    let belt = [
        (0.46, 0.026, Region::Pelvis, vec3(0.08, 0.06, 0.13)),
        (0.4, 0.024, Region::Pelvis, vec3(-0.08, 0.06, 0.13)),
    ];
    let has_headband = matches!(fighter, FighterName::Kai | FighterName::Kenji);
    let worn = headband.iter().filter(|_| has_headband).chain(&belt);
    worn.enumerate()
        .map(|(index, &(length, half_width, region, offset))| ClothMotion {
            tied_at: TiedAt { region, offset },
            half_width,
            segment: length / (POINT_COUNT - 1) as f32,
            points: [Vec3::ZERO; POINT_COUNT],
            velocities: [Vec3::ZERO; POINT_COUNT],
            anchor: None,
            phase: fighter as usize as f32 * 1.7 + index as f32 * 2.3,
        })
        .collect()
}

impl ClothMotion {
    pub fn strip(&self) -> ClothStrip {
        ClothStrip { points: self.points, half_width: self.half_width }
    }

    pub fn update(&mut self, anchor: Vec3, seconds: f32, wind: Vec3) {
        let from = match self.anchor {
            Some(before) if before.distance(anchor) < TELEPORT_DISTANCE => before,
            _ => {
                self.points = std::array::from_fn(|index| anchor - Vec3::Y * (index as f32 * self.segment));
                self.velocities = [Vec3::ZERO; POINT_COUNT];
                anchor
            }
        };
        self.anchor = Some(anchor);
        self.phase += seconds;
        let stepped_seconds = seconds.min(LONGEST_STEPPED_SECONDS);
        if stepped_seconds <= 1e-5 {
            self.points[0] = anchor;
            return;
        }
        let steps = (stepped_seconds / LONGEST_STEP_SECONDS).ceil();
        for step in 1..=steps as usize {
            self.step(from.lerp(anchor, step as f32 / steps), stepped_seconds / steps, wind);
        }
    }

    fn step(&mut self, anchor: Vec3, seconds: f32, wind: Vec3) {
        let gusts = |speed: f32| (self.phase * speed).sin();
        let aside = wind.cross(Vec3::Y).normalize_or_zero();
        let wind = wind * (1.0 + gusts(2.3) * 0.5) + Vec3::Y * (gusts(5.1) * 1.4) + aside * (gusts(3.4) * 1.2);
        let drag = DRAG_PER_STEP.powf(seconds / REFERENCE_STEP_SECONDS);
        let before = self.points;
        for index in 0..POINT_COUNT {
            let flutter = (self.phase * 9.0 - index as f32 * 1.1).sin() * 1.6;
            self.velocities[index] = self.velocities[index] * drag + (wind + Vec3::Y * (flutter - 6.0)) * seconds;
            self.points[index] += self.velocities[index] * seconds;
            self.points[index].y = self.points[index].y.max(0.015);
        }
        for _ in 0..STRETCH_PASSES {
            self.points[0] = anchor;
            for index in 1..POINT_COUNT {
                let along = self.points[index] - self.points[index - 1];
                let length = along.length().max(1e-5);
                let correction = along * ((length - self.segment) / length * if index == 1 { 1.0 } else { 0.5 });
                self.points[index] -= correction;
                if index > 1 {
                    self.points[index - 1] += correction;
                }
            }
        }
        for index in 0..POINT_COUNT {
            self.velocities[index] = (self.points[index] - before[index]) / seconds;
        }
    }
}
