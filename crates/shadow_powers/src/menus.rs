use crate::arena::{ARENAS, ArenaStage};
use crate::cast::{describe_fighter, power_label, weapon_label};
use crate::effects::Effects;
use crate::interface::{ACCENT, DIM, Fonts, IsLoaded, LIGHT, PANEL, SOFT, full_screen};
use crate::particles::Particles;
use crate::progress::Progress;
use crate::session::{FightRoom, Wifi, WifiNews};
use crate::sounds::{Sound, SoundBoard};
use crate::story::{OPENING, STORY_FIGHTS, story_opponent};
use crate::view::{Framing, View};
use crate::warriors::{Presence, WarriorOrder, WarriorStage};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use fight_core::{BotLevel, FighterChoice, FighterName, Weapon};
use fight_net::discovery::GAME_PORT;
use fight_net::{NetStage, PlayerProfile, local_addresses};
use std::f32::consts::FRAC_PI_2;
use std::net::{IpAddr, SocketAddr};

const NAME_LENGTH_MAXIMUM: usize = 14;
const ADDRESS_LENGTH_MAXIMUM: usize = 21;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MenuSystems;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Purpose {
    Story(usize),
    Computer,
    CreateWifiGame,
    JoinWifiGame(SocketAddr),
    Lobby,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    MyFighter,
    MyWeapon,
    TheirFighter,
    TheirWeapon,
    Arena,
    Level,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum AfterScene {
    Fight(usize),
    StoryMap,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Title,
    StoryMap,
    Scene { lines: Vec<&'static str>, line: usize, next: SceneEnd },
    Choosing { purpose: Purpose, step: usize },
    WifiMenu,
    WifiSearch,
    WifiAddress,
    Lobby,
    Notice(String),
    Fight,
    Result,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneEnd(AfterScene);

#[derive(Resource)]
pub struct Menu {
    pub screen: Screen,
    row: usize,
    is_open_in_fight: bool,
    is_changed: bool,
    choices: [FighterChoice; 2],
    level: BotLevel,
    arena: usize,
    typed_address: String,
    purpose: Purpose,
    seen: String,
}

#[derive(Component)]
struct MenuRoot;

#[derive(Clone, Copy, PartialEq)]
enum Press {
    Up,
    Down,
    Left,
    Right,
    Pick,
    Back,
}

pub fn plugin(app: &mut App) {
    let own_choice = |fighter: FighterName| FighterChoice::new(fighter, describe_fighter(fighter).own_weapon);
    app.insert_resource(Progress::load())
        .insert_resource(Menu {
            screen: Screen::Title,
            row: 0,
            is_open_in_fight: false,
            is_changed: true,
            choices: [own_choice(FighterName::Leo), own_choice(FighterName::Kai)],
            level: BotLevel::Normal,
            arena: 0,
            typed_address: String::new(),
            purpose: Purpose::Computer,
            seen: String::new(),
        })
        .add_systems(
            Update,
            (follow_news, read_keys.run_if(|is_loaded: Res<IsLoaded>| is_loaded.0), arrange_stage, draw_menu)
                .chain()
                .in_set(MenuSystems)
                .after(crate::session::SessionSystems),
        );
}

fn level_label(level: BotLevel) -> &'static str {
    match level {
        BotLevel::Beginner => "Beginner",
        BotLevel::Easy => "Easy",
        BotLevel::Normal => "Normal",
        BotLevel::Hard => "Hard",
        BotLevel::Master => "Master",
    }
}

fn steps_of(purpose: Purpose, is_host: bool) -> &'static [Step] {
    match purpose {
        Purpose::Computer => &[Step::MyFighter, Step::MyWeapon, Step::TheirFighter, Step::TheirWeapon, Step::Arena, Step::Level],
        Purpose::CreateWifiGame => &[Step::MyFighter, Step::MyWeapon, Step::Arena],
        Purpose::Lobby if is_host => &[Step::MyFighter, Step::MyWeapon, Step::Arena],
        Purpose::Story(_) | Purpose::JoinWifiGame(_) | Purpose::Lobby => &[Step::MyFighter, Step::MyWeapon],
    }
}

fn position<T: PartialEq>(all: &[T], wanted: &T) -> usize {
    all.iter().position(|entry| entry == wanted).unwrap_or(0)
}

impl Menu {
    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.row = 0;
        self.is_open_in_fight = false;
        self.is_changed = true;
    }

    fn step(&self, is_host: bool) -> Option<Step> {
        match self.screen {
            Screen::Choosing { purpose, step } => steps_of(purpose, is_host).get(step).copied(),
            _ => None,
        }
    }

    fn start_choosing(&mut self, purpose: Purpose, is_host: bool) {
        self.purpose = purpose;
        self.go(Screen::Choosing { purpose, step: 0 });
        self.row = self.chosen_row(is_host);
    }

    fn chosen_row(&self, is_host: bool) -> usize {
        match self.step(is_host) {
            Some(Step::MyFighter) => position(&FighterName::ALL, &self.choices[0].fighter),
            Some(Step::TheirFighter) => position(&FighterName::ALL, &self.choices[1].fighter),
            Some(Step::MyWeapon) => position(&Weapon::ALL, &self.choices[0].weapon),
            Some(Step::TheirWeapon) => position(&Weapon::ALL, &self.choices[1].weapon),
            Some(Step::Arena) => self.arena,
            Some(Step::Level) => position(&BotLevel::ALL, &self.level),
            None => 0,
        }
    }

    fn try_on(&mut self, is_host: bool) {
        let row = self.row;
        match self.step(is_host) {
            Some(Step::MyFighter) => self.choices[0].fighter = FighterName::ALL[row],
            Some(Step::TheirFighter) => self.choices[1].fighter = FighterName::ALL[row],
            Some(Step::MyWeapon) => self.choices[0].weapon = Weapon::ALL[row],
            Some(Step::TheirWeapon) => self.choices[1].weapon = Weapon::ALL[row],
            Some(Step::Arena) => self.arena = row,
            Some(Step::Level) => self.level = BotLevel::ALL[row],
            None => {}
        }
    }

    #[cfg(feature = "rehearsal")]
    pub fn show_fight(&mut self) {
        self.purpose = Purpose::Computer;
        self.go(Screen::Fight);
    }

    fn is_playing_alone(purpose: Purpose) -> bool {
        matches!(purpose, Purpose::Story(_) | Purpose::Computer)
    }

    fn is_locked(&self, row: usize, is_host: bool, progress: &Progress) -> bool {
        let Screen::Choosing { purpose, .. } = self.screen else { return false };
        Self::is_playing_alone(purpose)
            && match self.step(is_host) {
                Some(Step::MyFighter | Step::TheirFighter) => !progress.has_fighter(FighterName::ALL[row]),
                Some(Step::MyWeapon | Step::TheirWeapon) => !progress.has_weapon(Weapon::ALL[row]),
                _ => false,
            }
    }
}

