//! Small pictures the game paints for itself at the start: rough stone with clouds, and the sprites of fire, smoke and snow.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use fight_core::random::SeededRandom;
use std::f32::consts::PI;

const GRAIN_SIDE: usize = 512;
const SPRITE_SIDE: usize = 128;
const PORE_CELLS: usize = 32;
const THREAD_COUNT: usize = 32;
pub const SPRITE_COLUMNS: usize = 4;
pub const SPRITE_ROWS: usize = 2;

/// The places of the sprites in their common picture.
#[derive(Clone, Copy, PartialEq)]
pub enum Sprite {
    Smoke(usize),
    Flame(usize),
    Snowflake,
    Leaf,
    Ember,
    Dust,
}

impl Sprite {
    pub fn cell(self) -> usize {
        match self {
            Self::Smoke(kind) => kind % 2,
            Self::Flame(kind) => 2 + kind % 2,
            Self::Snowflake => 4,
            Self::Leaf => 5,
            Self::Ember => 6,
            Self::Dust => 7,
        }
    }
}

#[derive(Resource)]
pub struct PaintedTextures {
    /// Slope in red and green, height in blue, soft clouds in alpha. Repeats without a seam.
    pub grain: Handle<Image>,
    /// Density in red, inner light in green.
    pub sprites: Handle<Image>,
    /// For the fighters: soft clouds in red, pores and leather cells in green, woven threads in blue.
    pub fibres: Handle<Image>,
}

pub fn plugin(app: &mut App) {
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let textures = PaintedTextures {
        grain: images.add(paint_grain()),
        sprites: images.add(paint_sprites()),
        fibres: images.add(paint_fibres()),
    };
    app.insert_resource(textures);
}

/// Random numbers on a grid that repeats, blended softly between the grid points.
struct RepeatingNoise {
    cells: usize,
    chances: Vec<f32>,
}

impl RepeatingNoise {
    fn new(cells: usize, random: &mut SeededRandom) -> Self {
        Self {
            cells,
            chances: (0..cells * cells).map(|_| random.between(0, 10_000) as f32 / 10_000.0).collect(),
        }
    }

    /// The place goes from 0 to 1 over the whole picture.
    fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * self.cells as f32, y * self.cells as f32);
        let corner = |column: usize, row: usize| {
            let (column, row) = (x.floor() as i32 + column as i32, y.floor() as i32 + row as i32);
            let side = self.cells as i32;
            self.chances[(row.rem_euclid(side) * side + column.rem_euclid(side)) as usize]
        };
        let ease = |share: f32| share * share * (3.0 - 2.0 * share);
        let (right, down) = (ease(x - x.floor()), ease(y - y.floor()));
        let upper = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * right;
        let lower = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * right;
        upper + (lower - upper) * down
    }
}

struct Clouds(Vec<(RepeatingNoise, f32)>);

impl Clouds {
    fn new(smallest_cells: usize, layers: usize, roughness: f32, random: &mut SeededRandom) -> Self {
        let weights: Vec<f32> = (0..layers).map(|layer| roughness.powi(layer as i32)).collect();
        let total: f32 = weights.iter().sum();
        Self(weights.into_iter().enumerate().map(|(layer, weight)| (RepeatingNoise::new(smallest_cells << layer, random), weight / total)).collect())
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        self.0.iter().map(|(noise, weight)| noise.at(x, y) * weight).sum()
    }
}

