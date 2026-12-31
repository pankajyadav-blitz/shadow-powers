use std::ops::{BitOr, BitOrAssign};

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct Buttons(u16);

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct PlayerInput {
    pub held: Buttons,
    pub pressed_since_last_tick: Buttons,
}

impl PlayerInput {
    pub const NONE: Self = Self::holding(Buttons::NONE);

    pub const fn holding(held: Buttons) -> Self {
        Self {
            held,
            pressed_since_last_tick: Buttons::NONE,
        }
    }

    pub const fn tapping(pressed_since_last_tick: Buttons) -> Self {
        Self {
            held: Buttons::NONE,
            pressed_since_last_tick,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Controls {
    pub held: Buttons,
    pub pressed: Buttons,
}

#[derive(Clone, Debug, Default, Hash)]
pub(crate) struct InputReader {
    held_before: Buttons,
    latest_direction: Buttons,
}

impl InputReader {
    pub fn read(&mut self, input: PlayerInput, forward: Buttons) -> Controls {
        const BOTH_DIRECTIONS: Buttons = Buttons(Buttons::LEFT.0 | Buttons::RIGHT.0);
        let pressed = input.pressed_since_last_tick | input.held.without(self.held_before);
        self.held_before = input.held;
        let mut held = input.held | input.pressed_since_last_tick;
        if pressed.contains(BOTH_DIRECTIONS) {
            self.latest_direction = forward;
        } else if pressed.overlaps(BOTH_DIRECTIONS) {
            self.latest_direction = Buttons(pressed.0 & BOTH_DIRECTIONS.0);
        }
        if held.contains(BOTH_DIRECTIONS) {
            held = held.without(BOTH_DIRECTIONS) | self.latest_direction;
        }
        Controls { held, pressed }
    }
}

impl Buttons {
    pub const NONE: Self = Self(0);
    pub const LEFT: Self = Self(1);
    pub const RIGHT: Self = Self(1 << 1);
    pub const JUMP: Self = Self(1 << 2);
    pub const DUCK: Self = Self(1 << 3);
    pub const BLOCK: Self = Self(1 << 4);
    pub const ATTACK: Self = Self(1 << 5);
    pub const KICK: Self = Self(1 << 6);
    pub const POWER: Self = Self(1 << 7);
    pub const THROW: Self = Self(1 << 8);
    pub const ALL: Self = Self((1 << 9) - 1);

    pub const fn from_bits(bits: u16) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn contains(self, buttons: Self) -> bool {
        self.0 & buttons.0 == buttons.0
    }

    pub const fn overlaps(self, buttons: Self) -> bool {
        self.0 & buttons.0 != 0
    }

    pub const fn without(self, buttons: Self) -> Self {
        Self(self.0 & !buttons.0)
    }
}

impl BitOr for Buttons {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Buttons {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}