fn is_hosting(wifi: &Wifi) -> bool {
    wifi.game.as_ref().is_some_and(|game| game.local_player() == 0)
}

fn rows_of(menu: &Menu, room: &FightRoom, wifi: &Wifi, progress: &Progress) -> Vec<String> {
    let is_host = is_hosting(wifi);
    match &menu.screen {
        Screen::Title => ["Story", "Fight the computer", "Play with a friend on Wi-Fi", "Quit"].map(String::from).to_vec(),
        Screen::StoryMap => STORY_FIGHTS
            .iter()
            .enumerate()
            .map(|(index, fight)| {
                let mark = if index < progress.fights_won {
                    "Won"
                } else if index == progress.fights_won {
                    "Next"
                } else {
                    "Locked"
                };
                format!(
                    "{mark}   {}{}",
                    describe_fighter(fight.opponent).name,
                    if fight.is_guardian { ", guardian" } else { "" }
                )
            })
            .collect(),
        Screen::Choosing { .. } => match menu.step(is_host) {
            Some(Step::MyFighter | Step::TheirFighter) => FighterName::ALL.map(|fighter| describe_fighter(fighter).name.to_string()).to_vec(),
            Some(Step::MyWeapon | Step::TheirWeapon) => Weapon::ALL.map(|weapon| weapon_label(weapon).to_string()).to_vec(),
            Some(Step::Arena) => ARENAS.iter().map(|arena| arena.name.to_string()).collect(),
            Some(Step::Level) => BotLevel::ALL.map(|level| level_label(level).to_string()).to_vec(),
            None => Vec::new(),
        },
        Screen::WifiMenu => vec!["Create a game".into(), "Join a game".into(), format!("Your name: {}_", progress.player_name)],
        Screen::WifiSearch => {
            let mut rows: Vec<String> = wifi
                .hosts
                .iter()
                .map(|host| {
                    let state = if !host.is_same_version {
                        ", another version"
                    } else if !host.is_open {
                        ", full"
                    } else {
                        ""
                    };
                    format!("{}  ({}){state}", host.name, host.address.ip())
                })
                .collect();
            rows.push("Type the address myself".into());
            rows
        }
        Screen::WifiAddress => vec![format!("{}_", menu.typed_address)],
        Screen::Lobby => {
            let is_ready = wifi.game.as_ref().is_some_and(|game| game.me().is_ready);
            vec![
                if is_ready { "Ready! Waiting for your friend" } else { "I am ready" }.into(),
                "Change my choices".into(),
                "Leave".into(),
            ]
        }
        Screen::Notice(_) => vec!["Back".into()],
        Screen::Result => match menu.purpose {
            Purpose::Story(_) if room.session.as_ref().is_some_and(|session| session.winner == Some(0)) => vec!["Continue the story".into()],
            Purpose::Story(_) | Purpose::Computer => vec!["Fight again".into(), "Change fighters".into(), "Main menu".into()],
            _ => vec!["Back to the lobby".into(), "Leave".into()],
        },
        Screen::Fight if menu.is_open_in_fight => vec!["Continue".into(), "Leave the fight".into()],
        Screen::Fight | Screen::Scene { .. } => Vec::new(),
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Surroundings<'w> {
    room: ResMut<'w, FightRoom>,
    wifi: ResMut<'w, Wifi>,
    progress: ResMut<'w, Progress>,
    arena: ResMut<'w, ArenaStage>,
    sounds: ResMut<'w, SoundBoard>,
    effects: ResMut<'w, Effects>,
    particles: ResMut<'w, Particles>,
    time: Res<'w, Time<Real>>,
}

impl Surroundings<'_> {
    fn end_fight(&mut self) {
        self.room.session = None;
        self.room.moments.clear();
        self.effects.clear();
        self.particles.clear();
    }

    fn start_story_fight(&mut self, menu: &mut Menu, story_fight: usize) {
        let fight = &STORY_FIGHTS[story_fight];
        self.end_fight();
        self.arena.chosen = fight.arena;
        self.room.start_against_bot(menu.choices[0], story_opponent(fight), fight.level);
        menu.go(Screen::Fight);
    }

    fn start_computer_fight(&mut self, menu: &mut Menu) {
        self.end_fight();
        self.arena.chosen = menu.arena;
        self.room.start_against_bot(menu.choices[0], menu.choices[1], menu.level);
        menu.go(Screen::Fight);
    }

    fn my_profile(&self, menu: &Menu) -> PlayerProfile {
        let name = self.progress.player_name.trim();
        PlayerProfile {
            name: if name.is_empty() { "Player".into() } else { name.into() },
            choice: menu.choices[0],
        }
    }
}

