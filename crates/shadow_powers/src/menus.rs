use crate::arena::{ARENAS, ArenaStage};
use crate::cast::{describe_fighter, power_label, protection_label, protection_words, tool_label, weapon_label, weapon_skill_words, weapon_weight_words};
use crate::credits::{CREDITS, save_licenses};
use crate::effects::Effects;
use crate::interface::{ACCENT, DIM, Fonts, IsLoaded, LIGHT, PANEL, SOFT, full_screen};
use crate::particles::Particles;
use crate::progress::{NAME_LENGTH_MAXIMUM, Progress, TEAM_WORD_LENGTH_MAXIMUM};
use crate::session::{FightRoom, Wifi, WifiGame, WifiNews, is_team_word_complete, whom_the_start_waits_for};
use crate::sounds::{MenuSound, SoundBoard};
use crate::story::{OPENING, STORY_FIGHTS, story_opponent};
use crate::view::{Framing, View};
use crate::warriors::{Presence, WarriorOrder, WarriorStage};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use fight_core::players::TEAM_COUNT;
use fight_core::{BotLevel, FighterChoice, FighterName, PLAYERS_MAXIMUM, Weapon, team_of};
use fight_net::{BattleMode, GAME_PORT, NetStage, Occupant, PlayerProfile, local_addresses};
use std::f32::consts::FRAC_PI_2;
use std::net::{IpAddr, SocketAddr};
use std::ops::Range;

