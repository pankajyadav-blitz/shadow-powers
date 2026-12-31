use crate::arena::ArenaPictures;
use crate::bundled_assets::bundled_path;
use crate::warriors::WarriorLibrary;
use bevy::prelude::*;
use bevy::text::{FontSize, FontSource};

pub const LIGHT: Color = Color::srgb(1.0, 0.945, 0.863);
pub const SOFT: Color = Color::srgb(0.9, 0.79, 0.66);
pub const DIM: Color = Color::srgba(0.9, 0.79, 0.66, 0.4);
pub const ACCENT: Color = Color::srgb(1.0, 0.48, 0.21);
pub const PANEL: Color = Color::srgba(0.078, 0.043, 0.051, 0.74);

#[derive(Resource)]
pub struct Fonts {
    pub strong: Handle<Font>,
    pub plain: Handle<Font>,
}

pub fn plugin(app: &mut App) {
    let assets = app.world().resource::<AssetServer>();
    let fonts = Fonts {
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

#[derive(Component)]
struct LoadingCover;

/// The first seconds are spent unpacking pictures and warriors; keys wait until everything is there.
#[derive(Resource)]
pub struct IsLoaded(pub bool);

pub fn cover_plugin(app: &mut App) {
    app.insert_resource(IsLoaded(false)).add_systems(Startup, hang_cover).add_systems(Update, lift_cover);
}

fn hang_cover(mut commands: Commands, fonts: Res<Fonts>) {
    commands
        .spawn((
            LoadingCover,
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..full_screen()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(20),
        ))
        .with_child(fonts.heading("Loading…", 6.0, SOFT));
}

fn lift_cover(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut settled: Local<(f32, u32)>,
    assets: Res<AssetServer>,
    pictures: Res<ArenaPictures>,
    library: Res<WarriorLibrary>,
    mut is_loaded: ResMut<IsLoaded>,
    cover: Query<Entity, With<LoadingCover>>,
) {
    let is_waiting =
        pictures.0.iter().any(|picture| !assets.is_loaded_with_dependencies(picture)) || library.models.values().any(|model| !assets.is_loaded_with_dependencies(model));
    if is_loaded.0 || is_waiting {
        return;
    }
    settled.0 += time.delta_secs();
    settled.1 += 1;
    if settled.0 < SETTLING_SECONDS || settled.1 < SETTLING_FRAMES {
        return;
    }
    is_loaded.0 = true;
    for entity in &cover {
        commands.entity(entity).despawn();
    }
}
