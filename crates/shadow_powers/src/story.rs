use crate::cast::describe_fighter;
use fight_core::{BotLevel, FighterChoice, FighterName};

pub struct StoryFight {
    pub arena: usize,
    pub opponent: FighterName,
    pub level: BotLevel,
    pub health_percent: i32,
    pub is_guardian: bool,
    pub before: &'static [&'static str],
    pub after: &'static [&'static str],
}

pub const OPENING: &[&str] = &[
    "Six lands once kept six lanterns. While they burned, no shadow could hold a throne.",
    "Then Kaal, the Shadow King, climbed out of the dark and swallowed their light.",
    "He turned each keeper into a guardian of shadow and gave them one order: let nobody pass.",
    "One fighter still carries a spark. Win back the six flames, then put out the king.",
];

const fn fight(arena: usize, opponent: FighterName, level: BotLevel, health_percent: i32, before: &'static [&'static str], after: &'static [&'static str]) -> StoryFight {
    StoryFight {
        arena,
        opponent,
        level,
        health_percent,
        is_guardian: false,
        before,
        after,
    }
}

const fn guardian(
    arena: usize,
    opponent: FighterName,
    level: BotLevel,
    health_percent: i32,
    before: &'static [&'static str],
    after: &'static [&'static str],
) -> StoryFight {
    StoryFight {
        arena,
        opponent,
        level,
        health_percent,
        is_guardian: true,
        before,
        after,
    }
}

pub static STORY_FIGHTS: [StoryFight; 13] = [
    fight(
        0,
        FighterName::Kai,
        BotLevel::Beginner,
        80,
        &["Kai: Nobody walks to the temple gate with a spark in their chest. Show me you can protect it."],
        &["Kai: Good. Kenji waits under the gate. He was my teacher, before the king took his eyes."],
    ),
    guardian(
        0,
        FighterName::Kenji,
        BotLevel::Easy,
        90,
        &["Kenji: The moon bleeds because I let the lantern die. Turn back, or bleed with it."],
        &["Kenji: ...I can see the moon again. Take the first flame. The second one burns under the volcano."],
    ),
    fight(
        1,
        FighterName::Jonah,
        BotLevel::Easy,
        100,
        &["Jonah: The bridge to the fortress is mine to guard. I do not trust anyone who smells of lantern oil."],
        &["Jonah: You hit like a landslide. Brutus hits harder. Keep moving."],
    ),
    guardian(
        1,
        FighterName::Brutus,
        BotLevel::Normal,
        105,
        &["Brutus: I forged the king's crown in this fire. I will forge your grave in it too."],
        &["Brutus: The iron is gone from my heart. Take the second flame before the mountain wakes up."],
    ),
    fight(
        2,
        FighterName::Mira,
        BotLevel::Normal,
        95,
        &["Mira: The snow keeps every footprint. Yours stop here, unless you are faster than the wind."],
        &["Mira: Then go on. But walk softly. Axel hears the ice crack a mile away."],
    ),
    guardian(
        2,
        FighterName::Axel,
        BotLevel::Normal,
        110,
        &["Axel: I froze this temple so nobody would hear it cry. Leave it quiet."],
        &["Axel: Listen... the bells. The third flame is yours. The next one is above the clouds."],
    ),
    fight(
        3,
        FighterName::Tara,
        BotLevel::Normal,
        105,
        &["Tara: Thin air, thin luck. Most climbers die on this pass. I only help them along."],
        &["Tara: Ishani was kind once. If any of her is left, bring it back."],
    ),
    guardian(
        3,
        FighterName::Ishani,
        BotLevel::Hard,
        105,
        &["Ishani: These peaks touched the sun every morning. The king asked me for one of those mornings. I gave him all of them."],
        &["Ishani: Sunrise... I had forgotten the colour. Take the fourth flame and follow the river down to the sea."],
    ),
    fight(
        4,
        FighterName::Jonah,
        BotLevel::Hard,
        100,
        &["Jonah: The king promised me my village back. I am sorry. I have to stop you this time."],
        &["Jonah: He lied to me. Of course he lied. Morgan holds the lighthouse. Finish it."],
    ),
    guardian(
        4,
        FighterName::Morgan,
        BotLevel::Hard,
        110,
        &["Morgan: No light, no lighthouse. No lighthouse, more wrecks. More wrecks, more gold. Why would I want your flame?"],
        &["Morgan: Fine. Light it. I was tired of hearing them drown. The last keeper stands in the fields of Haryana."],
    ),
    fight(
        5,
        FighterName::Kai,
        BotLevel::Hard,
        110,
        &["Kai: The king caught me on the road. My hands are not mine. Do not hold back!"],
        &["Kai: Thank you. I am free. Veer is the strongest of them all. Do not let him hold you."],
    ),
    guardian(
        5,
        FighterName::Veer,
        BotLevel::Hard,
        120,
        &["Veer: I have wrestled bulls, storms and kings. I lost to only one of them. You are not him."],
        &["Veer: Ha! That is how a warrior stands! Six flames. Now he has to come to you."],
    ),
    guardian(
        0,
        FighterName::Kaal,
        BotLevel::Master,
        135,
        &[
            "Kaal: Six little flames. Do you know what light is? It is the thing that makes shadows.",
            "Kaal: Without you I would be nothing. So come. Make me bigger.",
        ],
        &[
            "The crown cracks. Six flames leave six lanterns and climb into one sky.",
            "Every shadow in the six lands is small again, and stays where it belongs: at somebody's feet.",
            "The Last Lantern burns. Thank you for playing.",
        ],
    ),
];

pub fn story_opponent(story_fight: &StoryFight) -> FighterChoice {
    let mut choice = FighterChoice::new(story_fight.opponent, describe_fighter(story_fight.opponent).own_weapon);
    choice.health_percent = story_fight.health_percent;
    choice
}
