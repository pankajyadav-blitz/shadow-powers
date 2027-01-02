mod arena_page;
mod cards;
mod credits_page;
mod cut;
pub mod easel;
mod fighters_page;
mod friends;
mod home;
mod lineup;
pub mod painting;
pub mod pieces;
mod result_page;
mod room_page;
mod scene;
mod setup;
mod sheets;
mod stage;
mod story_map;
mod title;
mod weapons_page;

use crate::arena::{ARENAS, ArenaStage};
use crate::calm::CalmWish;
use crate::cast::describe_fighter;
use crate::credits::save_licenses;
use crate::effects::Effects;
use crate::fighter_surfaces::Wardrobe;
use crate::interface::IsLoaded;
use crate::menus::pieces::{TABS, Tab};
use crate::menus::room_page::{LobbyAction, lobby_actions, seat_on_other_team, set_next_computer_level};
use crate::menus::setup::{MODES, Step, steps_of};
use crate::particles::Particles;
use crate::progress::{NAME_LENGTH_MAXIMUM, Progress, TEAM_WORD_LENGTH_MAXIMUM};
use crate::session::{FightRoom, Wifi, WifiNews, whom_the_start_waits_for};
use crate::sounds::{MenuSound, SoundBoard};
use crate::story::{OPENING, STORY_FIGHTS, story_opponent};
use crate::warriors::WarriorLibrary;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use fight_core::{BotLevel, FighterChoice, FighterName, PLAYERS_MAXIMUM, Weapon};
use fight_net::{BattleMode, GAME_PORT, PlayerProfile};
use std::net::{IpAddr, SocketAddr};

