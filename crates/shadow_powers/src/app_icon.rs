use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;
use winit::window::Icon;

const SIDE: u32 = 64;
static PIXELS: &[u8; (SIDE * SIDE * 4) as usize] = include_bytes!("../icon/window_64.rgba");

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show_in_title_and_taskbar);
}

/// The window exists only some time after the start, so this tries until it is there.
fn show_in_title_and_taskbar(_main_thread: NonSendMarker, window: Single<Entity, With<PrimaryWindow>>, mut is_shown: Local<bool>) {
    if *is_shown {
        return;
    }
    WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(window) = windows.get_window(*window) {
            window.set_window_icon(Icon::from_rgba(PIXELS.to_vec(), SIDE, SIDE).ok());
            *is_shown = true;
        }
    });
}
