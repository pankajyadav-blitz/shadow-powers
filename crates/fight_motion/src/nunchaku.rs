use glam::Vec3;

const CHAIN_LENGTH: f32 = 0.13;
const STICK_LENGTH: f32 = 0.32;
const LONGEST_STEP_SECONDS: f32 = 1.0 / 170.0;
const REFERENCE_STEP_SECONDS: f32 = 1.0 / 180.0;
const DRAG_PER_STEP: f32 = 0.996;
const GRAVITY: f32 = 9.81;
const LENGTH_PASSES: usize = 6;
const TELEPORT_DISTANCE: f32 = 0.8;
const LOWEST_POINT: f32 = 0.02;
const LONGEST_STEPPED_SECONDS: f32 = 0.1;

// The loose half of the nunchaku: its two ends hang from the chain.
#[derive(Default)]
pub struct SwingingStick {
    pub ends: [Vec3; 2],
    velocities: [Vec3; 2],
    anchor: Option<Vec3>,
}

impl SwingingStick {
    pub fn update(&mut self, anchor: Vec3, seconds: f32) {
        let from = match self.anchor {
            Some(before) if before.distance(anchor) < TELEPORT_DISTANCE => before,
            _ => {
                let top = anchor - Vec3::Y * CHAIN_LENGTH;
                self.ends = [top, top - Vec3::Y * STICK_LENGTH];
                self.velocities = [Vec3::ZERO; 2];
                anchor
            }
        };
        self.anchor = Some(anchor);
        let stepped_seconds = seconds.min(LONGEST_STEPPED_SECONDS);
        if stepped_seconds <= 1e-5 {
            return;
        }
        let steps = (stepped_seconds / LONGEST_STEP_SECONDS).ceil();
        for step in 1..=steps as usize {
            self.step(from.lerp(anchor, step as f32 / steps), stepped_seconds / steps);
        }
    }

    fn step(&mut self, anchor: Vec3, seconds: f32) {
        let before = self.ends;
        let drag = DRAG_PER_STEP.powf(seconds / REFERENCE_STEP_SECONDS);
        for (end, velocity) in self.ends.iter_mut().zip(&mut self.velocities) {
            *velocity = *velocity * drag - Vec3::Y * (GRAVITY * seconds);
            *end += *velocity * seconds;
        }
        let [top, bottom] = &mut self.ends;
        for _ in 0..LENGTH_PASSES {
            *top = anchor + (*top - anchor).normalize_or(Vec3::NEG_Y) * CHAIN_LENGTH;
            let along = *bottom - *top;
            let length = along.length().max(1e-5);
            let correction = along * ((length - STICK_LENGTH) / length * 0.5);
            *top += correction;
            *bottom -= correction;
        }
        for end in &mut self.ends {
            end.y = end.y.max(LOWEST_POINT);
        }
        for index in 0..2 {
            self.velocities[index] = (self.ends[index] - before[index]) / seconds;
        }
    }
}
