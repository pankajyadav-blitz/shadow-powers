use crate::bundled_assets::{bundled_bytes, bundled_path};
use crate::canvas::{Canvas, light, paint};
use crate::looks::{packed_mesh_parts, ArenaLayerMaterial, FLOOR_LIGHT_COUNT_MAXIMUM, FloorLook, FloorMaterial, LIMB_COUNT_MAXIMUM, LIMBS_PER_WARRIOR, LayerLook, MistLook, MistMaterial, WARRIOR_COUNT_MAXIMUM};
use crate::compact_pictures::{PackedPicture, PicturePacking, packed_picture};
use crate::painted_textures::{PaintedTextures, Sprite};
use crate::particles::Particles;
use crate::quality::{PictureQuality, QualityLevel};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::{GltfAssetLabel, GltfLoaderSettings};
use bevy::prelude::*;
use bevy::render::render_resource::WgpuFeatures;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::world_serialization::{WorldAsset, WorldAssetRoot, WorldInstanceReady};
use serde_json::Value;
use wgpu_types::DeviceType;

const FLOOR_BRIGHTNESS: f32 = 0.95;
/// The share of a flash that is left in the next frame.
const FLASH_FADING: f32 = 0.8;
const DARKENING_PER_SECOND: f32 = 7.0;
const FIRE: LinearRgba = LinearRgba::rgb(1.0, 0.2, 0.02);
const PICTURES: [&str; 4] = ["floor", "near", "far", "sky"];
const WEATHER_ROOM: Vec3 = Vec3::new(20.0, 6.5, 20.0);
const PICTURES_ON_THEIR_WAY_MAXIMUM: usize = 2;
/// Sprites keep a clear border around their picture.
const SPRITE_GROWTH: f32 = 1.9;
const WEATHER_AHEAD: f32 = 7.0;
/// Radius, height and thickness of the mist rings around the platform.
const MIST_RINGS: [(f32, f32, f32); 2] = [(13.0, 1.5, 0.6), (21.0, 3.2, 1.0)];

struct Weather {
    color: LinearRgba,
    size: f32,
    count: u32,
    drift: Vec3,
    sway: f32,
    sprite: Sprite,
    glows: bool,
}

/// How the finished picture of an arena is coloured. Start from `Grading::PLAIN` and change what the place needs.
#[derive(Clone, Copy)]
pub struct Grading {
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub shadow_tint: Vec3,
    pub light_tint: Vec3,
    pub glow_tint: Vec3,
    pub glow_strength: f32,
    /// Only what is brighter than this glows.
    pub glow_threshold: f32,
    /// Light shafts from the sun or moon when it is in the picture.
    pub ray_strength: f32,
    pub vignette: f32,
    /// Hot air that trembles in the distance.
    pub shimmer: f32,
}

impl Grading {
    pub const PLAIN: Self = Self {
        exposure: 1.06,
        contrast: 0.3,
        saturation: 1.05,
        shadow_tint: Vec3::new(0.94, 0.97, 1.06),
        light_tint: Vec3::new(1.03, 1.0, 0.96),
        glow_tint: Vec3::ONE,
        glow_strength: 0.3,
        glow_threshold: 1.0,
        ray_strength: 0.6,
        vignette: 0.42,
        shimmer: 0.0,
    };
}

/// What lies in the air between the camera and the scenery.
#[derive(Clone, Copy)]
struct Haze {
    color: Vec3,
    near: f32,
    far: f32,
}

pub struct ArenaDescription {
    pub name: &'static str,
    folder: &'static str,
    weather: Weather,
    mist: LinearRgba,
    shadow_strength: f32,
    highlight_boost: f32,
    /// Colour and strength of the light that catches the edges of the fighters.
    pub sun_color: Vec3,
    haze: Haze,
    /// From dry stone at 0 to a floor full of water at 1.
    wetness: f32,
    has_rain: bool,
    /// How much flat ground in the distance moves like water or lava.
    liquid: f32,
    pub grading: Grading,
}

