use bevy::prelude::*;
use fight_core::{FighterName, PowerKind, ProtectionKind, ToolKind, Weapon};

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

/// Several players may pick the same fighter, so every later one gets a paler glow.
pub fn slot_colors(fighters: &[FighterName]) -> Vec<LinearRgba> {
    fighters
        .iter()
        .enumerate()
        .map(|(slot, fighter)| {
            let color = describe_fighter(*fighter).color;
            let earlier = fighters[..slot].iter().filter(|other| *other == fighter).count();
            let keep = [1.0, 0.35, 0.7, 0.15][earlier];
            let pale = (1.0 - keep) * 0.77;
            LinearRgba::rgb(color.red * keep + pale, color.green * keep + pale, color.blue * keep + pale)
        })
        .collect()
}

pub fn tool_label(tool: ToolKind) -> &'static str {
    match tool {
        ToolKind::FlameDagger => "Flame dagger",
        ToolKind::LightningKunai => "Kunai",
        ToolKind::IceShard => "Ice shards",
        ToolKind::SlingStone => "Sling stone",
        ToolKind::WindChakram => "Chakram",
        ToolKind::NinjaStar => "Ninja stars",
        ToolKind::PoisonDart => "Darts",
        ToolKind::IronBall => "Iron ball",
        ToolKind::SunDisc => "Sun disc",
        ToolKind::LotusArrow => "Arrows",
        ToolKind::Harpoon => "Harpoon",
        ToolKind::ShadowBlade => "Shadow blade",
    }
}

pub fn protection_label(protection: ProtectionKind) -> &'static str {
    match protection {
        ProtectionKind::FlameShield => "Flame shield",
        ProtectionKind::StormBlink => "Storm blink",
        ProtectionKind::IceArmour => "Ice armour",
        ProtectionKind::StoneSkin => "Stone skin",
        ProtectionKind::WindWall => "Wind wall",
        ProtectionKind::SmokeBomb => "Smoke bomb",
        ProtectionKind::VenomSkin => "Venom skin",
        ProtectionKind::IronSkin => "Iron skin",
        ProtectionKind::SunMirror => "Sun mirror",
        ProtectionKind::LotusBlessing => "Blessing",
        ProtectionKind::TideBubble => "Tide bubble",
        ProtectionKind::VoidCloak => "Void cloak",
    }
}

/// What the protection does, for the choice of a fighter.
pub fn protection_words(protection: ProtectionKind) -> &'static str {
    match protection {
        ProtectionKind::FlameShield => "burns whoever hits you",
        ProtectionKind::StormBlink => "jump away as lightning",
        ProtectionKind::IceArmour => "freezes whoever hits you",
        ProtectionKind::StoneSkin => "nothing knocks you back",
        ProtectionKind::WindWall => "throws stars and powers back",
        ProtectionKind::SmokeBomb => "nobody can see or hit you",
        ProtectionKind::VenomSkin => "poisons whoever hits you",
        ProtectionKind::IronSkin => "nothing knocks you back",
        ProtectionKind::SunMirror => "sends hits and powers back",
        ProtectionKind::LotusBlessing => "heals you and your friend",
        ProtectionKind::TideBubble => "heals and washes off poison and fire",
        ProtectionKind::VoidCloak => "powers turn into your energy",
    }
}