fn follow_news(mut menu: ResMut<Menu>, mut around: Surroundings) {
    match std::mem::take(&mut around.wifi.news) {
        WifiNews::Nothing => {}
        WifiNews::MatchStarted { choices, arena } => {
            menu.choices[0] = choices[around.wifi.game.as_ref().map_or(0, |game| game.local_player())];
            around.arena.chosen = arena.min(ARENAS.len() - 1);
            around.effects.clear();
            around.particles.clear();
            menu.purpose = Purpose::Lobby;
            menu.go(Screen::Fight);
        }
        WifiNews::Closed(reason) => {
            around.end_fight();
            menu.go(Screen::Notice(reason));
        }
    }
    if menu.screen == Screen::Fight
        && let Some(winner) = around.room.session.as_ref().and_then(|session| session.winner)
    {
        if let (Purpose::Story(fight), 0) = (menu.purpose, winner)
            && fight == around.progress.fights_won
        {
            around.progress.fights_won += 1;
            around.progress.save();
        }
        menu.go(Screen::Result);
    }
}

fn read_keys(
    mut menu: ResMut<Menu>,
    mut around: Surroundings,
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    let is_naming = menu.screen == Screen::WifiMenu && menu.row == 2;
    let is_typing = is_naming || menu.screen == Screen::WifiAddress;
    for key in typed.read().filter(|key| key.state.is_pressed()) {
        if !is_typing {
            continue;
        }
        let text = if is_naming { &mut around.progress.player_name } else { &mut menu.typed_address };
        let length_maximum = if is_naming { NAME_LENGTH_MAXIMUM } else { ADDRESS_LENGTH_MAXIMUM };
        match &key.logical_key {
            Key::Backspace => drop(text.pop()),
            Key::Space if is_naming && text.len() < length_maximum => text.push(' '),
            Key::Character(letters) => {
                let is_allowed = |letter: &char| {
                    if is_naming {
                        letter.is_ascii_alphanumeric() || *letter == '-'
                    } else {
                        letter.is_ascii_digit() || matches!(letter, '.' | ':')
                    }
                };
                for letter in letters.chars().filter(is_allowed) {
                    if text.len() < length_maximum {
                        text.push(letter);
                    }
                }
            }
            _ => continue,
        }
        menu.is_changed = true;
    }

    let letters_are_taken = is_typing || (menu.screen == Screen::Fight && !around.room.is_paused());
    let is_down = |arrow: KeyCode, letter: KeyCode| keys.just_pressed(arrow) || (!letters_are_taken && keys.just_pressed(letter));
    let press = if is_down(KeyCode::ArrowUp, KeyCode::KeyW) {
        Press::Up
    } else if is_down(KeyCode::ArrowDown, KeyCode::KeyS) {
        Press::Down
    } else if is_down(KeyCode::ArrowLeft, KeyCode::KeyA) {
        Press::Left
    } else if is_down(KeyCode::ArrowRight, KeyCode::KeyD) {
        Press::Right
    } else if keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || is_down(KeyCode::Enter, KeyCode::KeyJ)
        || is_down(KeyCode::Enter, KeyCode::Space)
    {
        Press::Pick
    } else if keys.just_pressed(KeyCode::Escape) {
        Press::Back
    } else {
        return;
    };
    if menu.screen == Screen::Fight {
        return press_in_fight(&mut menu, &mut around, press);
    }
    let rows = rows_of(&menu, &around.room, &around.wifi, &around.progress).len();
    let is_host = is_hosting(&around.wifi);
    let columns = if matches!(menu.screen, Screen::Choosing { .. }) && rows > 6 { 2 } else { 1 };
    let row = menu.row as isize
        + match press {
            Press::Up => -columns,
            Press::Down => columns,
            Press::Left if columns == 2 => -1,
            Press::Right if columns == 2 => 1,
            _ => 0,
        };
    match press {
        Press::Pick => {
            around.sounds.play(Sound::MenuPick);
            pick(&mut menu, &mut around, &mut exit);
        }
        Press::Back => step_back(&mut menu, &mut around),
        _ if rows > 1 && row != menu.row as isize => {
            menu.row = row.rem_euclid(rows as isize) as usize;
            menu.try_on(is_host);
            menu.is_changed = true;
            around.sounds.play(Sound::MenuMove);
        }
        _ => {}
    }
}