impl ArenaDescription {
    const PLAIN: Self = Self {
        name: "",
        folder: "",
        weather: weather(1.0, 1.0, 1.0, 0.015, 200, Vec3::new(-0.3, -0.3, 0.0), 0.3, Sprite::Dust, false),
        mist: LinearRgba::new(0.5, 0.5, 0.5, 0.3),
        shadow_strength: 0.6,
        highlight_boost: 0.0,
        sun_color: Vec3::new(1.0, 0.85, 0.7),
        haze: Haze {
            color: Vec3::new(0.5, 0.5, 0.5),
            near: 0.25,
            far: 0.35,
        },
        wetness: 0.0,
        has_rain: false,
        liquid: 0.0,
        grading: Grading::PLAIN,
    };
}

const fn weather(red: f32, green: f32, blue: f32, size: f32, count: u32, drift: Vec3, sway: f32, sprite: Sprite, glows: bool) -> Weather {
    Weather {
        color: LinearRgba::rgb(red, green, blue),
        size,
        count,
        drift,
        sway,
        sprite,
        glows,
    }
}

pub static ARENAS: [ArenaDescription; 12] = [
    ArenaDescription {
        name: "Blood moon temple",
        folder: "blood_moon_temple",
        weather: weather(0.42, 0.06, 0.03, 0.028, 170, Vec3::new(-0.5, -0.42, 0.1), 0.35, Sprite::Leaf, false),
        mist: LinearRgba::new(0.1, 0.085, 0.095, 0.22),
        shadow_strength: 0.62,
        highlight_boost: 0.6,
        sun_color: Vec3::new(1.3, 0.95, 0.78),
        haze: Haze { color: Vec3::new(0.075, 0.065, 0.08), near: 0.12, far: 0.22 },
        wetness: 0.16,
        grading: Grading { contrast: 0.34, saturation: 1.04, shadow_tint: Vec3::new(0.96, 0.97, 1.06), light_tint: Vec3::new(1.03, 1.0, 0.97), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Volcano fortress",
        folder: "volcano_fortress",
        weather: weather(2.6, 0.7, 0.12, 0.015, 240, Vec3::new(0.35, 0.8, 0.0), 0.25, Sprite::Ember, true),
        mist: LinearRgba::new(0.24, 0.15, 0.11, 0.22),
        shadow_strength: 0.6,
        highlight_boost: 0.6,
        sun_color: Vec3::new(1.4, 1.02, 0.76),
        haze: Haze { color: Vec3::new(0.17, 0.112, 0.09), near: 0.12, far: 0.22 },
        wetness: 0.22,
        liquid: 0.9,
        grading: Grading { contrast: 0.36, saturation: 1.04, shadow_tint: Vec3::new(0.97, 0.97, 1.03), light_tint: Vec3::new(1.03, 1.0, 0.96), glow_strength: 0.4, shimmer: 0.0011, ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Moonlit snow temple",
        folder: "moonlit_snow_temple",
        weather: weather(0.8, 0.85, 0.92, 0.019, 380, Vec3::new(-0.4, -0.75, 0.0), 0.3, Sprite::Snowflake, false),
        mist: LinearRgba::new(0.3, 0.34, 0.41, 0.24),
        shadow_strength: 0.62,
        highlight_boost: 0.15,
        sun_color: Vec3::new(0.98, 1.06, 1.18),
        haze: Haze { color: Vec3::new(0.105, 0.135, 0.19), near: 0.1, far: 0.2 },
        wetness: 0.3,
        grading: Grading { contrast: 0.32, saturation: 1.04, shadow_tint: Vec3::new(0.95, 0.98, 1.06), light_tint: Vec3::new(1.0, 1.0, 1.01), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Himalaya sunrise",
        folder: "himalaya_sunrise",
        weather: weather(0.95, 0.92, 0.92, 0.017, 220, Vec3::new(-0.6, -0.5, 0.0), 0.35, Sprite::Snowflake, false),
        mist: LinearRgba::new(0.72, 0.68, 0.7, 0.24),
        shadow_strength: 0.5,
        highlight_boost: -0.14,
        sun_color: Vec3::new(1.5, 1.22, 0.96),
        haze: Haze { color: Vec3::new(0.5, 0.53, 0.62), near: 0.08, far: 0.18 },
        wetness: 0.12,
        grading: Grading { contrast: 0.3, saturation: 1.08, shadow_tint: Vec3::new(0.95, 0.97, 1.06), light_tint: Vec3::new(1.03, 1.0, 0.97), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Mountain sea coast",
        folder: "mountain_sea_coast",
        weather: weather(0.85, 0.88, 0.9, 0.013, 240, Vec3::new(0.7, 0.12, 0.2), 0.4, Sprite::Dust, false),
        mist: LinearRgba::new(0.58, 0.64, 0.68, 0.22),
        shadow_strength: 0.55,
        highlight_boost: -0.14,
        sun_color: Vec3::new(1.45, 1.28, 1.06),
        haze: Haze { color: Vec3::new(0.48, 0.56, 0.62), near: 0.08, far: 0.18 },
        wetness: 0.4,
        liquid: 0.5,
        grading: Grading { contrast: 0.3, saturation: 1.08, shadow_tint: Vec3::new(0.95, 0.98, 1.05), light_tint: Vec3::new(1.02, 1.0, 0.97), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Haryana battlefield",
        folder: "haryana_battlefield",
        weather: weather(1.0, 0.82, 0.5, 0.014, 200, Vec3::new(0.45, 0.06, 0.0), 0.3, Sprite::Ember, true),
        mist: LinearRgba::new(0.68, 0.56, 0.42, 0.18),
        shadow_strength: 0.6,
        highlight_boost: -0.1,
        sun_color: Vec3::new(1.55, 1.22, 0.86),
        haze: Haze { color: Vec3::new(0.66, 0.54, 0.43), near: 0.1, far: 0.2 },
        grading: Grading { contrast: 0.32, saturation: 1.06, shadow_tint: Vec3::new(0.97, 0.97, 1.04), light_tint: Vec3::new(1.03, 1.0, 0.96), shimmer: 0.0006, ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Rajasthan desert fort",
        folder: "rajasthan_desert_fort",
        weather: weather(0.8, 0.66, 0.5, 0.012, 260, Vec3::new(0.95, 0.03, 0.15), 0.3, Sprite::Dust, false),
        mist: LinearRgba::new(0.7, 0.58, 0.45, 0.16),
        shadow_strength: 0.58,
        highlight_boost: -0.1,
        sun_color: Vec3::new(1.55, 1.25, 0.92),
        haze: Haze { color: Vec3::new(0.66, 0.55, 0.45), near: 0.09, far: 0.2 },
        grading: Grading { contrast: 0.32, saturation: 1.06, shadow_tint: Vec3::new(0.96, 0.97, 1.05), light_tint: Vec3::new(1.03, 1.0, 0.97), shimmer: 0.0008, ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Jungle temple",
        folder: "jungle_temple",
        weather: weather(1.2, 1.3, 0.5, 0.016, 130, Vec3::new(0.12, 0.05, 0.08), 0.6, Sprite::Ember, true),
        mist: LinearRgba::new(0.42, 0.48, 0.44, 0.2),
        shadow_strength: 0.6,
        highlight_boost: 0.1,
        sun_color: Vec3::new(1.45, 1.32, 1.06),
        haze: Haze { color: Vec3::new(0.33, 0.4, 0.37), near: 0.12, far: 0.24 },
        wetness: 0.3,
        grading: Grading { contrast: 0.32, saturation: 1.06, shadow_tint: Vec3::new(0.96, 0.99, 1.03), light_tint: Vec3::new(1.02, 1.0, 0.97), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Storm monastery",
        folder: "storm_monastery",
        weather: weather(0.6, 0.64, 0.72, 0.009, 420, Vec3::new(-0.9, -5.5, 0.2), 0.04, Sprite::Dust, false),
        mist: LinearRgba::new(0.2, 0.215, 0.25, 0.26),
        shadow_strength: 0.62,
        highlight_boost: 0.3,
        sun_color: Vec3::new(0.98, 1.05, 1.18),
        haze: Haze { color: Vec3::new(0.115, 0.125, 0.155), near: 0.14, far: 0.26 },
        wetness: 0.75,
        has_rain: true,
        grading: Grading { contrast: 0.32, saturation: 1.04, shadow_tint: Vec3::new(0.95, 0.98, 1.06), light_tint: Vec3::new(1.0, 1.0, 1.01), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Varanasi ghats",
        folder: "varanasi_ghats",
        weather: weather(1.7, 0.9, 0.35, 0.013, 150, Vec3::new(0.14, 0.16, 0.05), 0.5, Sprite::Ember, true),
        mist: LinearRgba::new(0.5, 0.43, 0.43, 0.18),
        shadow_strength: 0.58,
        sun_color: Vec3::new(1.4, 1.1, 0.84),
        haze: Haze { color: Vec3::new(0.42, 0.37, 0.41), near: 0.08, far: 0.18 },
        wetness: 0.25,
        liquid: 0.5,
        grading: Grading { contrast: 0.32, saturation: 1.07, shadow_tint: Vec3::new(0.96, 0.97, 1.05), light_tint: Vec3::new(1.03, 1.0, 0.97), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Bamboo forest",
        folder: "bamboo_forest",
        weather: weather(0.46, 0.36, 0.16, 0.026, 130, Vec3::new(-0.35, -0.4, 0.12), 0.55, Sprite::Leaf, false),
        mist: LinearRgba::new(0.6, 0.64, 0.58, 0.22),
        shadow_strength: 0.52,
        highlight_boost: -0.12,
        sun_color: Vec3::new(1.42, 1.32, 1.1),
        haze: Haze { color: Vec3::new(0.5, 0.54, 0.48), near: 0.08, far: 0.18 },
        wetness: 0.15,
        grading: Grading { contrast: 0.34, saturation: 1.06, shadow_tint: Vec3::new(0.97, 0.99, 1.03), light_tint: Vec3::new(1.02, 1.0, 0.97), ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
    ArenaDescription {
        name: "Crystal cave",
        folder: "crystal_cave",
        weather: weather(0.5, 1.3, 1.5, 0.014, 170, Vec3::new(0.06, 0.1, 0.05), 0.5, Sprite::Ember, true),
        mist: LinearRgba::new(0.17, 0.22, 0.25, 0.2),
        shadow_strength: 0.58,
        highlight_boost: 0.1,
        sun_color: Vec3::new(1.02, 1.12, 1.18),
        haze: Haze { color: Vec3::new(0.1, 0.15, 0.18), near: 0.14, far: 0.24 },
        wetness: 0.35,
        grading: Grading { exposure: 0.92, contrast: 0.34, saturation: 1.06, shadow_tint: Vec3::new(0.97, 0.98, 1.04), light_tint: Vec3::new(1.0, 1.0, 1.0), glow_strength: 0.26, glow_threshold: 1.3, ..Grading::PLAIN },
        ..ArenaDescription::PLAIN
    },
];

/// A limb that throws a shadow on the floor: start with radius, end.
#[derive(Clone, Copy)]
pub struct ShadowLimb {
    pub start: Vec3,
    pub end: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy)]
struct Shine {
    place: Vec3,
    color: LinearRgba,
    strength: f32,
}

/// An arena on its way from the program file to the graphics card.
struct Delivery {
    arena: usize,
    packing: PicturePacking,
    ground: Handle<WorldAsset>,
    pictures: [PictureOnItsWay; 4],
}

/// Unpacked pictures are large, so only a few are on their way at the same time.
#[derive(Default)]
enum PictureOnItsWay {
    #[default]
    Waiting,
    Unpacking(Handle<Image>),
    Packing(Task<PackedPicture>),
    Here {
        picture: Handle<Image>,
        height_share: f32,
    },
}

#[derive(Resource, Default)]
pub struct ArenaStage {
    pub chosen: usize,
    pub wanted_darkness: f32,
    pub shadow_limbs: [Vec<ShadowLimb>; WARRIOR_COUNT_MAXIMUM],
    shines: Vec<Shine>,
    darkness: f32,
    built: Option<usize>,
    packing: Option<PicturePacking>,
    sun: Vec3,
    sky: Option<(Handle<Image>, f32)>,
    flash: Vec3,
    strongest_shine: Option<Shine>,
    delivery: Option<Delivery>,
    flames: Vec<(Vec3, f32)>,
    clock_seconds: f32,
    flame_debt: f32,
}

impl ArenaStage {
    pub fn shine(&mut self, place: Vec3, color: LinearRgba, strength: f32) {
        self.shines.push(Shine { place, color, strength });
    }

    pub fn arena(&self) -> &'static ArenaDescription {
        &ARENAS[self.built.unwrap_or(self.chosen)]
    }

    /// The direction toward the sun or moon.
    pub fn sun(&self) -> Vec3 {
        self.sun.normalize_or(Vec3::Y)
    }

    /// The painted sky and the part of the picture that holds it.
    pub fn sky(&self) -> Option<&(Handle<Image>, f32)> {
        self.sky.as_ref()
    }

    /// What falls on a fighter from the open sky, and what the ground throws back.
    pub fn light_around(&self) -> (Vec3, Vec3) {
        let Haze { color, .. } = self.arena().haze;
        let sky = color * 0.5 + Vec3::splat(0.3);
        (sky, sky * 0.35 + self.arena().sun_color * 0.05)
    }

    pub fn brightness(&self) -> f32 {
        1.0 - self.darkness
    }

    /// Colour and strength of the brightest power at the moment.
    pub fn flash(&self) -> Vec3 {
        self.flash
    }

    /// Where the brightest light stands and how strong it is, for the edges of the fighters.
    pub fn flash_light(&self) -> (Vec3, LinearRgba) {
        self.strongest_shine.map_or((Vec3::Y, LinearRgba::BLACK), |shine| (shine.place, shine.color * shine.strength))
    }

    pub fn is_ready(&self) -> bool {
        self.built == Some(self.chosen)
    }
}

#[derive(Component)]
struct ArenaGround {
    floor: Handle<FloorMaterial>,
    layers: [Handle<ArenaLayerMaterial>; 3],
}

#[derive(Component)]
struct MistRing {
    share: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<ArenaStage>()
        .add_systems(Startup, hang_mist)
        .add_systems(Update, (order_arena, build_arena, light_arena, blow_weather).chain())
        .add_systems(PostUpdate, light_floor.after(TransformSystems::Propagate))
        .add_observer(paint_ground);
}

fn arena_file(arena: usize, file: &str) -> String {
    format!("battlegrounds/{}/{file}", ARENAS[arena].folder)
}

fn hang_mist(mut commands: Commands, textures: Res<PaintedTextures>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<MistMaterial>>) {
    for (index, (radius, height, share)) in MIST_RINGS.into_iter().enumerate() {
        commands.spawn((
            MistRing { share },
            NoFrustumCulling,
            Mesh3d(meshes.add(Cylinder::new(radius, height).mesh().without_caps().resolution(64))),
            MeshMaterial3d(materials.add(MistMaterial {
                look: MistLook {
                    offset: index as f32 * 7.0,
                    ..default()
                },
                grain: textures.grain.clone(),
            })),
            Transform::from_xyz(0.0, height * 0.32 - 0.5, 0.0),
        ));
    }
}

/// A graphics card reads packed pictures for free; a computer without one would unpack them again for every point it draws.
pub fn packing_for(level: QualityLevel, device: Option<&RenderDevice>, graphics_card: Option<&RenderAdapterInfo>) -> PicturePacking {
    let has_graphics_card = graphics_card.is_some_and(|card| card.device_type != DeviceType::Cpu);
    let is_compact = device.is_some_and(|device| device.features().contains(WgpuFeatures::TEXTURE_COMPRESSION_BC))
        && (has_graphics_card || cfg!(feature = "rehearsal") && std::env::var("REHEARSAL_PACKED").is_ok());
    PicturePacking {
        is_compact,
        is_half_size: level.is_simple() || (!is_compact && level != QualityLevel::High),
        sharpness_on_slopes: match level {
            _ if !has_graphics_card => 1,
            QualityLevel::Low => 2,
            QualityLevel::Medium => 4,
            QualityLevel::High => 8,
        },
    }
}

fn order_arena(mut stage: ResMut<ArenaStage>, assets: Res<AssetServer>, quality: Res<PictureQuality>, device: Option<Res<RenderDevice>>, graphics_card: Option<Res<RenderAdapterInfo>>) {
    let packing = packing_for(quality.level, device.as_deref(), graphics_card.as_deref());
    let is_coming = stage.delivery.as_ref().is_some_and(|delivery| delivery.arena == stage.chosen && delivery.packing == packing);
    if stage.built == Some(stage.chosen) && stage.packing == Some(packing) {
        stage.delivery = None;
    } else if !is_coming {
        let arena = stage.chosen;
        let ground = GltfAssetLabel::Scene(0).from_asset(bundled_path(&arena_file(arena, "ground.glb")));
        stage.delivery = Some(Delivery {
            arena,
            packing,
            ground: assets
                .load_builder()
                .with_settings(|settings: &mut GltfLoaderSettings| {
                    settings.load_meshes = RenderAssetUsages::RENDER_WORLD;
                    settings.mesh_compression = Some(packed_mesh_parts());
                })
                .load(ground),
            pictures: default(),
        });
    }
}

fn place_in(entry: &Value) -> Vec3 {
    Vec3::from_array([0, 1, 2].map(|index| entry[index].as_f64().unwrap_or_default() as f32))
}

fn build_arena(
    mut commands: Commands,
    mut stage: ResMut<ArenaStage>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut layers: ResMut<Assets<ArenaLayerMaterial>>,
    mut floors: ResMut<Assets<FloorMaterial>>,
    textures: Res<PaintedTextures>,
    old_grounds: Query<Entity, With<ArenaGround>>,
) {
    let Some(delivery) = &mut stage.delivery else { return };
    let (arena, packing) = (delivery.arena, delivery.packing);
    let count_on_their_way = delivery.pictures.iter().filter(|picture| matches!(picture, PictureOnItsWay::Unpacking(_) | PictureOnItsWay::Packing(_))).count();
    let mut free_places = PICTURES_ON_THEIR_WAY_MAXIMUM - count_on_their_way;
    for (picture, name) in delivery.pictures.iter_mut().zip(PICTURES) {
        match picture {
            PictureOnItsWay::Waiting if free_places > 0 => {
                free_places -= 1;
                *picture = PictureOnItsWay::Unpacking(assets.load(bundled_path(&arena_file(arena, &format!("{name}.webp")))));
            }
            PictureOnItsWay::Unpacking(handle) => {
                if let Some(unpacked) = images.remove(&*handle) {
                    *picture = PictureOnItsWay::Packing(AsyncComputeTaskPool::get().spawn(async move { packed_picture(unpacked, packing) }));
                }
            }
            PictureOnItsWay::Packing(task) => {
                if let Some(packed) = block_on(poll_once(task)) {
                    *picture = PictureOnItsWay::Here {
                        picture: images.add(packed.picture),
                        height_share: packed.height_share,
                    };
                }
            }
            _ => {}
        }
    }
    let mut arrived = delivery.pictures.iter().filter_map(|picture| match picture {
        PictureOnItsWay::Here { picture, height_share } => Some((picture.clone(), *height_share)),
        _ => None,
    });
    let (Some((floor, _)), Some(near), Some(far), Some(sky)) = (arrived.next(), arrived.next(), arrived.next(), arrived.next()) else { return };
    if !assets.is_loaded_with_dependencies(&delivery.ground) {
        return;
    }
    let (index, ground) = (delivery.arena, delivery.ground.clone());
    let arena = &ARENAS[index];
    let layout: Value = serde_json::from_slice(bundled_bytes(&arena_file(index, "layout.json"))).expect("arena layout is valid");
    for old_ground in &old_grounds {
        commands.entity(old_ground).despawn();
    }
    let sun = place_in(&layout["sun"]).normalize_or(Vec3::Y);
    let (sky_picture, sky_height_share) = sky.clone();
    let mut layer = |(picture, height_share): (Handle<Image>, f32), alpha_mode: AlphaMode, look: LayerLook| {
        layers.add(ArenaLayerMaterial {
            look: LayerLook {
                haze_color: arena.haze.color,
                light: 1.0,
                highlight_boost: arena.highlight_boost,
                height_share,
                ..look
            },
            picture,
            grain: textures.grain.clone(),
            alpha_mode,
        })
    };
    let near_look = LayerLook {
        haze: arena.haze.near,
        cover: 1.0,
        haze_start: 12.0,
        haze_depth: 22.0,
        haze_height: 7.0,
        liquid: arena.liquid,
        ..default()
    };
    let far_look = LayerLook {
        haze: arena.haze.far,
        cover: 0.9,
        haze_start: 30.0,
        haze_depth: 120.0,
        haze_height: 45.0,
        liquid: arena.liquid,
        ..default()
    };
    let sky_look = LayerLook {
        haze_depth: 1.0,
        haze_height: 1.0,
        ..default()
    };
    commands.spawn((
        ArenaGround {
            floor: floors.add(FloorMaterial {
                look: FloorLook {
                    sun,
                    brightness: FLOOR_BRIGHTNESS,
                    sun_color: arena.sun_color.normalize_or(Vec3::ONE) * 1.7,
                    shadow_strength: arena.shadow_strength,
                    light_count: 0,
                    wetness: arena.wetness,
                    ripples: if arena.has_rain { 1.0 } else { 0.0 },
                    sky_height_share,
                    warriors: [Vec4::ZERO; WARRIOR_COUNT_MAXIMUM],
                    limb_starts: [Vec4::ZERO; LIMB_COUNT_MAXIMUM],
                    limb_ends: [Vec4::ZERO; LIMB_COUNT_MAXIMUM],
                    light_places: [Vec4::ZERO; FLOOR_LIGHT_COUNT_MAXIMUM],
                    light_colors: [Vec4::ZERO; FLOOR_LIGHT_COUNT_MAXIMUM],
                },
                picture: floor,
                grain: textures.grain.clone(),
                sky: sky_picture.clone(),
            }),
            layers: [
                layer(near, AlphaMode::AlphaToCoverage, near_look),
                layer(far, AlphaMode::Opaque, far_look),
                layer(sky, AlphaMode::Opaque, sky_look),
            ],
        },
        WorldAssetRoot(ground),
        Transform::default(),
    ));
    let listed = |key: &str| layout[key].as_array().into_iter().flatten();
    let amount = |entry: &Value, index: usize| entry[index].as_f64().unwrap_or_default() as f32;
    let flames = listed("flames").map(|flame| (place_in(flame), amount(flame, 3))).collect();
    stage.flames = flames;
    stage.built = Some(index);
    stage.packing = Some(packing);
    stage.sun = sun;
    stage.sky = Some((sky_picture, sky_height_share));
    stage.delivery = None;
}

fn paint_ground(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    grounds: Query<&ArenaGround>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    drawn: Query<(), With<Mesh3d>>,
) {
    let Ok(ground) = grounds.get(ready.entity) else { return };
    for part in children.iter_descendants(ready.entity).filter(|entity| drawn.contains(*entity)) {
        let layer = std::iter::once(part)
            .chain(parents.iter_ancestors(part))
            .filter_map(|entity| names.get(entity).ok())
            .find_map(|name| PICTURES.iter().position(|picture| name.as_str() == *picture));
        let mut part = commands.entity(part);
        part.remove::<MeshMaterial3d<StandardMaterial>>();
        match layer {
            Some(0) => part.insert(MeshMaterial3d(ground.floor.clone())),
            Some(index) => part.insert(MeshMaterial3d(ground.layers[index - 1].clone())),
            None => part.insert(Visibility::Hidden),
        };
    }
}

fn light_arena(
    time: Res<Time>,
    mut stage: ResMut<ArenaStage>,
    mut layers: ResMut<Assets<ArenaLayerMaterial>>,
    mut mists: ResMut<Assets<MistMaterial>>,
    mist_rings: Query<(&MistRing, &MeshMaterial3d<MistMaterial>)>,
    grounds: Query<&ArenaGround>,
) {
    let blend = 1.0 - (-DARKENING_PER_SECOND * time.delta_secs()).exp();
    stage.darkness += (stage.wanted_darkness - stage.darkness) * blend;
    let brightness = 1.0 - stage.darkness;
    for handle in grounds.iter().flat_map(|ground| &ground.layers) {
        if let Some(mut material) = layers.get_mut(handle) {
            material.look.light = brightness;
        }
    }
    let mist = ARENAS[stage.built.unwrap_or_default()].mist;
    for (ring, handle) in &mist_rings {
        if let Some(mut material) = mists.get_mut(&handle.0) {
            material.look.color = LinearRgba::new(mist.red * brightness, mist.green * brightness, mist.blue * brightness, mist.alpha * ring.share);
        }
    }
}

fn blow_weather(time: Res<Time>, quality: Res<PictureQuality>, mut stage: ResMut<ArenaStage>, mut canvas: ResMut<Canvas>, mut particles: ResMut<Particles>) {
    let seconds = time.delta_secs();
    stage.clock_seconds += seconds;
    let clock = stage.clock_seconds;
    let Some(built) = stage.built else { return };
    let Weather {
        color,
        size,
        count,
        drift,
        sway,
        sprite,
        glows,
    } = &ARENAS[built].weather;
    let count = if quality.level.is_simple() { count / 2 } else { *count };
    let ahead = canvas.up.cross(canvas.right) * WEATHER_AHEAD;
    let corner = Vec3::new(canvas.eye.x + ahead.x, 0.0, canvas.eye.z + ahead.z) - Vec3::new(WEATHER_ROOM.x, 0.0, WEATHER_ROOM.z) / 2.0;
    for index in 0..count {
        let seed = Vec3::new(0.7549, 0.5698, 0.3247) * index as f32;
        let seed = seed - seed.floor();
        let drifted = seed * WEATHER_ROOM + *drift * clock * (0.6 + seed.y * 0.8) - corner;
        let mut place = corner + drifted - (drifted / WEATHER_ROOM).floor() * WEATHER_ROOM;
        place.x += (clock * (0.8 + seed.z) + seed.x * 40.0).sin() * sway;
        place.z += (clock * (0.6 + seed.x) + seed.y * 40.0).cos() * sway;
        let nearness = (place.distance(canvas.eye) - 1.0).clamp(0.0, 1.0);
        let fade = (place.y / 0.5).clamp(0.0, 1.0) * ((6.5 - place.y) / 1.5).clamp(0.0, 1.0) * nearness;
        let shade = if *glows { light(*color, fade) } else { paint(*color, fade * 0.85) };
        let radius = size * (0.6 + seed.z * 0.9);
        if ARENAS[built].has_rain {
            canvas.streak(place - *drift * 0.035, place, radius * 0.7, shade);
        } else {
            canvas.sprite(*sprite, place, radius * SPRITE_GROWTH, seed.x * 40.0 + clock * (seed.z - 0.5) * 3.0, shade);
        }
    }
    stage.flame_debt += seconds * 40.0;
    let puffs = stage.flame_debt.floor();
    stage.flame_debt -= puffs;
    for (place, size) in &stage.flames {
        for _ in 0..puffs as usize {
            particles.flame(*place, FIRE, 0.3 * size, 1);
        }
    }
}

fn light_floor(mut stage: ResMut<ArenaStage>, quality: Res<PictureQuality>, mut floors: ResMut<Assets<FloorMaterial>>, grounds: Query<&ArenaGround>) {
    let mut shines = std::mem::take(&mut stage.shines);
    shines.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    shines.truncate(FLOOR_LIGHT_COUNT_MAXIMUM);
    stage.strongest_shine = shines.first().copied();
    let flash = shines.first().map_or(Vec3::ZERO, |shine| shine.color.to_vec3() * shine.strength);
    stage.flash = stage.flash * FLASH_FADING + flash * (1.0 - FLASH_FADING);
    let limbs_of_warriors = std::mem::take(&mut stage.shadow_limbs);
    let Some(mut floor) = grounds.iter().next().and_then(|ground| floors.get_mut(&ground.floor)) else {
        return;
    };
    let look = &mut floor.look;
    look.brightness = FLOOR_BRIGHTNESS * (1.0 - stage.darkness);
    look.wetness = if quality.level.is_simple() { 0.0 } else { stage.arena().wetness };
    look.light_count = shines.len() as u32;
    for (warrior, limbs) in limbs_of_warriors.iter().enumerate() {
        let count = limbs.len().min(LIMBS_PER_WARRIOR);
        let middle = limbs.iter().take(count).map(|limb| (limb.start + limb.end) / 2.0).sum::<Vec3>() / count.max(1) as f32;
        look.warriors[warrior] = middle.extend(count as f32);
        for (index, limb) in limbs.iter().take(count).enumerate() {
            look.limb_starts[warrior * LIMBS_PER_WARRIOR + index] = limb.start.extend(limb.radius);
            look.limb_ends[warrior * LIMBS_PER_WARRIOR + index] = limb.end.extend(0.0);
        }
    }
    for (index, shine) in shines.iter().enumerate() {
        look.light_places[index] = shine.place.extend(shine.strength);
        look.light_colors[index] = shine.color.to_vec4();
    }
}
