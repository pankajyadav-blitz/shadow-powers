use fight_core::{ProtectionKind, ToolKind, Weapon};
use glam::vec3;

use crate::filters::{Key, curve_through, smooth};
use crate::joints::{Pose, Side};
use crate::limb_reach::{lower_body, move_wrist, twist_upper_body};

// The shown hand trails behind its keys.
const SOFTENING_LAG_SECONDS: f32 = 0.028;
const TOSS_SECONDS: f32 = 0.4;
const PROTECTING_SECONDS: f32 = 0.32;

// Seconds, then the busy hand and the other hand (outward, up, forward), body depth, lean, and twist toward the busy side.
type GestureKey = Key<9>;

const FLAT_FLICK: &[GestureKey] = &[
    (0.0, [0.1, 1.2, 0.3, 0.2, 1.2, 0.3, 0.05, 0.05, 0.0]), (0.1, [-0.24, 1.22, 0.16, 0.24, 1.05, 0.3, 0.12, 0.1, -0.6]),
    (0.17, [0.06, 1.3, 0.6, 0.22, 1.0, 0.1, 0.12, 0.16, 0.1]), (0.24, [0.5, 1.28, 0.36, 0.26, 0.98, 0.0, 0.1, 0.12, 0.5]), (TOSS_SECONDS, [0.4, 1.15, 0.3, 0.24, 1.1, 0.2, 0.04, 0.05, 0.2]),
];
const OVERARM: &[GestureKey] = &[
    (0.0, [0.3, 1.3, 0.1, 0.2, 1.25, 0.35, 0.05, 0.0, 0.1]), (0.1, [0.36, 1.66, -0.28, 0.12, 1.4, 0.45, 0.08, -0.14, 0.7]),
    (0.17, [0.08, 1.58, 0.6, 0.26, 1.1, 0.12, 0.1, 0.2, -0.25]), (0.24, [-0.12, 1.0, 0.5, 0.3, 1.0, -0.06, 0.16, 0.36, -0.6]), (TOSS_SECONDS, [0.05, 0.95, 0.36, 0.26, 1.05, 0.1, 0.1, 0.2, -0.3]),
];
const SIDE_ARM: &[GestureKey] = &[
    (0.0, [0.35, 1.1, 0.1, 0.15, 1.2, 0.35, 0.06, 0.02, 0.2]), (0.1, [0.52, 1.12, -0.3, 0.0, 1.25, 0.4, 0.16, 0.06, 0.85]),
    (0.17, [0.18, 1.22, 0.58, 0.26, 1.1, 0.1, 0.18, 0.14, -0.2]), (0.24, [-0.34, 1.24, 0.4, 0.34, 1.05, -0.1, 0.16, 0.16, -0.8]), (TOSS_SECONDS, [-0.16, 1.15, 0.36, 0.28, 1.1, 0.1, 0.08, 0.08, -0.35]),
];
const JAVELIN: &[GestureKey] = &[
    (0.0, [0.3, 1.45, 0.0, 0.14, 1.3, 0.4, 0.05, -0.02, 0.2]), (0.1, [0.34, 1.62, -0.36, 0.06, 1.5, 0.56, 0.12, -0.16, 0.75]),
    (0.17, [0.08, 1.58, 0.6, 0.28, 1.15, 0.05, 0.12, 0.2, -0.35]), (0.25, [-0.04, 1.22, 0.56, 0.32, 1.0, -0.12, 0.18, 0.32, -0.55]), (TOSS_SECONDS, [0.06, 1.1, 0.4, 0.26, 1.05, 0.05, 0.1, 0.16, -0.25]),
];
const UNDERARM: &[GestureKey] = &[
    (0.0, [0.3, 0.95, 0.05, 0.18, 1.25, 0.35, 0.08, 0.06, 0.1]), (0.1, [0.32, 0.8, -0.34, 0.1, 1.35, 0.4, 0.2, 0.22, 0.55]),
    (0.17, [0.1, 1.15, 0.6, 0.24, 1.15, 0.2, 0.16, 0.14, -0.1]), (0.25, [-0.02, 1.68, 0.4, 0.3, 1.0, 0.0, 0.05, -0.04, -0.35]), (TOSS_SECONDS, [0.1, 1.35, 0.34, 0.26, 1.1, 0.15, 0.04, 0.0, -0.1]),
];

