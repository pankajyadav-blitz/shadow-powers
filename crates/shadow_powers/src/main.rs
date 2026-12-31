#![cfg_attr(not(feature = "rehearsal"), windows_subsystem = "windows")]

mod arena;
mod bundled_assets;
mod canvas;
mod cast;
mod effects;
mod hud;
mod interface;
mod looks;
mod menus;
mod particles;
mod progress;
#[cfg(feature = "rehearsal")]
mod rehearsal;
mod session;
mod sounds;
mod story;
mod view;
mod warriors;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};

fn main() {
    let window = Window {
        title: "Shadow Powers".into(),
        resolution: WindowResolution::new(1280, 720),
        present_mode: PresentMode::AutoVsync,
        ..default()
    };
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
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
            warriors::plugin,
            effects::plugin,
            menus::plugin,
            hud::plugin,
        ));
    #[cfg(feature = "rehearsal")]
    app.add_plugins(rehearsal::plugin);
    app.run();
}
