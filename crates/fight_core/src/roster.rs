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
    Zara,
    Bagha,
    Nyra,
    Otto,
}

impl FighterName {
    pub const ALL: [Self; 16] = [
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
        Self::Zara,
        Self::Bagha,
        Self::Nyra,
        Self::Otto,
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
            Self::Zara => PowerKind::SandBlast,
            Self::Bagha => PowerKind::TigerPounce,
            Self::Nyra => PowerKind::BloodDrain,
            Self::Otto => PowerKind::TimeBomb,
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
            Self::Zara => PowerKind::Sandstorm,
            Self::Bagha => PowerKind::TigerHunt,
            Self::Nyra => PowerKind::CrimsonBloom,
            Self::Otto => PowerKind::BombRain,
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
    Glaive,
    Claws,
    Katana,
    Tonfas,
}

impl Weapon {
    pub const ALL: [Self; 18] = [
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
        Self::Glaive,
        Self::Claws,
        Self::Katana,
        Self::Tonfas,
    ];

    pub fn is_blade(self) -> bool {
        !matches!(
            self,
            Self::Fists | Self::Staff | Self::Hammer | Self::Nunchaku | Self::Mace | Self::Tonfas
        )
    }
}
