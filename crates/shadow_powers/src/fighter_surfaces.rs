//! Skin, hair, cloth, leather and metal of the fighters and their weapons.

use crate::arena::packing_for;
use crate::bundled_assets::bundled_bytes;
use crate::compact_pictures::{PicturePacking, packed_picture};
use crate::quality::{PictureQuality, QualityLevel};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageAddressMode, ImageSampler, ImageType};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use serde_json::Value;
use std::collections::HashMap;

const NO_BONE: f32 = 9.0;
const EYES: [&str; 2] = ["eye_brown", "eye_green"];
const BROWS: [&str; 2] = ["brow1", "brow2"];
const GOLD: Vec3 = Vec3::new(0.46, 0.3, 0.13);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    Skin,
    Eye,
    Card,
    Hair,
    Steel,
    Leather,
    Cloth,
    Lace,
    Velvet,
    Plain,
}

impl SurfaceKind {
    fn shader_words(self) -> &'static [&'static str] {
        match self {
            Self::Skin => &["IS_SKIN"],
            Self::Eye => &["IS_EYE"],
            Self::Card => &["IS_CARD"],
            Self::Hair => &["IS_HAIR"],
            Self::Steel => &["IS_GEAR", "IS_STEEL"],
            Self::Leather => &["IS_GEAR", "IS_LEATHER"],
            Self::Cloth => &["IS_GEAR", "IS_CLOTH"],
            Self::Lace => &["IS_GEAR", "IS_LACE"],
            Self::Velvet => &["IS_GEAR", "IS_VELVET"],
            Self::Plain => &["IS_GEAR"],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct FighterLook {
    pub tint: Vec3,
    pub lacquer: f32,
    pub trim: Vec3,
    pub bone_above: f32,
    pub upper_cloth: Vec3,
    pub pattern: f32,
    pub leg_cloth: Vec3,
    pub paint: f32,
    pub scan_size: f32,
    pub scan_rough: f32,
    pub metal: f32,
    pub softness: f32,
}

/// The light around one fighter at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct FighterLight {
    pub sun: Vec3,
    pub sky_height_share: f32,
    pub sun_color: Vec3,
    pub brightness: f32,
    pub sky_color: Vec3,
    pub edge_strength: f32,
    pub ground_color: Vec3,
    pub frost: f32,
    pub edge_color: Vec3,
    pub hit_flash: f32,
    pub flash_place: Vec3,
    pub glow: f32,
    pub flash_color: Vec3,
    pub has_shadows: f32,
    pub key_color: Vec3,
    pub unused: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(FighterSurfaceKey)]
pub struct FighterSurface {
    #[uniform(0)]
    pub look: FighterLook,
    #[uniform(1)]
    pub light: FighterLight,
    #[texture(3)]
    #[sampler(2)]
    pub photo: Handle<Image>,
    #[texture(4)]
    pub scan: Handle<Image>,
    #[texture(5)]
    pub ornament: Handle<Image>,
    #[texture(6)]
    pub grain: Handle<Image>,
    #[texture(7)]
    pub sky: Handle<Image>,
    pub kind: SurfaceKind,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FighterSurfaceKey {
    kind: SurfaceKind,
    has_shadows: bool,
}

impl From<&FighterSurface> for FighterSurfaceKey {
    fn from(surface: &FighterSurface) -> Self {
        Self {
            kind: surface.kind,
            has_shadows: surface.light.has_shadows > 0.5,
        }
    }
}

impl Material for FighterSurface {
    fn vertex_shader() -> ShaderRef {
        "embedded://shaders/fighter.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/fighter.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.kind == SurfaceKind::Card { AlphaMode::Blend } else { AlphaMode::Opaque }
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        let kind = key.bind_group_data.kind;
        let words = kind.shader_words().iter().copied().chain(key.bind_group_data.has_shadows.then_some("HAS_SUN_SHADOWS"));
        let words: Vec<&str> = words.collect();
        descriptor.vertex.shader_defs.extend(words.iter().map(|word| (*word).into()));
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.extend(words.iter().map(|word| (*word).into()));
        }
        Ok(())
    }
}

/// How a material of the model builder is drawn.
struct Recipe {
    kind: SurfaceKind,
    scan: &'static str,
    size: f32,
    rough: f32,
    metal: f32,
    softness: f32,
}

const fn recipe(kind: SurfaceKind, scan: &'static str, size: f32, rough: f32, metal: f32, softness: f32) -> Recipe {
    Recipe {
        kind,
        scan,
        size,
        rough,
        metal,
        softness,
    }
}

fn recipe_of_clothes(material: &str) -> Recipe {
    match material {
        "skin" => recipe(SurfaceKind::Skin, "leather", 0.3, 1.0, 0.0, 0.55),
        "eye" => recipe(SurfaceKind::Eye, "leather", 0.3, 1.0, 0.0, 0.2),
        "brow" | "lash" => recipe(SurfaceKind::Card, "leather", 0.3, 1.0, 0.0, 0.0),
        "locks" | "hair" | "fur" => recipe(SurfaceKind::Hair, "leather", 0.3, 1.0, 0.0, 0.3),
        "steel" => recipe(SurfaceKind::Steel, "dark", 0.7, 0.72, 1.0, 0.0),
        "gold" => recipe(SurfaceKind::Plain, "gold", 0.3, 2.3, 1.0, 0.0),
        "leather" => recipe(SurfaceKind::Leather, "leather", 0.3, 0.8, 0.0, 0.25),
        "velvet" => recipe(SurfaceKind::Velvet, "velvet", 0.12, 0.9, 0.0, 0.45),
        "lace" => recipe(SurfaceKind::Lace, "cloth", 0.1, 0.9, 0.0, 0.4),
        _ => recipe(SurfaceKind::Cloth, "cloth", 0.09, 1.0, 0.0, 0.45),
    }
}

fn recipe_of_weapons(material: &str) -> (Recipe, Vec3) {
    match material {
        "leather" => (recipe(SurfaceKind::Plain, "leather", 0.16, 1.0, 0.0, 0.25), Vec3::new(0.1, 0.04, 0.02)),
        "wood" => (recipe(SurfaceKind::Plain, "leather", 0.2, 0.9, 0.0, 0.25), Vec3::new(0.2, 0.095, 0.04)),
        "brass" => (recipe(SurfaceKind::Plain, "gold", 0.25, 2.4, 1.0, 0.0), Vec3::new(0.75, 0.5, 0.2)),
        _ => (recipe(SurfaceKind::Plain, "steel", 0.45, 0.6, 1.0, 0.0), Vec3::new(0.62, 0.63, 0.66)),
    }
}

/// The colours of every fighter, from the same file the model builder reads.
struct FighterColors(Value);

impl FighterColors {
    fn of(&self, model: &str, part: &str) -> Option<Vec3> {
        let channels = self.0[model][part].as_array()?;
        Some(Vec3::from_array([0, 1, 2].map(|channel| channels[channel].as_f64().unwrap_or_default() as f32)))
    }

    fn number(&self, model: &str, habit: &str, otherwise: f32) -> f32 {
        self.0[model][habit].as_f64().map_or(otherwise, |number| number as f32)
    }

    fn word(&self, model: &str, habit: &str) -> &str {
        self.0[model][habit].as_str().unwrap_or_default()
    }
}

struct PictureOnItsWay {
    picture: Handle<Image>,
    unpacking: Task<Option<Image>>,
}

/// Everything the surfaces are made of. Photographs of skin are kept only for the fighters on the stage.
#[derive(Resource)]
pub struct Wardrobe {
    colors: FighterColors,
    shared_pictures: HashMap<&'static str, Handle<Image>>,
    skins: HashMap<&'static str, Handle<Image>>,
    on_their_way: Vec<PictureOnItsWay>,
    packing: PicturePacking,
    sky: Handle<Image>,
}

const SHARED_PHOTOGRAPHS: [&str; 5] = ["eye_brown", "eye_green", "brow1", "brow2", "lashes"];
const SHARED_MEASURES: [&str; 7] = ["steel_form", "dark_form", "gold_form", "leather_form", "cloth_form", "velvet_form", "ornament"];

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<FighterSurface>::default())
        .add_systems(Startup, open_wardrobe)
        .add_systems(Update, hang_up_pictures);
}