fn byte(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn finished_picture(width: usize, height: usize, mut pixels: Vec<u8>, format: TextureFormat, address_mode: ImageAddressMode, sharpness_on_slopes: u16) -> Image {
    let channels = pixels.len() / (width * height);
    let (mut start, mut copy_width, mut copy_height, mut copies) = (0, width, height, 1);
    while copy_width > 1 || copy_height > 1 {
        let (half_width, half_height) = ((copy_width / 2).max(1), (copy_height / 2).max(1));
        let end = pixels.len();
        for row in 0..half_height {
            for column in 0..half_width {
                for channel in 0..channels {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .into_iter()
                        .map(|(right, down)| {
                            let (x, y) = ((column * 2 + right).min(copy_width - 1), (row * 2 + down).min(copy_height - 1));
                            u32::from(pixels[start + (y * copy_width + x) * channels + channel])
                        })
                        .sum();
                    pixels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        (start, copy_width, copy_height) = (end, half_width, half_height);
        copies += 1;
    }
    let size = Extent3d {
        width: width as u32,
        height: height as u32,
        depth_or_array_layers: 1,
    };
    let mut picture = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    picture.data = Some(pixels);
    picture.texture_descriptor.mip_level_count = copies;
    picture.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address_mode,
        address_mode_v: address_mode,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: sharpness_on_slopes,
        ..ImageSamplerDescriptor::linear()
    });
    picture
}

fn paint_grain() -> Image {
    let mut random = SeededRandom::new(41);
    let (stone, clouds) = (Clouds::new(8, 6, 0.78, &mut random), Clouds::new(3, 6, 0.55, &mut random));
    let place = |index: usize| index as f32 / GRAIN_SIDE as f32;
    let heights: Vec<f32> = (0..GRAIN_SIDE * GRAIN_SIDE).map(|index| stone.at(place(index % GRAIN_SIDE), place(index / GRAIN_SIDE))).collect();
    let height = |column: usize, row: usize| heights[row % GRAIN_SIDE * GRAIN_SIDE + column % GRAIN_SIDE];
    let mut pixels = Vec::with_capacity(GRAIN_SIDE * GRAIN_SIDE * 16 / 3);
    for row in 0..GRAIN_SIDE {
        for column in 0..GRAIN_SIDE {
            let slope_across = height(column + 1, row) - height(column + GRAIN_SIDE - 1, row);
            let slope_along = height(column, row + 1) - height(column, row + GRAIN_SIDE - 1);
            pixels.extend([
                byte(0.5 + slope_across * 2.2),
                byte(0.5 + slope_along * 2.2),
                byte(0.5 + (height(column, row) - 0.5) * 1.6),
                byte(0.5 + (clouds.at(place(column), place(row)) - 0.5) * 1.5),
            ]);
        }
    }
    finished_picture(GRAIN_SIDE, GRAIN_SIDE, pixels, TextureFormat::Rgba8Unorm, ImageAddressMode::Repeat, 4)
}

fn paint_fibres() -> Image {
    let mut random = SeededRandom::new(77);
    let layers = [(6, 0.45), (14, 0.28), (34, 0.17), (90, 0.1)].map(|(cells, weight)| (RepeatingNoise::new(cells, &mut random), weight));
    let middles: Vec<Vec2> = (0..PORE_CELLS * PORE_CELLS).map(|_| Vec2::new(random.between(0, 1000) as f32, random.between(0, 1000) as f32) / 1000.0).collect();
    let mut pixels = Vec::with_capacity(GRAIN_SIDE * GRAIN_SIDE * 16 / 3);
    for row in 0..GRAIN_SIDE {
        for column in 0..GRAIN_SIDE {
            let (x, y) = (column as f32 / GRAIN_SIDE as f32, row as f32 / GRAIN_SIDE as f32);
            let clouds = layers.iter().map(|(noise, weight)| noise.at(x, y) * weight).sum::<f32>();
            let thread = Vec2::new(x, y) * THREAD_COUNT as f32;
            let (across, down) = ((thread.x.fract() * PI).sin(), (thread.y.fract() * PI).sin());
            let is_above = (thread.x as usize + thread.y as usize) % 2 == 1;
            let woven = if is_above { across * (0.55 + 0.45 * down) } else { down * (0.55 + 0.45 * across) };
            pixels.extend([byte(clouds), byte(wall_between_pores(x, y, &middles)), byte(woven), 255]);
        }
    }
    finished_picture(GRAIN_SIDE, GRAIN_SIDE, pixels, TextureFormat::Rgba8Unorm, ImageAddressMode::Repeat, 4)
}

/// Near zero between two cells and high inside one.
fn wall_between_pores(x: f32, y: f32, middles: &[Vec2]) -> f32 {
    let place = Vec2::new(x, y) * PORE_CELLS as f32;
    let (mut nearest, mut second) = (f32::MAX, f32::MAX);
    for (right, down) in (-1..=1).flat_map(|right| (-1..=1).map(move |down| (right, down))) {
        let cell = IVec2::new(place.x as i32 + right, place.y as i32 + down);
        let wrapped = cell.rem_euclid(IVec2::splat(PORE_CELLS as i32));
        let distance = (cell.as_vec2() + middles[wrapped.y as usize * PORE_CELLS + wrapped.x as usize]).distance(place);
        if distance < nearest {
            (nearest, second) = (distance, nearest);
        } else {
            second = second.min(distance);
        }
    }
    (second - nearest) * 1.7
}

fn smooth(from: f32, to: f32, number: f32) -> f32 {
    let share = ((number - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Density and inner light of a sprite at a place from -1 to 1; up is positive.
fn sprite_at(cell: usize, x: f32, y: f32, clouds: &Clouds) -> (f32, f32) {
    let distance = x.hypot(y);
    let border = 1.0 - smooth(0.82, 0.98, x.abs().max(y.abs()));
    let (across, along) = (x * 0.25 + 0.13 + cell as f32 * 0.31, y * 0.25 + 0.57);
    let cloud = clouds.at(across, along);
    let (density, inner_light) = match cell {
        0 | 1 => {
            let billow = clouds.at(across * 2.0 + 0.4, along * 2.0);
            let body = 1.0 - smooth(0.25, 0.95, distance + (cloud - 0.5) * 1.5);
            (body * (0.5 + billow * 0.9), 0.5 + (billow - clouds.at(across * 2.0 + 0.46, along * 2.0 - 0.08)) * 3.0 + y * 0.25)
        }
        2 | 3 => {
            let licking = (clouds.at(across * 1.5, along * 1.5) - 0.5) * 1.5;
            let height = (y + 1.0) / 2.0;
            let width = 0.62 * (1.0 - height).max(0.0).powf(0.65) * smooth(-0.02, 0.22, height) + 0.02;
            let aside = (x + licking * height * 1.1).abs() / width;
            let body = (1.0 - smooth(0.25, 1.0, aside)) * (1.0 - smooth(0.7, 0.98, height));
            (body, body * body * (1.0 - height * 0.7))
        }
        4 => {
            let angle = y.atan2(x);
            let arm = (angle * 3.0).cos().abs().powi(10);
            let body = (1.0 - smooth(0.0, 0.3, distance)) + arm * (1.0 - smooth(0.2, 0.72, distance)) * 0.55;
            (body.min(1.0), 0.5)
        }
        5 => {
            let (length, width) = (x * 0.8 + y * 0.6, y * 0.8 - x * 0.6);
            let half_width = 0.34 * (1.0 - (length / 0.86).powi(2)).max(0.0).powf(0.7);
            let body = 1.0 - smooth(0.85, 1.1, width.abs() / half_width.max(0.001));
            (body, 0.45 + 0.3 * (width * 9.0).clamp(-1.0, 1.0) - (1.0 - smooth(0.0, 0.05, width.abs())) * 0.3)
        }
        6 => {
            let core = 1.0 - smooth(0.05, 0.3, distance);
            let halo = (1.0 - smooth(0.0, 0.9, distance)).powi(3) * 0.5;
            ((core + halo).min(1.0), core)
        }
        _ => {
            let body = 1.0 - smooth(0.1, 0.9, (x * 0.8).hypot(y * 1.35) + (cloud - 0.5) * 1.2);
            (body * (0.35 + 0.65 * clouds.at(across * 4.0, along * 4.0)), 0.45 + y * 0.3)
        }
    };
    (density * border, inner_light)
}

fn paint_sprites() -> Image {
    let clouds = Clouds::new(5, 6, 0.6, &mut SeededRandom::new(97));
    let (width, height) = (SPRITE_COLUMNS * SPRITE_SIDE, SPRITE_ROWS * SPRITE_SIDE);
    let mut pixels = Vec::with_capacity(width * height * 8 / 3);
    for row in 0..height {
        for column in 0..width {
            let cell = row / SPRITE_SIDE * SPRITE_COLUMNS + column / SPRITE_SIDE;
            let inside = |index: usize| (index % SPRITE_SIDE) as f32 / SPRITE_SIDE as f32 * 2.0 - 1.0 + 1.0 / SPRITE_SIDE as f32;
            let (density, inner_light) = sprite_at(cell, inside(column), -inside(row), &clouds);
            pixels.extend([byte(density), byte(inner_light)]);
        }
    }
    finished_picture(width, height, pixels, TextureFormat::Rg8Unorm, ImageAddressMode::ClampToEdge, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_repeats_without_a_seam() {
        let clouds = Clouds::new(3, 5, 0.6, &mut SeededRandom::new(3));
        for step in 0..20 {
            let along = step as f32 / 20.0;
            assert!((clouds.at(0.0, along) - clouds.at(1.0, along)).abs() < 1e-3);
            assert!((clouds.at(along, 0.0) - clouds.at(along, 1.0)).abs() < 1e-3);
        }
    }

    #[test]
    fn every_sprite_is_clear_at_its_border_and_full_inside() {
        let clouds = Clouds::new(5, 6, 0.6, &mut SeededRandom::new(97));
        for cell in 0..SPRITE_COLUMNS * SPRITE_ROWS {
            let places = || (0..40).flat_map(|row| (0..40).map(move |column| (column as f32 / 19.5 - 1.0, row as f32 / 19.5 - 1.0)));
            let densities: Vec<f32> = places().map(|(x, y)| sprite_at(cell, x, y, &clouds).0).collect();
            assert!(densities.iter().copied().fold(0.0, f32::max) > 0.6, "sprite {cell} is empty");
            assert!(places().zip(&densities).filter(|((x, y), _)| x.abs().max(y.abs()) > 0.99).all(|(_, density)| *density < 0.01), "sprite {cell} is cut");
        }
    }
}
