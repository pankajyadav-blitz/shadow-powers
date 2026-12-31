use std::ops::{Add, AddAssign, Neg, Sub};

const UNIT: i32 = 1 << 14;

/// A place, a distance or a speed on the floor, in micrometres.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct Ground {
    pub x_um: i32,
    pub z_um: i32,
}

/// A direction on the floor. Whole numbers only, so every computer gets the same fight.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Heading {
    x: i32,
    z: i32,
}

impl Ground {
    pub const CENTRE: Self = Self::new(0, 0);

    pub const fn new(x_um: i32, z_um: i32) -> Self {
        Self { x_um, z_um }
    }

    pub fn length_um(self) -> i32 {
        let (x, z) = (i64::from(self.x_um), i64::from(self.z_um));
        ((x * x + z * z) as u64).isqrt() as i32
    }

    pub fn distance_um(self, other: Self) -> i32 {
        (other - self).length_um()
    }

    pub fn heading(self) -> Option<Heading> {
        let length_um = i64::from(self.length_um());
        (length_um > 0).then(|| Heading {
            x: (i64::from(self.x_um) * i64::from(UNIT) / length_um) as i32,
            z: (i64::from(self.z_um) * i64::from(UNIT) / length_um) as i32,
        })
    }

    pub fn heading_to(self, other: Self) -> Option<Heading> {
        (other - self).heading()
    }

    pub fn no_longer_than(self, longest_um: i32) -> Self {
        let length_um = self.length_um();
        if length_um <= longest_um {
            return self;
        }
        self.scaled(longest_um, length_um)
    }

    pub fn scaled(self, share: i32, whole: i32) -> Self {
        let part = |um: i32| (i64::from(um) * i64::from(share) / i64::from(whole)) as i32;
        Self::new(part(self.x_um), part(self.z_um))
    }

    pub fn each(self, change: impl Fn(i32) -> i32) -> Self {
        Self::new(change(self.x_um), change(self.z_um))
    }

    pub fn between(self, other: Self, share: i32, whole: i32) -> Self {
        self + (other - self).scaled(share, whole)
    }
}

impl Heading {
    pub const EAST: Self = Self { x: UNIT, z: 0 };

    pub fn times(self, um: i32) -> Ground {
        let part = |share: i32| (i64::from(share) * i64::from(um) / i64::from(UNIT)) as i32;
        Ground::new(part(self.x), part(self.z))
    }

    /// How much of the way points in this direction.
    pub fn along(self, way: Ground) -> i32 {
        ((i64::from(self.x) * i64::from(way.x_um) + i64::from(self.z) * i64::from(way.z_um))
            / i64::from(UNIT)) as i32
    }

    pub fn left(self) -> Self {
        Self {
            x: self.z,
            z: -self.x,
        }
    }

    pub fn right(self) -> Self {
        -self.left()
    }

    /// 100 when both point the same way, 0 at a right angle, -100 when opposite.
    pub fn agreement_percent(self, other: Self) -> i32 {
        ((i64::from(self.x) * i64::from(other.x) + i64::from(self.z) * i64::from(other.z)) * 100
            / (i64::from(UNIT) * i64::from(UNIT))) as i32
    }

    pub fn turned_toward(self, wanted: Self, share_percent: i32) -> Self {
        let is_opposite = self.agreement_percent(wanted) < -98;
        let wanted = if is_opposite { self.left() } else { wanted };
        let mixed = |from: i32, to: i32| from * 100 + (to - from) * share_percent;
        Ground::new(mixed(self.x, wanted.x), mixed(self.z, wanted.z))
            .heading()
            .unwrap_or(wanted)
    }

    /// Turned to the left by a small angle given as sideways per mille of ahead.
    pub fn leaning_left(self, sideways_per_mille: i32) -> Self {
        (self.times(1_000_000) + self.left().times(sideways_per_mille * 1000))
            .heading()
            .unwrap_or(self)
    }

    /// Angle for drawing: 0 looks along +Z, a quarter turn along +X.
    pub fn radians(self) -> f32 {
        (self.x as f32).atan2(self.z as f32)
    }
}

impl Neg for Heading {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            x: -self.x,
            z: -self.z,
        }
    }
}

impl Add for Ground {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x_um + other.x_um, self.z_um + other.z_um)
    }
}

impl Sub for Ground {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x_um - other.x_um, self.z_um - other.z_um)
    }
}

impl Neg for Ground {
    type Output = Self;

    fn neg(self) -> Self {
        Self::new(-self.x_um, -self.z_um)
    }
}

impl AddAssign for Ground {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_have_unit_length_and_left_is_left() {
        for (x, z) in [(3, 4), (-700_000, 12), (5_000_000, -9_000_000), (1, 0)] {
            let heading = Ground::new(x, z).heading().unwrap();
            assert!((heading.times(1_000_000).length_um() - 1_000_000).abs() < 300);
            assert_eq!(heading.agreement_percent(heading.left()), 0);
        }
        assert_eq!(Heading::EAST.left().times(100), Ground::new(0, -100));
        assert_eq!(Ground::CENTRE.heading(), None);
    }

    #[test]
    fn turning_always_arrives() {
        for wanted in [Heading::EAST.left(), Heading::EAST.right(), -Heading::EAST] {
            let mut heading = Heading::EAST;
            for _ in 0..60 {
                heading = heading.turned_toward(wanted, 25);
            }
            assert!(heading.agreement_percent(wanted) >= 99);
        }
    }
}
