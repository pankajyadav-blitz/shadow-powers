use crate::arena::{ArenaStage, ShadowLimb};
use crate::bundled_assets::{bundled_bytes, bundled_path};
use crate::canvas::{Canvas, light, paint};
use crate::cast::{describe_fighter, slot_colors, weapon_model};
use crate::figures::{draw_chain_links, draw_whip_lash};
use crate::finishes::Finishes;
use crate::looks::{BodyLook, WARRIOR_COUNT_MAXIMUM, GlowLook, GlowShellMaterial, ShadowBodyMaterial};
use crate::quality::{PictureQuality, QualityLevel};
use crate::session::{FightRoom, Session};
use crate::sides::{Role, role_of};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfAssetLabel;
use bevy::math::Vec3Swizzles;
use bevy::mesh::{MeshCompressionArgs, VertexAttributeValues};
use bevy::mesh::skinning::SkinnedMesh;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot, WorldInstanceReady};
use fight_core::fighter::FULL_ENERGY_MILLI;
use fight_core::players::are_opponents;
use fight_core::{FightEvent, Fighter, FighterName, FighterState, HitZone, Weapon};
use fight_motion::{FighterView, MoveLibrary, Puppet, PuppetFrame, Skeleton, TRAIL_SECONDS, TrailSample};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const TRAIL_STEPS: usize = 6;
const BODY_GLOW_WIDTH: f32 = 0.028;
const WEAPON_GLOW_WIDTH: f32 = 0.014;
const EDGE_LIGHT_STRENGTH: f32 = 0.12;
/// How much of the sun smooth cloth and steel send back.
const SHEEN: f32 = 0.05;
const FLASH_ON_BODY: f32 = 0.1;
const FLASH_SECONDS: f32 = 0.1;
const FROZEN: LinearRgba = LinearRgba::rgb(0.51, 0.87, 1.0);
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
    /// Meshes that already carry the normals of their outline.
    outlined: HashSet<AssetId<Mesh>>,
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
            assets.load(GltfAssetLabel::Scene(0).from_asset(bundled_path(&format!("{folder}/{name}.glb"))))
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

#[derive(Resource)]
struct SlotLooks {
    bodies: [Handle<ShadowBodyMaterial>; WARRIOR_COUNT_MAXIMUM],
    body_shells: [Handle<GlowShellMaterial>; WARRIOR_COUNT_MAXIMUM],
    weapon_shells: [Handle<GlowShellMaterial>; WARRIOR_COUNT_MAXIMUM],
}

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

#[derive(Component)]
struct GlowShell;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct WarriorSystems;

pub fn plugin(app: &mut App) {
    app.init_resource::<WarriorStage>()
        .add_systems(Startup, prepare_library)
        .add_systems(
            Update,
            (choose_models, call_warriors, pose_warriors, color_warriors, draw_cloth_and_trails)
                .chain()
                .in_set(WarriorSystems)
                .after(crate::session::SessionSystems),
        )
        .add_systems(PostUpdate, collect_shadow_limbs.after(TransformSystems::Propagate))
        .add_observer(dress_model);
}

fn prepare_library(mut commands: Commands, mut bodies: ResMut<Assets<ShadowBodyMaterial>>, mut shells: ResMut<Assets<GlowShellMaterial>>) {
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
        outlined: HashSet::new(),
        shows_simple_models: false,
    });
    let mut shell = |width: f32, depth_push: f32| {
        shells.add(GlowShellMaterial {
            look: GlowLook { width, depth_push, ..default() },
        })
    };
    commands.insert_resource(SlotLooks {
        bodies: [(); WARRIOR_COUNT_MAXIMUM].map(|()| bodies.add(ShadowBodyMaterial::default())),
        body_shells: [(); WARRIOR_COUNT_MAXIMUM].map(|()| shell(BODY_GLOW_WIDTH, 0.16)),
        weapon_shells: [(); WARRIOR_COUNT_MAXIMUM].map(|()| shell(WEAPON_GLOW_WIDTH, 0.05)),
    });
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
    mut library: ResMut<WarriorLibrary>,
    mut stage: ResMut<WarriorStage>,
    mut warriors: Query<(Entity, &mut Warrior)>,
    weapons: Query<(Entity, &WeaponModel)>,
) {
    library.forget_unused(&stage.orders);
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

/// The outline is the body itself, pushed outwards along one averaged normal per place: hard edges would tear it open.
/// That normal travels in the unused picture coordinates, so body and outline share one mesh.
fn add_outline_normals(mesh: &mut Mesh) {
    let places: Vec<[i32; 3]> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(places)) => places.iter().map(|place| place.map(|metres| (metres * 2000.0).round() as i32)).collect(),
        _ => return,
    };
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { return };
    let mut sums: HashMap<[i32; 3], Vec3> = HashMap::new();
    for (place, normal) in places.iter().zip(normals) {
        *sums.entry(*place).or_default() += Vec3::from_array(*normal);
    }
    let outline_normals: Vec<[f32; 2]> = places
        .iter()
        .zip(normals)
        .map(|(place, normal)| folded(sums[place].normalize_or(Vec3::from_array(*normal).normalize_or(Vec3::Y))).to_array())
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, outline_normals);
}

/// A direction as two numbers: the unit ball folded onto a square. The shader unfolds it again.
fn folded(direction: Vec3) -> Vec2 {
    let flat = direction / direction.abs().element_sum();
    let wrapped = (Vec2::ONE - flat.yx().abs()) * Vec2::new(1.0f32.copysign(flat.x), 1.0f32.copysign(flat.y));
    if flat.z >= 0.0 { flat.xy() } else { wrapped }
}