const FIGHTING_TIPS: [&str; 7] = [
    "Head hits hurt most, leg hits hurt less but slow the opponent down.",
    "Block just before a hit lands: that is a parry, and your next hit is stronger.",
    "Dodge with O and a direction. A dodge at the last moment gives energy.",
    "Block only covers the front. Walk around the opponent and hit from the side or back.",
    "Protection stops powers. Duck under thrown weapons, jump over ground powers.",
    "In a team fight, Tab changes the opponent you aim at.",
    "Every weapon has its own skill. Read it when you choose, and fight that way.",
];
const RESULT_DEAF_SECONDS: f32 = 0.9;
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
    Mode,
    Fighter(usize),
    Weapon(usize),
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
    Credits { saved: String },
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
    /// Fight keys are still being hit when a fight ends, so the result waits a moment before it listens.
    deaf_seconds: f32,
    is_changed: bool,
    choices: [FighterChoice; PLAYERS_MAXIMUM],
    mode: BattleMode,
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
    app.insert_resource(Progress::load())
        .insert_resource(Menu {
            screen: Screen::Title,
            row: 0,
            is_open_in_fight: false,
            deaf_seconds: 0.0,
            is_changed: true,
            choices: [FighterName::Leo, FighterName::Kai, FighterName::Mira, FighterName::Jonah].map(with_own_weapon),
            mode: BattleMode::Duel,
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

fn with_own_weapon(fighter: FighterName) -> FighterChoice {
    FighterChoice::new(fighter, describe_fighter(fighter).own_weapon)
}

fn mode_label(mode: BattleMode) -> &'static str {
    match mode {
        BattleMode::Duel => "1 against 1",
        BattleMode::Teams => "2 against 2",
    }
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

const MODES: [BattleMode; 2] = [BattleMode::Duel, BattleMode::Teams];
const OWN_CHOICE: [Step; 2] = [Step::Fighter(0), Step::Weapon(0)];
const FRIEND: usize = 2;

fn steps_of(purpose: Purpose, mode: BattleMode, is_host: bool) -> Vec<Step> {
    let own = OWN_CHOICE.to_vec();
    match (purpose, mode) {
        (Purpose::Computer, BattleMode::Duel) => [&[Step::Mode], &own[..], &[Step::Fighter(1), Step::Weapon(1), Step::Arena, Step::Level]].concat(),
        (Purpose::Computer, BattleMode::Teams) => {
            let others = [Step::Fighter(FRIEND), Step::Fighter(1), Step::Fighter(3), Step::Arena, Step::Level];
            [&[Step::Mode], &own[..], &others].concat()
        }
        (Purpose::CreateWifiGame, _) => [&[Step::Mode], &own[..], &[Step::Arena]].concat(),
        (Purpose::Lobby, _) if is_host => [&own[..], &[Step::Arena]].concat(),
        (Purpose::Story(_) | Purpose::JoinWifiGame(_) | Purpose::Lobby, _) => own,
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
            Screen::Choosing { purpose, step } => steps_of(purpose, self.mode, is_host).get(step).copied(),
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
            Some(Step::Mode) => position(&MODES, &self.mode),
            Some(Step::Fighter(slot)) => position(&FighterName::ALL, &self.choices[slot].fighter),
            Some(Step::Weapon(slot)) => position(&Weapon::ALL, &self.choices[slot].weapon),
            Some(Step::Arena) => self.arena,
            Some(Step::Level) => position(&BotLevel::ALL, &self.level),
            None => 0,
        }
    }

    fn try_on(&mut self, is_host: bool) {
        let row = self.row;
        match self.step(is_host) {
            Some(Step::Mode) => self.mode = MODES[row],
            Some(Step::Fighter(slot)) if slot > 0 && self.mode == BattleMode::Teams => self.choices[slot] = with_own_weapon(FighterName::ALL[row]),
            Some(Step::Fighter(slot)) => self.choices[slot].fighter = FighterName::ALL[row],
            Some(Step::Weapon(slot)) => self.choices[slot].weapon = Weapon::ALL[row],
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
                Some(Step::Fighter(_)) => !progress.has_fighter(FighterName::ALL[row]),
                Some(Step::Weapon(_)) => !progress.has_weapon(Weapon::ALL[row]),
                _ => false,
            }
    }
}

fn is_hosting(wifi: &Wifi) -> bool {
    wifi.game.as_ref().is_some_and(|game| game.is_host())
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LobbyAction {
    Ready,
    ChangeChoices,
    ChangeSides,
    ChangeMode,
    ChangeComputerLevel,
    Leave,
}

fn lobby_actions(wifi: &Wifi) -> Vec<LobbyAction> {
    let Some(game) = wifi.game.as_ref().filter(|game| game.stage() != NetStage::Joining) else {
        return vec![LobbyAction::Leave];
    };
    let mut actions = vec![LobbyAction::Ready, LobbyAction::ChangeChoices];
    if seat_on_other_team(game).is_some() {
        actions.push(LobbyAction::ChangeSides);
    }
    if game.is_host() {
        actions.push(LobbyAction::ChangeMode);
        if computer_level(game).is_some() {
            actions.push(LobbyAction::ChangeComputerLevel);
        }
    }
    actions.push(LobbyAction::Leave);
    actions
}

fn is_ready(game: &WifiGame) -> bool {
    matches!(game.seats().get(game.local_player()), Some(Occupant::Person { is_ready: true, .. }))
}

fn seat_on_other_team(game: &WifiGame) -> Option<usize> {
    let own_team = team_of(game.local_player());
    let seats = game.seats();
    (0..seats.len()).find(|seat| team_of(*seat) != own_team && matches!(seats[*seat], Occupant::Computer { .. })).or_else(|| (game.mode() == BattleMode::Teams).then_some(game.local_player() ^ 1))
}

fn computer_level(game: &WifiGame) -> Option<BotLevel> {
    game.seats().iter().find_map(|seat| match seat {
        Occupant::Computer { level, .. } => Some(*level),
        _ => None,
    })
}

fn set_next_computer_level(game: &mut WifiGame) {
    let Some(level) = computer_level(game) else { return };
    let next = BotLevel::ALL[(position(&BotLevel::ALL, &level) + 1) % BotLevel::ALL.len()];
    for (seat, occupant) in game.seats().into_iter().enumerate() {
        if let Occupant::Computer { choice, .. } = occupant {
            game.set_computer(seat, next, choice);
        }
    }
}

fn seat_choice(occupant: &Occupant) -> Option<FighterChoice> {
    match occupant {
        Occupant::Empty => None,
        Occupant::Person { choice, .. } | Occupant::Computer { choice, .. } => Some(*choice),
    }
}

fn describe_other_wifis(wifi: &Wifi, progress: &Progress) -> String {
    match &wifi.meeting_point {
        _ if !is_team_word_complete(&progress.team_word) => "Other Wi-Fis: type a team word first.".into(),
        None => "Other Wi-Fis: cannot be searched.".into(),
        Some(meeting_point) if !meeting_point.is_reachable() => "Other Wi-Fis: connecting…".into(),
        Some(_) if wifi.far_address.is_none() => format!("Friends in this building with the team word {} are found. Other Wi-Fis: not possible here, because this one has no IPv6.", progress.team_word),
        Some(_) => format!("Other Wi-Fis: everybody with the team word {} is found.", progress.team_word),
    }
}

fn describe_seat(occupant: &Occupant, is_mine: bool) -> String {
    let fighter = |choice: &FighterChoice| describe_fighter(choice.fighter).name;
    match occupant {
        Occupant::Empty => "free place".into(),
        Occupant::Computer { choice, .. } => format!("computer ({})", fighter(choice)),
        Occupant::Person {
            name, choice, is_ready, is_host, ..
        } => {
            let name = if is_mine { "You" } else { name };
            let state = match (is_host, is_ready) {
                (true, _) => "starts the fight",
                (false, true) => "ready",
                (false, false) => "not ready",
            };
            format!("{name} ({}), {state}", fighter(choice))
        }
    }
}

fn rows_of(menu: &Menu, room: &FightRoom, wifi: &Wifi, progress: &Progress) -> Vec<String> {
    let is_host = is_hosting(wifi);
    match &menu.screen {
        Screen::Title => ["Story", "Fight the computer", "Play with friends on Wi-Fi", "Credits", "Quit"].map(String::from).to_vec(),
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
                    "{}   {mark}   {}{}",
                    index + 1,
                    describe_fighter(fight.opponent).name,
                    if fight.is_guardian { ", guardian" } else { "" }
                )
            })
            .collect(),
        Screen::Choosing { .. } => match menu.step(is_host) {
            Some(Step::Mode) => MODES.map(|mode| mode_label(mode).to_string()).to_vec(),
            Some(Step::Fighter(_)) => FighterName::ALL.map(|fighter| describe_fighter(fighter).name.to_string()).to_vec(),
            Some(Step::Weapon(_)) => Weapon::ALL.map(|weapon| weapon_label(weapon).to_string()).to_vec(),
            Some(Step::Arena) => ARENAS.iter().map(|arena| arena.name.to_string()).collect(),
            Some(Step::Level) => BotLevel::ALL.map(|level| level_label(level).to_string()).to_vec(),
            None => Vec::new(),
        },
        Screen::WifiMenu => vec!["Create a game".into(), "Join a game".into(), format!("Your name: {}_", progress.player_name), format!("Team word: {}_", progress.team_word)],
        Screen::WifiSearch => {
            let mut rows: Vec<String> = wifi
                .hosts
                .iter()
                .map(|host| {
                    let state = if !host.is_same_version {
                        ", another version"
                    } else if !host.is_open {
                        ", full"
                    } else if host.needs_word {
                        ", team word"
                    } else {
                        ""
                    };
                    let place = if host.is_on_another_wifi() { "another Wi-Fi".into() } else { host.address.ip().to_string() };
                    format!("{}, {} of {} people  ({place}){state}", host.name, host.people, host.seats)
                })
                .collect();
            rows.push("Type the address myself".into());
            rows
        }
        Screen::WifiAddress => vec![format!("{}_", menu.typed_address)],
        Screen::Lobby => {
            let Some(game) = &wifi.game else { return Vec::new() };
            lobby_actions(wifi)
                .into_iter()
                .map(|action| match action {
                    LobbyAction::Ready if game.is_host() => match whom_the_start_waits_for(game) {
                        Some(who) => format!("Start the fight (waiting for {who})"),
                        None => "Start the fight".into(),
                    },
                    LobbyAction::Ready if is_ready(game) => "Ready! Your friend starts the fight".into(),
                    LobbyAction::Ready => "I am ready".into(),
                    LobbyAction::ChangeChoices => "Change my choices".into(),
                    LobbyAction::ChangeSides => "Go to the other team".into(),
                    LobbyAction::ChangeMode => format!("Fight: {}", mode_label(game.mode())),
                    LobbyAction::ChangeComputerLevel => format!("Computer fighters: {}", computer_level(game).map_or("none", level_label)),
                    LobbyAction::Leave => "Leave".into(),
                })
                .collect()
        }
        Screen::Notice(_) | Screen::Credits { .. } => vec!["Back".into()],
        Screen::Result => match menu.purpose {
            Purpose::Story(_) if room.session.as_ref().is_some_and(|session| session.is_won()) => vec!["Continue the story".into()],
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
        self.room.start_against_computers(vec![menu.choices[0], story_opponent(fight)], fight.level);
        menu.go(Screen::Fight);
    }

    fn start_computer_fight(&mut self, menu: &mut Menu) {
        self.end_fight();
        self.arena.chosen = menu.arena;
        self.room.start_against_computers(menu.choices[..menu.mode.seat_count()].to_vec(), menu.level);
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
        WifiNews::MatchStarted { arena } => {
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
        && let Some(is_won) = around.room.session.as_ref().filter(|session| session.winning_team.is_some()).map(|session| session.is_won())
    {
        if let (Purpose::Story(fight), true) = (menu.purpose, is_won)
            && fight == around.progress.fights_won
        {
            around.progress.fights_won += 1;
            around.progress.save();
        }
        menu.go(Screen::Result);
        menu.deaf_seconds = RESULT_DEAF_SECONDS;
    }
}

fn read_keys(
    mut menu: ResMut<Menu>,
    mut around: Surroundings,
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    if menu.deaf_seconds > 0.0 {
        menu.deaf_seconds -= around.time.delta_secs();
        return;
    }
    let is_naming = menu.screen == Screen::WifiMenu && menu.row >= 2;
    let is_team_word = is_naming && menu.row == 3;
    let is_typing = is_naming || menu.screen == Screen::WifiAddress;
    for key in typed.read().filter(|key| key.state.is_pressed()) {
        if !is_typing {
            continue;
        }
        let (text, length_maximum) = if is_team_word {
            (&mut around.progress.team_word, TEAM_WORD_LENGTH_MAXIMUM)
        } else if is_naming {
            (&mut around.progress.player_name, NAME_LENGTH_MAXIMUM)
        } else {
            (&mut menu.typed_address, ADDRESS_LENGTH_MAXIMUM)
        };
        match &key.logical_key {
            Key::Backspace => drop(text.pop()),
            Key::Space if is_naming && !is_team_word && text.len() < length_maximum => text.push(' '),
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
    let columns = columns_of(&menu.screen, rows) as isize;
    let row = menu.row as isize
        + match press {
            Press::Up => -columns,
            Press::Down => columns,
            Press::Left if columns > 1 => -1,
            Press::Right if columns > 1 => 1,
            _ => 0,
        };
    match press {
        Press::Pick => {
            around.sounds.play_menu(MenuSound::Pick);
            pick(&mut menu, &mut around, &mut exit);
        }
        Press::Back => {
            around.sounds.play_menu(MenuSound::Back);
            step_back(&mut menu, &mut around);
        }
        _ if rows > 1 && row != menu.row as isize => {
            menu.row = row.rem_euclid(rows as isize) as usize;
            menu.try_on(is_host);
            menu.is_changed = true;
            around.sounds.play_menu(MenuSound::Move);
        }
        _ => {}
    }
}

/// Fighting a friend cannot be paused, so there the menu opens over the running fight.
fn press_in_fight(menu: &mut Menu, around: &mut Surroundings, press: Press) {
    let is_open = menu.is_open_in_fight;
    let can_pause = around.room.session.as_ref().is_some_and(|session| !session.is_on_wifi);
    let mut set_open = |menu: &mut Menu, is_open: bool| {
        menu.row = 0;
        menu.is_open_in_fight = is_open;
        menu.is_changed = true;
        if let Some(session) = around.room.session.as_mut().filter(|_| can_pause) {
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
            3 => menu.go(Screen::Credits { saved: save_licenses() }),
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
            if step + 1 < steps_of(purpose, menu.mode, is_host).len() {
                menu.go(Screen::Choosing { purpose, step: step + 1 });
                menu.row = menu.chosen_row(is_host);
                return;
            }
            finish_choosing(menu, around, purpose);
        }
        Screen::WifiMenu => match menu.row {
            0 => {
                around.progress.save();
                menu.start_choosing(Purpose::CreateWifiGame, true);
            }
            1 => {
                around.progress.save();
                around.wifi.search(&around.progress.team_word);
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
        Screen::Lobby => {
            let Some(action) = lobby_actions(&around.wifi).get(menu.row).copied() else { return };
            menu.is_changed = true;
            match (action, &mut around.wifi.game) {
                (LobbyAction::ChangeChoices, _) => menu.start_choosing(Purpose::Lobby, is_host),
                (LobbyAction::Leave, _) | (_, None) => step_back(menu, around),
                (LobbyAction::Ready, Some(game)) => {
                    let wanted = if game.is_host() { whom_the_start_waits_for(game).is_none() } else { !is_ready(game) };
                    game.set_ready(wanted);
                }
                (LobbyAction::ChangeSides, Some(game)) => {
                    if let Some(seat) = seat_on_other_team(game) {
                        game.move_to_seat(seat);
                    }
                }
                (LobbyAction::ChangeMode, Some(game)) => {
                    let wanted = if game.mode() == BattleMode::Duel { BattleMode::Teams } else { BattleMode::Duel };
                    game.set_mode(wanted);
                }
                (LobbyAction::ChangeComputerLevel, Some(game)) => set_next_computer_level(game),
            }
        }
        Screen::Notice(_) | Screen::Credits { .. } => step_back(menu, around),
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
        Purpose::CreateWifiGame => around.wifi.host(my_profile, menu.arena, menu.mode, &around.progress.team_word),
        Purpose::JoinWifiGame(address) => around.wifi.join(address, my_profile),
        Purpose::Lobby => {
            if let Some(game) = &mut around.wifi.game {
                game.set_choice(menu.choices[0]);
                if game.is_host() {
                    game.set_arena(menu.arena as u8);
                }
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
    let has_won = around.room.session.as_ref().is_some_and(|session| session.is_won());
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
        Screen::Title => menu.row = 4,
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
        | Screen::Lobby
        | Screen::Notice(_) => {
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

type Lineup = [Option<WarriorOrder>; PLAYERS_MAXIMUM];

fn standing(choice: FighterChoice, place: Vec3, heading: f32) -> Option<WarriorOrder> {
    Some(WarriorOrder {
        fighter: choice.fighter,
        weapon: choice.weapon,
        presence: Presence::Standing { place, heading },
    })
}

fn alone(choice: FighterChoice, heading: f32) -> Lineup {
    [standing(choice, Vec3::ZERO, heading), None, None, None]
}

/// The two teams look at each other; the second fighter of a team stands a step behind.
fn face_to_face(choices: &[Option<FighterChoice>], middle: f32) -> Lineup {
    std::array::from_fn(|slot| {
        let choice = choices.get(slot).copied().flatten()?;
        let side = if team_of(slot) == 0 { -1.0 } else { 1.0 };
        let place = if slot < TEAM_COUNT { Vec3::X * 0.75 } else { Vec3::new(1.5, 0.0, -1.1) };
        standing(choice, Vec3::new(middle + place.x * side, 0.0, place.z), -FRAC_PI_2 * side)
    })
}

fn arrange_stage(menu: Res<Menu>, room: Res<FightRoom>, wifi: Res<Wifi>, mut stage: ResMut<WarriorStage>, mut view: ResMut<View>, mut arena: ResMut<ArenaStage>) {
    let is_host = is_hosting(&wifi);
    let (orders, framing) = match (&menu.screen, &room.session) {
        (Screen::Fight | Screen::Result, Some(session)) => {
            let orders = std::array::from_fn(|slot| {
                let fighter = session.after.fighters().get(slot)?;
                Some(WarriorOrder {
                    fighter: fighter.name,
                    weapon: fighter.weapon,
                    presence: Presence::Fighting,
                })
            });
            (orders, Framing::Fight)
        }
        (Screen::Choosing { .. }, _) => match menu.step(is_host) {
            Some(Step::Fighter(slot)) => (alone(menu.choices[slot], 0.75), Framing::OneWarrior),
            Some(Step::Weapon(slot)) => (alone(menu.choices[slot], 0.95), Framing::Weapon),
            _ if Menu::is_playing_alone(menu.purpose) => (face_to_face(&menu.choices.map(Some)[..menu.mode.seat_count()], -0.3), Framing::Wide),
            _ => ([standing(menu.choices[0], Vec3::X * -0.4, 1.1), None, None, None], Framing::Wide),
        },
        (
            Screen::Scene {
                next: SceneEnd(AfterScene::Fight(story_fight)),
                ..
            },
            _,
        ) => (
            face_to_face(&[Some(menu.choices[0]), Some(story_opponent(&STORY_FIGHTS[*story_fight]))], 0.0),
            Framing::Fight,
        ),
        (Screen::StoryMap, _) => {
            let fight = &STORY_FIGHTS[menu.row.min(STORY_FIGHTS.len() - 1)];
            (alone(story_opponent(fight), 0.75), Framing::OneWarrior)
        }
        (Screen::Lobby, _) => {
            let seats: Vec<Option<FighterChoice>> = wifi.game.as_ref().map_or_else(Vec::new, |game| game.seats().iter().map(seat_choice).collect());
            (face_to_face(&seats, -0.6), Framing::Wide)
        }
        _ => (
            [
                standing(menu.choices[0], Vec3::X * 0.15, 1.05),
                standing(with_own_weapon(FighterName::Brutus), Vec3::X * 1.4, 0.8),
                None,
                None,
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

/// The story is longer than the screen is high.
fn rows_shown(screen: &Screen, row_count: usize, chosen: usize) -> Range<usize> {
    const STORY_ROWS_SHOWN: usize = 12;
    if !matches!(screen, Screen::StoryMap) {
        return 0..row_count;
    }
    let first = chosen.saturating_sub(STORY_ROWS_SHOWN / 2).min(row_count.saturating_sub(STORY_ROWS_SHOWN));
    first..(first + STORY_ROWS_SHOWN).min(row_count)
}

fn columns_of(screen: &Screen, row_count: usize) -> u16 {
    match (screen, row_count) {
        (Screen::Choosing { .. }, 13..) => 3,
        (Screen::Choosing { .. }, 7..) => 2,
        _ => 1,
    }
}

fn describe_screen(menu: &Menu, room: &FightRoom, wifi: &Wifi, progress: &Progress) -> (String, Vec<String>, &'static str) {
    let is_host = is_hosting(wifi);
    let choose = "W A S D to choose, J to pick, Esc to go back";
    match &menu.screen {
        Screen::Title => ("Shadow Powers".into(), Vec::new(), "W S to choose, J or Enter to pick, F11 for full screen or window"),
        Screen::StoryMap => {
            let fight = &STORY_FIGHTS[menu.row];
            let next = if menu.row > progress.fights_won {
                "Win the fights before this one first."
            } else {
                "J to fight"
            };
            (
                "The Last Lantern".into(),
                vec![
                    format!("Fight {} of {}, won {}", menu.row + 1, STORY_FIGHTS.len(), progress.fights_won),
                    format!("{}, {} level", ARENAS[fight.arena].name, level_label(fight.level)),
                    next.into(),
                ],
                choose,
            )
        }
        Screen::Choosing { .. } => {
            let whose = |slot: usize| match (slot, menu.mode) {
                (0, _) => "your",
                (FRIEND, _) => "your friend's",
                (1, BattleMode::Duel) => "the opponent's",
                (1, BattleMode::Teams) => "opponent 1's",
                _ => "opponent 2's",
            };
            let heading = match menu.step(is_host) {
                Some(Step::Mode) => "How do you want to fight?".into(),
                Some(Step::Fighter(slot)) => format!("Choose {} fighter", whose(slot)),
                Some(Step::Weapon(slot)) => format!("Choose {} weapon", whose(slot)),
                Some(Step::Arena) => "Choose the arena".into(),
                _ => "Choose the level".into(),
            };
            let mut details = Vec::new();
            if let Some(Step::Fighter(_)) = menu.step(is_host) {
                let fighter = FighterName::ALL[menu.row];
                details.push(format!("Power: {}.  Super: {}", power_label(fighter.power()), power_label(fighter.super_power())));
                details.push(format!("Throws: {}", tool_label(fighter.tool()).to_lowercase()));
                details.push(format!("Protection: {}, {}", protection_label(fighter.protection()), protection_words(fighter.protection())));
            }
            if let Some(Step::Weapon(_)) = menu.step(is_host) {
                let (skill, words) = weapon_skill_words(Weapon::ALL[menu.row]);
                details.push(format!("{skill}: {words}"));
                details.extend(weapon_weight_words(Weapon::ALL[menu.row]).map(str::to_string));
            }
            if menu.is_locked(menu.row, is_host, progress) {
                details.push("Locked. Beat this guardian in the story to open it.".into());
            }
            (heading, details, choose)
        }
        Screen::WifiMenu => (
            "Play on Wi-Fi".into(),
            vec![
                "Up to four friends. On the same Wi-Fi the games find each other.".into(),
                "On different Wi-Fis too, once everybody has typed the same team word (6 letters or more). The game remembers it.".into(),
                "With a team word nobody else can join your games. If Windows asks about the network, allow the game.".into(),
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
                    "Games found:"
                }
                .into(),
                describe_other_wifis(wifi, progress),
            ],
            choose,
        ),
        Screen::WifiAddress => (
            "Type the address".into(),
            vec!["The friend who opened the game sees it in the lobby, for example 192.168.1.20".into()],
            "Enter to join, Esc to go back",
        ),
        Screen::Lobby => {
            let mut details = Vec::new();
            if let Some(game) = &wifi.game {
                if game.stage() == NetStage::Joining {
                    details.push("Joining…".into());
                } else {
                    let seats = game.seats();
                    for team in 0..TEAM_COUNT {
                        let members: Vec<String> = seats
                            .iter()
                            .enumerate()
                            .filter(|(seat, _)| team_of(*seat) == team)
                            .map(|(seat, occupant)| describe_seat(occupant, seat == game.local_player()))
                            .collect();
                        details.push(format!("Team {}: {}", team + 1, members.join("  and  ")));
                    }
                    let people = seats.iter().filter(|seat| matches!(seat, Occupant::Person { .. })).count();
                    if game.is_host() && people < seats.len() {
                        details.push("Your friends pick Join a game.".into());
                        details.push(describe_other_wifis(wifi, progress));
                        let addresses: Vec<String> = local_addresses()
                            .iter()
                            .map(|address| match game.port() {
                                Some(port) if port != GAME_PORT => format!("{address}:{port}"),
                                _ => address.to_string(),
                            })
                            .collect();
                        details.push(format!("Your address: {}", addresses.join("  or  ")));
                    }
                }
                if game.is_protected_by_word() {
                    details.push("Only friends with the team word can join.".into());
                }
                details.push(format!("Arena: {}", ARENAS[usize::from(game.arena()).min(ARENAS.len() - 1)].name));
            }
            ("Lobby".into(), details, choose)
        }
        Screen::Notice(reason) => ("Notice".into(), vec![reason.clone()], "J or Enter to go back"),
        Screen::Credits { saved } => (
            "Credits".into(),
            CREDITS.into_iter().map(String::from).chain([saved.clone()]).collect(),
            "J or Enter to go back",
        ),
        Screen::Result => {
            let Some(session) = &room.session else { return Default::default() };
            let is_won = session.is_won();
            let own_team = team_of(session.local_player);
            let team_names = |team: usize| {
                let names: Vec<&str> = session
                    .after
                    .fighters()
                    .iter()
                    .filter(|fighter| team_of(fighter.player) == team)
                    .map(|fighter| describe_fighter(fighter.name).name)
                    .collect();
                names.join(" and ")
            };
            let mut details = vec![format!(
                "{} {} : {} {}",
                team_names(own_team),
                session.after.wins(own_team),
                session.after.wins(1 - own_team),
                team_names(1 - own_team)
            )];
            if let (Purpose::Story(story_fight), true) = (menu.purpose, is_won)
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
                match (is_won, session.after.is_team_fight()) {
                    (true, false) => "You win",
                    (false, false) => "You lose",
                    (true, true) => "Your team wins",
                    (false, true) => "Your team loses",
                }
                .into(),
                details,
                "W S to choose, J to pick",
            )
        }
        Screen::Fight if room.is_paused() => ("Paused".into(), FIGHTING_TIPS.map(String::from).to_vec(), "W S to choose, J to pick, Esc to continue"),
        Screen::Fight => (
            "The fight goes on".into(),
            vec!["A fight against friends cannot be paused.".into()],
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
                        page.spawn(Node {
                            display: Display::Grid,
                            grid_template_columns: RepeatedGridTrack::auto(columns_of(screen, rows.len())),
                            column_gap: vw(1),
                            row_gap: vh(0.5),
                            ..default()
                        })
                        .with_children(|list| {
                            for index in rows_shown(screen, rows.len(), menu.row) {
                                let is_chosen = index == menu.row;
                                let is_locked = menu.is_locked(index, is_host, &progress) || (matches!(screen, Screen::StoryMap) && index > progress.fights_won);
                                let color = if is_locked {
                                    DIM
                                } else if is_chosen {
                                    LIGHT
                                } else {
                                    SOFT
                                };
                                let size = if rows.len() > 24 {
                                    2.7
                                } else if rows.len() > 12 {
                                    2.9
                                } else {
                                    3.6
                                };
                                list.spawn((
                                    Node {
                                        padding: UiRect::axes(vw(1.2), vh(0.5)),
                                        border: UiRect::left(px(4)),
                                        ..default()
                                    },
                                    BackgroundColor(if is_chosen { ACCENT.with_alpha(0.3) } else { PANEL.with_alpha(0.34) }),
                                    BorderColor::all(if is_chosen { ACCENT } else { Color::NONE }),
                                ))
                                .with_child(fonts.words(rows[index].clone(), size, color));
                            }
                        });
                        page.spawn(fonts.words(hint, 2.4, SOFT));
                    });
                });
        }
    }
}
