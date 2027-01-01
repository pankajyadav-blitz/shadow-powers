//! F7 and F8 make music and everything else quieter; the game remembers it.

use crate::interface::{Fonts, LIGHT, full_screen};
use crate::progress::{FULL_LEVEL, Progress};
use bevy::prelude::*;

const NOTE_SECONDS: f32 = 1.6;

#[derive(Component)]
struct VolumeNote {
    seconds_left: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (change_volume, fade_note));
}

pub fn share_of(level: u8) -> f32 {
    [0.0, 0.3, 0.6, 1.0][usize::from(level.min(FULL_LEVEL))]
}

fn word_for(level: u8) -> &'static str {
    ["off", "quiet", "medium", "full"][usize::from(level.min(FULL_LEVEL))]
}

/// One step quieter; after silence it starts again at full.
fn next_level(level: u8) -> u8 {
    level.checked_sub(1).unwrap_or(FULL_LEVEL)
}

fn change_volume(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, mut progress: ResMut<Progress>, fonts: Res<Fonts>, notes: Query<Entity, With<VolumeNote>>) {
    let words = if keys.just_pressed(KeyCode::F7) {
        progress.music_level = next_level(progress.music_level);
        format!("Music: {}", word_for(progress.music_level))
    } else if keys.just_pressed(KeyCode::F8) {
        progress.sound_level = next_level(progress.sound_level);
        format!("All sounds: {}", word_for(progress.sound_level))
    } else {
        return;
    };
    progress.save();
    for note in &notes {
        commands.entity(note).despawn();
    }
    commands
        .spawn((
            VolumeNote { seconds_left: NOTE_SECONDS },
            Node {
                justify_content: JustifyContent::Center,
                padding: UiRect::top(vh(18)),
                ..full_screen()
            },
            GlobalZIndex(15),
        ))
        .with_child(fonts.words(words, 4.0, LIGHT));
}

fn fade_note(mut commands: Commands, time: Res<Time<Real>>, mut notes: Query<(Entity, &mut VolumeNote)>) {
    for (entity, mut note) in &mut notes {
        note.seconds_left -= time.delta_secs();
        if note.seconds_left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_goes_through_all_levels_and_comes_back() {
        let mut level = FULL_LEVEL;
        let words: Vec<&str> = (0..5)
            .map(|_| {
                let word = word_for(level);
                level = next_level(level);
                word
            })
            .collect();
        assert_eq!(words, ["full", "medium", "quiet", "off", "full"]);
        assert_eq!((share_of(0), share_of(FULL_LEVEL)), (0.0, 1.0));
    }
}
