//! The brushes of the menus: every one is a small shader that fills one rectangle of the window.

use crate::menus::easel::Spot;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// A colour as it is written in the design, with its cover.
pub fn hue(color: u32, cover: f32) -> Vec4 {
    let part = |shift: u32| (color >> shift & 255) as f32 / 255.0;
    Vec4::new(part(16), part(8), part(0), cover)
}

/// A flat sheet turned in space, seen from `eye`. Right, down and toward the player are positive; lengths in rem.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Sheet {
    eye: Vec4,
    origin: Vec4,
    across: Vec4,
    down: Vec4,
}

impl Sheet {
    /// `shift` moves the sheet after it was turned around `pivot`.
    pub fn turned(pivot: Vec3, turn: Quat, shift: Vec3, eye: Vec3) -> Self {
        let back = turn.inverse();
        let onto = |place: Vec3| back * (place - shift - pivot) + pivot;
        Self {
            eye: onto(eye).extend(1.0),
            origin: onto(Vec3::ZERO).extend(0.0),
            across: (back * Vec3::X).extend(0.0),
            down: (back * Vec3::Y).extend(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct Wash {
    start: Vec4,
    end: Vec4,
    shape: Vec4,
    span: Vec4,
}

/// Keep in step with `Look` in painted.wesl.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub struct PaintedLook {
    size: Vec4,
    margin: Vec4,
    fill: Vec4,
    tile: Vec4,
    place: Vec4,
    focus: Vec4,
    light: Vec4,
    fade: Vec4,
    cast_shape: Vec4,
    cast_color: Vec4,
    drop_shape: Vec4,
    drop_color: Vec4,
    dusk: Vec4,
    washes: [Wash; 4],
    line_colors: [Vec4; 3],
    line_places: [Vec4; 3],
    sheet: Sheet,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tile {
    Brass,
    Lacquer,
    Silk,
}

/// What one painted rectangle looks like. Every step adds a layer on top of the ones before, as listed in the shader.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub paint: PaintedLook,
    pub tile: Tile,
    pub picture: Option<Handle<Image>>,
}

const COVERS: f32 = 1.0;
const FITS: f32 = 2.0;
const HAS_HEIGHT: f32 = 3.0;
const HAS_WIDTH: f32 = 4.0;
const IS_BRUSH: f32 = 5.0;

impl Look {
    pub fn plain(fill: Vec4) -> Self {
        Self {
            paint: PaintedLook {
                size: Vec4::new(0.0, 0.0, 0.0, 1.0),
                margin: Vec4::ZERO,
                fill,
                tile: Vec4::new(1.0, 0.0, 0.0, 0.0),
                place: Vec4::ZERO,
                focus: Vec4::ZERO,
                light: Vec4::ONE,
                fade: Vec4::new(0.0, 0.0, 1.0, 0.0),
                cast_shape: Vec4::ZERO,
                cast_color: Vec4::ZERO,
                drop_shape: Vec4::ZERO,
                drop_color: Vec4::ZERO,
                dusk: Vec4::new(0.0, 0.0, 0.0, 1.0),
                washes: [Wash::default(); 4],
                line_colors: [Vec4::ZERO; 3],
                line_places: [Vec4::ZERO; 3],
                sheet: Sheet::default(),
            },
            tile: Tile::Lacquer,
            picture: None,
        }
    }

    pub fn clear() -> Self {
        Self::plain(Vec4::ZERO)
    }

    fn tiled(tile: Tile, width: f32, kind: f32, fill: Vec4) -> Self {
        let mut look = Self::plain(fill);
        look.tile = tile;
        look.paint.tile = Vec4::new(width, kind, 0.0, 0.0);
        look
    }

    pub fn brass(width: f32) -> Self {
        Self::tiled(Tile::Brass, width, 1.0, Vec4::ONE)
    }

    pub fn lacquer(width: f32) -> Self {
        Self::tiled(Tile::Lacquer, width, 1.0, Vec4::ONE)
    }

    /// Silk takes its colour from the dye below.
    pub fn silk(dye: u32, width: f32) -> Self {
        Self::tiled(Tile::Silk, width, 2.0, hue(dye, 1.0))
    }

    /// The stroke of a brush, drawn from left to right up to `reach`.
    pub fn brush(mark: &Handle<Image>, color: Vec4, reach: f32) -> Self {
        let mut look = Self::plain(color);
        look.picture = Some(mark.clone());
        look.paint.place = Vec4::new(IS_BRUSH, reach, 0.0, 0.0);
        look
    }

    fn with_picture(mut self, picture: &Handle<Image>, place: Vec4, focus: Vec2) -> Self {
        self.picture = Some(picture.clone());
        self.paint.place = place;
        self.paint.focus = focus.extend(0.0).extend(0.0);
        self
    }

    pub fn covered_by(self, picture: &Handle<Image>, focus: Vec2, zoom: f32) -> Self {
        self.with_picture(picture, Vec4::new(COVERS, 1.0, 1.0, zoom), focus)
    }

    /// The whole picture, inside these shares of the rectangle.
    pub fn holding(self, picture: &Handle<Image>, room: Vec2, focus: Vec2) -> Self {
        self.with_picture(picture, Vec4::new(FITS, room.x, room.y, 1.0), focus)
    }

    /// `middle` and `top` count from the corner of the rectangle.
    pub fn standing(self, picture: &Handle<Image>, middle: f32, top: f32, height: f32) -> Self {
        self.with_picture(picture, Vec4::new(HAS_HEIGHT, middle, top, height), Vec2::ZERO)
    }

    pub fn wide(self, picture: &Handle<Image>, middle: f32, top: f32, width: f32) -> Self {
        self.with_picture(picture, Vec4::new(HAS_WIDTH, middle, top, width), Vec2::ZERO)
    }

    pub fn lit(mut self, brightness: f32, saturation: f32) -> Self {
        (self.paint.light.x, self.paint.light.y) = (brightness, saturation);
        self
    }

    pub fn mirrored(mut self, is_mirrored: bool) -> Self {
        self.paint.light.w = if is_mirrored { -1.0 } else { 1.0 };
        self
    }

    /// The picture vanishes between these shares of its height.
    pub fn fading(mut self, from: f32, until: f32) -> Self {
        (self.paint.fade.x, self.paint.fade.y) = (from, until);
        self
    }

    fn washed(mut self, wash: Wash) -> Self {
        let free = self.paint.washes.iter_mut().find(|wash| wash.start.w + wash.end.w <= 0.0).expect("four washes are enough");
        *free = wash;
        self
    }

    /// From the left edge (0) to the right edge (1).
    pub fn across(self, start: (Vec4, f32), end: (Vec4, f32)) -> Self {
        self.washed(Wash { start: start.0, end: end.0, shape: Vec4::new(1.0, 0.0, 0.0, 0.0), span: Vec4::new(start.1, end.1, 0.0, 0.0) })
    }

    /// From the top edge (0) to the bottom edge (1).
    pub fn down(self, start: (Vec4, f32), end: (Vec4, f32)) -> Self {
        self.washed(Wash { start: start.0, end: end.0, shape: Vec4::new(0.0, 1.0, 0.0, 0.0), span: Vec4::new(start.1, end.1, 0.0, 0.0) })
    }

    pub fn around(self, middle: Vec2, radius: Vec2, start: (Vec4, f32), end: (Vec4, f32)) -> Self {
        self.washed(Wash { start: start.0, end: end.0, shape: middle.extend(radius.x).extend(radius.y), span: Vec4::new(start.1, end.1, 1.0, 0.0) })
    }

    /// A line of this thickness, `inset` away from the edge; a negative inset lies outside.
    pub fn line(mut self, inset: f32, thickness: f32, color: Vec4) -> Self {
        let free = self.paint.line_places.iter().position(|place| place.y <= 0.0).expect("three lines are enough");
        self.paint.line_places[free] = Vec4::new(inset, thickness, 0.0, 0.0);
        self.paint.line_colors[free] = color;
        self
    }

    /// Darkness that creeps in from the edges.
    pub fn dusk(mut self, strength: f32, reach: f32, inset: f32) -> Self {
        (self.paint.dusk.x, self.paint.dusk.y, self.paint.dusk.z) = (strength, reach, inset);
        self
    }

    pub fn rounded(mut self, radius: f32) -> Self {
        self.paint.size.z = radius;
        self
    }

    pub fn brightness(mut self, brightness: f32, saturation: f32) -> Self {
        (self.paint.fade.z, self.paint.dusk.w) = (brightness, saturation);
        self
    }

    pub fn cover(mut self, cover: f32) -> Self {
        self.paint.size.w *= cover;
        self
    }

    /// The shadow or the glow of the whole rectangle.
    pub fn casting(mut self, color: Vec4, down: f32, blur: f32) -> Self {
        self.paint.cast_shape = Vec4::new(0.0, down, blur, 0.0);
        self.paint.cast_color = color;
        self.with_margin(blur + down)
    }

    /// The shadow or the glow that follows the outline of the picture.
    pub fn dropping(mut self, color: Vec4, shift: Vec2, blur: f32) -> Self {
        self.paint.drop_shape = shift.extend(blur).extend(0.0);
        self.paint.drop_color = color;
        self
    }

    pub fn with_margin(mut self, margin: f32) -> Self {
        self.paint.margin = self.paint.margin.max(Vec4::splat(margin));
        self
    }

    pub fn on_sheet(mut self, sheet: Sheet, margin: f32) -> Self {
        self.paint.sheet = sheet;
        self.with_margin(margin)
    }

    /// The rectangle that is really drawn, with room for shadows.
    pub fn outline(&self, spot: Spot) -> Spot {
        let margin = self.paint.margin;
        Spot::new(spot.x - margin.x, spot.y - margin.y, spot.w + margin.x + margin.z, spot.h + margin.y + margin.w)
    }

    pub fn paint_at(&self, spot: Spot) -> PaintedLook {
        PaintedLook {
            size: Vec4::new(spot.w, spot.h, self.paint.size.z, self.paint.size.w),
            ..self.paint
        }
    }
}

/// Keep in step with `Look` in card.wesl.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct CardLook {
    pub sheet: Sheet,
    pub bounds: Vec4,
    pub lean: Vec4,
    /// Locked, chosen.
    pub marks: Vec4,
    pub glow: Vec4,
    pub sill_place: Vec4,
    pub rear_place: Vec4,
    pub seal_place: Vec4,
    pub padlock_place: Vec4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct InkLook {
    pub color: Vec4,
    pub size: Vec2,
    pub age_seconds: f32,
    pub seed: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct AirLook {
    pub color: Vec4,
    pub flake: Vec4,
    pub wind: Vec4,
    pub size: Vec4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct RoadLook {
    pub size: Vec2,
    pub offset: f32,
    pub fights_won: f32,
    pub fight_count: f32,
    pub second_part: f32,
    pub unused_a: f32,
    pub unused_b: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct CutLook {
    pub size: Vec2,
    pub low: f32,
    pub high: f32,
    pub age_seconds: f32,
    pub slash_seconds: f32,
    pub cut_seconds: f32,
    pub unused: f32,
}

macro_rules! brush {
    ($name:ident, $shader:literal { $($body:tt)* }) => {
        #[derive(Asset, AsBindGroup, TypePath, Clone)]
        pub struct $name { $($body)* }

        impl UiMaterial for $name {
            fn fragment_shader() -> ShaderRef {
                concat!("embedded://shaders/", $shader).into()
            }
        }
    };
}

brush!(Painted, "painted.wesl" {
    #[uniform(0)]
    pub look: PaintedLook,
    #[texture(1)]
    #[sampler(2)]
    pub tile: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub picture: Handle<Image>,
});
brush!(CardPaint, "card.wesl" {
    #[uniform(0)]
    pub look: CardLook,
    #[texture(1)]
    #[sampler(2)]
    pub brass: Handle<Image>,
    #[texture(3)]
    pub lacquer: Handle<Image>,
    #[texture(4)]
    #[sampler(5)]
    pub backdrop: Handle<Image>,
    #[texture(6)]
    pub portrait: Handle<Image>,
    #[texture(7)]
    pub boards: Handle<Image>,
});
brush!(InkPaint, "ink_burst.wesl" {
    #[uniform(0)]
    pub look: InkLook,
});
brush!(AirPaint, "weather_air.wesl" {
    #[uniform(0)]
    pub look: AirLook,
});
brush!(RoadPaint, "story_road.wesl" {
    #[uniform(0)]
    pub look: RoadLook,
});
brush!(CutPaint, "blade_cut.wesl" {
    #[uniform(0)]
    pub look: CutLook,
    #[texture(1)]
    #[sampler(2)]
    pub old_page: Handle<Image>,
});

/// The pictures every page needs; they stay in memory.
#[derive(Resource)]
pub struct PaintBox {
    brass: Handle<Image>,
    lacquer: Handle<Image>,
    silk: Handle<Image>,
    pub stroke: Handle<Image>,
    pub icon: Handle<Image>,
    pub white: Handle<Image>,
}

impl PaintBox {
    pub fn tile(&self, tile: Tile) -> &Handle<Image> {
        match tile {
            Tile::Brass => &self.brass,
            Tile::Lacquer => &self.lacquer,
            Tile::Silk => &self.silk,
        }
    }
}

pub fn only_for_drawing(settings: &mut ImageLoaderSettings) {
    settings.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
}

pub fn plugin(app: &mut App) {
    let assets = app.world().resource::<AssetServer>();
    // The other shaders of the menus import this one; nothing else keeps it.
    std::mem::forget(assets.load::<Shader>("embedded://shaders/menu_shared.wesl"));
    let repeating = |settings: &mut ImageLoaderSettings| {
        only_for_drawing(settings);
        settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
    };
    let tile = |name: &str| assets.load_builder().with_settings(repeating).load(crate::bundled_assets::bundled_path(&format!("cards/paint/{name}.webp")));
    let single = |name: &str| assets.load_builder().with_settings(only_for_drawing).load(crate::bundled_assets::bundled_path(&format!("cards/paint/{name}.webp")));
    let (brass, lacquer, silk, stroke, icon) = (tile("brass"), tile("lacquer"), tile("silk"), single("stroke"), single("icon"));
    let white = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
    app.insert_resource(PaintBox { brass, lacquer, silk, stroke, icon, white }).add_plugins((
        UiMaterialPlugin::<Painted>::default(),
        UiMaterialPlugin::<CardPaint>::default(),
        UiMaterialPlugin::<InkPaint>::default(),
        UiMaterialPlugin::<AirPaint>::default(),
        UiMaterialPlugin::<RoadPaint>::default(),
        UiMaterialPlugin::<CutPaint>::default(),
    ));
}
