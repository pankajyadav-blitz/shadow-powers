use crate::bundled_assets::{bundled_bytes, bundled_path};
use crate::canvas::{Canvas, light, paint};
use crate::looks::{ArenaLayerMaterial, FLOOR_LIGHT_COUNT_MAXIMUM, FloorLook, FloorMaterial, LIMB_COUNT_MAXIMUM, LayerLook, MistLook, MistMaterial};
use crate::particles::Particles;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use serde_json::Value;

const FLOOR_FRONT: f32 = 2.3;
const FLOOR_BACK: f32 = -2.6;
const FLOOR_HALF_LENGTH: f32 = 8.2;
const WALL_DEPTH: f32 = 2.0;
const FLOOR_BRIGHTNESS: f32 = 0.92;
const DARKENING_PER_SECOND: f32 = 7.0;
const FIRE: LinearRgba = LinearRgba::rgb(1.0, 0.2, 0.02);
const LAYERS: [&str; 3] = ["near", "middle", "back"];

struct Weather {
    color: LinearRgba,
    size: f32,
    count: u32,
    drift: Vec3,
    sway: f32,
    glows: bool,
}

pub struct ArenaDescription {
    pub name: &'static str,
    folder: &'static str,
    weather: Weather,
    sun: Vec3,
    mist: LinearRgba,
    shadow_strength: f32,
    highlight_boost: f32,
}

const fn weather(red: f32, green: f32, blue: f32, size: f32, count: u32, drift: Vec3, sway: f32, glows: bool) -> Weather {
    Weather {
        color: LinearRgba::rgb(red, green, blue),
        size,
        count,
        drift,
        sway,
        glows,
    }
}