/// Fighting a friend cannot be paused, so there the menu opens over the running fight.
fn press_in_fight(menu: &mut Menu, around: &mut Surroundings, press: Press) {
    let is_open = menu.is_open_in_fight;
    let is_against_bot = around.room.session.as_ref().is_some_and(|session| session.is_against_bot());
    let mut set_open = |menu: &mut Menu, is_open: bool| {
        menu.row = 0;
        menu.is_open_in_fight = is_open;
        menu.is_changed = true;
        if let Some(session) = around.room.session.as_mut().filter(|_| is_against_bot) {
            session.is_paused = is_open;
        }
    };
    match press {
        Press::Back => set_open(menu, !is_open),
        Press::Up | Press::Down if is_open => {
            menu.row = 1 - menu.row.min(1);
            menu.is_changed = true;
        }
        Press::Pick if is_open && menu.row == 0 => set_open(menu, false),
        Press::Pick if is_open => {
            let is_story = matches!(menu.purpose, Purpose::Story(_));
            let now = around.time.elapsed();
            around.wifi.leave(now);
            around.end_fight();
            menu.go(if is_story { Screen::StoryMap } else { Screen::Title });
        }
        _ => {}
    }
}

fn pick(menu: &mut Menu, around: &mut Surroundings, exit: &mut MessageWriter<AppExit>) {
    let is_host = is_hosting(&around.wifi);
    match menu.screen.clone() {
        Screen::Title => match menu.row {
            0 => {
                menu.go(Screen::StoryMap);
                menu.row = around.progress.fights_won.min(STORY_FIGHTS.len() - 1);
            }
            1 => menu.start_choosing(Purpose::Computer, false),
            2 => menu.go(Screen::WifiMenu),
            _ => drop(exit.write(AppExit::Success)),
        },
        Screen::StoryMap if menu.row <= around.progress.fights_won => menu.start_choosing(Purpose::Story(menu.row), false),
        Screen::StoryMap => {}
        Screen::Scene { lines, line, next } => {
            if line + 1 < lines.len() {
                menu.go(Screen::Scene { lines, line: line + 1, next });
            } else if let AfterScene::Fight(story_fight) = next.0 {
                around.start_story_fight(menu, story_fight);
            } else {
                around.end_fight();
                menu.go(Screen::StoryMap);
                menu.row = around.progress.fights_won.min(STORY_FIGHTS.len() - 1);
            }
        }
        Screen::Choosing { purpose, step } => {
            if menu.is_locked(menu.row, is_host, &around.progress) {
                return;
            }
            menu.try_on(is_host);
            if step + 1 < steps_of(purpose, is_host).len() {
                menu.go(Screen::Choosing { purpose, step: step + 1 });
                menu.row = menu.chosen_row(is_host);
                return;
            }
            finish_choosing(menu, around, purpose);
        }
        Screen::WifiMenu => match menu.row {
            0 => menu.start_choosing(Purpose::CreateWifiGame, true),
            1 => {
                around.wifi.search();
                menu.go(Screen::WifiSearch);
            }
            _ => around.progress.save(),
        },
        Screen::WifiSearch => {
            let hosts = around.wifi.hosts.clone();
            match hosts.get(menu.row) {
                Some(host) if host.is_open && host.is_same_version => menu.start_choosing(Purpose::JoinWifiGame(host.address), false),
                Some(_) => {}
                None => menu.go(Screen::WifiAddress),
            }
        }
        Screen::WifiAddress => {
            let typed = menu.typed_address.trim();
            let address = typed
                .parse::<SocketAddr>()
                .ok()
                .or_else(|| typed.parse::<IpAddr>().ok().map(|ip| SocketAddr::new(ip, GAME_PORT)));
            if let Some(address) = address {
                menu.start_choosing(Purpose::JoinWifiGame(address), false);
            } else {
                menu.typed_address.clear();
                menu.is_changed = true;
            }
        }
        Screen::Lobby => match menu.row {
            0 => {
                if let Some(game) = &mut around.wifi.game {
                    let is_ready = game.me().is_ready;
                    game.set_ready(!is_ready);
                }
                menu.is_changed = true;
            }
            1 => menu.start_choosing(Purpose::Lobby, is_host),
            _ => step_back(menu, around),
        },
        Screen::Notice(_) => step_back(menu, around),
        Screen::Result => pick_after_fight(menu, around),
        Screen::Fight => {}
    }
}