fn dress_model(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    looks: Res<SlotLooks>,
    mut library: ResMut<WarriorLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut warriors: Query<&mut Warrior>,
    weapons: Query<&WeaponModel>,
    children: Query<&Children>,
    names: Query<&Name>,
    drawn: Query<(&Mesh3d, Option<&SkinnedMesh>)>,
) {
    let root = ready.entity;
    let (slot, shell_look) = if let Ok(mut warrior) = warriors.get_mut(root) {
        let named: HashMap<&str, Entity> = children
            .iter_descendants(root)
            .filter_map(|entity| names.get(entity).ok().map(|name| (name.as_str(), entity)))
            .collect();
        warrior.bones = library.skeletons[&warrior.fighter].bones().iter().map(|bone| named[bone.name.as_str()]).collect();
        (warrior.slot, looks.body_shells[warrior.slot].clone())
    } else if let Ok(weapon) = weapons.get(root) {
        (weapon.slot, looks.weapon_shells[weapon.slot].clone())
    } else {
        return;
    };
    library.outlined.retain(|mesh| meshes.contains(*mesh));
    for entity in children.iter_descendants(root) {
        let Ok((mesh, skin)) = drawn.get(entity) else { continue };
        if library.outlined.insert(mesh.0.id()) {
            let mut body = meshes.get_mut(&mesh.0).expect("mesh is loaded with its scene");
            add_outline_normals(&mut body);
            if let Err(errors) = body.compress_mesh(&MeshCompressionArgs::regular()) {
                warn!("a model stays large in memory: {errors:?}");
            }
            body.asset_usage = RenderAssetUsages::RENDER_WORLD;
        }
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert((MeshMaterial3d(looks.bodies[slot].clone()), NoFrustumCulling));
        let mut glow = commands.spawn((
            GlowShell,
            mesh.clone(),
            MeshMaterial3d(shell_look.clone()),
            NoFrustumCulling,
            Transform::default(),
            ChildOf(entity),
        ));
        if let Some(skin) = skin {
            glow.insert(skin.clone());
        }
    }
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

fn glow_of(fighter: Option<&Fighter>, own_color: LinearRgba, flash_seconds: f32, clock_seconds: f32) -> (LinearRgba, LinearRgba, f32) {
    let Some(fighter) = fighter else {
        return (own_color, LinearRgba::BLACK, 0.55);
    };
    if fighter.frozen_centiticks > 0 {
        return (FROZEN, LinearRgba::rgb(0.004, 0.068, 0.17), 1.6);
    }
    if flash_seconds > 0.0 {
        return (LinearRgba::WHITE, LinearRgba::BLACK, 1.1);
    }
    let is_casting = matches!(fighter.state, FighterState::Cast | FighterState::Super | FighterState::Charging);
    let pulse = if fighter.energy_milli >= FULL_ENERGY_MILLI {
        1.6 + (clock_seconds * 7.0).sin() * 0.5
    } else {
        1.0
    };
    if fighter.is_hidden() {
        return (own_color, LinearRgba::BLACK, 0.12);
    }
    let color = if fighter.poisoned_centiticks > 0 { POISONED } else { own_color };
    (color, LinearRgba::BLACK, if is_casting { 1.8 } else { 0.55 } * pulse)
}

fn color_warriors(
    time: Res<Time>,
    room: Res<FightRoom>,
    looks: Res<SlotLooks>,
    mut stage: ResMut<WarriorStage>,
    arena: Res<ArenaStage>,
    mut bodies: ResMut<Assets<ShadowBodyMaterial>>,
    mut shells: ResMut<Assets<GlowShellMaterial>>,
) {
    let flash_light = arena.flash_light();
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
        let (color, interior, strength) = glow_of(fighter, own_color, stage.flash_seconds[slot], time.elapsed_secs());
        let strength = strength * if matches!(role, Some(Role::You | Role::Target)) { 1.5 } else { 1.0 };
        if let Some(mut body) = bodies.get_mut(&looks.bodies[slot]) {
            body.look = BodyLook {
                edge_light: own_color * EDGE_LIGHT_STRENGTH,
                interior,
                sun: arena.sun(),
                sheen: SHEEN,
                sun_color: arena.arena().sun_color * arena.brightness(),
                flash_place: flash_light.0,
                flash_color: flash_light.1 * FLASH_ON_BODY,
            };
        }
        for shell in [&looks.body_shells[slot], &looks.weapon_shells[slot]] {
            if let Some(mut material) = shells.get_mut(shell) {
                material.look.color = LinearRgba::new(color.red * strength, color.green * strength, color.blue * strength, 1.0);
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

fn draw_cloth_and_trails(stage: Res<WarriorStage>, mut canvas: ResMut<Canvas>) {
    for (slot, frame) in stage.frames.iter().enumerate() {
        let Some(frame) = frame else { continue };
        let color = stage.color_of(slot);
        for strip in &frame.cloth {
            let edge: Vec<_> = strip.points.iter().map(|point| (*point, strip.half_width + 0.016, light(color, 0.3))).collect();
            canvas.ribbon(&edge);
            let eye = canvas.eye;
            let sheet: Vec<_> = strip
                .points
                .iter()
                .enumerate()
                .map(|(index, point)| {
                    let along = strip.points[(index + 1).min(strip.points.len() - 1)] - strip.points[index.saturating_sub(1)];
                    let side = along.cross(eye - *point).normalize_or_zero() * strip.half_width;
                    (*point - side, *point + side, paint(LinearRgba::BLACK, 1.0))
                })
                .collect();
            canvas.sheet(&sheet);
        }
        if let Some([from, to]) = frame.chain {
            canvas.ribbon(&[(from, 0.012, paint(LinearRgba::BLACK, 1.0)), (to, 0.012, paint(LinearRgba::BLACK, 1.0))]);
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