pub static ARENAS: [ArenaDescription; 6] = [
    ArenaDescription {
        name: "Blood moon temple",
        folder: "blood_moon_temple",
        weather: weather(0.68, 0.018, 0.004, 0.028, 170, Vec3::new(-0.5, -0.42, 0.1), 0.35, false),
        sun: Vec3::new(1.2, 4.4, -6.0),
        mist: LinearRgba::new(0.74, 0.1, 0.023, 0.3),
        shadow_strength: 0.62,
        highlight_boost: 0.6,
    },
    ArenaDescription {
        name: "Volcano fortress",
        folder: "volcano_fortress",
        weather: weather(2.6, 0.5, 0.05, 0.015, 240, Vec3::new(0.35, 0.8, 0.0), 0.25, true),
        sun: Vec3::new(0.4, 4.8, -6.0),
        mist: LinearRgba::new(0.67, 0.07, 0.007, 0.26),
        shadow_strength: 0.6,
        highlight_boost: 0.6,
    },
    ArenaDescription {
        name: "Moonlit snow temple",
        folder: "moonlit_snow_temple",
        weather: weather(0.71, 0.84, 1.0, 0.019, 380, Vec3::new(-0.4, -0.75, 0.0), 0.3, false),
        sun: Vec3::new(-1.6, 4.6, -6.0),
        mist: LinearRgba::new(0.21, 0.43, 0.79, 0.34),
        shadow_strength: 0.62,
        highlight_boost: 0.15,
    },
    ArenaDescription {
        name: "Himalaya sunrise",
        folder: "himalaya_sunrise",
        weather: weather(1.0, 0.79, 0.67, 0.017, 220, Vec3::new(-0.6, -0.5, 0.0), 0.35, false),
        sun: Vec3::new(-5.0, 4.4, -3.2),
        mist: LinearRgba::new(0.87, 0.46, 0.33, 0.34),
        shadow_strength: 0.5,
        highlight_boost: -0.14,
    },
    ArenaDescription {
        name: "Mountain sea coast",
        folder: "mountain_sea_coast",
        weather: weather(0.74, 0.89, 0.82, 0.013, 240, Vec3::new(0.7, 0.12, 0.2), 0.4, false),
        sun: Vec3::new(-1.6, 4.4, -6.0),
        mist: LinearRgba::new(0.33, 0.58, 0.5, 0.3),
        shadow_strength: 0.55,
        highlight_boost: -0.14,
    },
    ArenaDescription {
        name: "Haryana battlefield",
        folder: "haryana_battlefield",
        weather: weather(1.4, 0.8, 0.18, 0.014, 200, Vec3::new(0.45, 0.06, 0.0), 0.3, true),
        sun: Vec3::new(0.5, 4.4, -6.0),
        mist: LinearRgba::new(0.89, 0.36, 0.045, 0.24),
        shadow_strength: 0.6,
        highlight_boost: -0.1,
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

#[derive(Resource, Default)]
pub struct ArenaStage {
    pub chosen: usize,
    pub wanted_darkness: f32,
    pub shadow_limbs: Vec<ShadowLimb>,
    shines: Vec<Shine>,
    darkness: f32,
    built: Option<usize>,
    flames: Vec<(Vec3, f32)>,
    clock_seconds: f32,
    flame_debt: f32,
}

impl ArenaStage {
    pub fn shine(&mut self, place: Vec3, color: LinearRgba, strength: f32) {
        self.shines.push(Shine { place, color, strength });
    }
}

#[derive(Component)]
struct ArenaPart;

#[derive(Component)]
struct MistPlane {
    share: f32,
}

#[derive(Resource)]
pub struct ArenaPictures(pub Vec<Handle<Image>>);

pub fn plugin(app: &mut App) {
    app.init_resource::<ArenaStage>()
        .add_systems(Startup, (hang_mist, load_pictures))
        .add_systems(Update, (build_arena, light_arena, blow_weather).chain())
        .add_systems(PostUpdate, light_floor.after(TransformSystems::Propagate));
}

fn picture_path(folder: &str, layer: &str) -> String {
    bundled_path(&format!("arenas/{folder}/{layer}.webp"))
}

fn load_pictures(mut commands: Commands, assets: Res<AssetServer>) {
    let pictures = ARENAS
        .iter()
        .flat_map(|arena| ["floor", "near", "middle", "back"].map(|layer| assets.load(picture_path(arena.folder, layer))))
        .collect();
    commands.insert_resource(ArenaPictures(pictures));
}

fn hang_mist(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<MistMaterial>>) {
    for (index, (depth, width, height, share)) in [(-3.2, 26.0, 1.5, 0.75), (-9.0, 44.0, 3.0, 1.0)].into_iter().enumerate() {
        commands.spawn((
            MistPlane { share },
            Mesh3d(meshes.add(Rectangle::new(width, height))),
            MeshMaterial3d(materials.add(MistMaterial {
                look: MistLook {
                    offset: index as f32 * 7.0,
                    ..default()
                },
            })),
            Transform::from_xyz(0.0, height * 0.32 - 0.25, depth),
        ));
    }
}

fn number(layout: &Value, path: &[&str]) -> f32 {
    path.iter().fold(layout, |value, key| &value[*key]).as_f64().unwrap_or_default() as f32
}

fn build_arena(
    mut commands: Commands,
    mut stage: ResMut<ArenaStage>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut layers: ResMut<Assets<ArenaLayerMaterial>>,
    mut floors: ResMut<Assets<FloorMaterial>>,
    old_parts: Query<Entity, With<ArenaPart>>,
) {
    if stage.built == Some(stage.chosen) {
        return;
    }
    stage.built = Some(stage.chosen);
    for part in &old_parts {
        commands.entity(part).despawn();
    }
    let arena = &ARENAS[stage.chosen];
    let layout: Value = serde_json::from_slice(bundled_bytes(&format!("arenas/{}/layout.json", arena.folder))).expect("arena layout is valid");
    let eye_distance = -layout["eye"][1].as_f64().unwrap_or(-6.5) as f32;
    let eye_height = layout["eye"][2].as_f64().unwrap_or(1.25) as f32;
    let picture = |layer: &str| assets.load(picture_path(arena.folder, layer));

    for layer in LAYERS {
        let [depth, reach, low, high] = ["depth", "reach", "low", "high"].map(|key| number(&layout, &["layers", layer, key]));
        let distance = depth + eye_distance;
        commands.spawn((
            ArenaPart,
            NoFrustumCulling,
            Mesh3d(meshes.add(Rectangle::new(2.0 * reach * distance, (high - low) * distance))),
            MeshMaterial3d(layers.add(ArenaLayerMaterial {
                look: LayerLook {
                    light: 1.0,
                    highlight_boost: arena.highlight_boost,
                    ..default()
                },
                picture: picture(layer),
                alpha_mode: if layer == "back" { AlphaMode::Opaque } else { AlphaMode::Blend },
            })),
            Transform::from_xyz(0.0, eye_height + (high + low) / 2.0 * distance, -depth),
        ));
    }

    let [reach, low, high] = ["reach", "low", "high"].map(|key| number(&layout, &["layers", "floor", key]));
    let floor = floors.add(FloorMaterial {
        look: FloorLook {
            eye: Vec4::new(eye_distance, eye_height, reach, 0.0),
            picture_range: Vec4::new(low, high, FLOOR_BRIGHTNESS, arena.shadow_strength),
            sun: arena.sun.normalize().extend(0.0),
            counts: Vec4::ZERO,
            limb_starts: [Vec4::ZERO; LIMB_COUNT_MAXIMUM],
            limb_ends: [Vec4::ZERO; LIMB_COUNT_MAXIMUM],
            light_places: [Vec4::ZERO; FLOOR_LIGHT_COUNT_MAXIMUM],
            light_colors: [Vec4::ZERO; FLOOR_LIGHT_COUNT_MAXIMUM],
        },
        picture: picture("floor"),
    });
    let top = Plane3d::default().mesh().size(FLOOR_HALF_LENGTH * 2.0, FLOOR_FRONT - FLOOR_BACK);
    commands.spawn((
        ArenaPart,
        Mesh3d(meshes.add(top)),
        MeshMaterial3d(floor.clone()),
        Transform::from_xyz(0.0, 0.0, (FLOOR_FRONT + FLOOR_BACK) / 2.0),
    ));
    commands.spawn((
        ArenaPart,
        Mesh3d(meshes.add(Rectangle::new(FLOOR_HALF_LENGTH * 2.0, WALL_DEPTH))),
        MeshMaterial3d(floor),
        Transform::from_xyz(0.0, -WALL_DEPTH / 2.0, FLOOR_FRONT),
    ));

    stage.flames = layout["flames"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|flame| {
            let [x, y, z, size] = [0, 1, 2, 3].map(|index| flame[index].as_f64().unwrap_or_default() as f32);
            (Vec3::new(x, z, -y), size)
        })
        .collect();
}

fn light_arena(
    time: Res<Time>,
    mut stage: ResMut<ArenaStage>,
    mut layers: ResMut<Assets<ArenaLayerMaterial>>,
    mut mists: ResMut<Assets<MistMaterial>>,
    mist_planes: Query<(&MistPlane, &MeshMaterial3d<MistMaterial>)>,
    layer_planes: Query<&MeshMaterial3d<ArenaLayerMaterial>>,
) {
    let blend = 1.0 - (-DARKENING_PER_SECOND * time.delta_secs()).exp();
    stage.darkness += (stage.wanted_darkness - stage.darkness) * blend;
    let brightness = 1.0 - stage.darkness;
    for handle in &layer_planes {
        if let Some(mut material) = layers.get_mut(&handle.0) {
            material.look.light = brightness;
        }
    }
    let mist = ARENAS[stage.chosen].mist;
    for (plane, handle) in &mist_planes {
        if let Some(mut material) = mists.get_mut(&handle.0) {
            material.look.color = LinearRgba::new(mist.red * brightness, mist.green * brightness, mist.blue * brightness, mist.alpha * plane.share);
        }
    }
}

fn blow_weather(time: Res<Time>, mut stage: ResMut<ArenaStage>, mut canvas: ResMut<Canvas>, mut particles: ResMut<Particles>) {
    let seconds = time.delta_secs();
    stage.clock_seconds += seconds;
    let clock = stage.clock_seconds;
    let Weather {
        color,
        size,
        count,
        drift,
        sway,
        glows,
    } = &ARENAS[stage.chosen].weather;
    let room = Vec3::new(18.0, 6.5, 11.0);
    for index in 0..*count {
        let seed = Vec3::new(0.7549, 0.5698, 0.3247) * index as f32;
        let seed = seed - seed.floor();
        let mut place = seed * room + *drift * clock * (0.6 + seed.y * 0.8);
        place = place - (place / room).floor() * room - Vec3::new(9.0, 0.0, 8.5);
        place.x += (clock * (0.8 + seed.z) + seed.x * 40.0).sin() * sway;
        place.z += (clock * (0.6 + seed.x) + seed.y * 40.0).cos() * sway * 0.6;
        let fade = (place.y / 0.5).clamp(0.0, 1.0) * ((6.5 - place.y) / 1.5).clamp(0.0, 1.0);
        let shade = if *glows { light(*color, fade) } else { paint(*color, fade * 0.85) };
        canvas.disc(place, size * (0.6 + seed.z * 0.9), shade);
    }
    stage.flame_debt += seconds * 55.0;
    let puffs = stage.flame_debt.floor();
    stage.flame_debt -= puffs;
    for (place, size) in &stage.flames {
        for _ in 0..puffs as usize {
            particles.flame(*place, FIRE, 0.3 * size, 1);
        }
    }
}

fn light_floor(mut stage: ResMut<ArenaStage>, mut floors: ResMut<Assets<FloorMaterial>>, floor_parts: Query<&MeshMaterial3d<FloorMaterial>>) {
    let mut shines = std::mem::take(&mut stage.shines);
    shines.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    shines.truncate(FLOOR_LIGHT_COUNT_MAXIMUM);
    let limbs = std::mem::take(&mut stage.shadow_limbs);
    let Some(mut floor) = floor_parts.iter().next().and_then(|handle| floors.get_mut(&handle.0)) else {
        return;
    };
    let look = &mut floor.look;
    look.picture_range.z = FLOOR_BRIGHTNESS * (1.0 - stage.darkness);
    look.counts = Vec4::new(limbs.len().min(LIMB_COUNT_MAXIMUM) as f32, shines.len() as f32, 0.0, 0.0);
    for (index, limb) in limbs.iter().take(LIMB_COUNT_MAXIMUM).enumerate() {
        look.limb_starts[index] = limb.start.extend(limb.radius);
        look.limb_ends[index] = limb.end.extend(0.0);
    }
    for (index, shine) in shines.iter().enumerate() {
        look.light_places[index] = shine.place.extend(shine.strength);
        look.light_colors[index] = shine.color.to_vec4();
    }
}