fn finish_choosing(menu: &mut Menu, around: &mut Surroundings, purpose: Purpose) {
    let my_profile = around.my_profile(menu);
    let connected = match purpose {
        Purpose::Story(story_fight) => {
            around.arena.chosen = STORY_FIGHTS[story_fight].arena;
            let opening = if story_fight == 0 { OPENING } else { &[] };
            let lines = [opening, STORY_FIGHTS[story_fight].before].concat();
            menu.go(Screen::Scene {
                lines,
                line: 0,
                next: SceneEnd(AfterScene::Fight(story_fight)),
            });
            return;
        }
        Purpose::Computer => return around.start_computer_fight(menu),
        Purpose::CreateWifiGame => around.wifi.host(my_profile, menu.arena),
        Purpose::JoinWifiGame(address) => around.wifi.join(address, my_profile),
        Purpose::Lobby => {
            if let Some(game) = &mut around.wifi.game {
                game.set_choice(menu.choices[0]);
                game.set_arena(menu.arena as u8);
            }
            Ok(())
        }
    };
    match connected {
        Ok(()) => menu.go(Screen::Lobby),
        Err(reason) => menu.go(Screen::Notice(reason)),
    }
}

fn pick_after_fight(menu: &mut Menu, around: &mut Surroundings) {
    let has_won = around.room.session.as_ref().is_some_and(|session| session.winner == Some(0));
    match (menu.purpose, menu.row) {
        (Purpose::Story(story_fight), _) if has_won => {
            let lines = STORY_FIGHTS[story_fight].after.to_vec();
            menu.go(Screen::Scene {
                lines,
                line: 0,
                next: SceneEnd(AfterScene::StoryMap),
            });
        }
        (Purpose::Story(story_fight), 0) => around.start_story_fight(menu, story_fight),
        (Purpose::Computer, 0) => around.start_computer_fight(menu),
        (purpose @ (Purpose::Story(_) | Purpose::Computer), 1) => {
            around.end_fight();
            menu.start_choosing(purpose, false);
        }
        (Purpose::Story(_) | Purpose::Computer, _) => step_back(menu, around),
        (_, 0) => {
            if let Some(game) = &mut around.wifi.game {
                game.return_to_lobby();
            }
            around.end_fight();
            menu.go(Screen::Lobby);
        }
        _ => step_back(menu, around),
    }
}

fn step_back(menu: &mut Menu, around: &mut Surroundings) {
    let now = around.time.elapsed();
    match menu.screen.clone() {
        Screen::Title => menu.row = 3,
        Screen::Choosing { purpose, step } if step > 0 => {
            menu.go(Screen::Choosing { purpose, step: step - 1 });
            menu.row = menu.chosen_row(is_hosting(&around.wifi));
        }
        Screen::Choosing {
            purpose: Purpose::Story(story_fight),
            ..
        } => {
            menu.go(Screen::StoryMap);
            menu.row = story_fight;
        }
        Screen::Choosing { purpose: Purpose::Lobby, .. } => menu.go(Screen::Lobby),
        Screen::Choosing {
            purpose: Purpose::CreateWifiGame | Purpose::JoinWifiGame(_),
            ..
        }
        | Screen::WifiSearch
        | Screen::WifiAddress
        | Screen::Lobby => {
            around.wifi.leave(now);
            around.end_fight();
            menu.go(Screen::WifiMenu);
        }
        _ => {
            around.progress.save();
            around.wifi.leave(now);
            around.end_fight();
            menu.go(Screen::Title);
        }
    }
    menu.is_changed = true;
}

fn standing(choice: FighterChoice, x: f32, heading: f32) -> Option<WarriorOrder> {
    Some(WarriorOrder {
        fighter: choice.fighter,
        weapon: choice.weapon,
        presence: Presence::Standing { place: Vec3::X * x, heading },
    })
}

