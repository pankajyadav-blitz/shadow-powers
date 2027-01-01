use fight_core::{StrikeSpec, Weapon};
use glam::{Vec3, vec3};

use crate::filters::smooth;
use crate::moves::Clip;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Carry {
    EmptyHanded,
    Pair,
    TwoHanded { second_grip_mm: i32 },
    OneHanded,
    Chained,
}

pub struct WeaponStyle {
    pub carry: Carry,
    pub scale: f32,
    pub edge: [f32; 2],
    pub guard_wrist: Option<Vec3>,
    pub guard_direction: Vec3,
    pub run_carry: RunCarry,
    pub lowest_corner: Vec3,
    pub highest_corner: Vec3,
    pub pair_guard: Option<PairGuard>,
    // Continues the forearm instead of pointing where the fighter aims.
    pub sits_on_forearm: bool,
    // Metres from the grip to where a flexible lash or chain begins; the box is then that of the handle.
    pub lash_from: Option<f32>,
}

// How a pair of weapons changes the stance of every fighter who holds it. Wrists are seen from the neck.
#[derive(Clone, Copy)]
pub struct PairGuard {
    pub wrists: [Vec3; 2],
    pub elbows_out: f32,
    pub depth: f32,
    pub lean: f32,
}

// Where the right wrist (seen from the neck) and the weapon go while running.
#[derive(Clone, Copy)]
pub struct RunCarry {
    pub wrist: Vec3,
    pub direction: Vec3,
}

const fn run_carry(wrist: Vec3, direction: Vec3) -> RunCarry {
    RunCarry { wrist, direction }
}

// The blade trails low behind the hip.
const TRAILING: RunCarry = run_carry(vec3(-0.3, -0.48, -0.02), vec3(-0.3, -0.22, -0.93));
// Both short blades point back along the forearms.
const TUCKED_BACK: RunCarry = run_carry(vec3(-0.26, -0.36, 0.1), vec3(-0.12, -0.12, -0.98));
// A long shaft is held level at its middle.
const LEVELLED: RunCarry = run_carry(vec3(-0.27, -0.46, 0.04), vec3(0.12, 0.14, 0.98));
const ON_THE_SHOULDER: RunCarry = run_carry(vec3(-0.17, -0.2, 0.2), vec3(-0.18, 0.5, -0.85));

impl WeaponStyle {
    pub fn is_held(&self) -> bool {
        self.carry != Carry::EmptyHanded
    }

    pub fn second_grip_below(&self) -> Option<f32> {
        match self.carry {
            Carry::TwoHanded { second_grip_mm } => Some(second_grip_mm as f32 / 1000.0),
            _ => None,
        }
    }
}

const fn style(carry: Carry, edge: [f32; 2], guard_wrist: Option<Vec3>, guard_direction: Vec3, run_carry: RunCarry, box_corners: [Vec3; 2]) -> WeaponStyle {
    WeaponStyle {
        carry,
        scale: 1.0,
        edge,
        guard_wrist,
        guard_direction,
        run_carry,
        lowest_corner: box_corners[0],
        highest_corner: box_corners[1],
        pair_guard: None,
        sits_on_forearm: false,
        lash_from: None,
    }
}

const fn on_forearms(edge: [f32; 2], pair_guard: PairGuard, box_corners: [Vec3; 2]) -> WeaponStyle {
    WeaponStyle {
        pair_guard: Some(pair_guard),
        sits_on_forearm: true,
        ..style(Carry::Pair, edge, None, Vec3::Z, TUCKED_BACK, box_corners)
    }
}

const fn two_handed(second_grip_mm: i32) -> Carry {
    Carry::TwoHanded { second_grip_mm }
}

