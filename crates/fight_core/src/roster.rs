use crate::powers::PowerKind;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FighterName {
    Leo,
    Kai,
    Axel,
    Jonah,
    Mira,
    Kenji,
    Tara,
    Brutus,
    Veer,
    Ishani,
    Morgan,
    Kaal,
}

impl FighterName {
    pub const ALL: [Self; 12] = [
        Self::Leo,
        Self::Kai,
        Self::Axel,
        Self::Jonah,
        Self::Mira,
        Self::Kenji,
        Self::Tara,
        Self::Brutus,
        Self::Veer,
        Self::Ishani,
        Self::Morgan,
        Self::Kaal,
    ];

    pub fn power(self) -> PowerKind {
        match self {
            Self::Leo => PowerKind::Fireball,
            Self::Kai => PowerKind::LightningStrike,
            Self::Axel => PowerKind::IceTrail,
            Self::Jonah => PowerKind::Shockwave,
            Self::Mira => PowerKind::WindBlade,
            Self::Kenji => PowerKind::ShadowStep,
            Self::Tara => PowerKind::PoisonCloud,
            Self::Brutus => PowerKind::IronCharge,
            Self::Veer => PowerKind::SunFlare,
            Self::Ishani => PowerKind::SpiritTrident,
            Self::Morgan => PowerKind::TideWave,
            Self::Kaal => PowerKind::VoidPull,
        }
    }

    pub fn super_power(self) -> PowerKind {
        match self {
            Self::Leo => PowerKind::FireBeam,
            Self::Kai => PowerKind::LightningStorm,
            Self::Axel => PowerKind::IceEruption,
            Self::Jonah => PowerKind::FallingBoulders,
            Self::Mira => PowerKind::Tornado,
            Self::Kenji => PowerKind::ShadowClones,
            Self::Tara => PowerKind::VenomRain,
            Self::Brutus => PowerKind::IronStorm,
            Self::Veer => PowerKind::SolarRain,
            Self::Ishani => PowerKind::TridentRain,
            Self::Morgan => PowerKind::Maelstrom,
            Self::Kaal => PowerKind::Eclipse,
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Weapon {
    Fists,
    Sword,
    Daggers,
    Staff,
    Hammer,
    Nunchaku,
    Spear,
    Axes,
    Sai,
    Scythe,
    Mace,
    Trident,
    Sabres,
    Greatsword,
}

impl Weapon {
    pub const ALL: [Self; 14] = [
        Self::Fists,
        Self::Sword,
        Self::Daggers,
        Self::Staff,
        Self::Hammer,
        Self::Nunchaku,
        Self::Spear,
        Self::Axes,
        Self::Sai,
        Self::Scythe,
        Self::Mace,
        Self::Trident,
        Self::Sabres,
        Self::Greatsword,
    ];

    pub fn is_blade(self) -> bool {
        !matches!(
            self,
            Self::Fists | Self::Staff | Self::Hammer | Self::Nunchaku | Self::Mace
        )
    }
}
