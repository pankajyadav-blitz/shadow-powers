use std::collections::VecDeque;

use fight_core::Weapon;
use glam::{Mat3, Quat, Vec3};

use crate::filters::TurnPursuit;
use crate::nunchaku::SwingingStick;
use crate::weapon_style::{Carry, WeaponStyle, style_of};

pub const TRAIL_SECONDS: f32 = 0.16;
const MOST_TRAIL_SAMPLES: usize = 40;
const TILTS_TRIED: usize = 40;
const LOWEST_WEAPON_POINT: f32 = 0.02;
const LARGEST_TURN_GAP: f32 = 0.9;
const HALVINGS: usize = 14;
const DROPPED_FLAT_BELOW: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponTransform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailSample {
    pub base: Vec3,
    pub tip: Vec3,
    pub age_seconds: f32,
}

// The tilt closest to the wanted one that keeps the whole weapon above the ground, or the least deep one.
fn nearest_clear_rise(wanted: f32, depth: impl Fn(f32) -> f32) -> f32 {
    if depth(wanted) <= 0.0 {
        return wanted;
    }
    let mut least_deep = (f32::INFINITY, wanted);
    for step in 1..=TILTS_TRIED * 2 {
        let offset = step.div_ceil(2) as f32 / TILTS_TRIED as f32 * if step % 2 == 0 { -2.0 } else { 2.0 };
        let mut clear = wanted + offset;
        if clear.abs() > 1.0 {
            continue;
        }
        let deepest = depth(clear);
        if deepest < least_deep.0 {
            least_deep = (deepest, clear);
        }
        if deepest > 0.0 {
            continue;
        }
        let mut too_deep = clear - offset.signum() * 2.0 / TILTS_TRIED as f32;
        for _ in 0..HALVINGS {
            let middle = (clear + too_deep) * 0.5;
            if depth(middle) > 0.0 { too_deep = middle } else { clear = middle }
        }
        return clear;
    }
    least_deep.1
}

pub struct WeaponMoment {
    pub grips: [Vec3; 2],
    pub root_turn: Quat,
    pub is_swinging: bool,
    pub strikes_with_left: bool,
}

pub struct HeldWeapon {
    pub weapon: Weapon,
    pub style: &'static WeaponStyle,
    direction: Vec3,
    turn: TurnPursuit,
    // Rotates the blade around the handle: 0 stands upright, 1 lies flat.
    flatness: f32,
    pub world_direction: Vec3,
    pub transforms: [Option<WeaponTransform>; 2],
    loose_stick: Option<SwingingStick>,
    pub chain: Option<[Vec3; 2]>,
    pub trail: VecDeque<TrailSample>,
}

impl HeldWeapon {
    pub fn new(weapon: Weapon) -> Self {
        let style = style_of(weapon);
        Self {
            weapon,
            style,
            direction: style.guard_direction.normalize(),
            turn: TurnPursuit::resting_at(Quat::IDENTITY),
            flatness: 0.0,
            world_direction: Vec3::Y,
            transforms: [None; 2],
            loose_stick: (style.carry == Carry::Chained).then(SwingingStick::default),
            chain: None,
            trail: VecDeque::with_capacity(MOST_TRAIL_SAMPLES),
        }
    }

    pub fn rest_in_guard(&mut self) {
        self.direction = self.style.guard_direction.normalize();
        self.turn = TurnPursuit::resting_at(Quat::IDENTITY);
        self.loose_stick = self.loose_stick.is_some().then(SwingingStick::default);
        self.trail.clear();
    }

    pub fn turn_toward(&mut self, wanted: Vec3, rate: f32, seconds: f32) {
        let guard = self.style.guard_direction.normalize();
        let target = Quat::from_rotation_arc(guard, wanted.normalize_or(guard));
        self.direction = self.turn.follow(target, rate, LARGEST_TURN_GAP, seconds) * guard;
    }

    pub fn local_direction(&self) -> Vec3 {
        self.direction.normalize_or(self.style.guard_direction)
    }

    pub fn wanted_direction(&self, root_turn: Quat, tipped: Quat) -> Vec3 {
        root_turn * tipped * self.local_direction()
    }

