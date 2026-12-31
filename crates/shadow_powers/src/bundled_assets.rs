use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/bundled_files.rs"));

pub fn plugin(app: &mut App) {
    let registry = app.world().resource::<EmbeddedAssetRegistry>();
    for (name, bytes) in BUNDLED_FILES {
        registry.insert_asset(PathBuf::from(name), Path::new(name), *bytes);
    }
}

pub fn bundled_path(name: &str) -> String {
    format!("embedded://{name}")
}

pub fn bundled_bytes(name: &str) -> &'static [u8] {
    BUNDLED_FILES
        .iter()
        .find(|(file, _)| *file == name)
        .map(|(_, bytes)| *bytes)
        .unwrap_or_else(|| panic!("{name} is not bundled with the game"))
}