const CROSSED_ARMS: &[GestureKey] = &[
    (0.0, [0.2, 1.2, 0.3, 0.2, 1.2, 0.3, 0.05, 0.02, 0.0]), (0.08, [-0.12, 1.24, 0.3, -0.12, 1.18, 0.36, 0.17, 0.14, 0.0]), (0.16, [-0.13, 1.22, 0.29, -0.13, 1.16, 0.35, 0.2, 0.16, 0.0]),
    (0.26, [0.34, 0.95, 0.16, 0.34, 0.95, 0.16, 0.1, -0.08, 0.0]), (PROTECTING_SECONDS, [0.36, 0.92, 0.12, 0.36, 0.92, 0.12, 0.08, -0.06, 0.0]),
];
const HANDS_TO_THE_GROUND: &[GestureKey] = &[
    (0.0, [0.2, 1.2, 0.3, 0.2, 1.2, 0.3, 0.1, 0.1, 0.0]), (0.12, [0.13, 0.52, 0.46, 0.13, 0.52, 0.46, 0.38, 0.52, 0.0]), (0.18, [0.14, 0.42, 0.44, 0.14, 0.42, 0.44, 0.44, 0.6, 0.0]),
    (0.27, [0.3, 0.95, 0.42, 0.3, 0.95, 0.42, 0.2, 0.2, 0.0]), (PROTECTING_SECONDS, [0.32, 1.15, 0.36, 0.32, 1.15, 0.36, 0.12, 0.06, 0.0]),
];
const THROWN_DOWN: &[GestureKey] = &[
    (0.0, [0.3, 1.5, 0.2, 0.15, 1.3, 0.3, 0.05, 0.0, 0.1]), (0.075, [0.32, 1.85, 0.06, 0.02, 1.45, 0.32, 0.02, -0.1, 0.45]), (0.15, [0.14, 0.55, 0.42, -0.1, 1.42, 0.28, 0.3, 0.42, -0.35]),
    (0.22, [0.22, 0.55, 0.2, -0.12, 1.4, 0.26, 0.34, 0.36, -0.4]), (PROTECTING_SECONDS, [0.28, 0.75, 0.15, -0.05, 1.35, 0.28, 0.24, 0.2, -0.2]),
];
const OPEN_PALMS: &[GestureKey] = &[
    (0.0, [0.1, 1.2, 0.26, 0.1, 1.2, 0.26, 0.06, 0.05, 0.0]), (0.05, [0.06, 1.22, 0.2, 0.06, 1.22, 0.2, 0.1, 0.05, 0.0]), (0.13, [0.14, 1.36, 0.58, 0.14, 1.36, 0.58, 0.12, 0.1, 0.0]),
    (0.23, [0.5, 1.4, 0.36, 0.5, 1.4, 0.36, 0.08, -0.04, 0.0]), (PROTECTING_SECONDS, [0.54, 1.3, 0.24, 0.54, 1.3, 0.24, 0.05, -0.06, 0.0]),
];
const CLOAK_SWEEP: &[GestureKey] = &[
    (0.0, [0.35, 1.1, 0.15, 0.2, 1.1, 0.25, 0.05, 0.0, 0.2]), (0.06, [0.46, 1.05, 0.06, 0.26, 0.95, 0.1, 0.12, 0.02, 0.5]), (0.18, [-0.2, 1.46, 0.3, 0.32, 0.9, 0.08, 0.2, 0.16, -0.55]),
    (0.25, [-0.24, 1.46, 0.24, 0.32, 0.92, 0.08, 0.22, 0.18, -0.65]), (PROTECTING_SECONDS, [-0.1, 1.35, 0.28, 0.28, 1.0, 0.14, 0.14, 0.1, -0.35]),
];
// The bomb leaves the hand high above the head.
const OVERARM_LOB: &[GestureKey] = &[
    (0.0, [0.16, 1.2, 0.34, 0.08, 1.2, 0.36, 0.06, 0.08, 0.0]), (0.09, [0.34, 1.6, -0.22, 0.16, 1.45, 0.42, 0.14, -0.16, 0.65]),
    (0.17, [0.1, 1.82, 0.44, 0.24, 1.2, 0.16, 0.02, 0.06, -0.2]), (0.25, [-0.06, 1.3, 0.56, 0.3, 1.0, -0.02, 0.1, 0.26, -0.5]), (TOSS_SECONDS, [0.08, 1.05, 0.38, 0.26, 1.05, 0.1, 0.08, 0.14, -0.25]),
];
const CHEST_OUT_ROAR: &[GestureKey] = &[
    (0.0, [0.2, 1.15, 0.32, 0.2, 1.15, 0.32, 0.06, 0.08, 0.0]), (0.07, [0.02, 1.02, 0.32, 0.02, 1.02, 0.32, 0.18, 0.3, 0.0]), (0.17, [0.62, 1.3, 0.14, 0.62, 1.3, 0.14, -0.06, -0.34, 0.0]),
    (0.26, [0.68, 1.4, 0.02, 0.68, 1.4, 0.02, -0.08, -0.44, 0.0]), (PROTECTING_SECONDS, [0.66, 1.36, 0.04, 0.66, 1.36, 0.04, -0.06, -0.38, 0.0]),
];