/// Fight keys are still being hit when a fight ends, so the menus wait a moment before they listen.
const DEAF_SECONDS: f32 = 0.9;
/// The last blow, the fall and the winner are worth a look before the result comes.
const ENDING_SECONDS: f32 = 3.6;
const LINEUP_SECONDS: f32 = 2.6;
const LINEUP_SECONDS_ON_WIFI: f32 = 1.0;
/// A new arena and new fighters are ordered, put up and drawn once behind the page before it opens.
const LINEUP_SETTLING_FRAMES: u32 = 5;
const MESSAGE_SECONDS: f32 = 2.1;
const ADDRESS_LENGTH_MAXIMUM: usize = 21;
const LANTERN_SECONDS: f32 = 0.085;
const LANTERN_COUNT: usize = 6;
const LOCKED_WORDS: &str = "Locked. Beat this guardian in the story to open it.";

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
enum AfterScene {
    Fight(usize),
    StoryMap,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Title,
    Home,
    StoryMap,
    Scene { lines: Vec<&'static str>, line: usize, arena: usize, next: SceneEnd },
    Choosing { purpose: Purpose, step: usize },
    Fighters,
    Weapons,
    Arenas,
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

/// Moments in seconds of the menu clock, for everything that moves.
#[derive(Clone, Copy, Debug)]
struct Moments {
    chosen: f32,
    turned: f32,
    taken: f32,
    refused: f32,
    line_started: f32,
    doors: [f32; PLAYERS_MAXIMUM],
    stamps: [f32; PLAYERS_MAXIMUM],
}

const LONG_AGO: f32 = -1000.0;

#[derive(Resource)]
pub struct Menu {
    pub screen: Screen,
    row: usize,
    old_row: usize,
    is_open_in_fight: bool,
    deaf_seconds: f32,
    is_changed: bool,
    choices: [FighterChoice; PLAYERS_MAXIMUM],
    mode: BattleMode,
    level: BotLevel,
    arena: usize,
    typed_address: String,
    purpose: Purpose,
    clock: f32,
    moments: Moments,
    /// The lanterns of the title page are being lit since then.
    lit_at: Option<f32>,
    lined_up_at: Option<f32>,
    /// For how many frames the arena and the fighters have been complete behind the line-up.
    ready_frames: u32,
    ended_at: Option<f32>,
    is_at_plate: bool,
    is_turned: bool,
    is_line_whole: bool,
    weapon_kind: usize,
    message: Option<(String, f32)>,
    /// Who sits where in the lobby, and who of them is ready.
    seats_seen: [(bool, bool); PLAYERS_MAXIMUM],
    addresses: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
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
        .insert_resource(Menu::new())
        .add_plugins((painting::plugin, cut::plugin, stage::plugin))
        .add_systems(
            Update,
            (follow_news, read_keys.run_if(|is_loaded: Res<IsLoaded>| is_loaded.0), stage::arrange_stage, stage::paint_pages)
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

fn position<T: PartialEq>(all: &[T], wanted: &T) -> usize {
    all.iter().position(|entry| entry == wanted).unwrap_or(0)
}

impl Menu {
    fn new() -> Self {
        Self {
            screen: Screen::Title,
            row: 0,
            old_row: 0,
            is_open_in_fight: false,
            deaf_seconds: 0.0,
            is_changed: true,
            choices: [FighterName::Leo, FighterName::Kai, FighterName::Mira, FighterName::Jonah].map(with_own_weapon),
            mode: BattleMode::Duel,
            level: BotLevel::Normal,
            arena: 0,
            typed_address: String::new(),
            purpose: Purpose::Computer,
            clock: 0.0,
            moments: Moments {
                chosen: LONG_AGO,
                turned: LONG_AGO,
                taken: LONG_AGO,
                refused: LONG_AGO,
                line_started: LONG_AGO,
                doors: [LONG_AGO; PLAYERS_MAXIMUM],
                stamps: [LONG_AGO; PLAYERS_MAXIMUM],
            },
            lit_at: None,
            lined_up_at: None,
            ready_frames: 0,
            ended_at: None,
            is_at_plate: false,
            is_turned: false,
            is_line_whole: false,
            weapon_kind: 0,
            message: None,
            seats_seen: [(false, false); PLAYERS_MAXIMUM],
            addresses: Vec::new(),
        }
    }

    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        (self.row, self.old_row) = (0, 0);
        self.is_open_in_fight = false;
        self.is_at_plate = false;
        self.is_turned = false;
        self.is_changed = true;
        self.lit_at = None;
        self.lined_up_at = None;
        self.ready_frames = 0;
        self.ended_at = None;
        self.moments.chosen = self.clock;
        self.moments.taken = LONG_AGO;
        self.moments.turned = LONG_AGO;
    }

    fn go_to_row(&mut self, screen: Screen, row: usize) {
        self.go(screen);
        (self.row, self.old_row) = (row, row);
    }

    fn open_tab(&mut self, tab: Tab, progress: &Progress) {
        match tab {
            Tab::Home => self.go(Screen::Home),
            Tab::Story => self.go_to_row(Screen::StoryMap, progress.fights_won.min(STORY_FIGHTS.len() - 1)),
            Tab::Fighters => self.go_to_row(Screen::Fighters, position(&FighterName::ALL, &self.choices[0].fighter)),
            Tab::Weapons => {
                self.weapon_kind = 0;
                self.go_to_row(Screen::Weapons, position(&Weapon::ALL, &self.choices[0].weapon));
            }
            Tab::Arenas => self.go_to_row(Screen::Arenas, self.arena),
            Tab::Friends => self.go(Screen::WifiMenu),
        }
    }

    /// The pages that are turned with Q and E.
    fn tab(&self) -> Option<Tab> {
        match self.screen {
            Screen::Home => Some(Tab::Home),
            Screen::StoryMap => Some(Tab::Story),
            Screen::Fighters => Some(Tab::Fighters),
            Screen::Weapons => Some(Tab::Weapons),
            Screen::Arenas => Some(Tab::Arenas),
            Screen::WifiMenu => Some(Tab::Friends),
            _ => None,
        }
    }

    fn is_naming(&self) -> bool {
        self.screen == Screen::WifiMenu && self.row >= 2
    }

    fn step(&self, is_host: bool) -> Option<Step> {
        match self.screen {
            Screen::Choosing { purpose, step } => steps_of(purpose, self.mode, is_host).get(step).copied(),
            _ => None,
        }
    }

    fn start_choosing(&mut self, purpose: Purpose, is_host: bool) {
        self.purpose = purpose;
        self.suggest_different_fighters();
        self.show_step(purpose, 0, is_host);
    }

    /// Everybody else can still be changed to the same fighter on their own page.
    fn suggest_different_fighters(&mut self) {
        let own = self.choices[0].fighter;
        for slot in 1..self.choices.len() {
            if self.choices[slot].fighter == own {
                let is_free = |fighter: &FighterName| self.choices.iter().all(|choice| choice.fighter != *fighter);
                let other = [FighterName::Kai, FighterName::Leo, FighterName::Jonah, FighterName::Mira, FighterName::Tara].into_iter().find(is_free);
                self.choices[slot] = with_own_weapon(other.expect("more names than places"));
            }
        }
    }

    fn show_step(&mut self, purpose: Purpose, step: usize, is_host: bool) {
        self.go(Screen::Choosing { purpose, step });
        self.row = self.chosen_row(is_host);
        self.old_row = self.row;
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
        match self.screen {
            Screen::Fighters => !progress.has_fighter(FighterName::ALL[row]),
            Screen::Weapons => Weapon::ALL.get(row).is_some_and(|weapon| !progress.has_weapon(*weapon)),
            Screen::Choosing { purpose, .. } if Self::is_playing_alone(purpose) => match self.step(is_host) {
                Some(Step::Fighter(_)) => !progress.has_fighter(FighterName::ALL[row]),
                Some(Step::Weapon(_)) => !progress.has_weapon(Weapon::ALL[row]),
                _ => false,
            },
            _ => false,
        }
    }

    fn say(&mut self, words: impl Into<String>) {
        self.message = Some((words.into(), self.clock));
        self.is_changed = true;
    }

    fn refuse(&mut self, words: &str) {
        self.moments.refused = self.clock;
        self.say(words);
    }

    /// The fighters are introduced before a fight.
    /// The line-up stays until nothing of the last arena can be seen any more.
    pub fn is_fight_ready(&self) -> bool {
        self.ready_frames >= LINEUP_SETTLING_FRAMES
    }

    fn watch_line_up(&mut self, is_complete: bool, wanted_seconds: f32) {
        self.ready_frames = if is_complete { self.ready_frames + 1 } else { 0 };
        if self.is_fight_ready() && self.lined_up_at.is_some_and(|since| self.clock - since > wanted_seconds) {
            self.lined_up_at = None;
            self.is_changed = true;
        }
    }

    pub fn is_lining_up(&self) -> bool {
        self.screen == Screen::Fight && self.lined_up_at.is_some()
    }

    /// The fight can be seen and its display is wanted.
    pub fn is_showing_fight(&self) -> bool {
        self.screen == Screen::Fight && !self.is_lining_up()
    }

    fn is_whole_line_shown(&self, is_calm: bool) -> bool {
        let Screen::Scene { lines, line, .. } = &self.screen else { return true };
        is_calm || self.is_line_whole || scene::letters_shown(self.clock - self.moments.line_started) >= lines[*line].chars().count()
    }
}

pub fn is_hosting(wifi: &Wifi) -> bool {
    wifi.game.as_ref().is_some_and(|game| game.is_host())
}

/// How many rows and columns can be walked through on a page.
fn grid_of(menu: &Menu, room: &FightRoom, wifi: &Wifi) -> (usize, usize) {
    match menu.screen {
        Screen::Home => (home::ROW_COUNT, 1),
        Screen::StoryMap => (STORY_FIGHTS.len(), STORY_FIGHTS.len()),
        Screen::Fighters => (FighterName::ALL.len(), FighterName::ALL.len()),
        Screen::Arenas => (ARENAS.len(), ARENAS.len()),
        Screen::Choosing { .. } => menu.step(is_hosting(wifi)).map_or((0, 1), setup::options_of),
        Screen::WifiMenu => (4, 1),
        Screen::WifiSearch => (wifi.hosts.len() + 1, 1),
        Screen::Lobby => (lobby_actions(wifi).len(), 2),
        Screen::Result => (result_page::rows(menu, room).len(), 1),
        Screen::Fight => (2, 1),
        _ => (1, 1),
    }
}

/// Where a key leads in a grid; past the end it starts again.
fn row_after(row: usize, press: Press, rows: usize, columns: usize) -> usize {
    let step = match press {
        Press::Up if columns < rows => -(columns as isize),
        Press::Down if columns < rows => columns as isize,
        Press::Left if columns > 1 => -1,
        Press::Right if columns > 1 => 1,
        _ => 0,
    };
    let wanted = row as isize + step;
    if step.unsigned_abs() > 1 && rows % columns != 0 {
        // A last line with gaps: up and down stay in their column.
        let lines = rows.div_ceil(columns) as isize;
        let (line, column) = (row as isize / columns as isize, row as isize % columns as isize);
        let next = (line + step.signum()).rem_euclid(lines);
        return ((next * columns as isize + column) as usize).min(rows - 1);
    }
    wanted.rem_euclid(rows as isize) as usize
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
    library: Res<'w, WarriorLibrary>,
    wardrobe: Res<'w, Wardrobe>,
    assets: Res<'w, AssetServer>,
    calm: Res<'w, CalmWish>,
    time: Res<'w, Time<Real>>,
}

impl Surroundings<'_> {
    fn end_fight(&mut self) {
        self.room.session = None;
        self.room.is_held = false;
        self.room.moments.clear();
        self.effects.clear();
        self.particles.clear();
    }

    fn line_up(&mut self, menu: &mut Menu) {
        menu.go(Screen::Fight);
        menu.lined_up_at = Some(menu.clock);
        self.room.is_held = true;
    }

    fn start_story_fight(&mut self, menu: &mut Menu, story_fight: usize) {
        let fight = &STORY_FIGHTS[story_fight];
        self.end_fight();
        self.arena.chosen = fight.arena;
        self.room.start_against_computers(vec![menu.choices[0], story_opponent(fight)], fight.level);
        self.line_up(menu);
    }

    fn start_computer_fight(&mut self, menu: &mut Menu) {
        self.end_fight();
        self.arena.chosen = menu.arena;
        self.room.start_against_computers(menu.choices[..menu.mode.seat_count()].to_vec(), menu.level);
        self.line_up(menu);
    }

    fn is_everything_there(&self) -> bool {
        self.arena.is_ready() && self.library.is_ready(&self.assets) && self.wardrobe.is_ready()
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
    menu.clock = around.time.elapsed_secs();
    let clock = menu.clock;
    match std::mem::take(&mut around.wifi.news) {
        WifiNews::Nothing => {}
        WifiNews::MatchStarted { arena } => {
            around.arena.chosen = arena.min(ARENAS.len() - 1);
            around.effects.clear();
            around.particles.clear();
            menu.purpose = Purpose::Lobby;
            around.line_up(&mut menu);
        }
        WifiNews::Closed(reason) => {
            around.end_fight();
            menu.go(Screen::Notice(reason));
        }
    }
    if menu.screen == Screen::Title
        && let Some(lit_at) = menu.lit_at
        && (around.calm.0 || clock - lit_at > LANTERN_SECONDS * LANTERN_COUNT as f32 + 0.25)
    {
        menu.go(Screen::Home);
    }
    if menu.screen == Screen::Lobby {
        room_page::watch_seats(&mut menu, &around.wifi);
    }
    if menu.is_lining_up() {
        let is_on_wifi = around.room.session.as_ref().is_some_and(|session| session.is_on_wifi);
        let wanted_seconds = if is_on_wifi { LINEUP_SECONDS_ON_WIFI } else { LINEUP_SECONDS };
        menu.watch_line_up(around.is_everything_there(), wanted_seconds);
        around.room.is_held &= menu.is_lining_up();
    }
    if menu.screen == Screen::Fight
        && let Some(is_won) = around.room.session.as_ref().filter(|session| session.winning_team.is_some()).map(|session| session.is_won())
    {
        let Some(ended_at) = menu.ended_at else {
            if let (Purpose::Story(fight), true) = (menu.purpose, is_won)
                && fight == around.progress.fights_won
            {
                around.progress.fights_won += 1;
                around.progress.save();
            }
            menu.ended_at = Some(clock);
            menu.deaf_seconds = DEAF_SECONDS;
            return;
        };
        if clock - ended_at > ENDING_SECONDS {
            menu.go(Screen::Result);
            menu.deaf_seconds = DEAF_SECONDS * 0.5;
        }
    }
}

fn type_letters(menu: &mut Menu, progress: &mut Progress, typed: &mut MessageReader<KeyboardInput>) {
    let is_naming = menu.is_naming();
    let is_team_word = is_naming && menu.row == 3;
    for key in typed.read().filter(|key| key.state.is_pressed()) {
        if !is_naming && menu.screen != Screen::WifiAddress {
            continue;
        }
        let (text, length_maximum) = if is_team_word {
            (&mut progress.team_word, TEAM_WORD_LENGTH_MAXIMUM)
        } else if is_naming {
            (&mut progress.player_name, NAME_LENGTH_MAXIMUM)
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
        typed.clear();
        return;
    }
    type_letters(&mut menu, &mut around.progress, &mut typed);
    if menu.screen == Screen::Title {
        let is_for_the_title = |key: &KeyCode| !matches!(key, KeyCode::F7 | KeyCode::F8 | KeyCode::F10 | KeyCode::F11 | KeyCode::Tab | KeyCode::AltLeft | KeyCode::AltRight | KeyCode::SuperLeft | KeyCode::SuperRight);
        if menu.lit_at.is_none() && keys.get_just_pressed().any(is_for_the_title) {
            menu.lit_at = Some(menu.clock);
            menu.is_changed = true;
            around.sounds.play_menu(MenuSound::Pick);
        }
        return;
    }
    let is_typing = menu.is_naming() || menu.screen == Screen::WifiAddress;
    let letters_are_taken = is_typing || (menu.screen == Screen::Fight && !around.room.is_paused() && !menu.is_lining_up() && menu.ended_at.is_none());
    let is_down = |arrow: KeyCode, letter: KeyCode| keys.just_pressed(arrow) || (!letters_are_taken && keys.just_pressed(letter));
    if !is_typing && let Some(tab) = menu.tab() {
        let at = TABS.iter().position(|(other, _)| *other == tab).unwrap_or(0);
        let steps = if keys.just_pressed(KeyCode::KeyE) { 1 } else if keys.just_pressed(KeyCode::KeyQ) { TABS.len() - 1 } else { 0 };
        if steps > 0 {
            around.progress.save();
            menu.open_tab(TABS[(at + steps) % TABS.len()].0, &around.progress);
            around.sounds.play_menu(MenuSound::Pick);
            return;
        }
        if tab == Tab::Fighters && keys.just_pressed(KeyCode::KeyF) {
            menu.is_turned = !menu.is_turned;
            menu.moments.turned = menu.clock;
            menu.is_changed = true;
            around.sounds.play_menu(MenuSound::Move);
            return;
        }
    }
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
    match press {
        Press::Pick => pick(&mut menu, &mut around, &mut exit),
        Press::Back => {
            around.sounds.play_menu(MenuSound::Back);
            step_back(&mut menu, &mut around);
        }
        _ => walk(&mut menu, &mut around, press),
    }
}

fn walk(menu: &mut Menu, around: &mut Surroundings, press: Press) {
    let is_host = is_hosting(&around.wifi);
    let (rows, columns) = grid_of(menu, &around.room, &around.wifi);
    let next = match menu.screen {
        Screen::Weapons => weapons_page::row_after(menu.row, press, menu.weapon_kind),
        _ if menu.is_at_plate => menu.row,
        _ if rows > 1 => row_after(menu.row, press, rows, columns),
        _ => menu.row,
    };
    if next == menu.row && !menu.is_at_plate {
        return;
    }
    menu.is_at_plate = false;
    (menu.old_row, menu.row) = (menu.row, next);
    menu.moments.chosen = menu.clock;
    menu.is_changed = true;
    if !menu.is_locked(next, is_host, &around.progress) {
        menu.try_on(is_host);
    }
    around.sounds.play_menu(MenuSound::Move);
}

/// Fighting a friend cannot be paused, so there the menu opens over the running fight.
fn press_in_fight(menu: &mut Menu, around: &mut Surroundings, press: Press) {
    if menu.is_lining_up() {
        if press == Press::Pick && menu.is_fight_ready() {
            menu.lined_up_at = Some(LONG_AGO);
        }
        return;
    }
    if menu.ended_at.is_some() {
        if matches!(press, Press::Pick | Press::Back) {
            menu.ended_at = Some(LONG_AGO);
        }
        return;
    }
    let is_open = menu.is_open_in_fight;
    let can_pause = around.room.session.as_ref().is_some_and(|session| !session.is_on_wifi);
    let mut set_open = |menu: &mut Menu, is_open: bool| {
        (menu.row, menu.old_row) = (0, 0);
        menu.moments.chosen = menu.clock;
        menu.is_open_in_fight = is_open;
        menu.is_changed = true;
        if let Some(session) = around.room.session.as_mut().filter(|_| can_pause) {
            session.is_paused = is_open;
        }
    };
    match press {
        Press::Back => set_open(menu, !is_open),
        Press::Up | Press::Down if is_open => {
            menu.old_row = menu.row;
            menu.row = 1 - menu.row.min(1);
            menu.moments.chosen = menu.clock;
            menu.is_changed = true;
        }
        Press::Pick if is_open && menu.row == 0 => set_open(menu, false),
        Press::Pick if is_open => {
            let now = around.time.elapsed();
            around.wifi.leave(now);
            around.end_fight();
            match menu.purpose {
                Purpose::Story(story_fight) => menu.go_to_row(Screen::StoryMap, story_fight),
                _ => menu.go(Screen::Home),
            }
        }
        _ => {}
    }
}

fn pick(menu: &mut Menu, around: &mut Surroundings, exit: &mut MessageWriter<AppExit>) {
    let is_host = is_hosting(&around.wifi);
    let is_locked = menu.is_locked(menu.row, is_host, &around.progress);
    let is_far_story_fight = menu.screen == Screen::StoryMap && menu.row > around.progress.fights_won;
    around.sounds.play_menu(if is_locked || is_far_story_fight { MenuSound::Back } else { MenuSound::Pick });
    if is_locked {
        return menu.refuse(LOCKED_WORDS);
    }
    menu.is_changed = true;
    match menu.screen.clone() {
        Screen::Title | Screen::Fight => {}
        Screen::Home => match menu.row {
            0 => menu.open_tab(Tab::Story, &around.progress),
            1 => menu.start_choosing(Purpose::Computer, false),
            2 => menu.open_tab(Tab::Friends, &around.progress),
            3 => menu.open_tab(Tab::Fighters, &around.progress),
            4 => menu.open_tab(Tab::Weapons, &around.progress),
            5 => menu.open_tab(Tab::Arenas, &around.progress),
            6 => menu.go(Screen::Credits { saved: save_licenses() }),
            _ => drop(exit.write(AppExit::Success)),
        },
        Screen::StoryMap if is_far_story_fight => menu.refuse("Win the fights before this one first."),
        Screen::StoryMap => menu.start_choosing(Purpose::Story(menu.row), false),
        Screen::Scene { lines, line, arena, next } => {
            if !menu.is_whole_line_shown(around.calm.0) {
                menu.is_line_whole = true;
            } else if line + 1 < lines.len() {
                menu.screen = Screen::Scene { lines, line: line + 1, arena, next };
                start_line(menu);
            } else if let AfterScene::Fight(story_fight) = next.0 {
                around.start_story_fight(menu, story_fight);
            } else {
                around.end_fight();
                menu.open_tab(Tab::Story, &around.progress);
            }
        }
        Screen::Choosing { purpose, step } => {
            menu.try_on(is_host);
            if menu.step(is_host) == Some(Step::Fighter(0)) {
                menu.suggest_different_fighters();
            }
            if step + 1 < steps_of(purpose, menu.mode, is_host).len() {
                menu.show_step(purpose, step + 1, is_host);
            } else if !menu.is_at_plate {
                menu.is_at_plate = true;
            } else {
                finish_choosing(menu, around, purpose);
            }
        }
        Screen::Fighters => {
            let fighter = FighterName::ALL[menu.row];
            menu.choices[0] = with_own_weapon(fighter);
            menu.is_turned = false;
            menu.moments.taken = menu.clock;
            menu.say(format!("{} is your fighter", describe_fighter(fighter).name));
        }
        Screen::Weapons => {
            if let Some(weapon) = Weapon::ALL.get(menu.row) {
                menu.choices[0].weapon = *weapon;
                menu.moments.taken = menu.clock;
                menu.say(format!("{}: taken from the case", crate::cast::weapon_label(*weapon)));
            } else {
                menu.weapon_kind = menu.row - Weapon::ALL.len();
            }
        }
        Screen::Arenas => {
            menu.arena = menu.row;
            menu.say(format!("You fight in the {}", ARENAS[menu.row].name));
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
            _ => {
                around.progress.save();
                menu.say("Saved");
            }
        },
        Screen::WifiSearch => match around.wifi.hosts.get(menu.row) {
            Some(host) if host.is_open && host.is_same_version => menu.start_choosing(Purpose::JoinWifiGame(host.address), false),
            Some(host) if host.is_same_version => menu.refuse("That game has no free place."),
            Some(_) => menu.refuse("That friend has another version of the game."),
            None => menu.go(Screen::WifiAddress),
        },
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
                menu.refuse("That is not an address");
            }
        }
        Screen::Lobby => pick_in_lobby(menu, around),
        Screen::Notice(_) | Screen::Credits { .. } => step_back(menu, around),
        Screen::Result => pick_after_fight(menu, around),
    }
}

fn pick_in_lobby(menu: &mut Menu, around: &mut Surroundings) {
    let Some(action) = lobby_actions(&around.wifi).get(menu.row).copied() else { return };
    let is_host = is_hosting(&around.wifi);
    match (action, &mut around.wifi.game) {
        (LobbyAction::ChangeChoices, _) => menu.start_choosing(Purpose::Lobby, is_host),
        (LobbyAction::Leave, _) | (_, None) => step_back(menu, around),
        (LobbyAction::Ready, Some(game)) => {
            let waits_for = whom_the_start_waits_for(game).filter(|_| game.is_host());
            if let Some(who) = &waits_for {
                menu.refuse(&format!("Waiting for {who}"));
            }
            let wanted = if game.is_host() { waits_for.is_none() } else { !room_page::is_ready(game) };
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

fn start_line(menu: &mut Menu) {
    menu.is_line_whole = false;
    menu.moments.line_started = menu.clock;
    menu.is_changed = true;
}

fn tell(menu: &mut Menu, lines: Vec<&'static str>, arena: usize, next: AfterScene) {
    menu.go(Screen::Scene { lines, line: 0, arena, next: SceneEnd(next) });
    start_line(menu);
}

fn finish_choosing(menu: &mut Menu, around: &mut Surroundings, purpose: Purpose) {
    let my_profile = around.my_profile(menu);
    let connected = match purpose {
        Purpose::Story(story_fight) => {
            let fight = &STORY_FIGHTS[story_fight];
            around.arena.chosen = fight.arena;
            let opening = if story_fight == 0 { OPENING } else { &[] };
            return tell(menu, [opening, fight.before].concat(), fight.arena, AfterScene::Fight(story_fight));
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
        Ok(()) => enter_lobby(menu, &around.wifi),
        Err(reason) => menu.go(Screen::Notice(reason)),
    }
}

fn enter_lobby(menu: &mut Menu, wifi: &Wifi) {
    menu.go(Screen::Lobby);
    menu.seats_seen = Default::default();
    menu.addresses = room_page::own_addresses(wifi);
}

fn pick_after_fight(menu: &mut Menu, around: &mut Surroundings) {
    let has_won = around.room.session.as_ref().is_some_and(|session| session.is_won());
    match (menu.purpose, menu.row) {
        (Purpose::Story(story_fight), _) if has_won => {
            let fight = &STORY_FIGHTS[story_fight];
            tell(menu, fight.after.to_vec(), fight.arena, AfterScene::StoryMap);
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
            enter_lobby(menu, &around.wifi);
        }
        _ => step_back(menu, around),
    }
}

fn step_back(menu: &mut Menu, around: &mut Surroundings) {
    let now = around.time.elapsed();
    let is_host = is_hosting(&around.wifi);
    match menu.screen.clone() {
        Screen::Home | Screen::Title => menu.go(Screen::Title),
        Screen::Choosing { .. } if menu.is_at_plate => menu.is_at_plate = false,
        Screen::Choosing { purpose, step } if step > 0 => menu.show_step(purpose, step - 1, is_host),
        Screen::Choosing { purpose: Purpose::Story(story_fight), .. } => menu.go_to_row(Screen::StoryMap, story_fight),
        Screen::Choosing { purpose: Purpose::Lobby, .. } => enter_lobby(menu, &around.wifi),
        Screen::Choosing { purpose: Purpose::Computer, .. } => menu.go_to_row(Screen::Home, 1),
        Screen::WifiAddress => menu.go(Screen::WifiSearch),
        Screen::Choosing { .. } | Screen::WifiSearch | Screen::Lobby | Screen::Notice(_) => {
            around.wifi.leave(now);
            around.end_fight();
            menu.go(Screen::WifiMenu);
        }
        screen => {
            around.progress.save();
            around.wifi.leave(now);
            around.end_fight();
            let row = match screen {
                Screen::WifiMenu => 2,
                Screen::Fighters => 3,
                Screen::Weapons => 4,
                Screen::Arenas => 5,
                Screen::Credits { .. } => 6,
                _ => 0,
            };
            menu.go_to_row(Screen::Home, row);
        }
    }
    menu.is_changed = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_through_a_grid_never_leaves_it() {
        for (rows, columns) in [(8, 1), (26, 13), (28, 14), (12, 6), (5, 5), (2, 2), (5, 2), (28, 28)] {
            for row in 0..rows {
                for press in [Press::Up, Press::Down, Press::Left, Press::Right] {
                    assert!(row_after(row, press, rows, columns) < rows, "{rows} {columns} {row} {press:?}");
                }
            }
        }
        assert_eq!(row_after(3, Press::Down, 26, 13), 16);
        assert_eq!(row_after(16, Press::Down, 26, 13), 3);
        assert_eq!(row_after(0, Press::Left, 28, 28), 27);
        assert_eq!(row_after(5, Press::Up, 28, 28), 5);
        assert_eq!(row_after(3, Press::Down, 5, 2), 4);
        assert_eq!(row_after(4, Press::Down, 5, 2), 0);
    }

    #[test]
    fn nobody_is_suggested_twice_whatever_the_player_picks() {
        for own in FighterName::ALL {
            let mut menu = Menu::new();
            menu.choices[0] = with_own_weapon(own);
            menu.suggest_different_fighters();
            let names = menu.choices.map(|choice| choice.fighter);
            assert_eq!(names[0], own);
            assert!((0..names.len()).all(|slot| !names[..slot].contains(&names[slot])), "{names:?}");
        }
    }

    #[test]
    fn choosing_tries_on_what_is_walked_over_and_team_mates_bring_their_own_weapon() {
        let mut menu = Menu::new();
        menu.mode = BattleMode::Teams;
        menu.start_choosing(Purpose::Computer, false);
        menu.show_step(Purpose::Computer, 3, false);
        assert_eq!(menu.step(false), Some(Step::Fighter(setup::FRIEND)));
        menu.row = position(&FighterName::ALL, &FighterName::Nyra);
        menu.try_on(false);
        assert_eq!(menu.choices[setup::FRIEND], with_own_weapon(FighterName::Nyra));
        menu.show_step(Purpose::Computer, 1, false);
        menu.choices[0].weapon = Weapon::Scythe;
        menu.row = position(&FighterName::ALL, &FighterName::Nyra);
        menu.try_on(false);
        assert_eq!((menu.choices[0].fighter, menu.choices[0].weapon), (FighterName::Nyra, Weapon::Scythe));
    }

    #[test]
    fn guardians_stay_locked_alone_but_not_with_friends() {
        let mut progress = Progress::load();
        progress.fights_won = 0;
        let mut menu = Menu::new();
        let guardian = position(&FighterName::ALL, &FighterName::Kaal);
        menu.start_choosing(Purpose::Story(0), false);
        assert!(menu.is_locked(guardian, false, &progress));
        menu.start_choosing(Purpose::CreateWifiGame, true);
        menu.show_step(Purpose::CreateWifiGame, 1, true);
        assert!(!menu.is_locked(guardian, true, &progress));
        menu.open_tab(Tab::Fighters, &progress);
        assert!(menu.is_locked(guardian, false, &progress));
        progress.fights_won = STORY_FIGHTS.len();
        assert!(!menu.is_locked(guardian, false, &progress));
    }

    #[test]
    fn the_line_up_stays_until_the_arena_and_the_fighters_are_there() {
        let mut menu = Menu::new();
        menu.go(Screen::Fight);
        menu.lined_up_at = Some(0.0);
        menu.clock = 30.0;
        (0..100).for_each(|_| menu.watch_line_up(false, LINEUP_SECONDS));
        assert!(menu.is_lining_up() && !menu.is_fight_ready());
        (1..LINEUP_SETTLING_FRAMES).for_each(|_| menu.watch_line_up(true, LINEUP_SECONDS));
        menu.watch_line_up(false, LINEUP_SECONDS);
        assert!(menu.is_lining_up(), "the last arena was still there for a moment");
        (0..LINEUP_SETTLING_FRAMES).for_each(|_| menu.watch_line_up(true, LINEUP_SECONDS));
        assert!(!menu.is_lining_up());
    }

    #[test]
    fn a_line_up_with_everything_ready_takes_its_usual_time() {
        let mut menu = Menu::new();
        menu.go(Screen::Fight);
        menu.lined_up_at = Some(0.0);
        menu.clock = LINEUP_SECONDS - 0.1;
        (0..100).for_each(|_| menu.watch_line_up(true, LINEUP_SECONDS));
        assert!(menu.is_lining_up() && menu.is_fight_ready());
        menu.clock = LINEUP_SECONDS + 0.01;
        menu.watch_line_up(true, LINEUP_SECONDS);
        assert!(!menu.is_lining_up());
    }
}
