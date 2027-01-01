use crate::bundled_assets::{bundled_bytes, bundled_path};
use crate::canvas::{Canvas, light, paint};
use crate::looks::{
    ArenaLayerMaterial, FLOOR_LIGHT_COUNT_MAXIMUM, FloorLook, FloorMaterial, LIMB_COUNT_MAXIMUM, LIMBS_PER_WARRIOR, LayerLook, MistLook, MistMaterial, WARRIOR_COUNT_MAXIMUM,
};
use crate::particles::Particles;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfAssetLabel;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::world_serialization::{WorldAsset, WorldAssetRoot, WorldInstanceReady};
use serde_json::Value;

const FLOOR_BRIGHTNESS: f32 = 0.95;
const DARKENING_PER_SECOND: f32 = 7.0;
const FIRE: LinearRgba = LinearRgba::rgb(1.0, 0.2, 0.02);
const PICTURES: [&str; 4] = ["floor", "near", "far", "sky"];
const WEATHER_ROOM: Vec3 = Vec3::new(20.0, 6.5, 20.0);
const WEATHER_AHEAD: f32 = 7.0;
/// Radius, height and thickness of the mist rings around the platform.
const MIST_RINGS: [(f32, f32, f32); 2] = [(13.0, 1.5, 0.6), (21.0, 3.2, 1.0)];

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

pub static ARENAS: [ArenaDescription; 12] = [
    ArenaDescription {
        name: "Blood moon temple",
        folder: "blood_moon_temple",
        weather: weather(0.68, 0.018, 0.004, 0.028, 170, Vec3::new(-0.5, -0.42, 0.1), 0.35, false),
        mist: LinearRgba::new(0.74, 0.1, 0.023, 0.3),
        shadow_strength: 0.62,
        highlight_boost: 0.6,
    },
    ArenaDescription {
        name: "Volcano fortress",
        folder: "volcano_fortress",
        weather: weather(2.6, 0.5, 0.05, 0.015, 240, Vec3::new(0.35, 0.8, 0.0), 0.25, true),
        mist: LinearRgba::new(0.67, 0.07, 0.007, 0.26),
        shadow_strength: 0.6,
        highlight_boost: 0.6,
    },
    ArenaDescription {
        name: "Moonlit snow temple",
        folder: "moonlit_snow_temple",
        weather: weather(0.71, 0.84, 1.0, 0.019, 380, Vec3::new(-0.4, -0.75, 0.0), 0.3, false),
        mist: LinearRgba::new(0.21, 0.43, 0.79, 0.34),
        shadow_strength: 0.62,
        highlight_boost: 0.15,
    },
    ArenaDescription {
        name: "Himalaya sunrise",
        folder: "himalaya_sunrise",
        weather: weather(1.0, 0.79, 0.67, 0.017, 220, Vec3::new(-0.6, -0.5, 0.0), 0.35, false),
        mist: LinearRgba::new(0.87, 0.46, 0.33, 0.34),
        shadow_strength: 0.5,
        highlight_boost: -0.14,
    },
    ArenaDescription {
        name: "Mountain sea coast",
        folder: "mountain_sea_coast",
        weather: weather(0.74, 0.89, 0.82, 0.013, 240, Vec3::new(0.7, 0.12, 0.2), 0.4, false),
        mist: LinearRgba::new(0.33, 0.58, 0.5, 0.3),
        shadow_strength: 0.55,
        highlight_boost: -0.14,
    },
    ArenaDescription {
        name: "Haryana battlefield",
        folder: "haryana_battlefield",
        weather: weather(1.4, 0.8, 0.18, 0.014, 200, Vec3::new(0.45, 0.06, 0.0), 0.3, true),
        mist: LinearRgba::new(0.89, 0.36, 0.045, 0.24),
        shadow_strength: 0.6,
        highlight_boost: -0.1,
    },
    ArenaDescription {
        name: "Rajasthan desert fort",
        folder: "rajasthan_desert_fort",
        weather: weather(1.0, 0.62, 0.3, 0.012, 260, Vec3::new(0.95, 0.03, 0.15), 0.3, false),
        mist: LinearRgba::new(0.86, 0.44, 0.22, 0.2),
        shadow_strength: 0.58,
        highlight_boost: -0.1,
    },
    ArenaDescription {
        name: "Jungle temple",
        folder: "jungle_temple",
        weather: weather(1.1, 1.7, 0.25, 0.016, 130, Vec3::new(0.12, 0.05, 0.08), 0.6, true),
        mist: LinearRgba::new(0.15, 0.33, 0.215, 0.3),
        shadow_strength: 0.6,
        highlight_boost: 0.1,
    },
    ArenaDescription {
        name: "Storm monastery",
        folder: "storm_monastery",
        weather: weather(0.5, 0.52, 0.85, 0.009, 420, Vec3::new(-0.9, -5.5, 0.2), 0.04, false),
        mist: LinearRgba::new(0.15, 0.125, 0.4, 0.34),
        shadow_strength: 0.62,
        highlight_boost: 0.3,
    },
    ArenaDescription {
        name: "Varanasi ghats",
        folder: "varanasi_ghats",
        weather: weather(1.7, 0.62, 0.1, 0.013, 150, Vec3::new(0.14, 0.16, 0.05), 0.5, true),
        mist: LinearRgba::new(0.38, 0.21, 0.36, 0.22),
        shadow_strength: 0.58,
        highlight_boost: 0.0,
    },
    ArenaDescription {
        name: "Bamboo forest",
        folder: "bamboo_forest",
        weather: weather(0.5, 0.48, 0.1, 0.026, 130, Vec3::new(-0.35, -0.4, 0.12), 0.55, false),
        mist: LinearRgba::new(0.47, 0.54, 0.29, 0.28),
        shadow_strength: 0.52,
        highlight_boost: -0.12,
    },
    ArenaDescription {
        name: "Crystal cave",
        folder: "crystal_cave",
        weather: weather(0.3, 1.5, 1.9, 0.014, 170, Vec3::new(0.06, 0.1, 0.05), 0.5, true),
        mist: LinearRgba::new(0.07, 0.3, 0.38, 0.26),
        shadow_strength: 0.58,
        highlight_boost: 0.1,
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
    ground: Handle<WorldAsset>,
    pictures: [Handle<Image>; 4],
    shrinking: [Option<Task<Image>>; 4],
    finished: [Option<Handle<Image>>; 4],
}

#[derive(Resource, Default)]
pub struct ArenaStage {
    pub chosen: usize,
    pub wanted_darkness: f32,
    pub shadow_limbs: [Vec<ShadowLimb>; WARRIOR_COUNT_MAXIMUM],
    shines: Vec<Shine>,
    darkness: f32,
    built: Option<usize>,
    delivery: Option<Delivery>,
    flames: Vec<(Vec3, f32)>,
    clock_seconds: f32,
    flame_debt: f32,
}

impl ArenaStage {
    pub fn shine(&mut self, place: Vec3, color: LinearRgba, strength: f32) {
        self.shines.push(Shine { place, color, strength });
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

fn hang_mist(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<MistMaterial>>) {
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
            })),
            Transform::from_xyz(0.0, height * 0.32 - 0.5, 0.0),
        ));
    }
}