fn arrange_stage(menu: Res<Menu>, room: Res<FightRoom>, wifi: Res<Wifi>, mut stage: ResMut<WarriorStage>, mut view: ResMut<View>, mut arena: ResMut<ArenaStage>) {
    let is_host = is_hosting(&wifi);
    let face_to_face = |[left, right]: [FighterChoice; 2]| [standing(left, -0.75, FRAC_PI_2), standing(right, 0.75, -FRAC_PI_2)];
    let (orders, framing) = match (&menu.screen, &room.session) {
        (Screen::Fight | Screen::Result, Some(session)) => {
            let orders = [0, 1].map(|slot: usize| {
                let fighter = &session.after.fighters()[slot];
                Some(WarriorOrder {
                    fighter: fighter.name,
                    weapon: fighter.weapon,
                    presence: Presence::Fighting,
                })
            });
            (orders, Framing::Fight)
        }
        (Screen::Choosing { .. }, _) => match menu.step(is_host) {
            Some(Step::MyFighter) => ([standing(menu.choices[0], 0.0, 0.75), None], Framing::OneWarrior),
            Some(Step::MyWeapon) => ([standing(menu.choices[0], 0.0, 0.95), None], Framing::Weapon),
            Some(Step::TheirFighter) => ([standing(menu.choices[1], 0.0, 0.75), None], Framing::OneWarrior),
            Some(Step::TheirWeapon) => ([standing(menu.choices[1], 0.0, 0.95), None], Framing::Weapon),
            _ => (
                if Menu::is_playing_alone(menu.purpose) {
                    face_to_face(menu.choices)
                } else {
                    [standing(menu.choices[0], -0.4, 1.1), None]
                },
                Framing::Wide,
            ),
        },
        (
            Screen::Scene {
                next: SceneEnd(AfterScene::Fight(story_fight)),
                ..
            },
            _,
        ) => (face_to_face([menu.choices[0], story_opponent(&STORY_FIGHTS[*story_fight])]), Framing::Fight),
        (Screen::StoryMap, _) => {
            let fight = &STORY_FIGHTS[menu.row.min(STORY_FIGHTS.len() - 1)];
            ([standing(story_opponent(fight), 0.0, 0.75), None], Framing::OneWarrior)
        }
        (Screen::Lobby, _) => {
            let friend = wifi.game.as_ref().and_then(|game| game.peer()).and_then(|peer| peer.choice);
            (
                [
                    standing(menu.choices[0], -0.75, FRAC_PI_2),
                    friend.and_then(|choice| standing(choice, 0.75, -FRAC_PI_2)),
                ],
                Framing::Wide,
            )
        }
        _ => (
            [
                standing(menu.choices[0], 0.15, 1.05),
                standing(FighterChoice::new(FighterName::Brutus, Weapon::Hammer), 1.4, 0.8),
            ],
            Framing::Title,
        ),
    };
    if stage.orders != orders {
        stage.orders = orders;
    }
    view.framing = framing;
    let is_arena_step = menu.step(is_host) == Some(Step::Arena);
    let wanted_arena = match menu.screen {
        Screen::Choosing { .. } if is_arena_step => menu.arena,
        Screen::StoryMap => STORY_FIGHTS[menu.row.min(STORY_FIGHTS.len() - 1)].arena,
        Screen::Lobby => wifi.game.as_ref().map_or(menu.arena, |game| usize::from(game.arena()).min(ARENAS.len() - 1)),
        _ => arena.chosen,
    };
    if arena.chosen != wanted_arena {
        arena.chosen = wanted_arena;
    }
}

