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
    "Then Grahan, the Shadow King, climbed out of the dark and swallowed their light.",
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

pub static STORY_FIGHTS: [StoryFight; 28] = [
    fight(
        0,
        FighterName::Kai,
        BotLevel::Beginner,
        80,
        &["Denryo: Nobody walks to the temple gate with a spark in their chest. Show me you can protect it."],
        &["Denryo: Good. Mukage waits under the gate. He was my teacher, before the king took his eyes."],
    ),
    guardian(
        0,
        FighterName::Kenji,
        BotLevel::Easy,
        90,
        &["Mukage: The moon bleeds because I let the lantern die. Turn back, or bleed with it."],
        &["Mukage: ...I can see the moon again. Take the first flame. The second one burns under the volcano."],
    ),
    fight(
        1,
        FighterName::Jonah,
        BotLevel::Easy,
        100,
        &["Jiweni: The bridge to the fortress is mine to guard. I do not trust anyone who smells of lantern oil."],
        &["Jiweni: You hit like a landslide. Borvek hits harder. Keep moving."],
    ),
    guardian(
        1,
        FighterName::Brutus,
        BotLevel::Normal,
        105,
        &["Borvek: I forged the king's crown in this fire. I will forge your grave in it too."],
        &["Borvek: The iron is gone from my heart. Take the second flame before the mountain wakes up."],
    ),
    fight(
        2,
        FighterName::Mira,
        BotLevel::Normal,
        95,
        &["Vayuna: The snow keeps every footprint. Yours stop here, unless you are faster than the wind."],
        &["Vayuna: Then go on. But walk softly. Hrimar hears the ice crack a mile away."],
    ),
    guardian(
        2,
        FighterName::Axel,
        BotLevel::Normal,
        110,
        &["Hrimar: I froze this temple so nobody would hear it cry. Leave it quiet."],
        &["Hrimar: Listen... the bells. The third flame is yours. The next one is above the clouds."],
    ),
    fight(
        3,
        FighterName::Tara,
        BotLevel::Normal,
        105,
        &["Sumuya: Thin air, thin luck. Most climbers die on this pass. I only help them along."],
        &["Sumuya: Trisya was kind once. If any of her is left, bring it back."],
    ),
    guardian(
        3,
        FighterName::Ishani,
        BotLevel::Hard,
        105,
        &["Trisya: These peaks touched the sun every morning. The king asked me for one of those mornings. I gave him all of them."],
        &["Trisya: Sunrise... I had forgotten the colour. Take the fourth flame and follow the river down to the sea."],
    ),
    fight(
        4,
        FighterName::Jonah,
        BotLevel::Hard,
        100,
        &["Jiweni: The king promised me my village back. I am sorry. I have to stop you this time."],
        &["Jiweni: He lied to me. Of course he lied. Brinek holds the lighthouse. Finish it."],
    ),
    guardian(
        4,
        FighterName::Morgan,
        BotLevel::Hard,
        110,
        &["Brinek: No light, no lighthouse. No lighthouse, more wrecks. More wrecks, more gold. Why would I want your flame?"],
        &["Brinek: Fine. Light it. I was tired of hearing them drown. The last keeper stands in the fields of Haryana."],
    ),
    fight(
        5,
        FighterName::Kai,
        BotLevel::Hard,
        110,
        &["Denryo: The king caught me on the road. My hands are not mine. Do not hold back!"],
        &["Denryo: Thank you. I am free. Arkesh is the strongest of them all. Do not let him hold you."],
    ),
    guardian(
        5,
        FighterName::Veer,
        BotLevel::Hard,
        120,
        &["Arkesh: I have wrestled bulls, storms and kings. I lost to only one of them. You are not him."],
        &["Arkesh: Ha! That is how a warrior stands! Six flames. Now he has to come to you."],
    ),
    guardian(
        0,
        FighterName::Kaal,
        BotLevel::Master,
        135,
        &[
            "Grahan: Six little flames. Do you know what light is? It is the thing that makes shadows.",
            "Grahan: Without you I would be nothing. So come. Make me bigger.",
        ],
        &[
            "The crown cracks. Six flames leave six lanterns and climb into one sky.",
            "Every shadow in the six lands is small again, and stays where it belongs: at somebody's feet.",
            "The Last Lantern burns. But a lantern also shows what stands behind the throne.",
            "Grahan: You think I wanted to be king? I was the lid on the well. Listen... she is awake.",
        ],
    ),
    fight(
        6,
        FighterName::Zara,
        BotLevel::Normal,
        100,
        &["Part two: the well of shadows.", "Far under the six lands lies a cave where every lost shadow falls. Grahan sat on its lid. Now the lid is gone, and the shadows climb out.", "Simara: My caravan lost its shadows last night. People without a shadow forget their own names. Are you the one who broke the seal?"],
        &["Simara: You did not know. Nobody tells heroes the small print. Go up to the old fort: Dhumek has watched the sky from there for forty years."],
    ),
    fight(
        6,
        FighterName::Dhruv,
        BotLevel::Normal,
        110,
        &["Dhumek: I counted the stars tonight. Nine are missing. They fell down a well that should not be open. You opened it.", "Dhumek: If you are strong enough to close it, show me. If not, sit down and be quiet."],
        &["Dhumek: Good. A snake queen sleeps at the bottom: Sarpya. Each shadow she swallows makes her longer. Four wardens keep the way down. Start in the jungle."],
    ),
    fight(
        7,
        FighterName::Bagha,
        BotLevel::Normal,
        110,
        &["Vaghan: The jungle is silent. Silent means afraid. I smell lantern oil on you, and behind you something worse."],
        &["Vaghan: You did not run. Good. Gajrok has gone mad with the noise from below. Do not hit him because you hate him. Hit him to wake him."],
    ),
    fight(
        7,
        FighterName::Tusk,
        BotLevel::Hard,
        115,
        &["Gajrok: THE GROUND HUMS. THE GROUND HUMS AND NOBODY HEARS IT BUT ME."],
        &["Gajrok: ...Quiet. Oh, it is quiet. Little one, I owe you one wall. When you need a wall broken, call."],
    ),
    fight(
        8,
        FighterName::Nyra,
        BotLevel::Hard,
        100,
        &["Rosvyn: She offered me blood that never runs dry. All I have to do is stop you on these stairs."],
        &["Rosvyn: Ha... I have not lost since I died. Keep your promise of light, then. I never liked the taste of snakes."],
    ),
    fight(
        8,
        FighterName::Tenzin,
        BotLevel::Hard,
        115,
        &["Tsedor: The storm bells ring by themselves. You carry six flames and no peace at all.", "Tsedor: I will not let an angry hand close the well. Show me a calm one."],
        &["Tsedor: There. Between two blows you were quiet. Remember that place. You will need it at the bottom."],
    ),
    fight(
        9,
        FighterName::Otto,
        BotLevel::Hard,
        105,
        &["Fuzek: Nobody crosses the river tonight! I have put a bomb under every boat. For your own good! Mostly!"],
        &["Fuzek: Fine, FINE, take the boat. The one on the left. No! MY left!"],
    ),
    fight(
        9,
        FighterName::Vikram,
        BotLevel::Hard,
        115,
        &["Damaru: Every evening this drum told the river to sleep. Tonight the river answers. It wants a song with your bones in it."],
        &["Damaru: I can hear my own drum again! I will play until you are back. As long as you hear it, you know which way is up."],
    ),
    fight(
        10,
        FighterName::Hana,
        BotLevel::Hard,
        105,
        &["Hanemi: The bamboo drops its leaves in one night, once in a hundred years, when something big is about to die. Dance with me. Let us see who it is."],
        &["Hanemi: Not you, then. Good. Follow the black feathers. Korvya only steals from people she likes."],
    ),
    fight(
        10,
        FighterName::Raven,
        BotLevel::Hard,
        110,
        &["Korvya: My crows brought me a name. Yours. Written on the inside of a shadow.", "Korvya: I could sell it to the queen. Or I could see what it is worth."],
        &["Korvya: Too expensive for me. Take it back. And take a feather: crows always find the way out."],
    ),
    fight(
        10,
        FighterName::Luna,
        BotLevel::Hard,
        110,
        &["Selvya: I have hunted one snake across a hundred moons. It is my kill. Go home."],
        &["Selvya: You shoot like you mean it. Then we share her. The gate is under the crystal cave, and the man who holds the key smiles at nobody."],
    ),
    fight(
        11,
        FighterName::Rook,
        BotLevel::Hard,
        120,
        &["Lohgar: One lock. One key. One rule: nobody in, nobody out. I have not seen the sun since the rule was made."],
        &["Lohgar: You broke the lock, the key and the rule. ...Is it still warm, the sun?"],
    ),
    fight(
        11,
        FighterName::Djinn,
        BotLevel::Hard,
        115,
        &["Jinzar: Three wishes! First wish: you leave. Second wish: you leave quickly. The third one is mine. I wish to win."],
        &["Jinzar: Nobody ever wished ME something. You won, so you may. ...Free? You wish me free? Then hear a free word: she fears her own reflection."],
    ),
    fight(
        11,
        FighterName::Kaal,
        BotLevel::Master,
        120,
        &["Grahan: So. We meet at the bottom. I could not kill her, so I sat on her. A king is just a very proud cork.", "Grahan: She will break anybody who is weaker than me. Prove that you are not."],
        &["Grahan: Good. Then take it. All of it. A shadow is not evil, little lantern. It is the proof that something stands in the light."],
    ),
    fight(
        11,
        FighterName::Naga,
        BotLevel::Master,
        130,
        &["Sarpya: Ssso many footstepsss above me. So many shadows, and all of them fall down to me in the end.", "Sarpya: I have swallowed stars. I have swallowed kings. What are six little flames?", "You lift the lantern. In a thousand crystals, a thousand queens look back at her. For the first time, Sarpya is not sure which one is real."],
        &["The queen bursts like a dark wave, and every shadow she ever swallowed finds its way home.", "In the desert, a caravan remembers its names. At the river, a drum does not stop until morning.", "Lohgar stands outside for the first time in his life. It is still warm.", "Grahan closes the well, sits down on the lid, and makes a little room beside him. For visitors.", "The Last Lantern burns, and everybody has a shadow again. Thank you for playing."],
    ),
];

pub fn story_opponent(story_fight: &StoryFight) -> FighterChoice {
    let mut choice = FighterChoice::new(story_fight.opponent, describe_fighter(story_fight.opponent).own_weapon);
    choice.health_percent = story_fight.health_percent;
    choice
}
