use glam::{Quat, Vec3};

use crate::body::BodyShape;
use crate::filters::shortest_turn;
use crate::moves::StrikingLimb;

// Radians per second squared for each metre per second squared of the hands.
const WEAPON_TURN_SHARE: f32 = 2.2;
const FASTEST_WEAPON_TURN: f32 = 60.0;
const FOOT_TURN_SHARE: f32 = 0.3;

#[derive(Clone, Copy)]
pub struct MotionLimits {
    // How quickly a jump in the wanted movement is forgotten.
    pub fade_rate: f32,
    // Metres per second squared, metres per second.
    pub acceleration: f32,
    pub speed: f32,
    pub pelvis_acceleration: f32,
    pub trunk_acceleration: f32,
    pub trunk_speed: f32,
    // Elbows and knees around the line from the first to the last joint of their limb, in radians per second.
    pub swivel_speed: f32,
}

// Shows a wanted movement exactly, unless it jumps: then the shown one keeps its momentum and closes the gap smoothly.
#[derive(Clone, Copy, Default)]
struct Absorber {
    wanted: Vec3,
    shown: Vec3,
    velocity: Vec3,
    gap: Vec3,
    gap_velocity: Vec3,
}

impl Absorber {
    // Something moved it after `follow`: continue from there.
    fn notice_shown(&mut self, shown: Vec3) {
        self.shown = shown;
        self.gap = shown - self.wanted;
    }

    // The same for a movement that started after `follow`: it carries on from there.
    fn notice_moved(&mut self, shown: Vec3, seconds: f32) {
        if seconds > 1e-4 {
            let speed_gained = (shown - self.shown) / seconds;
            self.velocity += speed_gained;
            self.gap_velocity += speed_gained;
        }
        self.notice_shown(shown);
    }

    fn resting_at(position: Vec3) -> Self {
        Self { wanted: position, shown: position, ..Self::default() }
    }

    fn follow(&mut self, wanted: Vec3, acceleration: f32, speed: f32, fade_rate: f32, seconds: f32) -> Vec3 {
        fade(&mut self.gap, &mut self.gap_velocity, fade_rate, seconds);
        let velocity = (wanted + self.gap - self.shown) / seconds;
        let allowed = self.velocity + (velocity.clamp_length_max(speed) - self.velocity).clamp_length_max(acceleration * seconds);
        let held_back = allowed - velocity;
        self.gap += held_back * seconds;
        self.gap_velocity += held_back;
        self.wanted = wanted;
        self.shown = wanted + self.gap;
        self.velocity = allowed;
        self.shown
    }
}

fn fade(gap: &mut Vec3, velocity: &mut Vec3, rate: f32, seconds: f32) {
    let momentum = *velocity + *gap * rate;
    let share = (-rate * seconds).exp();
    *gap = (*gap + momentum * seconds) * share;
    *velocity = (*velocity - momentum * (rate * seconds)) * share;
}

#[derive(Clone, Copy, Default)]
struct TurnAbsorber {
    shown: Quat,
    spin: Vec3,
    gap: Vec3,
    gap_velocity: Vec3,
}

impl TurnAbsorber {
    fn resting_at(turn: Quat) -> Self {
        Self { shown: turn, ..Self::default() }
    }

    fn follow(&mut self, wanted: Quat, acceleration: f32, speed: f32, fade_rate: f32, seconds: f32) -> Quat {
        fade(&mut self.gap, &mut self.gap_velocity, fade_rate, seconds);
        let spin = shortest_turn(self.shown, Quat::from_scaled_axis(self.gap) * wanted) / seconds;
        let allowed = self.spin + (spin.clamp_length_max(speed) - self.spin).clamp_length_max(acceleration * seconds);
        let shown = Quat::from_scaled_axis(allowed * seconds) * self.shown;
        self.gap = shortest_turn(wanted, shown);
        self.gap_velocity += allowed - spin;
        self.shown = shown.normalize();
        self.spin = allowed;
        self.shown
    }
}

// An arm or a leg: how its upper bone lies, turned with the hinge of the elbow or knee, and how far that hinge is bent.
#[derive(Clone, Copy)]
pub struct LimbTurn {
    pub upper: Quat,
    pub bent: f32,
}

struct Settled {
    pelvis: Absorber,
    weapon_direction: Absorber,
    trunk: [TurnAbsorber; 4],
    grips: [Absorber; 2],
    toes: [Absorber; 2],
    feet: [Absorber; 2],
}

