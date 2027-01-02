//! Plays a written plan of key presses in the real game and takes pictures, so every screen can be tested.

use crate::arena::ArenaStage;
use crate::menus::{Menu, Screen};
use crate::progress::Progress;
use crate::quality::PictureQuality;
use crate::session::{FightRoom, Wifi, WifiGame};
use crate::sounds::SoundBoard;
use fight_net::{InternetBoard, Occupant};
use crate::story::STORY_FIGHTS;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use fight_core::{BotLevel, FightEvent, FighterChoice, FighterName, Weapon};
use std::collections::VecDeque;
use std::time::Duration;

const APPROACH_TICKS: usize = 24;
const GAP_BETWEEN_GLIMPSES_SECONDS: f32 = 0.11;
const MASHED_KEY_COUNT: usize = 15;
const KEYS: [(&str, KeyCode); 27] = [
    ("F", KeyCode::KeyF),
    ("A", KeyCode::KeyA),
    ("D", KeyCode::KeyD),
    ("E", KeyCode::KeyE),
    ("J", KeyCode::KeyJ),
    ("K", KeyCode::KeyK),
    ("L", KeyCode::KeyL),
    ("Q", KeyCode::KeyQ),
    ("S", KeyCode::KeyS),
    ("W", KeyCode::KeyW),
    ("C", KeyCode::KeyC),
    ("U", KeyCode::KeyU),
    ("I", KeyCode::KeyI),
    ("Space", KeyCode::Space),
    ("O", KeyCode::KeyO),
    ("Tab", KeyCode::Tab),
    ("F10", KeyCode::F10),
    ("F7", KeyCode::F7),
    ("F8", KeyCode::F8),
    ("F11", KeyCode::F11),
    ("Enter", KeyCode::Enter),
    ("Escape", KeyCode::Escape),
    ("Up", KeyCode::ArrowUp),
    ("Down", KeyCode::ArrowDown),
    ("Left", KeyCode::ArrowLeft),
    ("Right", KeyCode::ArrowRight),
    ("Backspace", KeyCode::Backspace),
];

#[derive(Resource)]
struct Plan {
    steps: VecDeque<String>,
    wait_seconds: f32,
    releases: Vec<KeyCode>,
    pictures: String,
    mashing_seconds: f32,
    seed: u64,
    frames: u32,
    started: std::time::Instant,
}

/// Tests use a board of their own, so they never reach the public one.
pub fn open_notice_board(topic: &str) -> InternetBoard {
    InternetBoard::open_at(&std::env::var("REHEARSAL_BOARD").unwrap_or_else(|_| "http://127.0.0.1:9".into()), topic)
}

pub fn plugin(app: &mut App) {
    let Ok(plan) = std::env::var("REHEARSAL_PLAN") else { return };
    if std::env::var("REHEARSAL_REAL_TIME").is_err() {
        let step_ms = std::env::var("REHEARSAL_STEP_MS").map_or(50.0, |step| step.parse().expect("milliseconds"));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(step_ms / 1000.0)));
    }
    app.insert_resource(Plan {
        steps: plan.split(';').map(|step| step.trim().to_string()).filter(|step| !step.is_empty()).collect(),
        wait_seconds: 0.2,
        releases: Vec::new(),
        pictures: std::env::var("REHEARSAL_PICTURES").unwrap_or_else(|_| ".".into()),
        mashing_seconds: 0.0,
        seed: u64::from(std::process::id()),
        frames: 0,
        started: std::time::Instant::now(),
    })
    .add_systems(Startup, (choose_size, hold_quality))
    .add_systems(First, follow_plan)
    .add_systems(Last, watch_line_up);
}

fn choose_size(mut window: Single<&mut Window>) {
    if let Ok(size) = std::env::var("REHEARSAL_SIZE") {
        window.mode = bevy::window::WindowMode::Windowed;
        let (width, height) = size.split_once('x').expect("a size like 640x360");
        window.resolution.set(width.parse().expect("width"), height.parse().expect("height"));
    }
}

/// A hidden test is slow for other reasons, so the level stays as the test wants it.
fn hold_quality(mut quality: ResMut<PictureQuality>) {
    quality.hold(&std::env::var("REHEARSAL_QUALITY").unwrap_or_else(|_| "Medium".into()));
}