fn unpacked(file: &str, is_color: bool, packing: PicturePacking) -> Option<Image> {
    let usage = RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD;
    let picture = Image::from_buffer(bundled_bytes(file), ImageType::Extension("webp"), CompressedImageFormats::NONE, is_color, ImageSampler::Default, usage);
    let picture = picture.inspect_err(|error| error!("{file}: {error}")).ok()?;
    let mut packed = packed_picture(picture, packing).picture;
    if let ImageSampler::Descriptor(sampler) = &mut packed.sampler {
        (sampler.address_mode_u, sampler.address_mode_v) = (ImageAddressMode::Repeat, ImageAddressMode::Repeat);
    }
    Some(packed)
}

fn open_wardrobe(
    mut commands: Commands,
    images: Res<Assets<Image>>,
    quality: Res<PictureQuality>,
    device: Option<Res<RenderDevice>>,
    graphics_card: Option<Res<RenderAdapterInfo>>,
) {
    let packing = packing_for(quality.level, device.as_deref(), graphics_card.as_deref());
    let colors = serde_json::from_slice(bundled_bytes("warriors/looks.json")).expect("the looks are valid");
    let mut wardrobe = Wardrobe {
        colors: FighterColors(colors),
        shared_pictures: HashMap::new(),
        skins: HashMap::new(),
        on_their_way: Vec::new(),
        packing,
        sky: Handle::default(),
    };
    for name in SHARED_PHOTOGRAPHS {
        let picture = wardrobe.order(&images, format!("warriors/surfaces/{name}.webp"), true);
        wardrobe.shared_pictures.insert(name, picture);
    }
    for name in SHARED_MEASURES {
        let picture = wardrobe.order(&images, format!("warriors/surfaces/{name}.webp"), false);
        wardrobe.shared_pictures.insert(name, picture);
    }
    commands.insert_resource(wardrobe);
}

