use crate::progress::save_beside_progress;
use bevy::prelude::*;

const LICENSES_FILE: &str = "THIRD-PARTY-LICENSES.txt";
const LICENSES: &str = include_str!("../../../THIRD-PARTY-LICENSES.txt");

pub struct Credit {
    pub crest: &'static str,
    pub title: &'static str,
    pub words: &'static str,
}

const fn credit(crest: &'static str, title: &'static str, words: &'static str) -> Credit {
    Credit { crest, title, words }
}

pub const CREDITS: [Credit; 6] = [
    credit("mira", "Movement", "Recordings from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217."),
    credit("rook", "Bodies", "Made with MPFB and MakeHuman."),
    credit("nyra", "Voices and sounds", "Voices by HaelDB, qubodup, thebardofblasphemy, Cici Fyre, Nocturnal_Vanguard, SkyRae and pushkin. Announcer by Kenney. Blows by Independent.nu and StarNinjas."),
    credit("bagha", "Surfaces", "ambientCG and Poly Haven."),
    credit("ishani", "Letters", "Rozha One by Indian Type Foundry. Barlow Condensed by The Barlow Project Authors."),
    credit("otto", "Engine", "Bevy, with many other free Rust libraries."),
];

pub fn save_licenses() -> String {
    match save_beside_progress(LICENSES_FILE, LICENSES) {
        Ok(file) => format!("All licences were saved next to your progress: {}", file.display()),
        Err(error) => {
            warn!("licences could not be saved: {error}");
            format!("The licences could not be saved. Read {LICENSES_FILE} on the download page of the game.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_libraries_have_the_versions_the_game_is_built_with() {
        let lock = include_str!("../../../Cargo.lock").replace("\r\n", "\n");
        let libraries: Vec<(&str, &str)> = LICENSES
            .lines()
            .skip_while(|line| *line != "Program libraries")
            .filter_map(|line| line.strip_prefix("    ")?.split_once(": ")?.0.split_once(' '))
            .take_while(|(_, version)| version.starts_with(|first: char| first.is_ascii_digit()))
            .collect();
        assert!(libraries.len() > 100);
        for (name, version) in libraries {
            assert!(lock.contains(&format!("name = \"{name}\"\nversion = \"{version}\"")), "run packaging/third_party_licenses.py again: {name} {version}");
        }
    }
}
