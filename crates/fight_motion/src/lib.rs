mod body;
mod casts;
mod choreography;
mod cloth;
mod error;
mod evasion;
mod filters;
mod flinch;
mod footwork;
mod gait;
mod gestures;
mod held_weapon;
mod joints;
mod limb_pace;
mod limb_reach;
mod liveliness;
mod moves;
mod nunchaku;
mod personality;
mod puppet;
mod ragdoll;
mod settling;
mod skeleton;
mod strike_motion;
mod throwing;
mod view;
mod weapon_style;

pub use cloth::ClothStrip;
pub use error::MotionError;
pub use held_weapon::{TRAIL_SECONDS, TrailSample, WeaponTransform};
pub use moves::MoveLibrary;
pub use puppet::{BodyPoints, OpponentPoints, Puppet, PuppetFrame};
pub use skeleton::{BoneRest, Skeleton};
pub use view::FighterView;

#[cfg(test)]
mod golden_tests;
#[cfg(test)]
mod quality_tests;