static FISTS: WeaponStyle = style(Carry::EmptyHanded, [0.0, 0.0], None, Vec3::Y, TUCKED_BACK, [Vec3::ZERO; 2]);
static SWORD: WeaponStyle = style(
    two_handed(140), [0.12, 0.84], Some(vec3(-0.07, -0.36, 0.34)), vec3(0.08, 0.72, 0.69), TRAILING,
    [vec3(-0.04, -0.235, -0.04), vec3(0.066, 0.84, 0.04)],
);
static DAGGERS: WeaponStyle = WeaponStyle {
    scale: 1.12,
    ..style(
        Carry::Pair, [0.07, 0.41], None, vec3(0.05, 0.62, 0.78), TUCKED_BACK,
        [vec3(-0.093, -0.103, -0.018), vec3(0.093, 0.417, 0.018)],
    )
};
static STAFF: WeaponStyle = style(
    two_handed(400), [0.35, 1.04], Some(vec3(-0.05, -0.36, 0.36)), vec3(0.12, 0.42, 0.9), LEVELLED,
    [vec3(-0.023, -0.83, -0.022), vec3(0.023, 1.05, 0.022)],
);
static HAMMER: WeaponStyle = style(
    two_handed(280), [0.5, 0.8], Some(vec3(-0.1, -0.33, 0.3)), vec3(0.02, 0.93, 0.36), ON_THE_SHOULDER,
    [vec3(-0.18, -0.43, -0.067), vec3(0.18, 0.85, 0.067)],
);
static NUNCHAKU: WeaponStyle = style(
    Carry::Chained, [0.1, 0.17], Some(vec3(-0.16, -0.12, 0.26)), vec3(-0.1, 0.55, 0.83), TUCKED_BACK,
    [vec3(-0.017, -0.166, -0.017), vec3(0.017, 0.176, 0.017)],
);
static SPEAR: WeaponStyle = style(
    two_handed(440), [0.85, 1.36], Some(vec3(-0.05, -0.38, 0.3)), vec3(0.1, 0.24, 0.96), LEVELLED,
    [vec3(-0.098, -0.86, -0.05), vec3(0.098, 1.36, 0.053)],
);
static AXES: WeaponStyle = style(
    Carry::Pair, [0.2, 0.42], None, vec3(0.05, 0.75, 0.66), TUCKED_BACK,
    [vec3(-0.155, -0.17, -0.02), vec3(0.103, 0.44, 0.02)],
);
static SAI: WeaponStyle = style(
    Carry::Pair, [0.08, 0.47], None, vec3(0.05, 0.6, 0.8), TUCKED_BACK,
    [vec3(-0.08, -0.108, -0.016), vec3(0.08, 0.475, 0.016)],
);
static SCYTHE: WeaponStyle = style(
    two_handed(360), [0.7, 1.12], Some(vec3(-0.08, -0.36, 0.3)), vec3(0.04, 0.88, 0.48), ON_THE_SHOULDER,
    [vec3(-0.703, -0.82, -0.026), vec3(0.16, 1.101, 0.026)],
);
static MACE: WeaponStyle = style(
    two_handed(320), [0.55, 0.85], Some(vec3(-0.1, -0.33, 0.3)), vec3(0.02, 0.92, 0.39), ON_THE_SHOULDER,
    [vec3(-0.126, -0.42, -0.121), vec3(0.126, 0.85, 0.121)],
);
static TRIDENT: WeaponStyle = style(
    two_handed(450), [0.85, 1.25], Some(vec3(-0.05, -0.38, 0.3)), vec3(0.1, 0.24, 0.96), LEVELLED,
    [vec3(-0.132, -0.75, -0.03), vec3(0.132, 1.25, 0.03)],
);
static SABRES: WeaponStyle = style(
    Carry::Pair, [0.12, 0.78], None, vec3(0.05, 0.75, 0.66), TRAILING,
    [vec3(-0.062, -0.092, -0.035), vec3(0.118, 0.78, 0.035)],
);
static GREATSWORD: WeaponStyle = style(
    two_handed(200), [0.15, 1.15], Some(vec3(-0.2, -0.42, 0.24)), vec3(-0.35, -0.12, 0.93), ON_THE_SHOULDER,
    [vec3(-0.185, -0.28, -0.027), vec3(0.185, 1.15, 0.027)],
);
static GLAIVE: WeaponStyle = style(
    two_handed(500), [0.85, 1.3], Some(vec3(-0.12, -0.25, 0.33)), vec3(-0.14, 0.5, 0.85), LEVELLED,
    [vec3(-0.111, -0.8, -0.051), vec3(0.109, 1.3, 0.048)],
);
static CLAWS: WeaponStyle = on_forearms(
    [0.07, 0.345],
    PairGuard { wrists: [vec3(0.18, -0.2, 0.44), vec3(-0.22, -0.28, 0.34)], elbows_out: 0.9, depth: -0.06, lean: 0.05 },
    [vec3(-0.1, -0.019, -0.021), vec3(0.068, 0.347, 0.021)],
);
static KATANA: WeaponStyle = style(
    two_handed(150), [0.07, 0.765], Some(vec3(-0.17, -0.5, 0.2)), vec3(-0.3, -0.28, 0.91), TRAILING,
    [vec3(-0.032, -0.232, -0.033), vec3(0.13, 0.768, 0.033)],
);
static TONFAS: WeaponStyle = on_forearms(
    [0.05, 0.165],
    PairGuard { wrists: [vec3(0.13, 0.03, 0.34), vec3(-0.15, 0.0, 0.24)], elbows_out: 0.15, depth: 0.0, lean: -0.02 },
    [vec3(-0.085, -0.335, -0.022), vec3(0.072, 0.165, 0.022)],
);
static FANS: WeaponStyle = style(
    Carry::Pair, [0.05, 0.37], None, vec3(0.3, 0.75, 0.58), TUCKED_BACK,
    [vec3(-0.404, -0.235, -0.018), vec3(0.404, 0.378, 0.018)],
);
static GADA: WeaponStyle = style(
    two_handed(260), [0.5, 0.9], Some(vec3(-0.1, -0.33, 0.3)), vec3(-0.06, 0.93, 0.36), ON_THE_SHOULDER,
    [vec3(-0.178, -0.4, -0.178), vec3(0.178, 0.94, 0.178)],
);
static RAPIER: WeaponStyle = style(
    Carry::OneHanded, [0.2, 1.05], Some(vec3(-0.06, -0.2, 0.44)), vec3(0.1, 0.22, 0.97), TRAILING,
    [vec3(-0.127, -0.168, -0.068), vec3(0.127, 1.05, 0.068)],
);
static CHAIN: WeaponStyle = WeaponStyle {
    lash_from: Some(0.1),
    ..style(
        Carry::OneHanded, [0.9, 1.72], Some(vec3(-0.18, -0.12, 0.3)), vec3(-0.2, 0.6, 0.78), TUCKED_BACK,
        [vec3(-0.02, -0.108, -0.02), vec3(0.02, 0.1, 0.02)],
    )
};
static SICKLES: WeaponStyle = style(
    Carry::Pair, [0.15, 0.47], None, vec3(0.05, 0.72, 0.69), TUCKED_BACK,
    [vec3(-0.289, -0.118, -0.02), vec3(0.057, 0.435, 0.02)],
);
static HALBERD: WeaponStyle = style(
    two_handed(470), [0.8, 1.39], Some(vec3(-0.08, -0.34, 0.32)), vec3(0.02, 0.42, 0.91), LEVELLED,
    [vec3(-0.272, -0.85, -0.029), vec3(0.231, 1.39, 0.029)],
);
static SCIMITAR: WeaponStyle = style(
    Carry::OneHanded, [0.1, 0.79], Some(vec3(-0.14, -0.2, 0.34)), vec3(-0.12, 0.78, 0.61), TRAILING,
    [vec3(-0.095, -0.134, -0.018), vec3(0.218, 0.794, 0.018)],
);
static WHIP: WeaponStyle = WeaponStyle {
    lash_from: Some(0.15),
    ..style(
        Carry::OneHanded, [1.0, 1.83], Some(vec3(-0.2, -0.16, 0.28)), vec3(-0.24, 0.66, 0.71), TUCKED_BACK,
        [vec3(-0.025, -0.135, -0.025), vec3(0.025, 0.15, 0.025)],
    )
};
static CRESCENT: WeaponStyle = style(
    Carry::OneHanded, [0.1, 0.47], Some(vec3(-0.1, -0.18, 0.4)), vec3(0.05, 0.9, 0.43), TUCKED_BACK,
    [vec3(-0.18, -0.47, -0.018), vec3(0.151, 0.47, 0.018)],
);
static GAUNTLETS: WeaponStyle = on_forearms(
    [0.0, 0.13],
    PairGuard { wrists: [vec3(0.14, -0.04, 0.4), vec3(-0.16, -0.08, 0.28)], elbows_out: 0.35, depth: 0.03, lean: 0.06 },
    [vec3(-0.129, -0.236, -0.099), vec3(0.114, 0.13, 0.099)],
);

