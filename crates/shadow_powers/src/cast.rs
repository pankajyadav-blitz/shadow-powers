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
        FighterName::Leo => ("Enjiro", "leo", [1.0, 0.145, 0.018], Weapon::Sword),
        FighterName::Kai => ("Denryo", "kai", [0.16, 0.34, 1.0], Weapon::Daggers),
        FighterName::Axel => ("Hrimar", "axel", [0.21, 0.75, 1.0], Weapon::Axes),
        FighterName::Jonah => ("Jiweni", "jonah", [0.75, 0.45, 0.07], Weapon::Spear),
        FighterName::Mira => ("Vayuna", "mira", [0.52, 0.81, 0.69], Weapon::Staff),
        FighterName::Kenji => ("Mukage", "ronin", [0.43, 0.15, 1.0], Weapon::Nunchaku),
        FighterName::Tara => ("Sumuya", "tara", [0.27, 0.75, 0.07], Weapon::Sai),
        FighterName::Brutus => ("Borvek", "brutus", [0.58, 0.62, 0.69], Weapon::Hammer),
        FighterName::Veer => ("Arkesh", "veer", [1.0, 0.42, 0.03], Weapon::Mace),
        FighterName::Ishani => ("Trisya", "ishani", [1.0, 0.3, 0.42], Weapon::Trident),
        FighterName::Morgan => ("Brinek", "morgan", [0.03, 0.55, 0.5], Weapon::Sabres),
        FighterName::Kaal => ("Grahan", "kaal", [0.75, 0.01, 0.05], Weapon::Greatsword),
        FighterName::Zara => ("Simara", "zara", [1.0, 0.62, 0.2], Weapon::Glaive),
        FighterName::Bagha => ("Vaghan", "bagha", [1.0, 0.27, 0.0], Weapon::Claws),
        FighterName::Nyra => ("Rosvyn", "nyra", [1.0, 0.03, 0.22], Weapon::Katana),
        FighterName::Otto => ("Fuzek", "otto", [0.95, 0.85, 0.12], Weapon::Tonfas),
        FighterName::Hana => ("Hanemi", "hana", [1.0, 0.36, 0.6], Weapon::Fans),
        FighterName::Vikram => ("Damaru", "vikram", [1.0, 0.52, 0.1], Weapon::Gada),
        FighterName::Dhruv => ("Dhumek", "dhruv", [0.36, 0.3, 1.0], Weapon::Rapier),
        FighterName::Rook => ("Lohgar", "rook", [0.5, 0.56, 0.5], Weapon::Chain),
        FighterName::Raven => ("Korvya", "raven", [0.34, 0.1, 0.62], Weapon::Sickles),
        FighterName::Tusk => ("Gajrok", "tusk", [0.62, 0.7, 0.2], Weapon::Halberd),
        FighterName::Djinn => ("Jinzar", "djinn", [0.1, 0.62, 1.0], Weapon::Scimitar),
        FighterName::Naga => ("Sarpya", "naga", [0.1, 0.9, 0.35], Weapon::Whip),
        FighterName::Luna => ("Selvya", "luna", [0.7, 0.8, 1.0], Weapon::Crescent),
        FighterName::Tenzin => ("Tsedor", "tenzin", [1.0, 0.72, 0.28], Weapon::Gauntlets),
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
        Weapon::Glaive => "Glaive",
        Weapon::Claws => "Claws",
        Weapon::Katana => "Katana",
        Weapon::Tonfas => "Tonfas",
        Weapon::Fans => "War fans",
        Weapon::Gada => "Gada",
        Weapon::Rapier => "Rapier",
        Weapon::Chain => "Chain",
        Weapon::Sickles => "Sickles",
        Weapon::Halberd => "Halberd",
        Weapon::Scimitar => "Scimitar",
        Weapon::Whip => "Whip",
        Weapon::Crescent => "Crescent blade",
        Weapon::Gauntlets => "Gauntlets",
    }
}

