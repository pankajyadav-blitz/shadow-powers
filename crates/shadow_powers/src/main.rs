#![cfg_attr(not(feature = "rehearsal"), windows_subsystem = "windows")]

mod app_icon;
mod arena;
mod bundled_assets;
mod calm;
mod canvas;
mod cast;
mod compact_pictures;
mod credits;
mod effects;
mod fighter_surfaces;
mod figures;
mod finishes;
mod full_screen;
mod hud;
mod interface;
mod looks;
mod menus;
mod painted_textures;
mod particles;
mod picture;
mod progress;
mod quality;
#[cfg(feature = "rehearsal")]
mod rehearsal;
mod session;
mod sides;
mod sounds;
mod trouble;
mod story;
mod tags;
mod updates;
mod view;
mod ward_effects;
mod warriors;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResizeConstraints, WindowResolution};
use bevy::winit::{UpdateMode, WinitSettings};
use std::time::Duration;

#[cfg(all(target_os = "linux", target_env = "gnu"))]
const LARGE_BLOCK_BYTES: libc::c_int = 256 * 1024;

/// Linux otherwise keeps the room of old arenas and fighters for itself, about 290 MB in a fight of four.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn give_large_blocks_back() {
    // SAFETY: only sets two limits of the allocator, before any other thread runs.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, LARGE_BLOCK_BYTES);
        libc::mallopt(libc::M_TRIM_THRESHOLD, LARGE_BLOCK_BYTES);
    }
}

fn main() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    give_large_blocks_back();
    trouble::show_trouble_in_a_window();
    let window = Window {
        title: "Rise of Fighters".into(),
        // Linux finds the icon of the app by this name.
        name: Some("rise-of-fighters".into()),
        resolution: WindowResolution::new(full_screen::WINDOW_WIDTH, full_screen::WINDOW_HEIGHT),
        mode: full_screen::window_mode(progress::Progress::load().is_full_screen),
        present_mode: PresentMode::AutoVsync,
        resize_constraints: WindowResizeConstraints {
            min_width: 800.0,
            min_height: 450.0,
            ..default()
        },
        ..default()
    };
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        // A Wi-Fi fight goes on while the window is in the background, but no faster than it has to.
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_millis(16)),
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins((app_icon::plugin, full_screen::plugin))
        .add_plugins((
            bundled_assets::plugin,
            interface::plugin,
            interface::cover_plugin,
            looks::plugin,
            canvas::plugin,
            particles::plugin,
            sounds::plugin,
            session::plugin,
            view::plugin,
            arena::plugin,
            (fighter_surfaces::plugin, warriors::plugin),
            (effects::plugin, finishes::plugin),
            (calm::plugin, updates::plugin, menus::plugin),
            hud::plugin,
            tags::plugin,
        ))
        .add_plugins((painted_textures::plugin, picture::plugin, quality::plugin));
    #[cfg(feature = "rehearsal")]
    app.add_plugins(rehearsal::plugin);
    app.run();
}
