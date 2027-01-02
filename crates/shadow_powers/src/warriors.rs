use crate::arena::{ArenaStage, ShadowLimb};
use crate::bundled_assets::{bundled_bytes, bundled_path};
use crate::canvas::{Canvas, light, paint};
use crate::cast::{describe_fighter, slot_colors, weapon_model};
use crate::figures::{draw_chain_links, draw_whip_lash};
use crate::finishes::Finishes;
use crate::fighter_surfaces::{FighterLight, FighterSurface, Wardrobe, casts_shadows};
use crate::looks::{WARRIOR_COUNT_MAXIMUM, packed_mesh_parts};
use crate::painted_textures::PaintedTextures;
use crate::quality::{PictureQuality, QualityLevel};
use crate::session::{FightRoom, Session};
use crate::sides::{Role, role_of};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{GltfAssetLabel, GltfLoaderSettings, GltfMaterialName};
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster};
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot, WorldInstanceReady};
use fight_core::fighter::FULL_ENERGY_MILLI;
use fight_core::players::are_opponents;
use fight_core::{FightEvent, Fighter, FighterName, FighterState, HitZone, Weapon};
use fight_motion::{FighterView, MoveLibrary, Puppet, PuppetFrame, Skeleton, TRAIL_SECONDS, TrailSample};
use std::collections::HashMap;
use std::sync::Arc;

