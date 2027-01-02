use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/bundled_files.rs"));

pub fn plugin(app: &mut App) {
    let registry = app.world().resource::<EmbeddedAssetRegistry>();
    for (name, bytes) in BUNDLED_FILES {
        registry.insert_asset(PathBuf::from(name), Path::new(name), *bytes);
    }
    #[cfg(feature = "rehearsal")]
    take_changed_shaders(registry);
}

/// A shader under work can be tried without building the whole game again.
#[cfg(feature = "rehearsal")]
fn take_changed_shaders(registry: &EmbeddedAssetRegistry) {
    let Ok(folder) = std::env::var("REHEARSAL_SHADERS") else { return };
    for entry in std::fs::read_dir(folder).expect("a folder of shaders").flatten() {
        let name = format!("shaders/{}", entry.file_name().to_string_lossy());
        registry.insert_asset(PathBuf::from(&name), Path::new(&name), std::fs::read(entry.path()).expect("a readable shader"));
    }
}

pub fn bundled_path(name: &str) -> String {
    format!("embedded://{name}")
}

pub fn bundled_bytes(name: &str) -> &'static [u8] {
    find_bundled_bytes(name).unwrap_or_else(|| panic!("{name} is not bundled with the game"))
}

pub fn find_bundled_bytes(name: &str) -> Option<&'static [u8]> {
    BUNDLED_FILES.iter().find(|(file, _)| *file == name).map(|(_, bytes)| *bytes)
}

pub fn is_bundled(name: &str) -> bool {
    BUNDLED_FILES.iter().any(|(file, _)| *file == name)
}
