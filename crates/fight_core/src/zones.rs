use crate::units::{centiticks_from_ms, um_from_mm};

const HEAD_STARTS_AT_UM: i32 = um_from_mm(1400);
const DUCKED_HEAD_STARTS_AT_UM: i32 = um_from_mm(850);
const LEGS_END_AT_UM: i32 = um_from_mm(700);
const DUCKED_LEGS_END_AT_UM: i32 = um_from_mm(380);
pub const LIMPING_CENTITICKS: i32 = centiticks_from_ms(1600);
pub const LIMPING_SPEED_PERCENT: i32 = 62;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum HitZone {
    Head,
    Body,
    Legs,
}

impl HitZone {
    pub fn at(height_on_body_um: i32, is_ducking: bool) -> Self {
        let (head_starts_at_um, legs_end_at_um) = if is_ducking {
            (DUCKED_HEAD_STARTS_AT_UM, DUCKED_LEGS_END_AT_UM)
        } else {
            (HEAD_STARTS_AT_UM, LEGS_END_AT_UM)
        };
        match height_on_body_um {
            height_um if height_um >= head_starts_at_um => Self::Head,
            height_um if height_um < legs_end_at_um => Self::Legs,
            _ => Self::Body,
        }
    }

    pub fn damage_percent(self) -> i32 {
        match self {
            Self::Head => 130,
            Self::Body => 100,
            Self::Legs => 80,
        }
    }

    pub fn stun_percent(self) -> i32 {
        match self {
            Self::Head => 110,
            Self::Body | Self::Legs => 100,
        }
    }
}
