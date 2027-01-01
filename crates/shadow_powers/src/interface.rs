use crate::arena::ArenaStage;
use crate::bundled_assets::bundled_path;
use crate::warriors::WarriorLibrary;
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};

pub const LIGHT: Color = Color::srgb(1.0, 0.945, 0.863);
pub const SOFT: Color = Color::srgb(0.9, 0.79, 0.66);
pub const DIM: Color = Color::srgba(0.9, 0.79, 0.66, 0.4);
pub const ACCENT: Color = Color::srgb(1.0, 0.48, 0.21);
pub const PANEL: Color = Color::srgba(0.078, 0.043, 0.051, 0.74);

#[derive(Resource)]
pub struct Fonts {
    /// Rozha One, for names and choices.
    pub carved: Handle<Font>,
    pub strong: Handle<Font>,
    pub plain: Handle<Font>,
}

pub fn plugin(app: &mut App) {
    let assets = app.world().resource::<AssetServer>();
    let fonts = Fonts {
        carved: assets.load(bundled_path("fonts/RozhaOne-Regular.ttf")),
        strong: assets.load(bundled_path("fonts/BarlowCondensed-SemiBold.ttf")),
        plain: assets.load(bundled_path("fonts/BarlowCondensed-Medium.ttf")),
    };
    app.insert_resource(fonts);
}

impl Fonts {
    fn write(font: &Handle<Font>, words: String, height_percent: f32, color: Color) -> (Text, TextFont, TextColor, TextShadow) {
        (
            Text::new(words),
            TextFont {
                font: FontSource::Handle(font.clone()),
                font_size: FontSize::Vh(height_percent),
                ..default()
            },
            TextColor(color),
            TextShadow {
                offset: Vec2::splat(1.5),
                color: Color::srgba(0.05, 0.02, 0.02, 0.8),
            },
        )
    }

    pub fn carved(&self, words: impl Into<String>, height_percent: f32, color: Color) -> (Text, TextFont, TextColor, TextShadow) {
        Self::write(&self.carved, words.into(), height_percent, color)
    }

    pub fn heading(&self, words: impl Into<String>, height_percent: f32, color: Color) -> (Text, TextFont, TextColor, TextShadow) {
        Self::write(&self.strong, words.into(), height_percent, color)
    }

    pub fn words(&self, words: impl Into<String>, height_percent: f32, color: Color) -> (Text, TextFont, TextColor, TextShadow) {
        Self::write(&self.plain, words.into(), height_percent, color)
    }
}

pub fn full_screen() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

/// Time for the graphics card to receive the pictures once they are unpacked.
const SETTLING_SECONDS: f32 = 0.8;
const SETTLING_FRAMES: u32 = 12;
const FADING_SECONDS: f32 = 0.9;
const NIGHT: Color = Color::srgb(0.012, 0.016, 0.032);
const TRACK_WIDTH_PERCENT: f32 = 34.0;
const GLEAM_WIDTH_PERCENT: f32 = 38.0;
const GLEAM_TRIP_SECONDS: f32 = 2.4;

#[derive(Component)]
struct LoadingCover;

#[derive(Component)]
struct LoadingGleam;

/// The first seconds are spent unpacking pictures and warriors; keys wait until everything is there.
#[derive(Resource)]
pub struct IsLoaded(pub bool);

pub fn cover_plugin(app: &mut App) {
    app.insert_resource(IsLoaded(false)).add_systems(Startup, hang_cover).add_systems(Update, (move_gleam, lift_cover, fade_cover).chain());
}

