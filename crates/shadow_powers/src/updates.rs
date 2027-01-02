//! Asks GitHub once per start whether a newer version is out. Nothing is installed; the home page only says so.

use bevy::prelude::*;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

pub const INSTALL_COMMAND: &str = if cfg!(windows) {
    "irm https://raw.githubusercontent.com/pankajyadav-blitz/rise-of-fighters/main/install.ps1 | iex"
} else {
    "curl -fsSL https://raw.githubusercontent.com/pankajyadav-blitz/rise-of-fighters/main/install.sh | sh"
};

/// The number of a newer version, once it is known.
#[derive(Resource, Default)]
pub struct NewerVersion(pub Option<String>);

#[derive(Resource)]
struct Answer(Mutex<Receiver<String>>);

pub fn plugin(app: &mut App) {
    let (found, answer) = channel();
    std::thread::spawn(move || {
        if let Some(version) = newest_version().filter(|version| is_newer(version, env!("CARGO_PKG_VERSION"))) {
            let _ = found.send(version);
        }
    });
    app.init_resource::<NewerVersion>().insert_resource(Answer(Mutex::new(answer))).add_systems(Update, hear_answer);
}

/// A rehearsal never goes on the internet.
fn newest_version() -> Option<String> {
    #[cfg(feature = "rehearsal")]
    return std::env::var("REHEARSAL_NEWEST_VERSION").ok();
    #[cfg(not(feature = "rehearsal"))]
    return fight_net::newest_released_version();
}

fn hear_answer(answer: Res<Answer>, mut newer: ResMut<NewerVersion>) {
    if let Some(version) = answer.0.lock().ok().and_then(|answer| answer.try_recv().ok()) {
        newer.0 = Some(version);
    }
}

/// Versions are numbers with dots, perhaps with a v in front. Anything else is never newer.
fn numbers_of(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let numbers = [parts.next()?, parts.next().unwrap_or("0"), parts.next().unwrap_or("0")].map(|part| part.parse().ok());
    if parts.next().is_some() {
        return None;
    }
    let [Some(large), Some(middle), Some(small)] = numbers else { return None };
    Some([large, middle, small])
}

fn is_newer(version: &str, own: &str) -> bool {
    numbers_of(version).zip(numbers_of(own)).is_some_and(|(version, own)| version > own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_number_is_newer() {
        for version in ["v4.0.1", "4.1.0", "v5.0.0", "v10", "4.0.10"] {
            assert!(is_newer(version, "4.0.0"), "{version}");
        }
        for version in ["v4.0.0", "3.9.9", "v4", "", "newest", "v5.0.0-beta", "5.0.0.1", "v5..0", "-5"] {
            assert!(!is_newer(version, "4.0.0"), "{version}");
        }
        assert!(!is_newer("4.9.0", "4.10.0"));
    }
}