fn hang_up_pictures(mut wardrobe: ResMut<Wardrobe>, mut images: ResMut<Assets<Image>>) {
    if wardrobe.on_their_way.is_empty() {
        return;
    }
    wardrobe.on_their_way.retain_mut(|coming| {
        let Some(unpacked) = block_on(poll_once(&mut coming.unpacking)) else { return true };
        if let Some(image) = unpacked
            && let Err(error) = images.insert(coming.picture.id(), image)
        {
            error!("a picture of a fighter was lost: {error}");
        }
        false
    });
}

impl Wardrobe {
    fn order(&mut self, images: &Assets<Image>, file: String, is_color: bool) -> Handle<Image> {
        let picture = images.reserve_handle();
        let packing = self.packing;
        let unpacking = AsyncComputeTaskPool::get().spawn(async move { unpacked(&file, is_color, packing) });
        self.on_their_way.push(PictureOnItsWay {
            picture: picture.clone(),
            unpacking,
        });
        picture
    }

    pub fn is_ready(&self) -> bool {
        self.on_their_way.is_empty()
    }

    pub fn order_skin(&mut self, images: &Assets<Image>, model: &'static str) {
        if !self.skins.contains_key(model) {
            let picture = self.order(images, format!("warriors/skins/{model}.webp"), true);
            self.skins.insert(model, picture);
        }
    }

    pub fn forget_skins(&mut self, is_on_stage: impl Fn(&str) -> bool) {
        self.skins.retain(|model, _| is_on_stage(model));
    }

    pub fn show_sky(&mut self, sky: &Handle<Image>) -> bool {
        let is_new = self.sky != *sky;
        self.sky = sky.clone();
        is_new
    }

    pub fn sky(&self) -> &Handle<Image> {
        &self.sky
    }

    fn shared(&self, name: &str) -> Handle<Image> {
        self.shared_pictures[name].clone()
    }