// The last word on how fast the body may change its movement, whatever the steps before it asked for.
#[derive(Default)]
pub struct Settling {
    before: Option<Settled>,
}

impl Settling {
    pub fn forget(&mut self) {
        self.before = None;
    }

    fn before(&mut self, wanted: &BodyShape) -> &mut Settled {
        self.before.get_or_insert_with(|| Settled {
            pelvis: Absorber::resting_at(wanted.pelvis),
            weapon_direction: Absorber::default(),
            trunk: wanted.trunk.map(TurnAbsorber::resting_at),
            grips: wanted.grips.map(Absorber::resting_at),
            toes: wanted.toes.map(Absorber::resting_at),
            feet: wanted.feet.map(Absorber::resting_at),
        })
    }

    // All points are relative to the fighter but turned like the world.
    pub fn follow_body(&mut self, wanted: &BodyShape, left_hand_comes_last: bool, limits: &MotionLimits, seconds: f32) -> BodyShape {
        let before = self.before(wanted);
        if seconds < 1e-4 {
            return *wanted;
        }
        BodyShape {
            pelvis: before.pelvis.follow(wanted.pelvis, limits.pelvis_acceleration, limits.speed, limits.fade_rate, seconds),
            trunk: std::array::from_fn(|index| before.trunk[index].follow(wanted.trunk[index], limits.trunk_acceleration, limits.trunk_speed, limits.fade_rate, seconds)),
            grips: std::array::from_fn(|index| {
                if index == 0 && left_hand_comes_last {
                    return wanted.grips[0];
                }
                before.grips[index].follow(wanted.grips[index], limits.acceleration, limits.speed, limits.fade_rate, seconds)
            }),
            toes: std::array::from_fn(|index| before.toes[index].follow(wanted.toes[index], limits.acceleration, limits.speed, limits.fade_rate, seconds)),
            feet: std::array::from_fn(|index| before.feet[index].follow(wanted.feet[index], limits.acceleration * FOOT_TURN_SHARE, limits.speed, limits.fade_rate, seconds)),
        }
    }

    // A left hand on a handle comes last, because its place depends on the settled right hand.
    pub fn follow_left_grip(&mut self, wanted: Vec3, limits: &MotionLimits, seconds: f32) -> Vec3 {
        let Some(before) = &mut self.before else {
            return wanted;
        };
        if seconds < 1e-4 {
            before.grips[0] = Absorber::resting_at(wanted);
            return wanted;
        }
        before.grips[0].follow(wanted, limits.acceleration, limits.speed, limits.fade_rate, seconds)
    }

    pub fn follow_weapon(&mut self, direction: Vec3, limits: &MotionLimits, seconds: f32) -> Vec3 {
        let Some(before) = &mut self.before else {
            return direction;
        };
        if before.weapon_direction.shown == Vec3::ZERO || seconds < 1e-4 {
            before.weapon_direction = Absorber::resting_at(direction);
            return direction;
        }
        let shown = before.weapon_direction.follow(direction, limits.acceleration * WEAPON_TURN_SHARE, FASTEST_WEAPON_TURN, limits.fade_rate, seconds);
        shown.normalize_or(direction)
    }

    // The correction comes again every frame, so its speed must not be carried on as well.
    pub fn notice_strike(&mut self, limb: StrikingLimb, end: Vec3) {
        let Some(before) = &mut self.before else {
            return;
        };
        match limb {
            StrikingLimb::Hand(side) => before.grips[side.index()].notice_shown(end),
            StrikingLimb::Foot(side) => before.toes[side.index()].notice_shown(end),
        }
    }

    // Later corrections, such as a foot kept in its place, belong to the movement too.
    pub fn notice_feet(&mut self, toes: [Vec3; 2], are_planted: [bool; 2], seconds: f32) {
        let Some(before) = &mut self.before else {
            return;
        };
        for (index, foot) in before.toes.iter_mut().enumerate() {
            if are_planted[index] {
                foot.notice_moved(toes[index], seconds);
            } else {
                foot.notice_shown(toes[index]);
            }
        }
    }

    pub fn notice_grips(&mut self, grips: [Vec3; 2]) {
        if let Some(before) = &mut self.before {
            before.grips.iter_mut().zip(grips).for_each(|(hand, shown)| hand.notice_shown(shown));
        }
    }
}
