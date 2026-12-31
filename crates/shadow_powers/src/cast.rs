use bevy::prelude::*;
use fight_core::{FighterName, PowerKind, Weapon};

pub struct FighterDescription {
    pub name: &'static str,
    pub model: &'static str,
    pub color: LinearRgba,
    pub own_weapon: Weapon,
}

pub fn describe_fighter(fighter: FighterName) -> FighterDescription {
    let (name, model, [red, green, blue], own_weapon) = match fighter {
        FighterName::Leo => ("Leo", "leo", [1.0, 0.145, 0.018], Weapon::Sword),
        FighterName::Kai => ("Kai", "kai", [0.16, 0.34, 1.0], Weapon::Daggers),
        FighterName::Axel => ("Axel", "axel", [0.21, 0.75, 1.0], Weapon::Axes),
        FighterName::Jonah => ("Jonah", "jonah", [0.75, 0.45, 0.07], Weapon::Spear),
        FighterName::Mira => ("Mira", "mira", [0.52, 0.81, 0.69], Weapon::Staff),
        FighterName::Kenji => ("Kenji", "ronin", [0.43, 0.15, 1.0], Weapon::Nunchaku),
        FighterName::Tara => ("Tara", "tara", [0.27, 0.75, 0.07], Weapon::Sai),
        FighterName::Brutus => ("Brutus", "brutus", [0.58, 0.62, 0.69], Weapon::Hammer),
        FighterName::Veer => ("Veer", "veer", [1.0, 0.42, 0.03], Weapon::Mace),
        FighterName::Ishani => ("Ishani", "ishani", [1.0, 0.3, 0.42], Weapon::Trident),
        FighterName::Morgan => ("Morgan", "morgan", [0.03, 0.55, 0.5], Weapon::Sabres),
        FighterName::Kaal => ("Kaal", "kaal", [0.75, 0.01, 0.05], Weapon::Greatsword),
    };
    FighterDescription {
        name,
        model,
        color: LinearRgba::rgb(red, green, blue),
        own_weapon,
    }
}

pub fn weapon_label(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Fists => "Fists",
        Weapon::Sword => "Sword",
        Weapon::Daggers => "Daggers",
        Weapon::Staff => "Staff",
        Weapon::Hammer => "War hammer",
        Weapon::Nunchaku => "Nunchaku",
        Weapon::Spear => "Spear",
        Weapon::Axes => "Twin axes",
        Weapon::Sai => "Sai",
        Weapon::Scythe => "Scythe",
        Weapon::Mace => "Mace",
        Weapon::Trident => "Trident",
        Weapon::Sabres => "Twin sabres",
        Weapon::Greatsword => "Greatsword",
    }
}

pub fn weapon_model(weapon: Weapon) -> Option<&'static str> {
    Some(match weapon {
        Weapon::Fists => return None,
        Weapon::Sword => "sword",
        Weapon::Daggers => "dagger",
        Weapon::Staff => "staff",
        Weapon::Hammer => "hammer",
        Weapon::Nunchaku => "nunchaku_stick",
        Weapon::Spear => "spear",
        Weapon::Axes => "axe",
        Weapon::Sai => "sai",
        Weapon::Scythe => "scythe",
        Weapon::Mace => "mace",
        Weapon::Trident => "trident",
        Weapon::Sabres => "sabre",
        Weapon::Greatsword => "greatsword",
    })
}

pub fn power_label(power: PowerKind) -> &'static str {
    match power {
        PowerKind::Fireball => "Fireball",
        PowerKind::FireBeam => "Fire beam",
        PowerKind::LightningStrike => "Lightning strike",
        PowerKind::LightningStorm => "Lightning storm",
        PowerKind::IceTrail => "Ice trail",
        PowerKind::IceEruption => "Ice eruption",
        PowerKind::Shockwave => "Shockwave",
        PowerKind::FallingBoulders => "Falling boulders",
        PowerKind::WindBlade => "Wind blade",
        PowerKind::Tornado => "Tornado",
        PowerKind::ShadowStep => "Shadow step",
        PowerKind::ShadowClones => "Shadow clones",
        PowerKind::PoisonCloud => "Poison cloud",
        PowerKind::VenomRain => "Venom rain",
        PowerKind::IronCharge => "Iron charge",
        PowerKind::IronStorm => "Iron storm",
        PowerKind::SunFlare => "Sun flare",
        PowerKind::SolarRain => "Solar rain",
        PowerKind::SpiritTrident => "Spirit trident",
        PowerKind::TridentRain => "Trident rain",
        PowerKind::TideWave => "Tide wave",
        PowerKind::Maelstrom => "Maelstrom",
        PowerKind::VoidPull => "Void pull",
        PowerKind::Eclipse => "Eclipse",
    }
}

/// Two players may pick the same fighter, so the second one gets a paler glow.
pub fn slot_colors(fighters: [FighterName; 2]) -> [LinearRgba; 2] {
    let [first, second] = fighters.map(|fighter| describe_fighter(fighter).color);
    if fighters[0] != fighters[1] {
        return [first, second];
    }
    let paler = LinearRgba::rgb(second.red * 0.35 + 0.5, second.green * 0.35 + 0.5, second.blue * 0.35 + 0.5);
    [first, paler]
}