    fn surface(&self, recipe: &Recipe, photo: Handle<Image>, grain: &Handle<Image>, look: FighterLook) -> FighterSurface {
        FighterSurface {
            look: FighterLook {
                scan_size: recipe.size,
                scan_rough: recipe.rough,
                metal: recipe.metal,
                softness: recipe.softness,
                ..look
            },
            light: FighterLight::default(),
            photo,
            scan: self.shared(&format!("{}_form", recipe.scan)),
            ornament: self.shared("ornament"),
            grain: grain.clone(),
            sky: self.sky.clone(),
            kind: recipe.kind,
        }
    }

    pub fn clothe(&self, model: &str, material: &str, grain: &Handle<Image>) -> FighterSurface {
        let recipe = recipe_of_clothes(material);
        let color = |part: &str| self.colors.of(model, part);
        let known = |names: [&'static str; 2], chosen: &str| names.into_iter().find(|name| *name == chosen).unwrap_or(names[0]);
        let photo = match material {
            "skin" => self.skins.get(model).cloned().unwrap_or_else(|| self.shared("lashes")),
            "eye" => self.shared(known(EYES, self.colors.word(model, "eye"))),
            "brow" => self.shared(known(BROWS, self.colors.word(model, "brow"))),
            _ => self.shared("lashes"),
        };
        let undersuit = color("undersuit").unwrap_or(Vec3::splat(0.04));
        let trim = match material {
            "skin" => color("paintColor"),
            "cloth" => color("clothTrim").or_else(|| color("trim")),
            _ => color("trim"),
        };
        let tint = match material {
            "gold" => Some(GOLD),
            "locks" => color("hair"),
            "fur" => color("fur").or_else(|| color("velvet")),
            _ => color(material),
        };
        let look = FighterLook {
            tint: tint.unwrap_or(Vec3::ONE),
            lacquer: if material == "steel" { self.colors.number(model, "lacquer", 0.0) } else { 0.0 },
            trim: trim.unwrap_or(Vec3::new(0.7, 0.55, 0.35)),
            bone_above: if matches!(material, "steel" | "gold") { self.colors.number(model, "boneAbove", NO_BONE) } else { NO_BONE },
            upper_cloth: undersuit,
            pattern: self.colors.number(model, "pattern", 0.0),
            leg_cloth: color("legs").unwrap_or(undersuit),
            paint: self.colors.number(model, "paint", 0.0),
            ..default()
        };
        self.surface(&recipe, photo, grain, look)
    }

    pub fn forge(&self, material: &str, grain: &Handle<Image>) -> FighterSurface {
        let (recipe, tint) = recipe_of_weapons(material);
        let look = FighterLook {
            tint,
            trim: Vec3::new(0.7, 0.55, 0.35),
            bone_above: NO_BONE,
            ..default()
        };
        self.surface(&recipe, self.shared("lashes"), grain, look)
    }
}

pub fn casts_shadows(level: QualityLevel) -> bool {
    level == QualityLevel::High
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::describe_fighter;
    use fight_core::FighterName;

    #[test]
    fn every_fighter_has_colours_for_all_clothes() {
        let colors = FighterColors(serde_json::from_slice(bundled_bytes("warriors/looks.json")).unwrap());
        for fighter in FighterName::ALL {
            let model = describe_fighter(fighter).model;
            for part in ["skin", "hair", "steel", "leather", "cloth", "velvet", "lace", "trim", "undersuit"] {
                assert!(colors.of(model, part).is_some(), "{model} has no colour for {part}");
            }
            assert!(EYES.contains(&colors.word(model, "eye")) && BROWS.contains(&colors.word(model, "brow")), "{model}");
        }
    }

    #[test]
    fn every_picture_of_a_surface_can_be_unpacked() {
        let plain = PicturePacking {
            is_compact: false,
            is_half_size: true,
            sharpness_on_slopes: 1,
        };
        let shared = SHARED_PHOTOGRAPHS.iter().chain(&SHARED_MEASURES).map(|name| format!("warriors/surfaces/{name}.webp"));
        let skins = FighterName::ALL.into_iter().map(|fighter| format!("warriors/skins/{}.webp", describe_fighter(fighter).model));
        for file in shared.chain(skins) {
            assert!(unpacked(&file, true, plain).is_some(), "{file}");
        }
    }
}
