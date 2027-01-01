use glam::{Mat3, Quat, Vec3};

use crate::filters::smooth;
use crate::held_weapon::{WeaponTransform, depth_below_ground};
use crate::weapon_style::WeaponStyle;

const GRAVITY: f32 = 9.8;
const TURNS_FLAT_SECONDS: f32 = 0.35;
const BOUNCE: f32 = 0.22;
const FLOOR_RUB: f32 = 9.0;
const FASTEST_DROP: f32 = 2.5;

// A weapon that has left a beaten hand: it falls, turns onto its flat side and stays where it comes to rest.
pub struct DroppedWeapon {
    transform: WeaponTransform,
    let_go_turn: Quat,
    flat_turn: Quat,
    velocity: Vec3,
    seconds: f32,
}

impl DroppedWeapon {
    pub fn new(transform: WeaponTransform, velocity: Vec3, style: &WeaponStyle) -> Self {
        let size = style.highest_corner - style.lowest_corner;
        let along = (transform.rotation * Vec3::Y).with_y(0.0).normalize_or(transform.rotation * Vec3::X);
        let thin_side = if size.x < size.z { Vec3::X } else { Vec3::Z };
        let up = if (transform.rotation * thin_side).y < 0.0 { Vec3::NEG_Y } else { Vec3::Y };
        let columns = if size.x < size.z { [up, along, up.cross(along)] } else { [along.cross(up), along, up] };
        Self {
            transform,
            let_go_turn: transform.rotation,
            flat_turn: Quat::from_mat3(&Mat3::from_cols(columns[0], columns[1], columns[2])),
            velocity: velocity.clamp_length_max(FASTEST_DROP),
            seconds: 0.0,
        }
    }

    pub fn update(&mut self, seconds: f32, style: &WeaponStyle) -> WeaponTransform {
        self.seconds += seconds;
        self.velocity.y -= GRAVITY * seconds;
        let place = &mut self.transform.translation;
        *place += self.velocity * seconds;
        self.transform.rotation = self.let_go_turn.slerp(self.flat_turn, smooth(self.seconds / TURNS_FLAT_SECONDS));
        let depth = depth_below_ground(style, *place, self.transform.rotation);
        if depth > 0.0 {
            place.y += depth;
            self.velocity.y = if self.seconds > TURNS_FLAT_SECONDS { -self.velocity.y * BOUNCE } else { 0.0 };
            if self.velocity.y < GRAVITY * 0.05 {
                self.velocity.y = 0.0;
            }
            self.velocity *= (-FLOOR_RUB * seconds).exp();
        }
        self.transform
    }
}