/// Tells how long the line-up hid the building of the arena, and every picture that shows a fight too early.
fn watch_line_up(time: Res<Time<Real>>, menu: Res<Menu>, arena: Res<ArenaStage>, mut opened_at: Local<Option<f32>>, mut seconds_without_arena: Local<f32>) {
    if menu.is_lining_up() {
        opened_at.get_or_insert(time.elapsed_secs());
        *seconds_without_arena += if arena.is_ready() { 0.0 } else { time.delta_secs() };
    } else if let Some(since) = opened_at.take() {
        let seconds = time.elapsed_secs() - since;
        println!("LINE-UP {seconds:.1} s, {:.1} s of it without the arena", std::mem::take(&mut *seconds_without_arena));
    }
    if menu.screen == Screen::Fight && !menu.is_lining_up() && !arena.is_ready() {
        println!("FAIL the last arena can be seen in the fight");
    }
}

fn people_in(game: &WifiGame) -> usize {
    game.seats().iter().filter(|seat| matches!(seat, Occupant::Person { .. })).count()
}

fn key_named(name: &str) -> KeyCode {
    KEYS.iter().find(|(key, _)| *key == name).unwrap_or_else(|| panic!("unknown key {name}")).1
}

fn let_computer_play(room: &mut FightRoom, level: Option<BotLevel>, seed: u64) {
    if let Some(session) = &mut room.session {
        session.let_computer_play(level, seed);
    }
}