fn describe_screen(menu: &Menu, room: &FightRoom, wifi: &Wifi, progress: &Progress) -> (String, Vec<String>, &'static str) {
    let is_host = is_hosting(wifi);
    let choose = "W A S D to choose, J to pick, Esc to go back";
    match &menu.screen {
        Screen::Title => ("Shadow Powers".into(), Vec::new(), "W S to choose, J or Enter to pick"),
        Screen::StoryMap => {
            let fight = &STORY_FIGHTS[menu.row];
            let next = if menu.row > progress.fights_won {
                "Win the fights before this one first."
            } else {
                "J to fight"
            };
            (
                "The Last Lantern".into(),
                vec![format!("{}, {} level", ARENAS[fight.arena].name, level_label(fight.level)), next.into()],
                choose,
            )
        }
        Screen::Choosing { .. } => {
            let whose = if matches!(menu.step(is_host), Some(Step::TheirFighter | Step::TheirWeapon)) {
                "opponent's"
            } else {
                "your"
            };
            let heading = match menu.step(is_host) {
                Some(Step::MyFighter | Step::TheirFighter) => format!("Choose {whose} fighter"),
                Some(Step::MyWeapon | Step::TheirWeapon) => format!("Choose {whose} weapon"),
                Some(Step::Arena) => "Choose the arena".into(),
                _ => "Choose the level".into(),
            };
            let mut details = Vec::new();
            if let Some(Step::MyFighter | Step::TheirFighter) = menu.step(is_host) {
                let fighter = FighterName::ALL[menu.row];
                details.push(format!("Ability: {}", power_label(fighter.power())));
                details.push(format!("Super: {}", power_label(fighter.super_power())));
            }
            if menu.is_locked(menu.row, is_host, progress) {
                details.push("Locked. Beat this guardian in the story to open it.".into());
            }
            (heading, details, choose)
        }
        Screen::WifiMenu => (
            "Play on Wi-Fi".into(),
            vec![
                "Both computers must be on the same Wi-Fi.".into(),
                "If Windows asks, allow the game on private networks.".into(),
            ],
            "Arrow keys to choose, Enter to pick, Esc to go back",
        ),
        Screen::WifiSearch => (
            "Join a game".into(),
            vec![
                if wifi.finder.is_none() {
                    "This computer cannot search the Wi-Fi. Type the address instead."
                } else if wifi.hosts.is_empty() {
                    "Looking for games on this Wi-Fi…"
                } else {
                    "Games found on this Wi-Fi:"
                }
                .into(),
            ],
            choose,
        ),
        Screen::WifiAddress => (
            "Type the address".into(),
            vec!["Your friend sees it in their lobby, for example 192.168.1.20".into()],
            "Enter to join, Esc to go back",
        ),
        Screen::Lobby => {
            let mut details = Vec::new();
            if let Some(game) = &wifi.game {
                match (game.stage(), game.peer()) {
                    (NetStage::Joining, _) => details.push("Joining…".into()),
                    (_, Some(peer)) => {
                        let choice = peer
                            .choice
                            .map(|choice| format!(": {} with {}", describe_fighter(choice.fighter).name, weapon_label(choice.weapon).to_lowercase()))
                            .unwrap_or_default();
                        details.push(format!("{}{choice}{}", peer.name, if peer.is_ready { ", ready" } else { ", choosing" }));
                    }
                    _ => {
                        details.push("Waiting for your friend. They pick Join a game.".into());
                        let addresses: Vec<String> = local_addresses()
                            .iter()
                            .map(|address| match game.announced_port() {
                                Some(port) if port != GAME_PORT => format!("{address}:{port}"),
                                _ => address.to_string(),
                            })
                            .collect();
                        details.push(format!("Your address: {}", addresses.join("  or  ")));
                    }
                }
                details.push(format!("Arena: {}", ARENAS[usize::from(game.arena()).min(ARENAS.len() - 1)].name));
            }
            ("Lobby".into(), details, choose)
        }
        Screen::Notice(reason) => ("Notice".into(), vec![reason.clone()], "J or Enter to go back"),
        Screen::Result => {
            let Some(session) = &room.session else { return Default::default() };
            let fighters = session.after.fighters();
            let winner = session.winner.unwrap_or(0);
            let names = [0, 1].map(|slot: usize| describe_fighter(fighters[slot].name).name);
            let mut details = vec![format!("{} {} : {} {}", names[0], fighters[0].wins, fighters[1].wins, names[1])];
            if let (Purpose::Story(story_fight), 0) = (menu.purpose, winner)
                && STORY_FIGHTS[story_fight].is_guardian
            {
                let opened = STORY_FIGHTS[story_fight].opponent;
                details.push(format!(
                    "{} and the {} are open for you now.",
                    describe_fighter(opened).name,
                    weapon_label(describe_fighter(opened).own_weapon).to_lowercase()
                ));
            }
            (
                if winner == session.local_player { "You win" } else { "You lose" }.into(),
                details,
                "W S to choose, J to pick",
            )
        }
        Screen::Fight if room.is_paused() => ("Paused".into(), Vec::new(), "W S to choose, J to pick, Esc to continue"),
        Screen::Fight => (
            "The fight goes on".into(),
            vec!["A fight against a friend cannot be paused.".into()],
            "Up and Down to choose, Enter to pick, Esc to continue",
        ),
        Screen::Scene { .. } => (String::new(), Vec::new(), "J to go on"),
    }
}