/// What the skill of a weapon does, and with it how to fight.
pub fn weapon_skill_words(weapon: Weapon) -> (&'static str, &'static str) {
    match weapon {
        Weapon::Fists => ("Rising rhythm", "every hit of a combo is stronger than the one before"),
        Weapon::Sword => ("Counter", "a hit after a parry or a perfect dodge does nearly double damage"),
        Weapon::Daggers => ("Backstab", "60 % more damage from behind"),
        Weapon::Staff => ("Long push", "throws the opponent far away"),
        Weapon::Hammer => ("Guard breaker", "hurts right through a block"),
        Weapon::Nunchaku => ("Daze", "the opponent stays stunned for longer"),
        Weapon::Spear => ("Keen tip", "30 % more damage from the far end of its reach"),
        Weapon::Axes => ("Finisher", "40 % more damage to an opponent who is nearly beaten"),
        Weapon::Sai => ("Blade catcher", "whoever hits your block loses their balance"),
        Weapon::Scythe => ("Reaper", "gives you back health with every hit"),
        Weapon::Mace => ("Shield crusher", "hits through stone skin, iron skin and other protections"),
        Weapon::Trident => ("Storm caller", "fills your power nearly twice as fast"),
        Weapon::Sabres => ("Dancer", "you can dodge again almost at once"),
        Weapon::Greatsword => ("Unstoppable", "punches and kicks do not interrupt its heavy blows"),
        Weapon::Glaive => ("Hamstring", "slows the opponent's steps"),
        Weapon::Claws => ("Open wounds", "the opponent goes on bleeding after a hit"),
        Weapon::Katana => ("First cut", "the first hit of every attack does 30 % more damage"),
        Weapon::Tonfas => ("Wall", "blocking costs almost no health and fills your power"),
        Weapon::Fans => ("Feather step", "quick dodges, and a block that costs little health"),
        Weapon::Gada => ("Ringing blow", "the opponent's head rings: they stay stunned for longer"),
        Weapon::Rapier => ("Duellist", "more damage from the tip and right after a parry or a perfect dodge"),
        Weapon::Chain => ("Short leash", "hits hardly push the opponent away and slow them down"),
        Weapon::Sickles => ("Harvest", "cuts bleed, and a weak opponent takes more damage"),
        Weapon::Halberd => ("Gate crusher", "a third of every blow goes through a block, from far away"),
        Weapon::Scimitar => ("Sand dance", "every hit of a combo is stronger than the one before"),
        Weapon::Whip => ("Whip crack", "the last part of its long reach hurts most"),
        Weapon::Crescent => ("Moonlight", "fills your power faster and gives back a little health"),
        Weapon::Gauntlets => ("Stone breaker", "breaks through protections and through a block"),
    }
}