pub fn style_of(weapon: Weapon) -> &'static WeaponStyle {
    match weapon {
        Weapon::Fists => &FISTS,
        Weapon::Sword => &SWORD,
        Weapon::Daggers => &DAGGERS,
        Weapon::Staff => &STAFF,
        Weapon::Hammer => &HAMMER,
        Weapon::Nunchaku => &NUNCHAKU,
        Weapon::Spear => &SPEAR,
        Weapon::Axes => &AXES,
        Weapon::Sai => &SAI,
        Weapon::Scythe => &SCYTHE,
        Weapon::Mace => &MACE,
        Weapon::Trident => &TRIDENT,
        Weapon::Sabres => &SABRES,
        Weapon::Greatsword => &GREATSWORD,
        Weapon::Glaive => &GLAIVE,
        Weapon::Claws => &CLAWS,
        Weapon::Katana => &KATANA,
        Weapon::Tonfas => &TONFAS,
        Weapon::Fans => &FANS,
        Weapon::Gada => &GADA,
        Weapon::Rapier => &RAPIER,
        Weapon::Chain => &CHAIN,
        Weapon::Sickles => &SICKLES,
        Weapon::Halberd => &HALBERD,
        Weapon::Scimitar => &SCIMITAR,
        Weapon::Whip => &WHIP,
        Weapon::Crescent => &CRESCENT,
        Weapon::Gauntlets => &GAUNTLETS,
    }
}

