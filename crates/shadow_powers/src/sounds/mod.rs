//! Voices and the weight of a blow come from `recordings`, everything else is made by the game itself: `tape` shapes it, `library` keeps it, `listener` decides what is heard, `board` takes the orders, `mixer` plays it.

mod announcer;
mod board;
mod cue;
mod damage;
mod elements;
mod endings;
mod finales;
mod library;
mod life;
mod listener;
mod mixer;
mod music;
mod recordings;
mod tape;
mod voices;
mod volume;
mod weapons;
#[cfg(test)]
mod workbench;

pub use board::SoundBoard;
pub use endings::MenuSound;

use crate::arena::{ARENAS, ArenaStage};
use crate::finishes::Finishes;
use crate::interface::IsLoaded;
use crate::progress::Progress;
use crate::session::{FightRoom, SessionSystems};
use crate::warriors::{WarriorStage, WarriorSystems};
use bevy::audio::{AddAudioSource, AudioPlayer, ChannelCount, Decodable, PlaybackSettings, SampleRate, Source};
use bevy::prelude::*;
use board::{Ear, Preparation};
use cue::Cue;
use library::{Library, locked};
use life::Ambience;
use listener::{Downfall, FightListener, Scene};
use mixer::{Desk, MixedStream};
use music::Music;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tape::SAMPLES_PER_SECOND;

/// The stream of all mixed sounds, as Bevy wants to have it.
#[derive(Asset, TypePath)]
struct Loudspeaker {
    desk: Arc<Mutex<Desk>>,
}

impl Decodable for Loudspeaker {
    type Decoder = MixedStream;

    fn decoder(&self) -> MixedStream {
        MixedStream::new(self.desk.clone())
    }
}

impl Source for MixedStream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        const { ChannelCount::new(2).unwrap() }
    }

    fn sample_rate(&self) -> SampleRate {
        const { SampleRate::new(SAMPLES_PER_SECOND).unwrap() }
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[derive(Resource, Default)]
struct Listening {
    listener: FightListener,
    prepared_for: Option<Preparation>,
}

pub fn plugin(app: &mut App) {
    let board = SoundBoard::new(Library::open());
    board.library.want(&Cue::always());
    let desk = board.desk.clone();
    app.add_audio_source::<Loudspeaker>()
        .insert_resource(board)
        .init_resource::<Listening>()
        .add_plugins(volume::plugin)
        .add_systems(Startup, move |mut commands: Commands, mut speakers: ResMut<Assets<Loudspeaker>>| {
            let speaker = speakers.add(Loudspeaker { desk: desk.clone() });
            commands.spawn((AudioPlayer(speaker), PlaybackSettings::ONCE));
        })
        .add_systems(Update, (prepare_sounds, listen_to_fight).chain().after(SessionSystems).after(WarriorSystems));
}

fn prepare_sounds(board: Res<SoundBoard>, mut listening: ResMut<Listening>, room: Res<FightRoom>, stage: Res<WarriorStage>, arena: Res<ArenaStage>) {
    let warriors = match &room.session {
        Some(session) => session.after.fighters().iter().map(|fighter| (fighter.name, fighter.weapon)).collect(),
        None => stage.orders.iter().flatten().map(|order| (order.fighter, order.weapon)).collect(),
    };
    let preparation = Preparation {
        warriors,
        ambience: Ambience::of_arena(ARENAS[arena.chosen].name),
        is_fighting: room.session.is_some(),
    };
    if listening.prepared_for.as_ref() != Some(&preparation) {
        board.library.want(&preparation.cues());
        listening.prepared_for = Some(preparation);
    }
}

fn listen_to_fight(
    time: Res<Time<Real>>,
    mut board: ResMut<SoundBoard>,
    mut listening: ResMut<Listening>,
    room: Res<FightRoom>,
    finishes: Res<Finishes>,
    stage: Res<WarriorStage>,
    arena: Res<ArenaStage>,
    progress: Res<Progress>,
    is_loaded: Res<IsLoaded>,
    camera: Single<&Transform, With<Camera3d>>,
) {
    board.clock_seconds += time.delta_secs();
    board.ear = Ear {
        place: camera.translation,
        right: *camera.right(),
    };
    let ambience = Ambience::of_arena(ARENAS[arena.chosen].name);
    {
        let mut desk = locked(&board.desk);
        (desk.echo_seconds, desk.echo_volume) = ambience.echo();
        desk.is_paused = room.is_paused();
        desk.sound_level = volume::share_of(progress.sound_level);
        desk.music_level = volume::share_of(progress.music_level);
    }
    let Some(session) = &room.session else {
        listening.listener = FightListener::default();
        if is_loaded.0 {
            board.lay_beds(&[(Cue::Music(Music::Menu), 1.0), (Cue::Ambience(ambience), 0.45)]);
        }
        return;
    };
    let downfalls: Vec<_> = finishes
        .running
        .iter()
        .map(|finish| Downfall {
            winner: finish.style,
            victim: finish.victim,
            ends_the_round: finish.ends_the_round,
            seconds: finish.seconds,
        })
        .collect();
    let scene = Scene {
        fight: &session.after,
        moments: &room.moments,
        downfalls: &downfalls,
        local_player: session.local_player,
        ambience,
        seconds: if session.is_paused { 0.0 } else { time.delta_secs() },
        feet: std::array::from_fn(|slot| stage.frames[slot].as_ref().map(|frame| frame.points.feet)),
    };
    listening.listener.hear(&scene, &mut board);
}
