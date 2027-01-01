use crate::interface::{Fonts, IsLoaded, LIGHT, PANEL};
use crate::progress::Progress;
use crate::session::FightRoom;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::Monitor;
use wgpu_types::DeviceType;

const SLOWEST_GOOD_FRAME_SECONDS: f32 = 1.0 / 50.0;
/// A screen that shows only 50 or fewer pictures per second must not count as a slow computer.
const SCREEN_RATE_TOLERANCE: f32 = 1.15;
const STEADY_FRAME_SECONDS: f32 = 1.0 / 57.0;
/// A longer frame is a hiccup of the computer and says nothing about its speed.
const HICCUP_SECONDS: f32 = 0.25;
const WARM_UP_SECONDS: f32 = 1.0;
const MEASURED_SECONDS: f32 = 3.0;
const STEADY_SECONDS_BEFORE_MORE: f32 = 45.0;
const NOTE_SECONDS: f32 = 2.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum QualityLevel {
    Low,
    Medium,
    High,
}

impl QualityLevel {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub fn word(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.word() == word)
    }

    fn lower(self) -> Option<Self> {
        Self::ALL.into_iter().rev().find(|level| *level < self)
    }

    fn higher(self) -> Option<Self> {
        Self::ALL.into_iter().find(|level| *level > self)
    }

    pub fn is_rich(self) -> bool {
        self == Self::High
    }

    pub fn is_simple(self) -> bool {
        self == Self::Low
    }
}

/// What the player or the speed of the computer decided, kept between two games.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QualityMemory {
    pub chosen_by_player: Option<QualityLevel>,
    pub found_by_speed: Option<QualityLevel>,
    /// This level was tried and was too slow, so it is never tried again on its own.
    pub too_slow: Option<QualityLevel>,
}

impl QualityMemory {
    fn after_slow(self, level: QualityLevel) -> Option<Self> {
        level.lower().map(|lower| Self {
            found_by_speed: Some(lower),
            too_slow: Some(level),
            ..self
        })
    }

    fn after_steady(self, level: QualityLevel) -> Option<Self> {
        level.higher().filter(|higher| self.too_slow.is_none_or(|slow| *higher < slow)).map(|higher| Self {
            found_by_speed: Some(higher),
            ..self
        })
    }

    /// One key goes round: low, medium, high, then back to the choice by speed.
    fn after_key(self, level: QualityLevel) -> Self {
        let chosen_by_player = match self.chosen_by_player {
            None => Some(QualityLevel::Low),
            Some(chosen) => chosen.higher(),
        };
        Self {
            chosen_by_player,
            found_by_speed: self.found_by_speed.or(Some(level)),
            too_slow: self.too_slow,
        }
    }
}

#[derive(Resource)]
pub struct PictureQuality {
    pub level: QualityLevel,
    memory: QualityMemory,
}

#[derive(Resource, Default)]
struct SpeedCheck {
    warm_up_seconds: f32,
    measured_seconds: f32,
    frame_count: u32,
    steady_seconds: f32,
    was_fighting: bool,
}

#[derive(Component)]
struct QualityNote {
    seconds_left: f32,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(PictureQuality {
        level: QualityLevel::Medium,
        memory: QualityMemory::default(),
    })
    .init_resource::<SpeedCheck>()
    .add_systems(PreStartup, choose_first_level)
    .add_systems(Update, (switch_with_f10, watch_speed, fade_note).chain());
}

fn first_level(memory: QualityMemory, graphics_card: DeviceType) -> QualityLevel {
    memory.chosen_by_player.or(memory.found_by_speed).unwrap_or(match graphics_card {
        DeviceType::DiscreteGpu => QualityLevel::High,
        DeviceType::Cpu => QualityLevel::Low,
        _ => QualityLevel::Medium,
    })
}

fn choose_first_level(mut quality: ResMut<PictureQuality>, progress: Res<Progress>, graphics_card: Option<Res<RenderAdapterInfo>>) {
    let kind = graphics_card.map_or(DeviceType::IntegratedGpu, |card| card.device_type);
    quality.memory = progress.quality;
    quality.level = first_level(progress.quality, kind);
}

impl PictureQuality {
    fn remember(&mut self, memory: QualityMemory, progress: &mut Progress) {
        self.memory = memory;
        self.level = memory.chosen_by_player.or(memory.found_by_speed).unwrap_or(self.level);
        progress.quality = memory;
        progress.save();
    }

    #[cfg(feature = "rehearsal")]
    pub fn hold(&mut self, word: &str) {
        self.memory.chosen_by_player = QualityLevel::from_word(word);
        self.level = self.memory.chosen_by_player.unwrap_or(self.level);
    }
}