pub fn weapon_weight_words(weapon: Weapon) -> Option<&'static str> {
    let skill = weapon.skill();
    if skill.pace_after_a_miss_percent < 100 {
        Some("Long: keeps opponents away, but weak up close and slow after a miss")
    } else if skill.walking_pace_percent > 100 {
        Some("Light: quick feet, get in close with it")
    } else if skill.walking_pace_percent < 100 {
        Some("Heavy: strong blows, slow feet")
    } else {
        None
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
        Weapon::Glaive => "glaive",
        Weapon::Claws => "claws",
        Weapon::Katana => "katana",
        Weapon::Tonfas => "tonfa",
        Weapon::Fans => "fans",
        Weapon::Gada => "gada",
        Weapon::Rapier => "rapier",
        Weapon::Chain => "chain_handle",
        Weapon::Sickles => "sickles",
        Weapon::Halberd => "halberd",
        Weapon::Scimitar => "scimitar",
        Weapon::Whip => "whip_handle",
        Weapon::Crescent => "crescent",
        Weapon::Gauntlets => "gauntlets",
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
        PowerKind::SandBlast => "Sand blast",
        PowerKind::Sandstorm => "Sandstorm",
        PowerKind::TigerPounce => "Tiger pounce",
        PowerKind::TigerHunt => "Tiger hunt",
        PowerKind::BloodDrain => "Blood drain",
        PowerKind::CrimsonBloom => "Crimson bloom",
        PowerKind::TimeBomb => "Time bomb",
        PowerKind::BombRain => "Bomb rain",
        PowerKind::BlossomRing => "Blossom ring",
        PowerKind::PetalStorm => "Petal storm",
        PowerKind::WarDrum => "War drum",
        PowerKind::ThunderDrums => "Thunder drums",
        PowerKind::FallingStar => "Falling star",
        PowerKind::MeteorShower => "Meteor shower",
        PowerKind::Shackle => "Shackle",
        PowerKind::IronCage => "Iron cage",
        PowerKind::CrowFlock => "Crow flock",
        PowerKind::CrowStorm => "Crow storm",
        PowerKind::Stampede => "Stampede",
        PowerKind::Earthquake => "Earthquake",
        PowerKind::FlameWave => "Flame wave",
        PowerKind::WishingFire => "Wishing fire",
        PowerKind::VenomSpit => "Venom spit",
        PowerKind::SnakePit => "Snake pit",
        PowerKind::MoonArc => "Moon arc",
        PowerKind::MoonFall => "Moon fall",
        PowerKind::SpiritPalm => "Spirit palm",
        PowerKind::ThousandPalms => "Thousand palms",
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
        ToolKind::SandKnife => "Sand knives",
        ToolKind::BoneBoomerang => "Boomerang",
        ToolKind::BloodNeedle => "Needles",
        ToolKind::FuseBomb => "Bombs",
        ToolKind::HairPin => "Hairpins",
        ToolKind::BronzeDisc => "Bronze disc",
        ToolKind::StarShard => "Star shards",
        ToolKind::Manacle => "Manacles",
        ToolKind::Feather => "Feathers",
        ToolKind::Javelin => "Javelins",
        ToolKind::OilLamp => "Oil lamps",
        ToolKind::FangDart => "Fang darts",
        ToolKind::MoonBlade => "Moon blades",
        ToolKind::PrayerBead => "Prayer beads",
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
        ProtectionKind::SandVeil => "Sand veil",
        ProtectionKind::TigerRoar => "Tiger roar",
        ProtectionKind::BloodPact => "Blood pact",
        ProtectionKind::BlastVest => "Blast vest",
        ProtectionKind::PetalVeil => "Petal veil",
        ProtectionKind::WarCry => "War cry",
        ProtectionKind::StarWard => "Star ward",
        ProtectionKind::IronCell => "Iron cell",
        ProtectionKind::FeatherCloak => "Feather cloak",
        ProtectionKind::ThickHide => "Thick hide",
        ProtectionKind::SmokeForm => "Smoke form",
        ProtectionKind::ScaleSkin => "Scale skin",
        ProtectionKind::MoonVeil => "Moon veil",
        ProtectionKind::InnerPeace => "Inner peace",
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
        ProtectionKind::SandVeil => "softer hits and much faster steps",
        ProtectionKind::TigerRoar => "stuns every opponent close to you",
        ProtectionKind::BloodPact => "hits give you health instead of taking it",
        ProtectionKind::BlastVest => "blows up in the face of whoever hits you",
        ProtectionKind::PetalVeil => "fast steps, and washes off poison and fire",
        ProtectionKind::WarCry => "you and your friend stand like rocks",
        ProtectionKind::StarWard => "sends powers back and fills your energy",
        ProtectionKind::IronCell => "bars take most of a hit and stop the attacker",
        ProtectionKind::FeatherCloak => "gone for a moment, with fast steps",
        ProtectionKind::ThickHide => "nothing knocks you back, for a long time",
        ProtectionKind::SmokeForm => "fast steps, and it burns whoever hits you",
        ProtectionKind::ScaleSkin => "poisons whoever hits you and washes off poison",
        ProtectionKind::MoonVeil => "powers turn into energy and a little health",
        ProtectionKind::InnerPeace => "gives back health and washes everything off",
    }
}