fn hang_cover(mut commands: Commands, fonts: Res<Fonts>, mut images: ResMut<Assets<Image>>) {
    // Unpacked right here, so it is there from the first picture on.
    let icon = Image::from_buffer(
        include_bytes!("../icon/loading_640.webp"),
        ImageType::Extension("webp"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the loading picture is valid");
    commands
        .spawn((
            LoadingCover,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..full_screen()
            },
            BackgroundColor(NIGHT),
            GlobalZIndex(20),
        ))
        .with_children(|cover| {
            cover.spawn((
                ImageNode::new(images.add(icon)),
                Node {
                    width: vh(46),
                    height: vh(46),
                    ..default()
                },
            ));
            cover.spawn((
                fonts.carved("Rise of Fighters", 8.6, LIGHT),
                Node {
                    margin: UiRect::top(vh(2.5)),
                    ..default()
                },
            ));
            cover
                .spawn((
                    Node {
                        width: vh(TRACK_WIDTH_PERCENT),
                        height: vh(0.5),
                        margin: UiRect::top(vh(4.5)),
                        overflow: Overflow::clip(),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(DIM.with_alpha(0.14)),
                ))
                .with_child((
                    LoadingGleam,
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(GLEAM_WIDTH_PERCENT),
                        height: percent(100),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(ACCENT),
                ));
            cover.spawn((
                fonts.words("Loading", 3.0, SOFT),
                Node {
                    margin: UiRect::top(vh(1.6)),
                    ..default()
                },
            ));
        });
}

/// A light that walks calmly along the line: nobody knows beforehand how long the loading takes.
fn move_gleam(time: Res<Time<Real>>, mut gleams: Query<&mut Node, With<LoadingGleam>>) {
    let share = 0.5 - (time.elapsed_secs() / GLEAM_TRIP_SECONDS * std::f32::consts::TAU).cos() * 0.5;
    for mut gleam in &mut gleams {
        gleam.left = percent(share * (100.0 - GLEAM_WIDTH_PERCENT));
    }
}

fn lift_cover(
    time: Res<Time<Real>>,
    mut settled: Local<(f32, u32)>,
    assets: Res<AssetServer>,
    arena: Res<ArenaStage>,
    library: Res<WarriorLibrary>,
    mut is_loaded: ResMut<IsLoaded>,
) {
    let is_waiting = !arena.is_ready() || !library.is_ready(&assets);
    if is_loaded.0 || is_waiting {
        return;
    }
    settled.0 += time.delta_secs();
    settled.1 += 1;
    is_loaded.0 = settled.0 >= SETTLING_SECONDS && settled.1 >= SETTLING_FRAMES;
}

fn fade_cover(
    mut commands: Commands,
    time: Res<Time<Real>>,
    is_loaded: Res<IsLoaded>,
    mut faded_seconds: Local<f32>,
    cover: Query<Entity, With<LoadingCover>>,
    children: Query<&Children>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut pictures: Query<&mut ImageNode>,
    mut writings: Query<(&mut TextColor, &mut TextShadow)>,
) {
    let Some(cover) = cover.iter().next().filter(|_| is_loaded.0) else { return };
    let seconds = time.delta_secs();
    let step = |share_left: fn(f32) -> f32| {
        share_left((*faded_seconds + seconds) / FADING_SECONDS) / share_left(*faded_seconds / FADING_SECONDS).max(0.001)
    };
    // The icon and the name go first, so they never lie over the title screen.
    let front_step = step(|faded| (1.0 - faded * 2.0).clamp(0.0, 1.0));
    let night_step = step(|faded| (2.0 - faded * 2.0).clamp(0.0, 1.0));
    *faded_seconds += seconds;
    if *faded_seconds >= FADING_SECONDS {
        commands.entity(cover).despawn();
        return;
    }
    let fade = |color: &mut Color, step: f32| *color = color.with_alpha(color.alpha() * step);
    for part in std::iter::once(cover).chain(children.iter_descendants(cover)) {
        if let Ok(mut background) = backgrounds.get_mut(part) {
            fade(&mut background.0, if part == cover { night_step } else { front_step });
        }
        if let Ok(mut picture) = pictures.get_mut(part) {
            fade(&mut picture.color, front_step);
        }
        if let Ok((mut color, mut shadow)) = writings.get_mut(part) {
            fade(&mut color.0, front_step);
            fade(&mut shadow.color, front_step);
        }
    }
}
