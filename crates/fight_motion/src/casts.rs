use fight_core::PowerKind;
use glam::{Vec3, vec3};

use crate::filters::{Key, curve_through, smooth};
use crate::joints::{Pose, Side};
use crate::limb_reach::{lower_body, move_wrist, twist_upper_body};

const CHARGE_SECONDS: f32 = 0.3;
const TOTAL_SECONDS: f32 = 0.72;
const SUPER_CHARGE_SECONDS: f32 = 0.95;
const SUPER_TOTAL_SECONDS: f32 = 2.5;
const SUPER_SIZE: f32 = 1.2;
// The shown hand trails behind its keys.
const SOFTENING_LAG_SECONDS: f32 = 0.028;

#[derive(Clone, Copy)]
struct Stance {
    hands: [Vec3; 2],
    depth: f32,
    lean: f32,
    twist: f32,
}

struct CastMotion {
    charge: Stance,
    release: Stance,
    release_seconds: f32,
    is_sweep: bool,
}

const fn stance(left: Vec3, right: Vec3, depth: f32, lean: f32, twist: f32) -> Stance {
    Stance { hands: [left, right], depth, lean, twist }
}

const fn throwing(charge: Stance, release: Stance) -> CastMotion {
    CastMotion { charge, release, release_seconds: 0.1, is_sweep: false }
}

const fn lasting(release_seconds: f32, motion: CastMotion) -> CastMotion {
    CastMotion { release_seconds, ..motion }
}

static FIRE: CastMotion = throwing(
    stance(vec3(-0.2, 1.02, -0.04), vec3(-0.24, 0.94, -0.02), 0.09, 0.0, 0.0),
    stance(vec3(0.05, 1.3, 0.62), vec3(-0.05, 1.22, 0.62), 0.09, 0.12, 0.0),
);
static LIGHTNING: CastMotion = throwing(
    stance(vec3(0.2, 1.2, 0.28), vec3(-0.2, 1.98, 0.02), 0.09, 0.0, 0.0),
    stance(vec3(0.18, 1.15, 0.2), vec3(-0.06, 1.25, 0.6), 0.09, 0.12, 0.0),
);
static GROUND: CastMotion = throwing(
    stance(vec3(0.16, 1.85, 0.08), vec3(-0.16, 1.85, 0.08), 0.0, 0.0, 0.0),
    stance(vec3(0.12, 0.42, 0.52), vec3(-0.12, 0.42, 0.52), 0.36, 0.62, 0.0),
);
static WIND: CastMotion = CastMotion {
    charge: stance(vec3(0.3, 1.15, -0.1), vec3(0.42, 1.3, 0.22), 0.12, 0.02, 0.55),
    release: stance(vec3(0.3, 1.05, 0.2), vec3(-0.6, 1.28, 0.2), 0.1, 0.08, -0.6),
    release_seconds: 0.2,
    is_sweep: true,
};
static POISON: CastMotion = lasting(0.16, throwing(
    stance(vec3(0.15, 1.35, 0.42), vec3(-0.32, 1.62, -0.24), 0.08, -0.06, -0.45),
    stance(vec3(0.25, 0.98, 0.0), vec3(0.04, 1.2, 0.6), 0.1, 0.2, 0.4),
));
static IRON: CastMotion = throwing(
    stance(vec3(0.2, 0.86, 0.24), vec3(-0.2, 0.86, 0.24), 0.3, 0.42, -0.35),
    stance(vec3(0.2, 0.9, 0.2), vec3(-0.2, 0.9, 0.2), 0.32, 0.5, -0.5),
);
static SHADOW: CastMotion = lasting(0.3, throwing(
    stance(vec3(0.04, 1.0, 0.36), vec3(-0.04, 0.96, 0.36), 0.1, 0.55, 0.0),
    stance(vec3(0.2, 1.05, 0.2), vec3(-0.2, 1.05, 0.2), 0.12, 0.08, 0.0),
));
static SUN: CastMotion = lasting(0.13, throwing(
    stance(vec3(-0.1, 1.24, 0.24), vec3(0.1, 1.18, 0.24), 0.14, 0.14, 0.0),
    stance(vec3(0.62, 1.52, 0.06), vec3(-0.62, 1.52, 0.06), 0.03, -0.12, 0.0),
));
static JAVELIN: CastMotion = lasting(0.13, throwing(
    stance(vec3(0.12, 1.42, 0.44), vec3(-0.36, 1.62, -0.3), 0.1, -0.1, -0.6),
    stance(vec3(0.28, 1.0, -0.06), vec3(-0.02, 1.36, 0.64), 0.12, 0.24, 0.55),
));
static TIDE: CastMotion = lasting(0.2, throwing(
    stance(vec3(0.24, 0.52, 0.16), vec3(-0.24, 0.52, 0.16), 0.3, 0.4, 0.0),
    stance(vec3(0.22, 1.72, 0.42), vec3(-0.22, 1.72, 0.42), 0.02, -0.06, 0.0),
));
static VOID: CastMotion = lasting(0.18, throwing(
    stance(vec3(0.26, 1.02, 0.0), vec3(-0.08, 1.3, 0.66), 0.1, 0.12, 0.35),
    stance(vec3(0.2, 1.05, 0.12), vec3(-0.08, 1.16, 0.18), 0.14, -0.04, -0.3),
));

