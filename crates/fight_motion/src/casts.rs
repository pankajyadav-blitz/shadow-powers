use fight_core::PowerKind;
use glam::{Vec3, vec3};

use crate::filters::smooth;
use crate::joints::{Pose, Side};
use crate::limb_reach::{lower_body, move_wrist, twist_upper_body};

const CHARGE_SECONDS: f32 = 0.3;
const TOTAL_SECONDS: f32 = 0.72;
const SUPER_CHARGE_SECONDS: f32 = 0.95;
const SUPER_TOTAL_SECONDS: f32 = 2.5;
const SUPER_SIZE: f32 = 1.2;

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

fn motion_of(power: PowerKind) -> &'static CastMotion {
    use PowerKind::*;
    match power {
        Fireball | FireBeam => &FIRE,
        LightningStrike | LightningStorm => &LIGHTNING,
        IceTrail | IceEruption | Shockwave | FallingBoulders => &GROUND,
        WindBlade | Tornado | SandBlast | Sandstorm => &WIND,
        PoisonCloud | VenomRain => &POISON,
        IronCharge | IronStorm | TigerPounce | TigerHunt => &IRON,
        ShadowStep | ShadowClones => &SHADOW,
        SunFlare | SolarRain => &SUN,
        SpiritTrident | TridentRain | TimeBomb | BombRain => &JAVELIN,
        TideWave | Maelstrom => &TIDE,
        VoidPull | Eclipse | BloodDrain | CrimsonBloom => &VOID,
    }
}

pub fn pose_cast(pose: &mut Pose, power: PowerKind, seconds: f32) {
    let motion = motion_of(power);
    let is_super = power.is_super();
    let (charge_seconds, total_seconds) = if is_super {
        (SUPER_CHARGE_SECONDS, SUPER_TOTAL_SECONDS)
    } else {
        (CHARGE_SECONDS, TOTAL_SECONDS)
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

fn swept(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    let level = |point: Vec3| vec3(point.x, 0.0, point.z);
    let (from_reach, to_reach) = (level(from).length(), level(to).length());
    let (from_angle, to_angle) = (from.x.atan2(from.z), to.x.atan2(to.z));
    let angle = from_angle + (to_angle - from_angle) * share;
    let reach = from_reach + (to_reach - from_reach) * share + (share * std::f32::consts::PI).sin() * 0.14;
    vec3(angle.sin() * reach, from.y + (to.y - from.y) * share, angle.cos() * reach)
}