// Seconds from impact and where the weapon points: +Z is the opponent, +X the fighter's left.
type SwingKey = (f32, Vec3);

const CHOP: &[SwingKey] = &[
    (-0.36, vec3(-0.1, 0.8, 0.5)), (-0.2, vec3(0.0, 0.45, -0.9)), (-0.09, vec3(0.0, 1.0, -0.15)), (0.0, vec3(0.0, 0.12, 1.0)),
    (0.09, vec3(0.05, -0.55, 0.85)), (0.24, vec3(0.05, -0.4, 0.9)), (0.4, vec3(0.0, 0.5, 0.8)),
];
const SWING: &[SwingKey] = &[
    (-0.33, vec3(-0.3, 0.85, 0.2)), (-0.17, vec3(-0.75, 0.55, -0.6)), (-0.07, vec3(-0.95, 0.3, 0.35)), (0.0, vec3(-0.1, 0.05, 1.0)),
    (0.07, vec3(0.85, -0.2, 0.5)), (0.2, vec3(0.9, -0.25, -0.25)), (0.36, vec3(0.3, 0.5, 0.75)),
];
const BACK_SWING: &[SwingKey] = &[
    (-0.33, vec3(0.5, 0.5, 0.6)), (-0.17, vec3(0.8, 0.45, -0.45)), (-0.07, vec3(0.95, 0.2, 0.35)), (0.0, vec3(0.1, 0.05, 1.0)),
    (0.07, vec3(-0.85, -0.05, 0.5)), (0.2, vec3(-0.9, 0.2, -0.2)), (0.36, vec3(-0.2, 0.7, 0.65)),
];
const RISING_SLASH: &[SwingKey] = &[
    (-0.46, vec3(-0.1, 0.2, 0.9)), (-0.24, vec3(-0.15, -0.65, -0.65)), (-0.1, vec3(-0.1, -0.85, 0.45)), (0.0, vec3(0.0, 0.1, 1.0)),
    (0.08, vec3(0.1, 0.85, 0.5)), (0.2, vec3(0.15, 0.95, -0.2)), (0.36, vec3(0.0, 0.75, 0.6)),
];
const THRUST: &[SwingKey] = &[
    (-0.3, vec3(0.0, 0.35, 0.9)), (-0.1, vec3(0.0, 0.08, 1.0)), (0.0, vec3(0.0, 0.02, 1.0)), (0.12, vec3(0.0, 0.05, 1.0)), (0.3, vec3(0.0, 0.5, 0.8)),
];

fn swing_keys(clip: Clip) -> &'static [SwingKey] {
    match clip {
        Clip::Chop => CHOP,
        Clip::Swing => SWING,
        Clip::BackSwing => BACK_SWING,
        Clip::RisingSlash => RISING_SLASH,
        _ => THRUST,
    }
}

pub fn swing_direction(clip: Clip, seconds_from_impact: f32) -> Vec3 {
    let keys = swing_keys(clip);
    let next = keys.partition_point(|(seconds, _)| *seconds <= seconds_from_impact);
    let (Some(&(from_seconds, from)), Some(&(to_seconds, to))) = (next.checked_sub(1).and_then(|last| keys.get(last)), keys.get(next)) else {
        return keys[next.min(keys.len() - 1)].1.normalize();
    };
    let progress = (seconds_from_impact - from_seconds) / (to_seconds - from_seconds);
    let is_whip = from_seconds >= -0.1 && to_seconds <= 0.1;
    from.lerp(to, if is_whip { progress } else { smooth(progress) }).normalize()
}

pub fn uses_whole_body_clip(spec: &StrikeSpec, clip: Clip) -> bool {
    !spec.uses_weapon && !matches!(clip, Clip::Jab | Clip::Cross)
}