    // The lowest grip decides, because a pair points both weapons the same way.
    pub fn clear_direction(&mut self, wanted: Vec3, grips: [Vec3; 2], root_turn: Quat) -> Vec3 {
        let is_pair = self.style.carry == Carry::Pair;
        let grip_height = if is_pair { grips[0].y.min(grips[1].y) } else { grips[1].y };
        let (low, high) = (self.style.lowest_corner, self.style.highest_corner);
        let blade_width = low.x.abs().max(high.x);
        self.flatness = 1.0 - ((grip_height - blade_width * 0.4 - 0.1) / blade_width.max(DROPPED_FLAT_BELOW)).clamp(0.0, 1.0);
        // Near the ground the weapon lies flat beside the body.
        let lying = wanted.y * (1.0 - self.flatness);
        let tilted = |rise: f32| {
            // A swing that would pass through the ground goes around the right side of the body instead.
            let around = root_turn * Vec3::NEG_X * (rise - wanted.y).abs();
            let level = (Vec3::new(wanted.x, 0.0, wanted.z) + around).normalize_or(root_turn * Vec3::Z);
            (level * (1.0 - rise * rise).max(0.0).sqrt() + Vec3::Y * rise).normalize_or(Vec3::Y)
        };
        let depth = |rise: f32| {
            let rotation = Quat::from_mat3(&self.blade_axes(tilted(rise), root_turn));
            self.depth_below_ground(Vec3::Y * grip_height, rotation)
        };
        tilted(nearest_clear_rise(lying, depth))
    }

    // How far the hands have to rise so that the weapon does not enter the ground.
    pub fn missing_height(&self, grip: Vec3, root_turn: Quat) -> f32 {
        self.depth_below_ground(grip, Quat::from_mat3(&self.blade_axes(self.world_direction, root_turn)))
    }

    fn blade_axes(&self, direction: Vec3, root_turn: Quat) -> Mat3 {
        let sideways = (root_turn * Vec3::X).lerp(Vec3::Y, self.flatness);
        let across = direction
            .cross(sideways)
            .try_normalize()
            .unwrap_or_else(|| direction.cross(root_turn * Vec3::Z).normalize_or(root_turn * Vec3::X));
        Mat3::from_cols(across, direction, across.cross(direction))
    }

    fn depth_below_ground(&self, grip: Vec3, rotation: Quat) -> f32 {
        depth_below_ground(self.style, grip, rotation)
    }

    pub fn update(&mut self, seconds: f32, moment: &WeaponMoment) {
        for sample in &mut self.trail {
            sample.age_seconds += seconds;
        }
        while self.trail.front().is_some_and(|sample| sample.age_seconds >= TRAIL_SECONDS) {
            self.trail.pop_front();
        }
        if !self.style.is_held() {
            return;
        }
        let direction = self.world_direction;
        let rotation = Quat::from_mat3(&self.blade_axes(direction, moment.root_turn));
        let held_at = |grip: Vec3| WeaponTransform {
            translation: grip + Vec3::Y * self.depth_below_ground(grip, rotation),
            rotation,
            scale: self.style.scale,
        };
        let [left, right] = moment.grips;
        self.transforms = [Some(held_at(right)), (self.style.carry == Carry::Pair).then(|| held_at(left))];
        let striking_grip = if moment.strikes_with_left && self.style.carry == Carry::Pair { left } else { right };
        let mut edge = self.style.edge.map(|distance| striking_grip + direction * distance);
        if let Some(stick) = &mut self.loose_stick {
            stick.update(edge[1], seconds);
            let [top, bottom] = stick.ends;
            let stick_turn = Quat::from_rotation_arc(Vec3::Y, (top - bottom).normalize_or(Vec3::Y));
            let middle = top.midpoint(bottom);
            self.transforms[1] = Some(WeaponTransform {
                translation: middle + Vec3::Y * depth_below_ground(self.style, middle, stick_turn),
                rotation: stick_turn,
                scale: self.style.scale,
            });
            self.chain = Some([edge[1], top]);
            edge = stick.ends;
        }
        if moment.is_swinging {
            if self.trail.len() == MOST_TRAIL_SAMPLES {
                self.trail.pop_front();
            }
            self.trail.push_back(TrailSample { base: edge[0].lerp(edge[1], 0.4), tip: edge[1], age_seconds: 0.0 });
        }
    }
}

fn depth_below_ground(style: &WeaponStyle, grip: Vec3, rotation: Quat) -> f32 {
    let up = rotation.inverse() * Vec3::Y;
    let lowest = (up * style.lowest_corner).min(up * style.highest_corner).element_sum();
    (LOWEST_WEAPON_POINT * 0.5 - grip.y - lowest).max(0.0)
}
