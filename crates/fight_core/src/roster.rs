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
    Hana,
    Vikram,
    Dhruv,
    Rook,
    Raven,
    Tusk,
    Djinn,
    Naga,
    Luna,
    Tenzin,
}

impl FighterName {
    pub const ALL: [Self; 26] = [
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
        Self::Hana,
        Self::Vikram,
        Self::Dhruv,
        Self::Rook,
        Self::Raven,
        Self::Tusk,
        Self::Djinn,
        Self::Naga,
        Self::Luna,
        Self::Tenzin,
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
            Self::Hana => PowerKind::BlossomRing,
            Self::Vikram => PowerKind::WarDrum,
            Self::Dhruv => PowerKind::FallingStar,
            Self::Rook => PowerKind::Shackle,
            Self::Raven => PowerKind::CrowFlock,
            Self::Tusk => PowerKind::Stampede,
            Self::Djinn => PowerKind::FlameWave,
            Self::Naga => PowerKind::VenomSpit,
            Self::Luna => PowerKind::MoonArc,
            Self::Tenzin => PowerKind::SpiritPalm,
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
            Self::Hana => PowerKind::PetalStorm,
            Self::Vikram => PowerKind::ThunderDrums,
            Self::Dhruv => PowerKind::MeteorShower,
            Self::Rook => PowerKind::IronCage,
            Self::Raven => PowerKind::CrowStorm,
            Self::Tusk => PowerKind::Earthquake,
            Self::Djinn => PowerKind::WishingFire,
            Self::Naga => PowerKind::SnakePit,
            Self::Luna => PowerKind::MoonFall,
            Self::Tenzin => PowerKind::ThousandPalms,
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
    Fans,
    Gada,
    Rapier,
    Chain,
    Sickles,
    Halberd,
    Scimitar,
    Whip,
    Crescent,
    Gauntlets,
}

impl Weapon {
    pub const ALL: [Self; 28] = [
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
        Self::Fans,
        Self::Gada,
        Self::Rapier,
        Self::Chain,
        Self::Sickles,
        Self::Halberd,
        Self::Scimitar,
        Self::Whip,
        Self::Crescent,
        Self::Gauntlets,
    ];

    pub fn is_blade(self) -> bool {
        !matches!(
            self,
            Self::Fists
                | Self::Staff
                | Self::Hammer
                | Self::Nunchaku
                | Self::Mace
                | Self::Tonfas
                | Self::Gada
                | Self::Chain
                | Self::Whip
                | Self::Gauntlets
        )
    }
}