fn draw_menu(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    room: Res<FightRoom>,
    wifi: Res<Wifi>,
    progress: Res<Progress>,
    fonts: Res<Fonts>,
    roots: Query<Entity, With<MenuRoot>>,
) {
    let is_live = matches!(menu.screen, Screen::Lobby | Screen::WifiSearch);
    if !menu.is_changed && !is_live {
        return;
    }
    let rows = rows_of(&menu, &room, &wifi, &progress);
    menu.row = menu.row.min(rows.len().saturating_sub(1));
    let (heading, details, hint) = describe_screen(&menu, &room, &wifi, &progress);
    let seen = format!("{:?} {} {rows:?} {heading} {details:?}", menu.screen, menu.row);
    if !menu.is_changed && seen == menu.seen {
        return;
    }
    menu.seen = seen;
    menu.is_changed = false;
    for root in &roots {
        commands.entity(root).despawn();
    }
    let is_host = is_hosting(&wifi);
    match &menu.screen {
        Screen::Fight if rows.is_empty() => {}
        Screen::Scene { lines, line, .. } => {
            commands
                .spawn((
                    MenuRoot,
                    Node {
                        align_items: AlignItems::FlexEnd,
                        justify_content: JustifyContent::Center,
                        padding: UiRect::bottom(vh(7)),
                        ..full_screen()
                    },
                ))
                .with_children(|screen| {
                    screen
                        .spawn((
                            Node {
                                width: vw(74),
                                flex_direction: FlexDirection::Column,
                                row_gap: vh(1.6),
                                padding: UiRect::axes(vw(3), vh(3.4)),
                                ..default()
                            },
                            BackgroundColor(PANEL.with_alpha(0.86)),
                        ))
                        .with_children(|panel| {
                            let (speaker, words) = lines[*line]
                                .split_once(": ")
                                .filter(|(speaker, _)| !speaker.contains(' '))
                                .unwrap_or(("", lines[*line]));
                            if !speaker.is_empty() {
                                panel.spawn(fonts.heading(speaker, 4.4, ACCENT));
                            }
                            panel.spawn(fonts.words(words, 3.9, LIGHT));
                            panel.spawn(fonts.words(hint, 2.3, SOFT));
                        });
                });
        }
        screen => {
            let is_centered = matches!(screen, Screen::Fight | Screen::Result);
            let is_right = matches!(screen, Screen::Choosing { .. } | Screen::StoryMap | Screen::Lobby);
            let align = if is_centered {
                AlignItems::Center
            } else if is_right {
                AlignItems::FlexEnd
            } else {
                AlignItems::FlexStart
            };
            let shade = if matches!(screen, Screen::Fight) { PANEL.with_alpha(0.6) } else { Color::NONE };
            commands
                .spawn((
                    MenuRoot,
                    Node {
                        flex_direction: FlexDirection::Column,
                        justify_content: if matches!(screen, Screen::Result) {
                            JustifyContent::FlexStart
                        } else {
                            JustifyContent::Center
                        },
                        align_items: align,
                        row_gap: vh(1.8),
                        padding: UiRect::axes(vw(4), vh(5)),
                        ..full_screen()
                    },
                    BackgroundColor(shade),
                    GlobalZIndex(5),
                ))
                .with_children(|screen_area| {
                    let is_boxed = !matches!(screen, Screen::Title | Screen::Fight);
                    let mut panel = screen_area.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: align,
                        row_gap: vh(1.8),
                        padding: if is_boxed { UiRect::axes(vw(2.4), vh(3)) } else { UiRect::ZERO },
                        border_radius: BorderRadius::all(vh(1.4)),
                        ..default()
                    });
                    if is_boxed {
                        panel.insert(BackgroundColor(PANEL.with_alpha(0.88)));
                    }
                    panel.with_children(|page| {
                        page.spawn(fonts.heading(heading, if matches!(screen, Screen::Title) { 15.0 } else { 8.0 }, LIGHT));
                        for detail in details {
                            page.spawn(Node { max_width: vw(46), ..default() }).with_child(fonts.words(detail, 3.2, SOFT));
                        }
                        let columns = if matches!(screen, Screen::Choosing { .. }) && rows.len() > 6 { 2 } else { 1 };
                        page.spawn(Node {
                            display: Display::Grid,
                            grid_template_columns: RepeatedGridTrack::auto(columns),
                            column_gap: vw(1),
                            row_gap: vh(0.5),
                            ..default()
                        })
                        .with_children(|list| {
                            for (index, row) in rows.iter().enumerate() {
                                let is_chosen = index == menu.row;
                                let is_locked = menu.is_locked(index, is_host, &progress) || (matches!(screen, Screen::StoryMap) && index > progress.fights_won);
                                let color = if is_locked {
                                    DIM
                                } else if is_chosen {
                                    LIGHT
                                } else {
                                    SOFT
                                };
                                let size = if rows.len() > 12 { 2.9 } else { 3.6 };
                                list.spawn((
                                    Node {
                                        padding: UiRect::axes(vw(1.2), vh(0.5)),
                                        border: UiRect::left(px(4)),
                                        ..default()
                                    },
                                    BackgroundColor(if is_chosen { ACCENT.with_alpha(0.3) } else { PANEL.with_alpha(0.34) }),
                                    BorderColor::all(if is_chosen { ACCENT } else { Color::NONE }),
                                ))
                                .with_child(fonts.words(row.clone(), size, color));
                            }
                        });
                        page.spawn(fonts.words(hint, 2.4, SOFT));
                    });
                });
        }
    }
}