fn show_note(commands: &mut Commands, fonts: &Fonts, notes: &Query<(Entity, &mut QualityNote)>, words: String) {
    for (entity, _) in notes {
        commands.entity(entity).despawn();
    }
    commands
        .spawn((
            QualityNote { seconds_left: NOTE_SECONDS },
            Node {
                position_type: PositionType::Absolute,
                bottom: vh(4),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(15),
        ))
        .with_child((
            Node {
                padding: UiRect::axes(vh(2), vh(0.7)),
                border_radius: BorderRadius::all(vh(0.8)),
                ..default()
            },
            BackgroundColor(PANEL),
            children![fonts.words(words, 2.8, LIGHT)],
        ));
}

fn switch_with_f10(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    fonts: Res<Fonts>,
    is_loaded: Res<IsLoaded>,
    mut quality: ResMut<PictureQuality>,
    mut progress: ResMut<Progress>,
    mut speed: ResMut<SpeedCheck>,
    notes: Query<(Entity, &mut QualityNote)>,
) {
    if !is_loaded.0 || !keys.just_pressed(KeyCode::F10) {
        return;
    }
    let memory = quality.memory.after_key(quality.level);
    quality.remember(memory, &mut progress);
    *speed = SpeedCheck::default();
    let choice = if memory.chosen_by_player.is_some() { "" } else { " (automatic)" };
    show_note(&mut commands, &fonts, &notes, format!("Picture quality: {}{choice}", quality.level.word()));
}

/// Goes down as soon as a fight stays slow, and up only between two fights, one try per level.
fn watch_speed(
    mut commands: Commands,
    time: Res<Time<Real>>,
    fonts: Res<Fonts>,
    room: Res<FightRoom>,
    window: Single<&Window>,
    monitors: Query<&Monitor>,
    mut quality: ResMut<PictureQuality>,
    mut progress: ResMut<Progress>,
    mut speed: ResMut<SpeedCheck>,
    notes: Query<(Entity, &mut QualityNote)>,
) {
    let is_fighting = room.session.is_some();
    let has_just_begun = is_fighting && !speed.was_fighting;
    speed.was_fighting = is_fighting;
    if quality.memory.chosen_by_player.is_some() {
        return;
    }
    if has_just_begun && speed.steady_seconds > STEADY_SECONDS_BEFORE_MORE {
        if let Some(memory) = quality.memory.after_steady(quality.level) {
            quality.remember(memory, &mut progress);
        }
        speed.steady_seconds = 0.0;
    }
    let seconds = time.delta_secs();
    if !is_fighting || !window.focused || room.is_paused() {
        speed.warm_up_seconds = 0.0;
        (speed.measured_seconds, speed.frame_count) = (0.0, 0);
        return;
    }
    speed.warm_up_seconds += seconds;
    if speed.warm_up_seconds < WARM_UP_SECONDS || seconds > HICCUP_SECONDS {
        return;
    }
    speed.measured_seconds += seconds;
    speed.frame_count += 1;
    if speed.measured_seconds < MEASURED_SECONDS {
        return;
    }
    let frame_seconds = speed.measured_seconds / speed.frame_count as f32;
    (speed.measured_seconds, speed.frame_count) = (0.0, 0);
    if frame_seconds < STEADY_FRAME_SECONDS {
        speed.steady_seconds += MEASURED_SECONDS;
    }
    let slowest_screen = monitors.iter().filter_map(|monitor| monitor.refresh_rate_millihertz).min().unwrap_or(60_000);
    let screen_seconds = 1000.0 / slowest_screen.max(1) as f32;
    if frame_seconds < SLOWEST_GOOD_FRAME_SECONDS.max(screen_seconds * SCREEN_RATE_TOLERANCE) {
        return;
    }
    if let Some(memory) = quality.memory.after_slow(quality.level) {
        quality.remember(memory, &mut progress);
        *speed = SpeedCheck { was_fighting: true, ..default() };
        show_note(&mut commands, &fonts, &notes, format!("Picture quality: {}, for a smooth fight (F10)", quality.level.word()));
    }
}

fn fade_note(mut commands: Commands, time: Res<Time<Real>>, mut notes: Query<(Entity, &mut QualityNote)>) {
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
    fn the_first_level_fits_the_graphics_card_until_something_better_is_known() {
        let unknown = QualityMemory::default();
        assert_eq!(first_level(unknown, DeviceType::IntegratedGpu), QualityLevel::Medium);
        assert_eq!(first_level(unknown, DeviceType::DiscreteGpu), QualityLevel::High);
        assert_eq!(first_level(unknown, DeviceType::Cpu), QualityLevel::Low);
        let found = QualityMemory { found_by_speed: Some(QualityLevel::Low), ..unknown };
        assert_eq!(first_level(found, DeviceType::DiscreteGpu), QualityLevel::Low);
        let chosen = QualityMemory { chosen_by_player: Some(QualityLevel::High), ..found };
        assert_eq!(first_level(chosen, DeviceType::IntegratedGpu), QualityLevel::High);
    }

    #[test]
    fn a_level_that_was_too_slow_is_never_tried_again_on_its_own() {
        let slow = QualityMemory::default().after_slow(QualityLevel::High).unwrap();
        assert_eq!(slow.found_by_speed, Some(QualityLevel::Medium));
        assert_eq!(slow.after_steady(QualityLevel::Medium), None);
        let slower = slow.after_slow(QualityLevel::Medium).unwrap();
        assert_eq!(slower.found_by_speed, Some(QualityLevel::Low));
        assert_eq!(slower.after_steady(QualityLevel::Low), None);
        assert_eq!(slower.after_slow(QualityLevel::Low), None);
    }

    #[test]
    fn one_key_goes_through_every_level_and_back_to_automatic() {
        let mut memory = QualityMemory::default();
        let mut seen = Vec::new();
        for _ in 0..4 {
            memory = memory.after_key(QualityLevel::Medium);
            seen.push(memory.chosen_by_player);
        }
        assert_eq!(seen, [Some(QualityLevel::Low), Some(QualityLevel::Medium), Some(QualityLevel::High), None]);
        assert_eq!(memory.found_by_speed, Some(QualityLevel::Medium));
    }
}