#[derive(Clone, Copy)]
pub struct Gesture {
    keys: &'static [GestureKey],
    busy_side: Side,
    pub seconds: f32,
    // The free hand of a runner keeps swinging.
    is_one_handed: bool,
}

// A hand that holds a weapon keeps it: only bare fists throw with the right.
pub fn tossing_side(weapon: Weapon) -> Side {
    if weapon == Weapon::Fists { Side::Right } else { Side::Left }
}

impl Gesture {
    pub fn tossing(tool: ToolKind, weapon: Weapon, seconds: f32) -> Self {
        let keys = match tool {
            ToolKind::NinjaStar | ToolKind::LightningKunai | ToolKind::PoisonDart | ToolKind::SandKnife | ToolKind::BloodNeedle | ToolKind::HairPin | ToolKind::Feather | ToolKind::FangDart | ToolKind::PrayerBead => FLAT_FLICK,
            ToolKind::SlingStone | ToolKind::IronBall | ToolKind::FlameDagger | ToolKind::Manacle => OVERARM,
            ToolKind::FuseBomb | ToolKind::OilLamp => OVERARM_LOB,
            ToolKind::WindChakram | ToolKind::SunDisc | ToolKind::BoneBoomerang | ToolKind::BronzeDisc | ToolKind::MoonBlade => SIDE_ARM,
            ToolKind::LotusArrow | ToolKind::Harpoon | ToolKind::Javelin => JAVELIN,
            ToolKind::IceShard | ToolKind::ShadowBlade | ToolKind::StarShard => UNDERARM,
        };
        Self { keys, busy_side: tossing_side(weapon), seconds, is_one_handed: weapon != Weapon::Fists }
    }

    pub fn protecting(protection: ProtectionKind, weapon: Weapon, seconds: f32) -> Self {
        let keys = match protection {
            ProtectionKind::StoneSkin | ProtectionKind::IronSkin | ProtectionKind::VenomSkin | ProtectionKind::BloodPact | ProtectionKind::BlastVest | ProtectionKind::IronCell | ProtectionKind::ThickHide | ProtectionKind::ScaleSkin => CROSSED_ARMS,
            ProtectionKind::FlameShield | ProtectionKind::IceArmour | ProtectionKind::TideBubble => HANDS_TO_THE_GROUND,
            ProtectionKind::SmokeBomb => THROWN_DOWN,
            ProtectionKind::WindWall | ProtectionKind::SunMirror | ProtectionKind::LotusBlessing | ProtectionKind::StarWard | ProtectionKind::MoonVeil | ProtectionKind::InnerPeace => OPEN_PALMS,
            ProtectionKind::TigerRoar | ProtectionKind::WarCry => CHEST_OUT_ROAR,
            ProtectionKind::StormBlink | ProtectionKind::VoidCloak | ProtectionKind::SandVeil | ProtectionKind::PetalVeil | ProtectionKind::FeatherCloak | ProtectionKind::SmokeForm => CLOAK_SWEEP,
        };
        Self { keys, busy_side: tossing_side(weapon), seconds, is_one_handed: false }
    }
}

pub fn pose_gesture(pose: &mut Pose, gesture: &Gesture) {
    let (seconds, ends) = (gesture.seconds + SOFTENING_LAG_SECONDS, gesture.keys[gesture.keys.len() - 1].0);
    let weight = smooth(seconds / 0.06) * smooth((ends + 0.1 - seconds) / 0.24);
    let [busy_out, busy_up, busy_ahead, other_out, other_up, other_ahead, depth, lean, twist] = curve_through(gesture.keys, seconds);
    let outward = gesture.busy_side.outward();
    lower_body(pose, depth * weight, lean * weight);
    // Turning to its left takes the right shoulder forward.
    twist_upper_body(pose, twist * outward * weight);
    move_wrist(pose, gesture.busy_side, vec3(busy_out * outward, busy_up, busy_ahead), weight, 0.7);
    let other_weight = if gesture.is_one_handed { 0.45 } else { 0.9 } * weight;
    move_wrist(pose, gesture.busy_side.other(), vec3(-other_out * outward, other_up, other_ahead), other_weight, 0.7);
}
