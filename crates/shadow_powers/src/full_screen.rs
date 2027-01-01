use crate::progress::Progress;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};

pub const WINDOW_WIDTH: u32 = 1280;
pub const WINDOW_HEIGHT: u32 = 720;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, switch_with_f11);
}

pub fn window_mode(is_full_screen: bool) -> WindowMode {
    if is_full_screen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed }
}

fn switch_with_f11(keys: Res<ButtonInput<KeyCode>>, mut window: Single<&mut Window>, mut progress: ResMut<Progress>) {
    if keys.just_pressed(KeyCode::F11) {
        progress.is_full_screen = window.mode == WindowMode::Windowed;
        window.mode = window_mode(progress.is_full_screen);
        if !progress.is_full_screen {
            window.resolution.set(WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32);
        }
        progress.save();
    }
}
