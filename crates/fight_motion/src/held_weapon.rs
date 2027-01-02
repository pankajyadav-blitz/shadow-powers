use std::collections::VecDeque;

use fight_core::Weapon;
use glam::{Mat3, Quat, Vec3};

use crate::body::Forearm;
use crate::dropped_weapon::DroppedWeapon;
use crate::filters::TurnPursuit;
use crate::joints::Side;
use crate::lash::{Lash, LashMoment};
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
    // Turned like the world.
    pub forearms: [Forearm; 2],
    pub root_turn: Quat,
    pub is_swinging: bool,
    pub strikes_with_left: bool,
    // 1 at the moment a whip or a chain is cracked out to its full length.
    pub crack: f32,
    pub is_let_go: bool,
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
    pub lash: Option<Lash>,
    dropped: [Option<DroppedWeapon>; 2],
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
            lash: style.lash_from.map(|handle_end| Lash::new(style.edge[1] - handle_end)),
            dropped: [None, None],
            trail: VecDeque::with_capacity(MOST_TRAIL_SAMPLES),
        }
    }

    pub fn rest_in_guard(&mut self) {
        self.direction = self.style.guard_direction.normalize();
        self.turn = TurnPursuit::resting_at(Quat::IDENTITY);
        self.loose_stick = self.loose_stick.is_some().then(SwingingStick::default);
        if let Some(lash) = &mut self.lash {
            lash.forget();
        }
        self.pick_up();
        self.trail.clear();
    }

    pub fn is_dropped(&self) -> bool {
        self.dropped[0].is_some()
    }

    pub fn is_in_hand(&self, side: Side) -> bool {
        self.style.is_held() && !self.is_dropped() && (side == Side::Right || self.style.carry == Carry::Pair)
    }

    fn pick_up(&mut self) {
        self.dropped = [None, None];
    }

    fn fall_from_hands(&mut self, before: [Option<WeaponTransform>; 2], seconds: f32) {
        for hand in 0..2 {
            let Some(held) = self.transforms[hand] else { continue };
            let before = before[hand].unwrap_or(held);
            let dropped = self.dropped[hand].get_or_insert_with(|| DroppedWeapon::new(before, (held.translation - before.translation) / seconds.max(1e-3), self.style));
            self.transforms[hand] = Some(dropped.update(seconds, self.style));
        }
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
    pub fn clear_direction(&mut self, wanted: Vec3, grips: [Vec3; 2], aim: f32, root_turn: Quat) -> Vec3 {
        let is_pair = self.style.carry == Carry::Pair;
        let grip_height = if is_pair { grips[0].y.min(grips[1].y) } else { grips[1].y };
        let (low, high) = (self.style.lowest_corner, self.style.highest_corner);
        let blade_width = low.x.abs().max(high.x);
        self.flatness = 1.0 - ((grip_height - blade_width * 0.4 - 0.1) / blade_width.max(DROPPED_FLAT_BELOW)).clamp(0.0, 1.0);
        // Near the ground the weapon lies flat beside the body, unless it is on its way to the opponent.
        let lying = wanted.y * (1.0 - self.flatness * (1.0 - aim));
        let tilted = |rise: f32| {
            // A swing that would pass through the ground goes around the right side of the body instead.
            risen(wanted, rise, root_turn * Vec3::NEG_X, root_turn)
        };
        let depth = |rise: f32| self.depth_below_ground(Vec3::Y * grip_height, self.turn_along(tilted(rise), root_turn));
        tilted(nearest_clear_rise(lying, depth))
    }

    // How far the hands have to rise so that the weapon does not enter the ground.
    pub fn missing_height(&self, grip: Vec3, forearm: Forearm, side: Side, root_turn: Quat) -> f32 {
        self.depth_below_ground(grip, self.turn_in_hand(grip, forearm, side, root_turn).1)
    }

    fn turn_along(&self, direction: Vec3, root_turn: Quat) -> Quat {
        blade_turn(direction, (root_turn * Vec3::X).lerp(Vec3::Y, self.flatness), root_turn)
    }

    // Where the weapon in this hand points, and how it is turned.
    fn turn_in_hand(&self, grip: Vec3, forearm: Forearm, side: Side, root_turn: Quat) -> (Vec3, Quat) {
        if !self.style.sits_on_forearm {
            return (self.world_direction, self.turn_along(self.world_direction, root_turn));
        }
        let outward = root_turn * Vec3::X * side.outward();
        let turned = |rise: f32| {
            let direction = if rise == forearm.along.y { forearm.along } else { risen(forearm.along, rise, outward, root_turn) };
            (direction, blade_turn(direction, -forearm.hinge, root_turn))
        };
        turned(nearest_clear_rise(forearm.along.y, |rise| self.depth_below_ground(grip, turned(rise).1)))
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
        let held_in = |side: Side| {
            let grip = moment.grips[side.index()];
            let (direction, rotation) = self.turn_in_hand(grip, moment.forearms[side.index()], side, moment.root_turn);
            let translation = grip + Vec3::Y * self.depth_below_ground(grip, rotation);
            (direction, WeaponTransform { translation, rotation, scale: self.style.scale })
        };
        let is_pair = self.style.carry == Carry::Pair;
        let striking_side = if moment.strikes_with_left && is_pair { Side::Left } else { Side::Right };
        let (striking_grip, direction) = (moment.grips[striking_side.index()], held_in(striking_side).0);
        let before = self.transforms;
        self.transforms = [Some(held_in(Side::Right).1), is_pair.then(|| held_in(Side::Left).1)];
        let (mut grip, mut direction) = (striking_grip, direction);
        if moment.is_let_go {
            self.fall_from_hands(before, seconds);
            if let Some(lying) = self.transforms[0] {
                (grip, direction) = (lying.translation, lying.rotation * Vec3::Y);
            }
        } else {
            self.pick_up();
        }
        let mut edge = self.style.edge.map(|distance| grip + direction * distance);
        if let (Some(lash), Some(handle_end)) = (&mut self.lash, self.style.lash_from) {
            lash.update(&LashMoment { anchor: grip + direction * handle_end, direction, crack: moment.crack }, seconds);
            edge = [lash.points[lash.points.len() / 2], lash.points[lash.points.len() - 1]];
        }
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

// The wanted direction at another steepness, swung around on the given side.
fn risen(wanted: Vec3, rise: f32, aside: Vec3, root_turn: Quat) -> Vec3 {
    let level = (wanted.with_y(0.0) + aside * (rise - wanted.y).abs()).normalize_or(root_turn * Vec3::Z);
    (level * (1.0 - rise * rise).max(0.0).sqrt() + Vec3::Y * rise).normalize_or(Vec3::Y)
}

fn blade_turn(direction: Vec3, sideways: Vec3, root_turn: Quat) -> Quat {
    let across = direction
        .cross(sideways)
        .try_normalize()
        .unwrap_or_else(|| direction.cross(root_turn * Vec3::Z).normalize_or(root_turn * Vec3::X));
    Quat::from_mat3(&Mat3::from_cols(across, direction, across.cross(direction)))
}

pub fn depth_below_ground(style: &WeaponStyle, grip: Vec3, rotation: Quat) -> f32 {
    let up = rotation.inverse() * Vec3::Y;
    let lowest = (up * style.lowest_corner).min(up * style.highest_corner).element_sum();
    (LOWEST_WEAPON_POINT * 0.5 - grip.y - lowest).max(0.0)
}