const TRAIL_STEPS: usize = 6;
const EDGE_LIGHT_STRENGTH: f32 = 0.5;
const FLASH_ON_BODY: f32 = 0.12;
/// The main light keeps only this much of the colour of the arena, so skin and cloth stay natural.
const KEY_COLOR_SHARE: f32 = 0.22;
const KEY_STRENGTH: f32 = 0.95;
/// Seen from the camera: to the side, upward and toward the camera.
const KEY_WAY: Vec3 = Vec3::new(-0.55, 0.75, 0.62);
const KEY_FOLLOWS_PER_SECOND: f32 = 2.5;
const SHADOW_MAP_SIDE: usize = 2048;
const SHADOWS_SEEN_FROM: f32 = 13.0;
const FLASH_SECONDS: f32 = 0.1;
const NUNCHAKU_CORD: LinearRgba = LinearRgba::rgb(0.2, 0.2, 0.21);
const POISONED: LinearRgba = LinearRgba::rgb(0.2, 0.9, 0.05);
const LIMBS: [(&str, &str, f32); 13] = [
    ("Bip01_Head", "Bip01_Neck", 0.12),
    ("Bip01_Neck", "Bip01_Spine1", 0.17),
    ("Bip01_Spine1", "Bip01_Pelvis", 0.16),
    ("Bip01_L_UpperArm", "Bip01_L_Forearm", 0.065),
    ("Bip01_L_Forearm", "Bip01_L_Hand", 0.055),
    ("Bip01_R_UpperArm", "Bip01_R_Forearm", 0.065),
    ("Bip01_R_Forearm", "Bip01_R_Hand", 0.055),
    ("Bip01_L_Thigh", "Bip01_L_Calf", 0.095),
    ("Bip01_L_Calf", "Bip01_L_Foot", 0.07),
    ("Bip01_L_Foot", "Bip01_L_Toe0", 0.055),
    ("Bip01_R_Thigh", "Bip01_R_Calf", 0.095),
    ("Bip01_R_Calf", "Bip01_R_Foot", 0.07),
    ("Bip01_R_Foot", "Bip01_R_Toe0", 0.055),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Presence {
    Fighting,
    Standing { place: Vec3, heading: f32 },
}

#[derive(Clone, Copy, PartialEq)]
pub struct WarriorOrder {
    pub fighter: FighterName,
    pub weapon: Weapon,
    pub presence: Presence,
}

/// What the current screen wants to see on the stage.
#[derive(Resource, Default)]
pub struct WarriorStage {
    pub orders: [Option<WarriorOrder>; WARRIOR_COUNT_MAXIMUM],
    pub frames: [Option<PuppetFrame>; WARRIOR_COUNT_MAXIMUM],
    pub flash_seconds: [f32; WARRIOR_COUNT_MAXIMUM],
    felt_hits: Vec<FeltHit>,
}

struct FeltHit {
    slot: usize,
    zone: HitZone,
    direction: Vec3,
}

impl WarriorStage {
    pub fn color_of(&self, slot: usize) -> LinearRgba {
        let fighters: Vec<FighterName> = self.orders[..=slot].iter().flatten().map(|order| order.fighter).collect();
        slot_colors(&fighters).last().copied().unwrap_or(LinearRgba::WHITE)
    }

    pub fn feel_hit(&mut self, slot: usize, zone: HitZone, direction: Vec3) {
        self.flash_seconds[slot] = FLASH_SECONDS;
        self.felt_hits.push(FeltHit { slot, zone, direction });
    }
}

#[derive(Resource)]
pub struct WarriorLibrary {
    models_in_use: HashMap<&'static str, Handle<WorldAsset>>,
    skeletons: HashMap<FighterName, Arc<Skeleton>>,
    moves: Arc<MoveLibrary>,
    shows_simple_models: bool,
}

impl WarriorLibrary {
    fn model(&mut self, name: &'static str, assets: &AssetServer) -> Handle<WorldAsset> {
        let load = || {
            let is_fighter = FighterName::ALL.iter().any(|fighter| describe_fighter(*fighter).model == name);
            let folder = match (is_fighter, self.shows_simple_models) {
                (true, true) => "warriors/simple",
                (true, false) => "warriors",
                (false, _) => "arsenal",
            };
            assets
                .load_builder()
                .with_settings(|settings: &mut GltfLoaderSettings| {
                    settings.load_meshes = RenderAssetUsages::RENDER_WORLD;
                    settings.mesh_compression = Some(packed_mesh_parts());
                })
                .load(GltfAssetLabel::Scene(0).from_asset(bundled_path(&format!("{folder}/{name}.glb"))))
        };
        self.models_in_use.entry(name).or_insert_with(load).clone()
    }

    fn forget_unused(&mut self, orders: &[Option<WarriorOrder>]) {
        let is_ordered = |name: &str| {
            let mut ordered = orders.iter().flatten();
            ordered.any(|order| describe_fighter(order.fighter).model == name || weapon_model(order.weapon) == Some(name))
        };
        self.models_in_use.retain(|name, _| is_ordered(name));
    }

    pub fn is_ready(&self, assets: &AssetServer) -> bool {
        self.models_in_use.values().all(|model| assets.is_loaded_with_dependencies(model))
    }
}

/// The light that each slot showed last.
#[derive(Resource, Default)]
struct SlotLights([FighterLight; WARRIOR_COUNT_MAXIMUM]);

/// The surfaces of one warrior or weapon.
#[derive(Component)]
struct Dressed {
    slot: usize,
    surfaces: Vec<Handle<FighterSurface>>,
}

#[derive(Component)]
struct KeyLight;

#[derive(Component)]
pub struct Warrior {
    slot: usize,
    fighter: FighterName,
    weapon: Weapon,
    puppet: Puppet,
    bones: Vec<Entity>,
    round: u32,
}

#[derive(Component)]
struct WeaponModel {
    slot: usize,
    hand: usize,
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct WarriorSystems;

pub fn plugin(app: &mut App) {
    app.init_resource::<WarriorStage>()
        .init_resource::<SlotLights>()
        .insert_resource(DirectionalLightShadowMap { size: SHADOW_MAP_SIDE })
        .add_systems(Startup, (prepare_library, hang_key_light))
        .add_systems(
            Update,
            (choose_models, call_warriors, pose_warriors, light_warriors, draw_lashes_and_trails)
                .chain()
                .in_set(WarriorSystems)
                .after(crate::session::SessionSystems),
        )
        .add_systems(PostUpdate, collect_shadow_limbs.after(TransformSystems::Propagate))
        .add_observer(dress_model);
}

fn prepare_library(mut commands: Commands) {
    let moves_text = std::str::from_utf8(bundled_bytes("motion/moves.json")).expect("moves are text");
    let personalities_text = std::str::from_utf8(bundled_bytes("motion/personalities.json")).expect("personalities are text");
    let mut skeletons = HashMap::new();
    for fighter in FighterName::ALL {
        let file = format!("warriors/{}.glb", describe_fighter(fighter).model);
        skeletons.insert(fighter, Arc::new(Skeleton::from_glb(bundled_bytes(&file)).expect("warrior skeleton is valid")));
    }
    commands.insert_resource(WarriorLibrary {
        models_in_use: HashMap::new(),
        skeletons,
        moves: Arc::new(MoveLibrary::from_json(moves_text, personalities_text).expect("moves are valid")),
        shows_simple_models: false,
    });
}

/// The fighters are the only things that throw real shadows; the arenas are painted with theirs.
fn hang_key_light(mut commands: Commands) {
    let shadow_reach = CascadeShadowConfigBuilder {
        num_cascades: 1,
        minimum_distance: 0.5,
        maximum_distance: SHADOWS_SEEN_FROM,
        ..default()
    };
    commands.spawn((
        KeyLight,
        DirectionalLight {
            shadow_maps_enabled: false,
            shadow_depth_bias: 0.03,
            shadow_normal_bias: 1.6,
            ..default()
        },
        shadow_reach.build(),
        Transform::default(),
    ));
}

/// The simple models have the same bones, so a fighter goes on in the same pose after the change.
fn choose_models(mut commands: Commands, assets: Res<AssetServer>, quality: Res<PictureQuality>, mut library: ResMut<WarriorLibrary>, mut warriors: Query<(Entity, &mut Warrior)>) {
    let wants_simple_models = quality.level != QualityLevel::High;
    if library.shows_simple_models == wants_simple_models {
        return;
    }
    library.shows_simple_models = wants_simple_models;
    library.models_in_use.clear();
    for (entity, mut warrior) in &mut warriors {
        warrior.bones.clear();
        commands.entity(entity).insert(WorldAssetRoot(library.model(describe_fighter(warrior.fighter).model, &assets)));
    }
}

fn call_warriors(
    mut commands: Commands,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    mut wardrobe: ResMut<Wardrobe>,
    mut library: ResMut<WarriorLibrary>,
    mut stage: ResMut<WarriorStage>,
    mut warriors: Query<(Entity, &mut Warrior)>,
    weapons: Query<(Entity, &WeaponModel)>,
) {
    library.forget_unused(&stage.orders);
    wardrobe.forget_skins(|model| stage.orders.iter().flatten().any(|order| describe_fighter(order.fighter).model == model));
    for slot in 0..WARRIOR_COUNT_MAXIMUM {
        let order = stage.orders[slot];
        let present = warriors.iter_mut().find(|(_, warrior)| warrior.slot == slot);
        let is_same_fighter = present.as_ref().zip(order).is_some_and(|((_, warrior), order)| warrior.fighter == order.fighter);
        let is_same_weapon = present.as_ref().zip(order).is_some_and(|((_, warrior), order)| warrior.weapon == order.weapon);
        if (is_same_fighter && is_same_weapon) || (present.is_none() && order.is_none()) {
            continue;
        }
        for (entity, _) in weapons.iter().filter(|(_, weapon)| weapon.slot == slot) {
            commands.entity(entity).despawn();
        }
        if let Some((entity, mut warrior)) = present {
            if let (true, Some(order)) = (is_same_fighter, order) {
                warrior.weapon = order.weapon;
                warrior.puppet.choose_weapon(order.weapon);
            } else {
                commands.entity(entity).despawn();
                stage.frames[slot] = None;
            }
        }
        let Some(order) = order else { continue };
        if !is_same_fighter {
            wardrobe.order_skin(&images, describe_fighter(order.fighter).model);
            let puppet = Puppet::new(library.skeletons[&order.fighter].clone(), order.fighter, order.weapon, library.moves.clone())
                .expect("every bundled warrior has a complete skeleton");
            commands.spawn((
                Warrior {
                    slot,
                    fighter: order.fighter,
                    weapon: order.weapon,
                    puppet,
                    bones: Vec::new(),
                    round: 0,
                },
                WorldAssetRoot(library.model(describe_fighter(order.fighter).model, &assets)),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        if let Some(model) = weapon_model(order.weapon) {
            for hand in [0, 1] {
                commands.spawn((
                    WeaponModel { slot, hand },
                    WorldAssetRoot(library.model(model, &assets)),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        }
    }
}

fn dress_model(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    textures: Res<PaintedTextures>,
    mut lights: ResMut<SlotLights>,
    library: Res<WarriorLibrary>,
    mut surfaces: ResMut<Assets<FighterSurface>>,
    mut warriors: Query<&mut Warrior>,
    weapons: Query<&WeaponModel>,
    children: Query<&Children>,
    names: Query<&Name>,
    drawn: Query<&GltfMaterialName, With<Mesh3d>>,
) {
    let root = ready.entity;
    let (slot, model) = if let Ok(mut warrior) = warriors.get_mut(root) {
        let named: HashMap<&str, Entity> = children
            .iter_descendants(root)
            .filter_map(|entity| names.get(entity).ok().map(|name| (name.as_str(), entity)))
            .collect();
        warrior.bones = library.skeletons[&warrior.fighter].bones().iter().map(|bone| named[bone.name.as_str()]).collect();
        (warrior.slot, Some(describe_fighter(warrior.fighter).model))
    } else if let Ok(weapon) = weapons.get(root) {
        (weapon.slot, None)
    } else {
        return;
    };
    let mut worn: HashMap<String, Handle<FighterSurface>> = HashMap::new();
    for entity in children.iter_descendants(root) {
        let Ok(material) = drawn.get(entity) else { continue };
        let material = material.split('.').next().unwrap_or_default();
        let surface = worn.entry(material.to_string()).or_insert_with(|| {
            surfaces.add(match model {
                Some(model) => wardrobe.clothe(model, material, &textures.fibres),
                None => wardrobe.forge(material, &textures.fibres),
            })
        });
        let mut part = commands.entity(entity);
        part.remove::<MeshMaterial3d<StandardMaterial>>().insert((MeshMaterial3d(surface.clone()), NoFrustumCulling));
        if matches!(material, "eye" | "brow" | "lash") {
            part.insert(NotShadowCaster);
        }
    }
    commands.entity(root).insert(Dressed {
        slot,
        surfaces: worn.into_values().collect(),
    });
    lights.0[slot] = FighterLight::default();
}

fn pose_warriors(
    time: Res<Time>,
    room: Res<FightRoom>,
    finishes: Res<Finishes>,
    mut stage: ResMut<WarriorStage>,
    mut warriors: Query<(&mut Warrior, &mut Transform, &mut Visibility), Without<WeaponModel>>,
    mut weapons: Query<(&WeaponModel, &mut Transform, &mut Visibility), Without<Warrior>>,
    mut bones: Query<&mut Transform, (Without<Warrior>, Without<WeaponModel>)>,
) {
    let seconds = if room.is_paused() { 0.0 } else { time.delta_secs() };
    let mut points_of = [None; WARRIOR_COUNT_MAXIMUM];
    for (warrior, _, _) in &warriors {
        points_of[warrior.slot] = Some(warrior.puppet.points().as_opponent());
    }
    let felt_hits = std::mem::take(&mut stage.felt_hits);
    for (mut warrior, mut transform, mut visibility) in &mut warriors {
        let slot = warrior.slot;
        let Some(order) = stage.orders[slot] else { continue };
        let partner = room.session.as_ref().and_then(|session| session.after.fighters().get(slot)).map_or(slot, |fighter| fighter.partner());
        match (order.presence, room.session.as_ref(), points_of[partner]) {
            (Presence::Fighting, Some(session), Some(points)) if partner != slot => {
                let [own, opponent] =
                    [slot, partner].map(|player| FighterView::between(&session.before.fighters()[player], &session.after.fighters()[player], session.share));
                if warrior.round != session.after.round() {
                    warrior.round = session.after.round();
                    warrior.puppet.reset(&own);
                }
                for hit in felt_hits.iter().filter(|hit| hit.slot == slot) {
                    warrior.puppet.feel_hit(hit.zone, hit.direction);
                }
                for moment in &room.moments {
                    if let FightEvent::Hit { victim, zone, .. } = *moment && victim == slot {
                        warrior.puppet.remember_struck_part(zone);
                    }
                }
                for finish in &finishes.running {
                    if finish.victim == slot {
                        warrior.puppet.learn_defeat(finish.defeat());
                    } else if finish.winner == slot && finish.ends_the_round {
                        warrior.puppet.close_the_round();
                    }
                }
                warrior.puppet.update(seconds, &own, &opponent, points);
            }
            (Presence::Standing { place, heading }, _, _) => {
                warrior.round = 0;
                warrior.puppet.show_idle(seconds, place, heading);
            }
            _ => continue,
        }
        let frame = warrior.puppet.frame().clone();
        transform.translation = frame.root_position;
        transform.rotation = Quat::from_rotation_y(frame.root_heading);
        for (index, bone) in warrior.bones.iter().enumerate() {
            if let Ok(mut bone_transform) = bones.get_mut(*bone) {
                bone_transform.rotation = frame.bone_rotations[index];
                if index == frame.pelvis_bone {
                    bone_transform.translation = frame.pelvis_translation;
                }
            }
        }
        let is_out_of_sight = order.presence == Presence::Fighting && room.session.as_ref().is_some_and(|session| is_out_of_sight(session, slot));
        *visibility = if warrior.bones.is_empty() || is_out_of_sight {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if is_out_of_sight {
            stage.frames[slot] = None;
            continue;
        }
        stage.frames[slot] = Some(frame);
    }
    for (weapon, mut transform, mut visibility) in &mut weapons {
        let held = stage.frames[weapon.slot].as_ref().and_then(|frame| frame.weapons[weapon.hand].as_ref());
        *visibility = if let Some(held) = held {
            *transform = Transform {
                translation: held.translation,
                rotation: held.rotation,
                scale: Vec3::splat(held.scale),
            };
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Smoke hides a fighter from the opponents; friends still see the outline.
pub fn is_out_of_sight(session: &Session, player: usize) -> bool {
    are_opponents(player, session.local_player) && session.after.fighters()[player].is_hidden()
}

/// What a power or an injury does to the look of a fighter.
fn condition_of(fighter: Option<&Fighter>, flash_seconds: f32, clock_seconds: f32) -> FighterLight {
    let mut condition = FighterLight {
        edge_strength: 1.0,
        hit_flash: 0.45 * (flash_seconds / FLASH_SECONDS).clamp(0.0, 1.0),
        ..default()
    };
    let Some(fighter) = fighter else { return condition };
    if fighter.is_hidden() {
        condition.glow = 0.5;
        return condition;
    }
    if fighter.frozen_centiticks > 0 {
        condition.frost = 0.8;
    }
    let is_casting = matches!(fighter.state, FighterState::Cast | FighterState::Super | FighterState::Charging);
    if is_casting {
        condition.glow = 0.5;
    }
    if fighter.energy_milli >= FULL_ENERGY_MILLI {
        condition.glow += 0.22 + (clock_seconds * 7.0).sin() * 0.1;
    }
    if fighter.poisoned_centiticks > 0 {
        condition.glow = condition.glow.max(0.45);
    }
    condition
}

fn light_warriors(
    time: Res<Time>,
    room: Res<FightRoom>,
    quality: Res<PictureQuality>,
    arena: Res<ArenaStage>,
    mut stage: ResMut<WarriorStage>,
    mut wardrobe: ResMut<Wardrobe>,
    mut lights: ResMut<SlotLights>,
    mut surfaces: ResMut<Assets<FighterSurface>>,
    dressed: Query<&Dressed>,
    key_light: Single<(&mut DirectionalLight, &mut Transform), With<KeyLight>>,
    camera: Single<&GlobalTransform, With<Camera3d>>,
) {
    let has_shadows = casts_shadows(quality.level);
    let (mut key_light, mut key_place) = key_light.into_inner();
    key_light.shadow_maps_enabled = has_shadows;
    let ahead = camera.forward().as_vec3().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let key_way = ahead.cross(Vec3::Y) * KEY_WAY.x + Vec3::Y * KEY_WAY.y - ahead * KEY_WAY.z;
    let wanted = Transform::default().looking_to(-key_way, Vec3::Y).rotation;
    key_place.rotation = key_place.rotation.slerp(wanted, 1.0 - (-KEY_FOLLOWS_PER_SECOND * time.delta_secs()).exp());
    let (flash_place, flash_color) = arena.flash_light();
    let Some((sky, sky_height_share)) = arena.sky() else { return };
    let has_new_sky = wardrobe.show_sky(sky);
    let (sky_color, ground_color) = arena.light_around();
    let sun_color = arena.arena().sun_color;
    let white = Vec3::splat(sun_color.element_sum() / 3.0);
    for slot in 0..WARRIOR_COUNT_MAXIMUM {
        stage.flash_seconds[slot] = (stage.flash_seconds[slot] - time.delta_secs()).max(0.0);
        let Some(order) = stage.orders[slot] else { continue };
        let fighter = room
            .session
            .as_ref()
            .filter(|_| order.presence == Presence::Fighting)
            .map(|session| &session.after.fighters()[slot]);
        let role = room.session.as_ref().filter(|session| fighter.is_some() && session.after.is_team_fight()).map(|session| role_of(session, slot));
        let own_color = role.map_or_else(|| stage.color_of(slot), Role::color);
        let edge_color = if fighter.is_some_and(|fighter| fighter.poisoned_centiticks > 0) { POISONED } else { own_color };
        let condition = condition_of(fighter, stage.flash_seconds[slot], time.elapsed_secs());
        let light = FighterLight {
            sun: arena.sun(),
            sky_height_share: *sky_height_share,
            sun_color,
            key_color: white.lerp(sun_color, KEY_COLOR_SHARE).normalize_or(Vec3::ONE) * 3f32.sqrt() * KEY_STRENGTH,
            brightness: arena.brightness(),
            sky_color,
            ground_color,
            edge_color: edge_color.to_vec3(),
            edge_strength: condition.edge_strength * EDGE_LIGHT_STRENGTH,
            flash_place,
            flash_color: flash_color.to_vec3() * FLASH_ON_BODY,
            has_shadows: f32::from(u8::from(has_shadows)),
            ..condition
        };
        if light == lights.0[slot] && !has_new_sky {
            continue;
        }
        lights.0[slot] = light;
        for surface in dressed.iter().filter(|dressed| dressed.slot == slot).flat_map(|dressed| &dressed.surfaces) {
            if let Some(mut surface) = surfaces.get_mut(surface) {
                surface.light = light;
                surface.sky = wardrobe.sky().clone();
            }
        }
    }
}

/// A fast swing moves far between two frames, so the trail follows a curve through its samples.
fn point_on_trail(samples: &[TrailSample], along: f32) -> (Vec3, Vec3, f32) {
    let index = (along as usize).min(samples.len() - 2);
    let share = along - index as f32;
    let near = |offset: isize| &samples[index.saturating_add_signed(offset).min(samples.len() - 1)];
    let (before, from, to, after) = (near(-1), near(0), near(1), near(2));
    let curve = |before: Vec3, from: Vec3, to: Vec3, after: Vec3| {
        let (leave, arrive) = ((to - before) / 2.0, (after - from) / 2.0);
        let (square, cube) = (share * share, share * share * share);
        from * (2.0 * cube - 3.0 * square + 1.0) + leave * (cube - 2.0 * square + share) + to * (3.0 * square - 2.0 * cube) + arrive * (cube - square)
    };
    (
        curve(before.base, from.base, to.base, after.base),
        curve(before.tip, from.tip, to.tip, after.tip),
        from.age_seconds.lerp(to.age_seconds, share),
    )
}

fn draw_lashes_and_trails(stage: Res<WarriorStage>, mut canvas: ResMut<Canvas>) {
    for (slot, frame) in stage.frames.iter().enumerate() {
        let Some(frame) = frame else { continue };
        let color = stage.color_of(slot);
        if let Some([from, to]) = frame.chain {
            canvas.ribbon(&[(from, 0.008, paint(NUNCHAKU_CORD, 1.0)), (to, 0.008, paint(NUNCHAKU_CORD, 1.0))]);
        }
        if !frame.lash.is_empty() {
            let is_chain = stage.orders[slot].is_some_and(|order| order.weapon == Weapon::Chain);
            let draw_lash = if is_chain { draw_chain_links } else { draw_whip_lash };
            draw_lash(&mut canvas, &frame.lash, color);
        }
        let shade = LinearRgba::rgb(0.75 + color.red * 0.25, 0.75 + color.green * 0.25, 0.75 + color.blue * 0.25);
        let trail: Vec<_> = (0..(frame.trail.len().max(1) - 1) * TRAIL_STEPS + 1)
            .take_while(|_| frame.trail.len() > 1)
            .map(|step| {
                let (base, tip, age_seconds) = point_on_trail(&frame.trail, step as f32 / TRAIL_STEPS as f32);
                let strength = (1.0 - age_seconds / TRAIL_SECONDS).max(0.0).powi(2) * 0.4;
                (base, tip, light(shade, strength))
            })
            .collect();
        canvas.sheet(&trail);
    }
}

fn collect_shadow_limbs(warriors: Query<&Warrior>, stage: Res<WarriorStage>, places: Query<&GlobalTransform>, names: Query<&Name>, mut arena: ResMut<ArenaStage>) {
    for warrior in &warriors {
        if stage.frames[warrior.slot].is_none() {
            continue;
        }
        let limbs = &mut arena.shadow_limbs[warrior.slot];
        let named: HashMap<&str, Vec3> = warrior
            .bones
            .iter()
            .filter_map(|bone| Some((names.get(*bone).ok()?.as_str(), places.get(*bone).ok()?.translation())))
            .collect();
        for (start, end, radius) in LIMBS {
            if let (Some(start), Some(end)) = (named.get(start), named.get(end)) {
                limbs.push(ShadowLimb {
                    start: *start,
                    end: *end,
                    radius,
                });
            }
        }
        for held in stage.frames[warrior.slot].iter().flat_map(|frame| frame.weapons.iter().flatten()) {
            let along = held.rotation * Vec3::Y * weapon_length(warrior.weapon);
            limbs.push(ShadowLimb {
                start: held.translation - along * 0.2,
                end: held.translation + along,
                radius: 0.02,
            });
        }
    }
}

fn weapon_length(weapon: Weapon) -> f32 {
    match weapon {
        Weapon::Fists => 0.0,
        Weapon::Nunchaku => 0.17,
        Weapon::Gauntlets => 0.12,
        Weapon::Claws | Weapon::Tonfas => 0.3,
        Weapon::Daggers | Weapon::Axes | Weapon::Sai | Weapon::Fans | Weapon::Sickles | Weapon::Crescent => 0.42,
        Weapon::Sword | Weapon::Hammer | Weapon::Mace | Weapon::Sabres | Weapon::Katana | Weapon::Gada | Weapon::Scimitar => 0.8,
        Weapon::Staff | Weapon::Scythe | Weapon::Trident | Weapon::Greatsword | Weapon::Glaive | Weapon::Rapier => 1.1,
        Weapon::Spear | Weapon::Halberd => 1.35,
        Weapon::Chain | Weapon::Whip => 1.7,
    }
}
