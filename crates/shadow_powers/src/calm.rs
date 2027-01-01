//! People who asked their computer for less movement get calm menus.

use bevy::prelude::*;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

#[derive(Resource, Default)]
pub struct CalmWish(pub bool);

#[derive(Resource)]
struct Asked(Mutex<Receiver<bool>>);

pub fn plugin(app: &mut App) {
    let (answer, asked) = channel();
    // Asking another program can take a moment, so the window does not wait for it.
    std::thread::spawn(move || answer.send(wants_less_movement()));
    app.init_resource::<CalmWish>().insert_resource(Asked(Mutex::new(asked))).add_systems(Update, hear_answer);
}

fn hear_answer(asked: Res<Asked>, mut wish: ResMut<CalmWish>) {
    if let Some(is_calm) = asked.0.lock().ok().and_then(|asked| asked.try_recv().ok()) {
        wish.0 = is_calm;
    }
}

fn wants_less_movement() -> bool {
    #[cfg(feature = "rehearsal")]
    return std::env::var("REHEARSAL_CALM").is_ok();
    #[cfg(not(feature = "rehearsal"))]
    return ask_the_system();
}

#[cfg(windows)]
#[cfg_attr(feature = "rehearsal", allow(dead_code))]
fn ask_the_system() -> bool {
    const GET_ANIMATIONS_OF_WINDOWS: u32 = 0x1042;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, size: u32, answer: *mut std::ffi::c_void, changes: u32) -> i32;
    }
    let mut are_animations_wanted: i32 = 1;
    // SAFETY: this question is answered with one 32 bit number, which lives on the stack until the call returns.
    let is_answered = unsafe { SystemParametersInfoW(GET_ANIMATIONS_OF_WINDOWS, 0, (&raw mut are_animations_wanted).cast(), 0) };
    is_answered != 0 && are_animations_wanted == 0
}

#[cfg(not(windows))]
#[cfg_attr(feature = "rehearsal", allow(dead_code))]
fn ask_the_system() -> bool {
    let (program, question, calm_answer): (_, &[&str], _) = if cfg!(target_os = "macos") {
        ("defaults", &["read", "com.apple.universalaccess", "reduceMotion"], "1")
    } else {
        ("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"], "false")
    };
    std::process::Command::new(program).args(question).output().is_ok_and(|answer| String::from_utf8_lossy(&answer.stdout).trim() == calm_answer)
}