fn order_arena(mut stage: ResMut<ArenaStage>, assets: Res<AssetServer>) {
    let is_coming = stage.delivery.as_ref().is_some_and(|delivery| delivery.arena == stage.chosen);
    if stage.built == Some(stage.chosen) {
        stage.delivery = None;
    } else if !is_coming {
        let arena = stage.chosen;
        stage.delivery = Some(Delivery {
            arena,
            ground: assets.load(GltfAssetLabel::Scene(0).from_asset(bundled_path(&arena_file(arena, "ground.glb")))),
            pictures: PICTURES.map(|picture| assets.load(bundled_path(&arena_file(arena, &format!("{picture}.webp"))))),
            shrinking: default(),
            finished: default(),
        });
    }
}

/// Adds the smaller copies of a picture that keep distant ground from flickering.
fn with_smaller_copies(picture: &Image) -> Image {
    let (mut width, mut height) = (picture.width() as usize, picture.height() as usize);
    let mut pixels = picture.data.clone().unwrap_or_default();
    let mut finished = picture.clone();
    let mut start = 0;
    let mut copies = 1;
    while width > 1 || height > 1 {
        let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
        let end = start + width * height * 4;
        let mut smaller = Vec::with_capacity(half_width * half_height * 4);
        for row in 0..half_height {
            let [upper, lower] = [row * 2, (row * 2 + 1).min(height - 1)].map(|row| &pixels[start + row * width * 4..start + (row + 1) * width * 4]);
            for column in 0..half_width {
                let (left, right) = (column * 8, (column * 2 + 1).min(width - 1) * 4);
                for channel in 0..4 {
                    let sum = [upper[left + channel], upper[right + channel], lower[left + channel], lower[right + channel]].map(u32::from).iter().sum::<u32>();
                    smaller.push(((sum + 2) / 4) as u8);
                }
            }
        }
        pixels.extend(smaller);
        (start, width, height) = (end, half_width, half_height);
        copies += 1;
    }
    finished.data = Some(pixels);
    finished.texture_descriptor.mip_level_count = copies;
    finished.asset_usage = RenderAssetUsages::RENDER_WORLD;
    finished.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    finished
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
    old_grounds: Query<Entity, With<ArenaGround>>,
) {
    let Some(delivery) = &mut stage.delivery else { return };
    for index in 0..PICTURES.len() {
        if delivery.finished[index].is_some() {
            continue;
        }
        if let Some(task) = &mut delivery.shrinking[index] {
            if let Some(picture) = block_on(poll_once(task)) {
                delivery.finished[index] = Some(images.add(picture));
                delivery.shrinking[index] = None;
            }
        } else if let Some(picture) = images.remove(&delivery.pictures[index]) {
            delivery.shrinking[index] = Some(AsyncComputeTaskPool::get().spawn(async move { with_smaller_copies(&picture) }));
        }
    }
    let [Some(floor), Some(near), Some(far), Some(sky)] = delivery.finished.clone() else { return };
    if !assets.is_loaded_with_dependencies(&delivery.ground) {
        return;
    }
    let (index, ground) = (delivery.arena, delivery.ground.clone());
    let arena = &ARENAS[index];
    let layout: Value = serde_json::from_slice(bundled_bytes(&arena_file(index, "layout.json"))).expect("arena layout is valid");
    for old_ground in &old_grounds {
        commands.entity(old_ground).despawn();
    }
    let mut layer = |picture: Handle<Image>, alpha_mode: AlphaMode| {
        layers.add(ArenaLayerMaterial {
            look: LayerLook {
                light: 1.0,
                highlight_boost: arena.highlight_boost,
                ..default()
            },
            picture,
            alpha_mode,
        })
    };
    commands.spawn((
        ArenaGround {
            floor: floors.add(FloorMaterial {
                look: FloorLook {
                    sun: place_in(&layout["sun"]).normalize_or(Vec3::Y),
                    brightness: FLOOR_BRIGHTNESS,
                    shadow_strength: arena.shadow_strength,
                    light_count: 0,
                    warriors: [Vec4::ZERO; WARRIOR_COUNT_MAXIMUM],
                    limb_starts: [Vec4::ZERO; LIMB_COUNT_MAXIMUM],
                    limb_ends: [Vec4::ZERO; LIMB_COUNT_MAXIMUM],
                    light_places: [Vec4::ZERO; FLOOR_LIGHT_COUNT_MAXIMUM],
                    light_colors: [Vec4::ZERO; FLOOR_LIGHT_COUNT_MAXIMUM],
                },
                picture: floor,
            }),
            layers: [
                layer(near, AlphaMode::AlphaToCoverage),
                layer(far, AlphaMode::Opaque),
                layer(sky, AlphaMode::Opaque),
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

fn blow_weather(time: Res<Time>, mut stage: ResMut<ArenaStage>, mut canvas: ResMut<Canvas>, mut particles: ResMut<Particles>) {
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
        glows,
    } = &ARENAS[built].weather;
    let ahead = canvas.up.cross(canvas.right) * WEATHER_AHEAD;
    let corner = Vec3::new(canvas.eye.x + ahead.x, 0.0, canvas.eye.z + ahead.z) - Vec3::new(WEATHER_ROOM.x, 0.0, WEATHER_ROOM.z) / 2.0;
    for index in 0..*count {
        let seed = Vec3::new(0.7549, 0.5698, 0.3247) * index as f32;
        let seed = seed - seed.floor();
        let drifted = seed * WEATHER_ROOM + *drift * clock * (0.6 + seed.y * 0.8) - corner;
        let mut place = corner + drifted - (drifted / WEATHER_ROOM).floor() * WEATHER_ROOM;
        place.x += (clock * (0.8 + seed.z) + seed.x * 40.0).sin() * sway;
        place.z += (clock * (0.6 + seed.x) + seed.y * 40.0).cos() * sway;
        let nearness = (place.distance(canvas.eye) - 1.0).clamp(0.0, 1.0);
        let fade = (place.y / 0.5).clamp(0.0, 1.0) * ((6.5 - place.y) / 1.5).clamp(0.0, 1.0) * nearness;
        let shade = if *glows { light(*color, fade) } else { paint(*color, fade * 0.85) };
        canvas.disc(place, size * (0.6 + seed.z * 0.9), shade);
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

fn light_floor(mut stage: ResMut<ArenaStage>, mut floors: ResMut<Assets<FloorMaterial>>, grounds: Query<&ArenaGround>) {
    let mut shines = std::mem::take(&mut stage.shines);
    shines.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    shines.truncate(FLOOR_LIGHT_COUNT_MAXIMUM);
    let limbs_of_warriors = std::mem::take(&mut stage.shadow_limbs);
    let Some(mut floor) = grounds.iter().next().and_then(|ground| floors.get_mut(&ground.floor)) else {
        return;
    };
    let look = &mut floor.look;
    look.brightness = FLOOR_BRIGHTNESS * (1.0 - stage.darkness);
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn smaller_copies_keep_the_average_colour() {
        let size = Extent3d {
            width: 8,
            height: 4,
            depth_or_array_layers: 1,
        };
        let pixels = (0..8 * 4).flat_map(|index| if index % 2 == 0 { [200, 0, 40, 255] } else { [100, 0, 40, 255] }).collect();
        let picture = Image::new(size, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        let finished = with_smaller_copies(&picture);
        assert_eq!(finished.texture_descriptor.mip_level_count, 4);
        let pixels = finished.data.unwrap();
        assert_eq!(pixels.len(), (8 * 4 + 4 * 2 + 2 + 1) * 4);
        assert_eq!(pixels[pixels.len() - 4..], [150, 0, 40, 255]);
    }
}
