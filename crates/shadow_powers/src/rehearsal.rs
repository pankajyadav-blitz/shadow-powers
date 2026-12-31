//! Plays a written plan of key presses in the real game and takes pictures, so every screen can be tested.

use crate::arena::ArenaStage;
use crate::menus::{Menu, Screen};
use crate::progress::Progress;
use crate::session::{FightRoom, Wifi};
use crate::story::STORY_FIGHTS;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use fight_core::{Bot, BotLevel, FightEvent, FighterChoice, FighterName, Weapon};
use std::collections::VecDeque;
use std::time::Duration;

const KEYS: [(&str, KeyCode); 17] = [
    ("A", KeyCode::KeyA),
    ("D", KeyCode::KeyD),
    ("E", KeyCode::KeyE),
    ("J", KeyCode::KeyJ),
    ("K", KeyCode::KeyK),
    ("L", KeyCode::KeyL),
    ("Q", KeyCode::KeyQ),
    ("S", KeyCode::KeyS),
    ("W", KeyCode::KeyW),
    ("Enter", KeyCode::Enter),
    ("Escape", KeyCode::Escape),
    ("Up", KeyCode::ArrowUp),
    ("Down", KeyCode::ArrowDown),
    ("Left", KeyCode::ArrowLeft),
    ("Right", KeyCode::ArrowRight),
    ("Space", KeyCode::Space),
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
    .add_systems(Startup, choose_size)
    .add_systems(First, follow_plan);
}

fn choose_size(mut window: Single<&mut Window>) {
    if let Ok(size) = std::env::var("REHEARSAL_SIZE") {
        let (width, height) = size.split_once('x').expect("a size like 640x360");
        window.resolution.set(width.parse().expect("width"), height.parse().expect("height"));
    }
}

fn key_named(name: &str) -> KeyCode {
    KEYS.iter().find(|(key, _)| *key == name).unwrap_or_else(|| panic!("unknown key {name}")).1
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
    is_loaded: Res<crate::interface::IsLoaded>,
    window: Single<Entity, With<Window>>,
    mut keyboard: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    if !is_loaded.0 {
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
            let key = KEYS[(roll / 5 % 9) as usize].1;
            send(key, None, if roll / 45 % 3 == 0 { ButtonState::Released } else { ButtonState::Pressed });
        }
        if plan.mashing_seconds <= 0.0 || room.session.as_ref().is_none_or(|session| session.winner.is_some()) {
            plan.mashing_seconds = 0.0;
            KEYS[..9].iter().for_each(|(_, key)| send(*key, None, ButtonState::Released));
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
        "mash" => plan.mashing_seconds = detail.parse().expect("seconds"),
        "until" => {
            if !format!("{:?}", menu.screen).starts_with(detail) {
                plan.steps.push_front(step.clone());
            }
        }
        "friend" => {
            if wifi.game.as_ref().is_none_or(|game| game.peer().is_none()) {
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
        "duel" => {
            let words: Vec<&str> = detail.split(' ').collect();
            let choice = |fighter: usize, weapon: usize| FighterChoice::new(FighterName::ALL[fighter], Weapon::ALL[weapon]);
            let numbers: Vec<usize> = words.iter().map(|word| word.parse().expect("a number")).collect();
            room.start_against_bot(choice(numbers[0], numbers[1]), choice(numbers[2], numbers[3]), BotLevel::Hard);
            arena.chosen = numbers[4];
            if let Some(session) = &mut room.session {
                session.stand_in = Some(Bot::new(0, BotLevel::Hard, 77 + numbers.iter().sum::<usize>() as u64));
            }
            menu.show_fight();
        }
        "lone" => {
            if let Some(session) = &mut room.session {
                session.stand_in = None;
            }
        }
        "stand_in" => {
            if let Some(session) = &mut room.session {
                session.stand_in = Some(Bot::new(0, BotLevel::Hard, detail.parse().expect("a number")));
            }
        }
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
        "seek" => {
            let is_wanted = |event: &FightEvent| format!("{event:?}").starts_with(detail);
            let choices = room.session.as_ref().map(|session| {
                [0, 1].map(|slot| {
                    let fighter = &session.after.fighters()[slot];
                    FighterChoice::new(fighter.name, fighter.weapon)
                })
            });
            let mut moments = room.session.as_mut().map(|session| session.skip_until(is_wanted)).unwrap_or_default();
            for seed in 0..60 {
                let Some([mine, theirs]) = choices.filter(|_| moments.is_empty()) else { break };
                room.start_against_bot(mine, theirs, BotLevel::Hard);
                let session = room.session.as_mut().expect("just started");
                session.stand_in = Some(Bot::new(0, BotLevel::Hard, seed));
                moments = session.skip_until(is_wanted);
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
        "vanish" => std::process::exit(0),
        "report" => {
            if let Some(session) = &room.session {
                let fighters = session.after.fighters();
                println!(
                    "FIGHT tick {} round {} {:?}",
                    session.after.tick(),
                    session.after.round(),
                    [0, 1].map(|slot: usize| (
                        fighters[slot].name,
                        fighters[slot].state,
                        fighters[slot].x_um / 1000,
                        fighters[slot].health_milli,
                        fighters[slot].energy_milli
                    ))
                );
            }
            if let Some(game) = &wifi.game {
                println!("WIFI {:?} {:?} checksum {:?}", game.stage(), game.status(), game.latest_checksum());
            }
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
