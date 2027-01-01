//! A blade goes through the old page; its halves fall apart and the next page is behind them.

use crate::menus::easel::{Spot, Stroke};
use crate::menus::painting::CutLook;
use crate::menus::pieces::Page;
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::schedule::Core2d;
use bevy::core_pipeline::upscaling::upscaling;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{Extent3d, TextureFormat};
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::texture::GpuImage;
use bevy::render::view::ViewTarget;
use bevy::render::RenderApp;
use bevy::ui_render::ui_pass;

pub const CUT_SECONDS: f32 = 0.56;
const SLASH_SECONDS: f32 = 0.13;
const SPARKS_LAST_SECONDS: f32 = 0.46;
const SPARK_COUNT: usize = 90;
const PICTURE_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

struct Spark {
    share: f32,
    way: Vec2,
    life_seconds: f32,
    thickness: f32,
}

#[derive(Resource, Default)]
pub struct BladeCut {
    started_at: Option<f32>,
    is_going_back: bool,
    old_page: Option<Handle<Image>>,
    sparks: Vec<Spark>,
    number: u32,
}

/// The picture of the old page is taken on the graphics card, at the end of one frame.
#[derive(Resource, Clone, Default)]
struct WantedCopy(Option<Handle<Image>>);

impl ExtractResource<RenderApp> for WantedCopy {
    type Source = Self;

    fn extract_resource(wanted: &Self) -> Self {
        wanted.clone()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<BladeCut>().init_resource::<WantedCopy>().add_plugins(ExtractResourcePlugin::<WantedCopy>::default()).add_systems(First, forget_wish);
    app.sub_app_mut(RenderApp).add_systems(Core2d, copy_page.after(ui_pass).before(upscaling));
}

fn forget_wish(mut wanted: ResMut<WantedCopy>) {
    if wanted.0.is_some() {
        wanted.0 = None;
    }
}

fn copy_page(view: ViewQuery<&ViewTarget>, wanted: Res<WantedCopy>, images: Res<RenderAssets<GpuImage>>, mut context: RenderContext) {
    let Some(copy) = wanted.0.as_ref().and_then(|wanted| images.get(wanted)) else { return };
    let page = view.into_inner().main_texture();
    // Other cameras paint pictures of other sizes.
    if page.size() != copy.texture.size() {
        return;
    }
    if page.format() != copy.texture.format() {
        warn_once!("the old page cannot be cut, its format is {:?}", page.format());
        return;
    }
    context.command_encoder().copy_texture_to_texture(page.as_image_copy(), copy.texture.as_image_copy(), page.size());
}

fn random_share(seed: u32) -> f32 {
    let mut mixed = seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x85EB_CA6B);
    ((mixed ^ (mixed >> 13)) & 0xffff) as f32 / 65535.0
}

/// Everything the cut needs from the rest of the game.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Blade<'w> {
    pub cut: ResMut<'w, BladeCut>,
    wanted: ResMut<'w, WantedCopy>,
    pub images: ResMut<'w, Assets<Image>>,
}

impl Blade<'_> {
    /// Asks for a picture of the page as it is now. The next page may come one frame later.
    pub fn take_picture(&mut self, window: &Window) {
        let mut picture = Image::new_uninit(
            Extent3d { width: window.physical_width().max(1), height: window.physical_height().max(1), depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            PICTURE_FORMAT,
            RenderAssetUsages::RENDER_WORLD,
        );
        picture.sampler = bevy::image::ImageSampler::linear();
        let picture = self.images.add(picture);
        self.wanted.0 = Some(picture.clone());
        self.cut.old_page = Some(picture);
    }
}

impl BladeCut {
    pub fn has_picture(&self) -> bool {
        self.old_page.is_some() && self.started_at.is_none()
    }

    pub fn start(&mut self, clock: f32, is_going_back: bool) {
        self.started_at = Some(clock);
        self.is_going_back = is_going_back;
        self.number = self.number.wrapping_add(1);
        let luck = |spark: usize, trait_number: u32| random_share(self.number * 7919 + spark as u32 * 31 + trait_number);
        self.sparks = (0..SPARK_COUNT)
            .map(|spark| {
                let side = if luck(spark, 1) < 0.5 { 1.0 } else { -1.0 };
                let angle = std::f32::consts::FRAC_PI_2 * side + (luck(spark, 2) - 0.5) * 1.5;
                Spark {
                    share: luck(spark, 3),
                    way: Vec2::from_angle(angle) * (8.0 + luck(spark, 4) * 50.0),
                    life_seconds: 0.16 + luck(spark, 5) * 0.3,
                    thickness: 0.06 + luck(spark, 6) * 0.1,
                }
            })
            .collect();
    }

    pub fn drop_picture(&mut self) {
        (self.old_page, self.started_at) = (None, None);
        self.sparks.clear();
    }

    pub fn is_running(&self) -> bool {
        self.started_at.is_some()
    }

    fn ends_of_line(&self) -> (f32, f32) {
        if self.is_going_back { (0.7, 0.3) } else { (0.3, 0.7) }
    }

    /// The halves of the old page lie below the beam.
    pub fn draw_halves(&mut self, page: &mut Page) {
        let (Some(started_at), Some(old_page)) = (self.started_at, self.old_page.clone()) else { return };
        let age = page.clock - started_at;
        if age >= CUT_SECONDS {
            self.old_page = None;
            return;
        }
        page.is_moving = true;
        let (low, high) = self.ends_of_line();
        let look = CutLook { size: page.size, low, high, age_seconds: age, slash_seconds: SLASH_SECONDS, cut_seconds: CUT_SECONDS, unused: 0.0 };
        page.strokes.push(Stroke::Cut { spot: page.whole(), look, old_page });
    }

    pub fn draw_sparks(&mut self, page: &mut Page) {
        let Some(started_at) = self.started_at else { return };
        let age = page.clock - started_at;
        if age >= CUT_SECONDS.max(SLASH_SECONDS + SPARKS_LAST_SECONDS) {
            self.drop_picture();
            page.is_moving = true;
            return;
        }
        page.is_moving = true;
        let (low, high) = self.ends_of_line();
        let (foot, top) = (Vec2::new(low * page.size.x, page.size.y), Vec2::new(high * page.size.x, 0.0));
        let line = (top - foot).normalize();
        for spark in &self.sparks {
            let since = age - spark.share * SLASH_SECONDS;
            let left = 1.0 - since / spark.life_seconds;
            if since < 0.0 || left <= 0.0 {
                // The number of strokes stays the same, so nothing has to be hung up or taken down in between.
                page.plain(Spot::default(), Vec4::ZERO);
                continue;
            }
            let way = line.rotate(spark.way);
            let fall = 60.0 * since;
            let place = foot.lerp(top, spark.share) + way * since + Vec2::Y * fall * since;
            let speed = way + Vec2::Y * fall * 2.0;
            let length = (speed.length() * 0.022 * left).max(spark.thickness);
            let middle = place - speed.normalize_or_zero() * length * 0.5;
            let color = Vec4::new(1.0, (150.0 + 90.0 * left) / 255.0, (50.0 + 130.0 * left) / 255.0, left);
            page.strokes.push(Stroke::Plain { spot: Spot::around(middle.x, middle.y, length, spark.thickness), turn: speed.to_angle(), color, radius: spark.thickness * 0.5 });
        }
    }
}