// Seconds from the release, then the left and the right hand (leftward, up, forward), body depth, lean, and twist to the left.
pub type CastKey = Key<9>;

// From behind the right hip up over the head, as if both hands scooped the sand off the ground.
const SAND_BLAST: &[CastKey] = &[
    (-0.3, [0.2, 1.1, 0.25, -0.25, 1.0, 0.2, 0.05, 0.05, 0.0]), (-0.09, [-0.08, 0.62, 0.28, -0.46, 0.56, -0.02, 0.26, 0.3, -0.6]),
    (0.03, [0.28, 1.15, 0.55, 0.0, 1.05, 0.62, 0.14, 0.12, 0.2]), (0.15, [0.5, 1.64, 0.35, 0.14, 1.7, 0.48, 0.02, -0.06, 0.5]), (0.42, [0.4, 1.3, 0.3, -0.05, 1.25, 0.4, 0.03, 0.0, 0.2]),
];
const SANDSTORM: &[CastKey] = &[
    (-0.95, [0.2, 1.1, 0.3, -0.2, 1.1, 0.3, 0.05, 0.05, 0.0]), (-0.55, [0.2, 0.62, 0.36, -0.5, 0.6, 0.0, 0.26, 0.28, -0.5]), (-0.16, [0.46, 0.55, 0.12, -0.16, 0.55, 0.4, 0.32, 0.34, 0.5]),
    (0.05, [0.52, 1.62, 0.3, -0.52, 1.62, 0.3, 0.02, -0.08, 0.0]), (0.36, [0.2, 1.82, 0.36, -0.58, 1.42, 0.14, 0.08, 0.02, -0.5]), (0.7, [0.58, 1.42, 0.14, -0.2, 1.82, 0.36, 0.08, 0.02, 0.5]),
    (1.04, [0.2, 1.82, 0.36, -0.58, 1.42, 0.14, 0.08, 0.02, -0.5]), (1.36, [0.5, 1.4, 0.2, -0.3, 1.5, 0.3, 0.05, 0.0, 0.3]), (1.55, [0.3, 1.2, 0.3, -0.3, 1.2, 0.3, 0.04, 0.0, 0.0]),
];
const CROUCH_BEFORE_THE_LEAP: &[CastKey] = &[
    (-0.3, [0.28, 1.0, 0.34, -0.28, 1.0, 0.34, 0.06, 0.1, 0.0]), (-0.12, [0.3, 0.66, 0.16, -0.3, 0.66, 0.16, 0.26, 0.34, 0.0]), (0.0, [0.3, 0.6, 0.02, -0.3, 0.6, 0.02, 0.3, 0.4, 0.0]),
    (0.42, [0.3, 0.9, 0.3, -0.3, 0.9, 0.3, 0.05, 0.1, 0.0]),
];
const ROAR: &[CastKey] = &[
    (-0.95, [0.26, 1.1, 0.34, -0.26, 1.1, 0.34, 0.05, 0.08, 0.0]), (-0.5, [-0.06, 0.95, 0.3, 0.06, 0.88, 0.36, 0.2, 0.4, 0.0]), (-0.12, [-0.1, 0.9, 0.28, 0.1, 0.84, 0.34, 0.26, 0.5, 0.0]),
    (0.06, [0.66, 1.3, 0.1, -0.66, 1.3, 0.1, -0.1, -0.38, 0.0]), (0.45, [0.68, 1.42, 0.02, -0.68, 1.42, 0.02, -0.06, -0.46, 0.07]), (0.85, [0.7, 1.34, 0.06, -0.7, 1.34, 0.06, -0.08, -0.4, -0.07]),
    (1.2, [0.66, 1.4, 0.04, -0.66, 1.4, 0.04, -0.08, -0.4, 0.0]), (1.55, [0.34, 1.05, 0.34, -0.34, 1.05, 0.34, 0.08, 0.1, 0.0]),
];
// A claw reaches out and drags the blood back to the chest.
// The thread of blood runs from the left hand for 0.45 s, so that hand stays out.
const BLOOD_DRAIN: &[CastKey] = &[
    (-0.3, [0.2, 1.2, 0.2, -0.16, 1.2, 0.3, 0.04, 0.0, 0.0]), (-0.1, [0.34, 1.42, -0.18, -0.14, 1.28, 0.38, 0.1, -0.08, 0.5]), (0.02, [0.04, 1.42, 0.64, -0.3, 1.08, 0.04, 0.1, 0.16, -0.4]),
    (0.12, [0.04, 1.42, 0.66, -0.32, 1.06, 0.0, 0.12, 0.18, -0.44]), (0.32, [0.1, 1.34, 0.46, -0.28, 1.08, 0.06, 0.14, 0.0, -0.12]), (0.42, [0.14, 1.28, 0.4, -0.26, 1.1, 0.12, 0.12, -0.05, 0.0]),
];
const CRIMSON_BLOOM: &[CastKey] = &[
    (-0.95, [0.16, 1.2, 0.3, -0.2, 1.2, 0.2, 0.04, 0.0, 0.0]), (-0.5, [0.06, 0.9, 0.34, -0.06, 0.86, 0.34, 0.16, 0.24, 0.0]), (-0.14, [0.3, 1.4, -0.14, -0.3, 1.4, -0.14, 0.1, -0.14, 0.0]),
    (0.04, [0.2, 1.46, 0.6, -0.2, 1.46, 0.6, 0.12, 0.18, 0.0]), (0.34, [0.24, 1.1, 0.2, -0.14, 1.46, 0.58, 0.14, 0.04, 0.35]), (0.66, [0.14, 1.46, 0.58, -0.24, 1.1, 0.2, 0.14, 0.04, -0.35]),
    (0.98, [0.24, 1.1, 0.2, -0.14, 1.46, 0.58, 0.14, 0.04, 0.35]), (1.28, [0.5, 1.55, 0.12, -0.5, 1.55, 0.12, 0.04, -0.14, 0.0]), (1.55, [0.25, 1.15, 0.25, -0.25, 1.15, 0.25, 0.04, 0.0, 0.0]),
];
// The fuse is lit in front of the chest before the arm goes back.
const TIME_BOMB: &[CastKey] = &[
    (-0.3, [0.06, 1.14, 0.34, -0.08, 1.14, 0.34, 0.06, 0.1, 0.0]), (-0.21, [0.06, 1.16, 0.34, -0.03, 1.24, 0.34, 0.06, 0.12, 0.05]), (-0.07, [0.16, 1.45, 0.42, -0.36, 1.66, -0.2, 0.1, -0.12, -0.6]),
    (0.03, [0.28, 1.1, 0.1, -0.1, 1.74, 0.5, 0.06, 0.14, 0.3]), (0.13, [0.3, 1.0, -0.04, 0.08, 1.1, 0.5, 0.14, 0.3, 0.5]), (0.42, [0.26, 1.1, 0.15, -0.1, 1.05, 0.36, 0.06, 0.1, 0.2]),
];
const BOMB_RAIN: &[CastKey] = &[
    (-0.95, [0.06, 1.14, 0.34, -0.08, 1.14, 0.34, 0.06, 0.1, 0.0]), (-0.6, [0.06, 1.16, 0.34, -0.02, 1.26, 0.34, 0.08, 0.14, 0.05]), (-0.4, [0.06, 1.14, 0.34, -0.06, 1.16, 0.36, 0.08, 0.14, 0.0]), (-0.14, [0.18, 1.45, 0.4, -0.36, 1.62, -0.18, 0.12, -0.12, -0.6]),
    (0.03, [0.3, 1.3, 0.0, -0.08, 1.74, 0.5, 0.06, 0.14, 0.3]), (0.26, [0.36, 1.62, -0.18, -0.16, 1.2, 0.42, 0.12, -0.08, 0.6]), (0.43, [0.08, 1.74, 0.5, -0.3, 1.3, 0.0, 0.06, 0.14, -0.3]),
    (0.66, [0.16, 1.2, 0.42, -0.36, 1.62, -0.18, 0.12, -0.08, -0.6]), (0.83, [0.3, 1.3, 0.0, -0.08, 1.74, 0.5, 0.06, 0.14, 0.3]), (1.06, [0.36, 1.62, -0.18, -0.16, 1.2, 0.42, 0.12, -0.08, 0.6]),
    (1.23, [0.08, 1.74, 0.5, -0.3, 1.2, 0.05, 0.06, 0.16, -0.3]), (1.55, [0.2, 1.1, 0.34, -0.24, 1.1, 0.3, 0.06, 0.08, 0.0]),
];
// Crossed sleeves fly open while the whole body turns.
const BLOSSOM_RING: &[CastKey] = &[
    (-0.3, [0.2, 1.2, 0.3, -0.2, 1.2, 0.3, 0.04, 0.0, 0.0]), (-0.1, [-0.16, 1.1, 0.3, 0.16, 1.3, 0.26, 0.14, 0.1, 0.5]),
    (0.02, [0.66, 1.25, 0.1, -0.66, 1.35, 0.1, 0.06, -0.06, -0.5]), (0.16, [0.5, 1.6, -0.1, -0.6, 1.0, 0.25, 0.04, -0.1, -0.75]),
    (0.42, [0.3, 1.25, 0.25, -0.3, 1.15, 0.3, 0.04, 0.0, -0.2]),
];
// A dance: the sleeves draw circles to both sides.
const PETAL_STORM: &[CastKey] = &[
    (-0.95, [0.2, 1.2, 0.3, -0.2, 1.2, 0.3, 0.04, 0.0, 0.0]), (-0.5, [-0.12, 1.0, 0.32, 0.12, 1.15, 0.3, 0.16, 0.14, 0.5]),
    (-0.12, [0.1, 1.95, 0.1, -0.1, 1.95, 0.1, 0.0, -0.1, 0.0]), (0.05, [0.68, 1.4, 0.1, -0.68, 1.4, 0.1, 0.08, 0.0, -0.4]),
    (0.4, [0.3, 1.75, 0.3, -0.62, 1.1, 0.1, 0.1, 0.0, -0.65]), (0.78, [0.62, 1.1, 0.1, -0.3, 1.75, 0.3, 0.1, 0.0, 0.65]),
    (1.16, [0.3, 1.75, 0.3, -0.62, 1.1, 0.1, 0.08, 0.0, -0.55]), (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// Left, right, both fists on an unseen drum, one blow for every beat.
const WAR_DRUM: &[CastKey] = &[
    (-0.3, [0.2, 1.3, 0.25, -0.2, 1.3, 0.25, 0.05, 0.0, 0.0]), (-0.09, [0.24, 1.9, 0.1, -0.24, 1.5, 0.2, 0.02, -0.1, 0.15]),
    (0.01, [0.14, 0.85, 0.46, -0.26, 1.85, 0.1, 0.18, 0.2, -0.2]), (0.17, [0.26, 1.85, 0.1, -0.14, 0.85, 0.46, 0.18, 0.2, 0.2]),
    (0.34, [0.14, 0.75, 0.48, -0.14, 0.75, 0.48, 0.26, 0.32, 0.0]), (0.42, [0.2, 0.95, 0.4, -0.2, 0.95, 0.4, 0.15, 0.15, 0.0]),
];
// Drum rolls that end with both fists on the ground.
const THUNDER_DRUMS: &[CastKey] = &[
    (-0.95, [0.2, 1.3, 0.25, -0.2, 1.3, 0.25, 0.05, 0.0, 0.0]), (-0.4, [0.3, 1.95, 0.0, -0.3, 1.95, 0.0, 0.0, -0.16, 0.0]),
    (0.02, [0.14, 0.8, 0.48, -0.3, 1.9, 0.1, 0.2, 0.25, -0.2]), (0.27, [0.3, 1.9, 0.1, -0.14, 0.8, 0.48, 0.2, 0.25, 0.2]),
    (0.53, [0.14, 0.8, 0.48, -0.3, 1.9, 0.1, 0.2, 0.25, -0.2]), (0.79, [0.3, 1.95, 0.0, -0.3, 1.95, 0.0, 0.0, -0.16, 0.0]),
    (1.05, [0.14, 0.6, 0.5, -0.14, 0.6, 0.5, 0.34, 0.45, 0.0]), (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// One finger picks a star and points at its new place.
const FALLING_STAR: &[CastKey] = &[
    (-0.3, [0.2, 1.2, 0.3, -0.14, 1.3, 0.3, 0.04, 0.0, 0.0]), (-0.08, [0.22, 1.1, 0.24, -0.14, 2.02, 0.12, 0.0, -0.14, -0.15]),
    (0.08, [0.22, 1.1, 0.22, -0.1, 2.04, 0.2, 0.0, -0.16, -0.1]), (0.22, [0.26, 1.05, 0.1, -0.02, 1.1, 0.64, 0.12, 0.2, 0.35]),
    (0.42, [0.24, 1.1, 0.2, -0.08, 1.0, 0.5, 0.08, 0.1, 0.2]),
];
// Both arms pull the sky down.
const METEOR_SHOWER: &[CastKey] = &[
    (-0.95, [0.2, 1.2, 0.3, -0.2, 1.2, 0.3, 0.04, 0.0, 0.0]), (-0.45, [0.3, 1.85, 0.1, -0.3, 1.85, 0.1, 0.0, -0.2, 0.0]),
    (-0.08, [0.44, 1.98, 0.0, -0.44, 1.98, 0.0, 0.0, -0.28, 0.0]), (0.06, [0.3, 1.1, 0.56, -0.3, 1.1, 0.56, 0.16, 0.2, 0.0]),
    (0.45, [0.5, 1.75, 0.1, -0.1, 1.05, 0.6, 0.1, 0.05, 0.3]), (0.85, [0.1, 1.05, 0.6, -0.5, 1.75, 0.1, 0.1, 0.05, -0.3]),
    (1.2, [0.36, 1.0, 0.5, -0.36, 1.0, 0.5, 0.16, 0.18, 0.0]), (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// Swung over the head, thrown, and pulled tight with both hands.
const SHACKLE: &[CastKey] = &[
    (-0.3, [0.16, 1.1, 0.3, -0.3, 1.3, 0.1, 0.05, 0.0, 0.0]), (-0.2, [0.2, 1.1, 0.3, -0.44, 1.8, 0.0, 0.05, -0.05, -0.3]),
    (-0.08, [0.2, 1.15, 0.35, -0.5, 1.55, -0.3, 0.1, -0.1, -0.7]), (0.03, [0.3, 1.05, 0.0, -0.02, 1.25, 0.66, 0.14, 0.26, 0.5]),
    (0.2, [0.1, 1.15, 0.45, -0.06, 1.15, 0.42, 0.16, -0.05, 0.1]), (0.42, [0.2, 1.1, 0.3, -0.2, 1.1, 0.3, 0.06, 0.0, 0.0]),
];
// Bars rise out of the ground, then the hands close them.
const IRON_CAGE: &[CastKey] = &[
    (-0.95, [0.2, 1.2, 0.3, -0.2, 1.2, 0.3, 0.05, 0.0, 0.0]), (-0.45, [0.5, 0.7, 0.2, -0.5, 0.7, 0.2, 0.22, 0.2, 0.0]),
    (-0.1, [0.6, 1.0, 0.2, -0.6, 1.0, 0.2, 0.16, 0.05, 0.0]), (0.05, [0.4, 1.75, 0.3, -0.4, 1.75, 0.3, 0.0, -0.1, 0.0]),
    (0.45, [0.3, 1.6, 0.45, -0.3, 1.6, 0.45, 0.04, 0.0, 0.0]), (0.85, [0.24, 1.35, 0.5, -0.24, 1.35, 0.5, 0.1, 0.08, 0.0]),
    (1.2, [0.05, 1.2, 0.45, -0.05, 1.2, 0.45, 0.18, 0.15, 0.0]), (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// The cloak is thrown open and the crows fly out.
const CROW_FLOCK: &[CastKey] = &[
    (-0.3, [-0.1, 1.1, 0.3, 0.1, 1.1, 0.3, 0.1, 0.12, 0.0]), (-0.1, [-0.16, 1.2, 0.26, 0.16, 1.2, 0.26, 0.16, 0.25, 0.0]),
    (0.02, [0.55, 1.55, 0.3, -0.55, 1.55, 0.3, 0.0, -0.1, 0.0]), (0.16, [0.66, 1.3, -0.1, -0.66, 1.3, -0.1, 0.0, -0.18, 0.0]),
    (0.42, [0.3, 1.15, 0.2, -0.3, 1.15, 0.2, 0.05, 0.0, 0.0]),
];
// Three beats of two wings.
const CROW_STORM: &[CastKey] = &[
    (-0.95, [-0.1, 1.1, 0.3, 0.1, 1.1, 0.3, 0.1, 0.12, 0.0]), (-0.4, [-0.16, 1.0, 0.28, 0.16, 1.0, 0.28, 0.28, 0.45, 0.0]),
    (0.02, [0.64, 1.7, 0.1, -0.64, 1.7, 0.1, 0.0, -0.25, 0.0]), (0.35, [0.68, 1.2, 0.0, -0.68, 1.2, 0.0, 0.06, -0.05, 0.0]),
    (0.65, [0.64, 1.75, 0.1, -0.64, 1.75, 0.1, 0.0, -0.2, 0.0]), (0.95, [0.68, 1.2, 0.0, -0.68, 1.2, 0.0, 0.06, -0.05, 0.0]),
    (1.25, [0.6, 1.7, 0.1, -0.6, 1.7, 0.1, 0.0, -0.15, 0.0]), (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// Head down like a bull elephant before it runs.
const STAMPEDE: &[CastKey] = &[
    (-0.3, [0.3, 1.0, 0.3, -0.3, 1.0, 0.3, 0.08, 0.1, 0.0]), (-0.14, [0.34, 0.6, 0.3, -0.34, 0.6, 0.3, 0.3, 0.45, 0.1]),
    (-0.05, [0.34, 0.5, 0.34, -0.34, 0.55, 0.3, 0.34, 0.6, -0.1]), (0.02, [0.3, 0.8, 0.3, -0.3, 0.8, 0.3, 0.26, 0.55, 0.0]),
    (0.42, [0.3, 0.95, 0.3, -0.3, 0.95, 0.3, 0.12, 0.2, 0.0]),
];
// Three times both fists hammer the floor.
const EARTHQUAKE: &[CastKey] = &[
    (-0.95, [0.2, 1.2, 0.3, -0.2, 1.2, 0.3, 0.05, 0.0, 0.0]), (-0.45, [0.25, 1.95, 0.0, -0.25, 1.95, 0.0, 0.0, -0.2, 0.0]),
    (-0.1, [0.2, 2.0, -0.05, -0.2, 2.0, -0.05, 0.0, -0.26, 0.0]), (0.03, [0.2, 0.35, 0.5, -0.2, 0.35, 0.5, 0.42, 0.7, 0.0]),
    (0.3, [0.24, 1.3, 0.3, -0.24, 1.3, 0.3, 0.1, 0.05, 0.0]), (0.54, [0.2, 0.35, 0.5, -0.2, 0.35, 0.5, 0.42, 0.7, 0.0]),
    (0.82, [0.24, 1.5, 0.2, -0.24, 1.5, 0.2, 0.06, 0.0, 0.0]), (1.08, [0.16, 0.32, 0.5, -0.16, 0.32, 0.5, 0.44, 0.72, 0.0]),
    (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// A low sweep, as if an oil lamp was poured over the floor.
const FLAME_WAVE: &[CastKey] = &[
    (-0.3, [0.1, 1.0, 0.3, -0.3, 0.9, 0.1, 0.06, 0.0, 0.0]), (-0.1, [0.1, 0.9, 0.25, -0.55, 0.75, -0.15, 0.2, 0.1, -0.6]),
    (0.02, [0.3, 1.0, 0.1, -0.1, 0.75, 0.6, 0.2, 0.2, 0.2]), (0.14, [0.35, 1.0, 0.0, 0.35, 1.1, 0.5, 0.12, 0.1, 0.6]),
    (0.42, [0.25, 1.1, 0.2, 0.0, 1.2, 0.4, 0.06, 0.0, 0.2]),
];
// Folded arms: a nod is enough, and the wish comes true.
const WISHING_FIRE: &[CastKey] = &[
    (-0.95, [0.1, 1.15, 0.3, -0.1, 1.15, 0.3, 0.05, 0.0, 0.0]), (-0.5, [0.06, 1.3, 0.3, -0.06, 1.3, 0.3, 0.04, 0.05, 0.0]),
    (-0.1, [-0.14, 1.28, 0.28, 0.14, 1.24, 0.3, 0.04, -0.05, 0.0]), (0.05, [0.5, 1.5, 0.4, -0.5, 1.5, 0.4, 0.0, -0.12, 0.0]),
    (0.4, [-0.14, 1.3, 0.28, 0.14, 1.26, 0.3, 0.0, -0.1, 0.0]), (0.75, [-0.14, 1.3, 0.28, 0.14, 1.26, 0.3, 0.0, -0.16, 0.1]),
    (1.08, [0.1, 1.1, 0.62, -0.1, 1.1, 0.62, 0.12, 0.2, 0.0]), (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// The head snaps forward between two hands like a cobra's hood.
const VENOM_SPIT: &[CastKey] = &[
    (-0.3, [0.2, 1.1, 0.3, -0.2, 1.1, 0.3, 0.05, 0.0, 0.0]), (-0.1, [0.34, 1.4, 0.1, -0.34, 1.4, 0.1, 0.08, -0.28, 0.0]),
    (0.02, [0.3, 1.2, 0.3, -0.3, 1.2, 0.3, 0.16, 0.36, 0.0]), (0.14, [0.34, 1.3, 0.3, -0.34, 1.3, 0.3, 0.14, 0.3, 0.0]),
    (0.42, [0.25, 1.15, 0.3, -0.25, 1.15, 0.3, 0.05, 0.05, 0.0]),
];
// Two hands strike in turn like two snakes.
const SNAKE_PIT: &[CastKey] = &[
    (-0.95, [0.2, 1.2, 0.3, -0.2, 1.2, 0.3, 0.05, 0.0, 0.0]), (-0.5, [0.1, 1.5, 0.3, -0.3, 1.0, 0.3, 0.1, 0.0, 0.3]),
    (-0.1, [0.3, 1.0, 0.3, -0.1, 1.7, 0.3, 0.05, 0.0, -0.3]), (0.05, [0.14, 1.1, 0.6, -0.1, 1.5, 0.3, 0.14, 0.15, -0.2]),
    (0.35, [0.1, 1.6, 0.3, -0.14, 1.1, 0.6, 0.14, 0.15, 0.2]), (0.65, [0.14, 1.0, 0.6, -0.1, 1.5, 0.3, 0.18, 0.2, -0.2]),
    (0.95, [0.1, 1.6, 0.3, -0.14, 1.0, 0.6, 0.18, 0.2, 0.2]), (1.2, [0.1, 0.8, 0.55, -0.1, 0.8, 0.55, 0.26, 0.35, 0.0]),
    (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// Thrown upward in the shape of the moon, and caught again.
const MOON_ARC: &[CastKey] = &[
    (-0.3, [0.2, 1.2, 0.3, -0.2, 1.3, 0.2, 0.05, 0.0, 0.0]), (-0.1, [0.0, 1.25, 0.4, -0.55, 1.0, -0.25, 0.16, 0.05, -0.75]),
    (0.03, [0.34, 1.1, 0.05, -0.1, 1.5, 0.64, 0.08, 0.1, 0.3]), (0.15, [0.36, 1.05, 0.0, 0.3, 1.85, 0.3, 0.03, 0.0, 0.7]),
    (0.3, [0.3, 1.1, 0.1, -0.1, 1.6, 0.4, 0.03, 0.0, 0.3]), (0.42, [0.26, 1.1, 0.2, -0.3, 1.2, 0.3, 0.05, 0.0, 0.0]),
];
// The hands form a full moon over the head and bring it down.
const MOON_FALL: &[CastKey] = &[
    (-0.95, [0.2, 1.2, 0.3, -0.2, 1.2, 0.3, 0.04, 0.0, 0.0]), (-0.45, [0.45, 1.2, 0.1, -0.45, 1.2, 0.1, 0.05, -0.1, 0.0]),
    (-0.1, [0.16, 2.0, 0.1, -0.16, 2.0, 0.1, 0.0, -0.18, 0.0]), (0.06, [0.2, 1.0, 0.56, -0.2, 1.0, 0.56, 0.16, 0.22, 0.0]),
    (0.45, [0.5, 1.5, 0.1, -0.14, 1.9, 0.2, 0.03, -0.1, -0.3]), (0.8, [0.14, 1.9, 0.2, -0.5, 1.5, 0.1, 0.03, -0.1, 0.3]),
    (1.15, [0.16, 0.95, 0.56, -0.16, 0.95, 0.56, 0.18, 0.25, 0.0]), (1.55, [0.26, 1.1, 0.3, -0.26, 1.1, 0.3, 0.05, 0.04, 0.0]),
];
// One calm step and one open hand.
const SPIRIT_PALM: &[CastKey] = &[
    (-0.3, [0.1, 1.2, 0.3, -0.1, 1.2, 0.3, 0.06, 0.0, 0.0]), (-0.1, [0.16, 1.1, 0.36, -0.26, 1.05, -0.1, 0.18, 0.0, -0.6]),
    (0.01, [0.2, 1.0, 0.05, -0.02, 1.25, 0.68, 0.2, 0.16, 0.55]), (0.16, [0.2, 1.0, 0.02, -0.02, 1.25, 0.68, 0.2, 0.16, 0.58]),
    (0.42, [0.12, 1.15, 0.25, -0.1, 1.15, 0.35, 0.06, 0.0, 0.1]),
];
// A prayer, then more hands than anybody can count.
const THOUSAND_PALMS: &[CastKey] = &[
    (-0.95, [0.04, 1.25, 0.28, -0.04, 1.25, 0.28, 0.05, 0.1, 0.0]), (-0.4, [0.04, 1.3, 0.28, -0.04, 1.3, 0.28, 0.03, 0.16, 0.0]),
    (-0.1, [0.25, 1.1, -0.05, -0.25, 1.1, -0.05, 0.14, 0.0, 0.0]), (0.02, [0.06, 0.97, 0.66, -0.22, 1.1, 0.08, 0.16, 0.14, -0.3]),
    (0.145, [0.22, 1.1, 0.08, -0.06, 1.33, 0.66, 0.16, 0.14, 0.3]), (0.27, [0.06, 1.15, 0.66, -0.22, 1.1, 0.08, 0.16, 0.14, -0.3]),
    (0.395, [0.22, 1.1, 0.08, -0.06, 0.97, 0.66, 0.16, 0.14, 0.3]), (0.52, [0.06, 1.33, 0.66, -0.22, 1.1, 0.08, 0.16, 0.14, -0.3]),
    (0.645, [0.22, 1.1, 0.08, -0.06, 1.15, 0.66, 0.16, 0.14, 0.3]), (0.77, [0.06, 0.97, 0.66, -0.22, 1.1, 0.08, 0.16, 0.14, -0.3]),
    (0.895, [0.22, 1.1, 0.08, -0.06, 1.33, 0.66, 0.16, 0.14, 0.3]), (1.02, [0.06, 1.15, 0.66, -0.22, 1.1, 0.08, 0.16, 0.14, -0.3]),
    (1.2, [0.08, 1.2, 0.66, -0.08, 1.2, 0.66, 0.18, 0.2, 0.0]), (1.55, [0.04, 1.25, 0.28, -0.04, 1.25, 0.28, 0.04, 0.06, 0.0]),
];

enum PowerMotion {
    Stances(&'static CastMotion),
    Keyed(&'static [CastKey]),
}

fn motion_of(power: PowerKind) -> PowerMotion {
    use PowerKind::*;
    use PowerMotion::*;
    match power {
        Fireball | FireBeam => Stances(&FIRE),
        LightningStrike | LightningStorm => Stances(&LIGHTNING),
        IceTrail | IceEruption | Shockwave | FallingBoulders => Stances(&GROUND),
        WindBlade | Tornado => Stances(&WIND),
        PoisonCloud | VenomRain => Stances(&POISON),
        IronCharge | IronStorm => Stances(&IRON),
        ShadowStep | ShadowClones => Stances(&SHADOW),
        SunFlare | SolarRain => Stances(&SUN),
        SpiritTrident | TridentRain => Stances(&JAVELIN),
        TideWave | Maelstrom => Stances(&TIDE),
        VoidPull | Eclipse => Stances(&VOID),
        SandBlast => Keyed(SAND_BLAST),
        Sandstorm => Keyed(SANDSTORM),
        TigerPounce => Keyed(CROUCH_BEFORE_THE_LEAP),
        TigerHunt => Keyed(ROAR),
        BloodDrain => Keyed(BLOOD_DRAIN),
        CrimsonBloom => Keyed(CRIMSON_BLOOM),
        TimeBomb => Keyed(TIME_BOMB),
        BombRain => Keyed(BOMB_RAIN),
        BlossomRing => Keyed(BLOSSOM_RING),
        PetalStorm => Keyed(PETAL_STORM),
        WarDrum => Keyed(WAR_DRUM),
        ThunderDrums => Keyed(THUNDER_DRUMS),
        FallingStar => Keyed(FALLING_STAR),
        MeteorShower => Keyed(METEOR_SHOWER),
        Shackle => Keyed(SHACKLE),
        IronCage => Keyed(IRON_CAGE),
        CrowFlock => Keyed(CROW_FLOCK),
        CrowStorm => Keyed(CROW_STORM),
        Stampede => Keyed(STAMPEDE),
        Earthquake => Keyed(EARTHQUAKE),
        FlameWave => Keyed(FLAME_WAVE),
        WishingFire => Keyed(WISHING_FIRE),
        VenomSpit => Keyed(VENOM_SPIT),
        SnakePit => Keyed(SNAKE_PIT),
        MoonArc => Keyed(MOON_ARC),
        MoonFall => Keyed(MOON_FALL),
        SpiritPalm => Keyed(SPIRIT_PALM),
        ThousandPalms => Keyed(THOUSAND_PALMS),
    }
}

pub fn pose_cast(pose: &mut Pose, power: PowerKind, seconds: f32) {
    let is_super = power.is_super();
    let (charge_seconds, total_seconds) = if is_super {
        (SUPER_CHARGE_SECONDS, SUPER_TOTAL_SECONDS)
    } else {
        (CHARGE_SECONDS, TOTAL_SECONDS)
    };
    let motion = match motion_of(power) {
        PowerMotion::Keyed(keys) => return pose_keyed_cast(pose, keys, seconds - charge_seconds, total_seconds - charge_seconds),
        PowerMotion::Stances(motion) => motion,
    };
    let weight = (seconds / 0.14).min((total_seconds - seconds) / 0.2).clamp(0.0, 1.0);
    let release = smooth((seconds - charge_seconds + 0.07) / motion.release_seconds);
    let size = if is_super { SUPER_SIZE } else { 1.0 };
    let (charge, thrown) = (&motion.charge, &motion.release);
    let mixed = |from: f32, to: f32| (from + (to - from) * release) * weight * size;
    lower_body(pose, mixed(charge.depth, thrown.depth), mixed(charge.lean, thrown.lean));
    twist_upper_body(pose, mixed(charge.twist, thrown.twist));
    for side in Side::BOTH {
        let (from, to) = (charge.hands[side.index()], thrown.hands[side.index()]);
        let mut target = if motion.is_sweep { swept(from, to, release) } else { from.lerp(to, release) };
        target.x *= size;
        target.z *= size;
        if is_super {
            target.x += (seconds * 70.0).sin() * 0.008;
        }
        move_wrist(pose, side, target, weight, 0.6);
    }
}

pub fn pose_keyed_cast(pose: &mut Pose, keys: &[CastKey], from_release: f32, ends: f32) {
    let starts = keys[0].0;
    let weight = smooth((from_release - starts) / 0.14) * smooth((ends - from_release) / 0.2);
    let [left_x, left_y, left_z, right_x, right_y, right_z, depth, lean, twist] = curve_through(keys, from_release + SOFTENING_LAG_SECONDS);
    lower_body(pose, depth * weight, lean * weight);
    twist_upper_body(pose, twist * weight);
    for (side, hand) in Side::BOTH.into_iter().zip([vec3(left_x, left_y, left_z), vec3(right_x, right_y, right_z)]) {
        move_wrist(pose, side, hand, weight, 0.6);
    }
}

fn swept(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    let level = |point: Vec3| vec3(point.x, 0.0, point.z);
    let (from_reach, to_reach) = (level(from).length(), level(to).length());
    let (from_angle, to_angle) = (from.x.atan2(from.z), to.x.atan2(to.z));
    let angle = from_angle + (to_angle - from_angle) * share;
    let reach = from_reach + (to_reach - from_reach) * share + (share * std::f32::consts::PI).sin() * 0.14;
    vec3(angle.sin() * reach, from.y + (to.y - from.y) * share, angle.cos() * reach)
}
