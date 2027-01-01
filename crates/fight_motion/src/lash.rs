use glam::Vec3;

const PART_COUNT: usize = 14;
const LONGEST_STEP_SECONDS: f32 = 1.0 / 170.0;
const LONGEST_STEPPED_SECONDS: f32 = 0.1;
const GRAVITY: f32 = 9.81;
const AIR_DRAG: f32 = 1.6;
const FLOOR_RUB: f32 = 12.0;
const LENGTH_PASSES: usize = 14;
const LOWEST_POINT: f32 = 0.015;
const TELEPORT_DISTANCE: f32 = 0.8;
// The part next to the handle still follows the handle's direction.
const STIFF_START: f32 = 0.35;
// A crack runs along the lash: the tip is straightened last.
const CRACK_DELAY: f32 = 0.55;

// The flexible part of a whip or a chain, from the end of the handle to the tip.
pub struct Lash {
    pub points: [Vec3; PART_COUNT + 1],
    velocities: [Vec3; PART_COUNT + 1],
    length: f32,
    anchor: Option<Vec3>,
}

pub struct LashMoment {
    pub anchor: Vec3,
    pub direction: Vec3,
    // 1: cracked out to its full length.
    pub crack: f32,
}

impl Lash {
    pub fn new(length: f32) -> Self {
        Self { points: [Vec3::ZERO; PART_COUNT + 1], velocities: [Vec3::ZERO; PART_COUNT + 1], length, anchor: None }
    }

    pub fn forget(&mut self) {
        self.anchor = None;
    }

    pub fn update(&mut self, moment: &LashMoment, seconds: f32) {
        let from = match self.anchor {
            Some(before) if before.distance(moment.anchor) < TELEPORT_DISTANCE => before,
            _ => {
                let hanging = (Vec3::NEG_Y + moment.direction.with_y(0.0) * 0.4).normalize();
                let part = self.length / PART_COUNT as f32;
                self.points = std::array::from_fn(|index| {
                    let point = moment.anchor + hanging * (part * index as f32);
                    let below = (LOWEST_POINT - point.y).max(0.0);
                    point + Vec3::Y * below + moment.direction.with_y(0.0) * below
                });
                self.velocities = [Vec3::ZERO; PART_COUNT + 1];
                moment.anchor
            }
        };
        self.anchor = Some(moment.anchor);
        let stepped_seconds = seconds.min(LONGEST_STEPPED_SECONDS);
        if stepped_seconds > 1e-5 {
            let steps = (stepped_seconds / LONGEST_STEP_SECONDS).ceil();
            for step in 1..=steps as usize {
                self.step(from.lerp(moment.anchor, step as f32 / steps), moment, stepped_seconds / steps);
            }
        }
        if moment.crack > 0.0 {
            self.straighten(moment);
        }
    }

    fn step(&mut self, anchor: Vec3, moment: &LashMoment, seconds: f32) {
        let before = self.points;
        for (point, velocity) in self.points.iter_mut().zip(&mut self.velocities) {
            *velocity = *velocity * (-AIR_DRAG * seconds).exp() - Vec3::Y * (GRAVITY * seconds);
            *point += *velocity * seconds;
        }
        let part = self.length / PART_COUNT as f32;
        for _ in 0..LENGTH_PASSES {
            self.points[0] = anchor;
            self.points[1] = self.points[1].lerp(anchor + moment.direction * part, STIFF_START);
            for index in 0..PART_COUNT {
                let along = self.points[index + 1] - self.points[index];
                let length = along.length().max(1e-5);
                let correction = along * ((length - part) / length);
                let near_share = if index == 0 { 0.0 } else { 0.5 };
                self.points[index] += correction * near_share;
                self.points[index + 1] -= correction * (1.0 - near_share);
            }
            for point in &mut self.points[1..] {
                point.y = point.y.max(LOWEST_POINT);
            }
        }
        for index in 0..=PART_COUNT {
            self.velocities[index] = (self.points[index] - before[index]) / seconds;
            if self.points[index].y < LOWEST_POINT + 0.004 {
                self.velocities[index] *= (-FLOOR_RUB * seconds).exp();
            }
        }
    }

    fn straighten(&mut self, moment: &LashMoment) {
        for (index, point) in self.points.iter_mut().enumerate() {
            let share = index as f32 / PART_COUNT as f32;
            let weight = ((moment.crack * (1.0 + CRACK_DELAY) - share * CRACK_DELAY)).clamp(0.0, 1.0);
            let straight = moment.anchor + moment.direction * (self.length * share);
            *point = point.lerp(straight, weight * weight * (3.0 - 2.0 * weight));
            point.y = point.y.max(LOWEST_POINT);
        }
    }
}