fn follow_plan(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut plan: ResMut<Plan>,
    mut menu: ResMut<Menu>,
    mut arena: ResMut<ArenaStage>,
    mut room: ResMut<FightRoom>,
    progress: Res<Progress>,
    mut cameras: Query<&mut Camera>,
    wifi: Res<Wifi>,
    sounds: Res<SoundBoard>,
    pictures: Res<Assets<Image>>,
    assets: Res<AssetServer>,
    is_loaded: Res<crate::interface::IsLoaded>,
    window: Single<Entity, With<Window>>,
    mut keyboard: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    if !is_loaded.0 {
        if plan.steps.front().is_some_and(|step| step == "draw off") {
            cameras.iter_mut().for_each(|mut camera| camera.is_active = false);
        }
        return;
    }
    let window = *window;
    plan.frames += 1;
    let mut send = |key_code: KeyCode, letter: Option<char>, state: ButtonState| {
        let logical_key = match (letter, key_code) {
            (Some(letter), _) => Key::Character(letter.to_string().into()),
            (None, KeyCode::Backspace) => Key::Backspace,
            _ => Key::F35,
        };
        keyboard.write(KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window,
        });
    };
    for key in std::mem::take(&mut plan.releases) {
        send(key, None, ButtonState::Released);
    }
    if plan.mashing_seconds > 0.0 {
        plan.mashing_seconds -= time.delta_secs();
        plan.seed = plan.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let roll = plan.seed >> 40;
        if roll % 5 == 0 {
            let key = KEYS[(roll / 5) as usize % MASHED_KEY_COUNT].1;
            send(key, None, if roll / 75 % 3 == 0 { ButtonState::Released } else { ButtonState::Pressed });
        }
        if plan.mashing_seconds <= 0.0 || room.session.as_ref().is_none_or(|session| session.winning_team.is_some()) {
            plan.mashing_seconds = 0.0;
            KEYS[..MASHED_KEY_COUNT].iter().for_each(|(_, key)| send(*key, None, ButtonState::Released));
        }
        return;
    }
    plan.wait_seconds -= time.delta_secs();
    if plan.wait_seconds > 0.0 {
        return;
    }
    let Some(step) = plan.steps.pop_front() else {
        println!("REHEARSAL DONE after {} frames in {:.1} s", plan.frames, plan.started.elapsed().as_secs_f32());
        exit.write(AppExit::Success);
        return;
    };
    let (order, detail) = step.split_once(' ').unwrap_or((&step, ""));
    println!("{:6.1} s, frame {:4}: {step}", plan.started.elapsed().as_secs_f32(), plan.frames);
    plan.wait_seconds = 0.07;
    match order {
        "tap" => {
            send(key_named(detail), None, ButtonState::Pressed);
            plan.releases.push(key_named(detail));
        }
        "hold" => send(key_named(detail), None, ButtonState::Pressed),
        "free" => send(key_named(detail), None, ButtonState::Released),
        "type" => detail.chars().for_each(|letter| send(KeyCode::F35, Some(letter), ButtonState::Pressed)),
        "wait" => plan.wait_seconds = detail.parse().expect("seconds"),
        "seed" => plan.seed = detail.parse().expect("a number"),
        "mash" => plan.mashing_seconds = detail.parse().expect("seconds"),
        "wander" => {
            let presses: usize = detail.parse().expect("a number of presses");
            plan.seed = plan.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let roll = (plan.seed >> 40) as usize;
            // Home is left on purpose, because its last row quits the game.
            let keys: &[&str] = match menu.screen {
                Screen::Home => [&["J"] as &[&str], &["S", "J"], &["S", "S", "J"], &["E"], &["S", "S", "S", "J"], &["S", "S", "S", "S", "J"]][roll % 6],
                _ => &[["J", "J", "J", "Enter", "Escape", "W", "A", "S", "S", "D", "D", "Tab", "Backspace", "K", "E", "F"][roll % 16]],
            };
            if presses % 100 == 0 {
                println!("ok   {presses} presses left, on {:?}", menu.screen);
            }
            if presses > 1 {
                plan.steps.push_front(format!("wander {}", presses - 1));
            }
            for key in keys.iter().rev() {
                plan.steps.push_front(format!("tap {key}"));
            }
        }
        "until" => {
            if !format!("{:?}", menu.screen).starts_with(detail) {
                plan.steps.push_front(step.clone());
            }
        }
        "friends" => {
            let wanted: usize = detail.parse().expect("a number of people");
            if wifi.game.as_ref().is_none_or(|game| people_in(game) < wanted) {
                plan.steps.push_front(step.clone());
            }
        }
        "found" => {
            if wifi.hosts.is_empty() {
                plan.steps.push_front(step.clone());
            }
        }
        "expect" => {
            let screen = format!("{:?}", menu.screen);
            println!("{} expected {detail}, on {screen}", if screen.starts_with(detail) { "ok  " } else { "FAIL" });
        }
        "fight" => {
            let numbers: Vec<usize> = detail.split(' ').map(|word| word.parse().expect("a number")).collect();
            let (arena_number, pairs) = numbers.split_first().expect("an arena");
            let choices = pairs
                .chunks(2)
                .map(|pair| FighterChoice::new(FighterName::ALL[pair[0]], Weapon::ALL[pair[1]]))
                .collect();
            room.start_against_computers(choices, BotLevel::Hard);
            arena.chosen = *arena_number;
            let_computer_play(&mut room, Some(BotLevel::Hard), 77 + numbers.iter().sum::<usize>() as u64);
            menu.show_fight();
        }
        "lone" => let_computer_play(&mut room, None, 0),
        "stand_in" => let_computer_play(&mut room, Some(BotLevel::Hard), detail.parse().expect("a number")),
        "story" => {
            let next: &[&str] = match &menu.screen {
                Screen::StoryMap if progress.fights_won >= STORY_FIGHTS.len() => {
                    println!("ok   story finished, {} fights won", progress.fights_won);
                    &[]
                }
                Screen::Fight => &["stand_in 5", "seek MatchEnded", "until Result", "report", "story"],
                _ => &["tap J", "story"],
            };
            for step in next.iter().rev() {
                plan.steps.push_front(step.to_string());
            }
            plan.wait_seconds = 0.0;
        }
        "draw" => {
            for mut camera in &mut cameras {
                camera.is_active = detail == "on";
            }
        }
        "approach" => {
            let is_wanted = |event: &FightEvent| format!("{event:?}").starts_with(detail);
            let choices: Vec<FighterChoice> = room.session.as_ref().map_or_else(Vec::new, |session| {
                let fighters = session.after.fighters();
                fighters.iter().map(|fighter| FighterChoice::new(fighter.name, fighter.weapon)).collect()
            });
            let was_found = (0..60).any(|seed| {
                room.start_against_computers(choices.clone(), BotLevel::Hard);
                let_computer_play(&mut room, Some(BotLevel::Hard), seed);
                room.session.as_mut().expect("just started").skip_until_shortly_before(is_wanted, APPROACH_TICKS)
            });
            println!("{} approach {detail}", if was_found { "ok  " } else { "FAIL" });
            plan.wait_seconds = 0.0;
        }
        "seek" => {
            let is_wanted = |event: &FightEvent| format!("{event:?}").starts_with(detail);
            let choices: Vec<FighterChoice> = room.session.as_ref().map_or_else(Vec::new, |session| {
                let fighters = session.after.fighters();
                fighters.iter().map(|fighter| FighterChoice::new(fighter.name, fighter.weapon)).collect()
            });
            let mut moments = room.session.as_mut().map(|session| session.skip_until(is_wanted)).unwrap_or_default();
            for seed in 0..60 {
                if !moments.is_empty() || choices.is_empty() {
                    break;
                }
                room.start_against_computers(choices.clone(), BotLevel::Hard);
                let_computer_play(&mut room, Some(BotLevel::Hard), seed);
                moments = room.session.as_mut().expect("just started").skip_until(is_wanted);
            }
            {
                println!("{} seek {detail}", if moments.is_empty() { "FAIL" } else { "ok  " });
                room.skipped_moments = moments;
            }
            plan.wait_seconds = 0.0;
        }
        "film" => {
            let (name, count) = detail.split_once(' ').expect("a name and a count");
            let count: usize = count.parse().expect("a count");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{}/{name}{:02}.png", plan.pictures, 99 - count)));
            if count > 1 {
                plan.steps.push_front(format!("film {name} {}", count - 1));
            }
            plan.wait_seconds = 0.0;
        }
        // Like a film with gaps; nothing is drawn in between, which is much quicker.
        "glimpses" => {
            let (name, count) = detail.split_once(' ').expect("a name and a count");
            let count: usize = count.parse().expect("a count");
            cameras.iter_mut().for_each(|mut camera| camera.is_active = true);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{}/{name}{:02}.png", plan.pictures, 99 - count)));
            if count > 1 {
                plan.steps.push_front(format!("glimpses {name} {}", count - 1));
            }
            plan.steps.push_front("blink".into());
            plan.wait_seconds = 0.0;
        }
        "blink" => {
            cameras.iter_mut().for_each(|mut camera| camera.is_active = false);
            plan.wait_seconds = GAP_BETWEEN_GLIMPSES_SECONDS;
        }
        "vanish" => std::process::exit(0),
        "report" => {
            println!("SOUND {}", sounds.describe());
            if let Some(session) = &room.session {
                println!("FIGHT tick {} round {} me {}", session.after.tick(), session.after.round(), session.local_player);
                for fighter in session.after.fighters() {
                    println!(
                        "  {:?} {:?} x {} z {} up {} health {} energy {} target {} tools {} protection {:?}",
                        fighter.name,
                        fighter.state,
                        fighter.spot.x_um / 1000,
                        fighter.spot.z_um / 1000,
                        fighter.height_um / 1000,
                        fighter.health_milli,
                        fighter.energy_milli,
                        fighter.target,
                        fighter.belt.carried,
                        fighter.protection.as_ref().map(|protection| protection.kind)
                    );
                }
            }
            if let Some(game) = &wifi.game {
                println!("WIFI {:?} {:?} checksum {:?}", game.stage(), game.status(), game.latest_checksum());
            }
        }
        "memory" => {
            let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
            let used = status.lines().find(|line| line.starts_with("VmRSS")).unwrap_or("unknown");
            let paths = pictures.ids().filter_map(|picture| assets.get_path(picture));
            let cards: Vec<String> = paths.map(|path| path.to_string()).filter(|path| path.contains("cards/")).collect();
            println!("MEMORY {detail}: {} pictures, {} of them for menus, {used}", pictures.len(), cards.len());
            println!("  {}", cards.join(" "));
        }
        "shot" => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{}/{detail}.png", plan.pictures)));
            plan.wait_seconds = 0.2;
        }
        _ => panic!("unknown step {step}"),
    }
}
