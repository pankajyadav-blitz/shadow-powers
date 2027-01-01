//! Turns a picture into 4 by 4 blocks the graphics card reads directly (BC7, mode 6): a quarter of the memory of plain pixels.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};

const BLOCK_SIDE: usize = 4;
const BLOCK_BYTES: usize = 16;
const AXIS_STEPS: usize = 3;
const ROWS_WORTH_A_THREAD: usize = 32;
/// How much of the second end colour each index takes, in 64ths.
const INDEX_SHARES: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

#[derive(Clone, Copy, PartialEq)]
pub struct PicturePacking {
    pub is_compact: bool,
    pub is_half_size: bool,
    pub sharpness_on_slopes: u16,
}

pub struct PackedPicture {
    pub picture: Image,
    /// Blocks need a height that divides by four; this share of the packed picture is the real one.
    pub height_share: f32,
}

struct Pixels {
    width: usize,
    height: usize,
    bytes: Vec<u8>,
}

impl Pixels {
    fn half(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let row_bytes = self.width * 4;
        let mut bytes = Vec::with_capacity(width * height * 4);
        for row in 0..height {
            let [upper, lower] = [row * 2, (row * 2 + 1).min(self.height - 1)].map(|row| &self.bytes[row * row_bytes..(row + 1) * row_bytes]);
            for column in 0..width {
                let (left, right) = (column * 8, (column * 2 + 1).min(self.width - 1) * 4);
                for channel in 0..4 {
                    let sum = [upper[left + channel], upper[right + channel], lower[left + channel], lower[right + channel]].map(u32::from).iter().sum::<u32>();
                    bytes.push(((sum + 2) / 4) as u8);
                }
            }
        }
        Self { width, height, bytes }
    }

    fn with_full_blocks(mut self) -> Self {
        let row_bytes = self.width * 4;
        let last_row = self.bytes[self.bytes.len() - row_bytes..].to_vec();
        while !self.height.is_multiple_of(BLOCK_SIDE) {
            self.bytes.extend(&last_row);
            self.height += 1;
        }
        self
    }

    fn block(&self, column: usize, row: usize) -> [[u8; 4]; 16] {
        std::array::from_fn(|index| {
            let x = (column * BLOCK_SIDE + index % BLOCK_SIDE).min(self.width - 1);
            let y = (row * BLOCK_SIDE + index / BLOCK_SIDE).min(self.height - 1);
            let start = (y * self.width + x) * 4;
            [self.bytes[start], self.bytes[start + 1], self.bytes[start + 2], self.bytes[start + 3]]
        })
    }

    fn write_blocks(&self, packed: &mut Vec<u8>) {
        let row_bytes = self.width.div_ceil(BLOCK_SIDE) * BLOCK_BYTES;
        let row_count = self.height.div_ceil(BLOCK_SIDE);
        let first_byte = packed.len();
        packed.resize(first_byte + row_bytes * row_count, 0);
        let free_cores = std::thread::available_parallelism().map_or(1, |cores| cores.get().saturating_sub(1).max(1));
        let rows_per_core = row_count.div_ceil(free_cores).max(ROWS_WORTH_A_THREAD);
        std::thread::scope(|threads| {
            for (part, part_bytes) in packed[first_byte..].chunks_mut(row_bytes * rows_per_core).enumerate() {
                threads.spawn(move || {
                    for (index, block) in part_bytes.chunks_exact_mut(BLOCK_BYTES).enumerate() {
                        let blocks_per_row = row_bytes / BLOCK_BYTES;
                        block.copy_from_slice(&packed_block(&self.block(index % blocks_per_row, part * rows_per_core + index / blocks_per_row)));
                    }
                });
            }
        });
    }
}

/// An end colour has seven bits per channel and one bit that all four channels share.
fn nearest_end(color: Vec4) -> ([u32; 4], u32) {
    let attempt = |shared: u32| {
        let channels = color.to_array().map(|channel| (((channel - shared as f32) / 2.0).round().clamp(0.0, 127.0)) as u32);
        let miss: f32 = channels.iter().zip(color.to_array()).map(|(channel, wanted)| ((channel * 2 + shared) as f32 - wanted).powi(2)).sum();
        (miss, channels, shared)
    };
    let (even, odd) = (attempt(0), attempt(1));
    let (_, channels, shared) = if even.0 < odd.0 { even } else { odd };
    (channels, shared)
}

fn packed_block(block: &[[u8; 4]; 16]) -> [u8; BLOCK_BYTES] {
    let colors = block.map(|color| Vec4::from_array(color.map(f32::from)));
    let middle = colors.iter().sum::<Vec4>() / 16.0;
    let (lowest, highest) = colors.iter().fold((colors[0], colors[0]), |(lowest, highest), color| (lowest.min(*color), highest.max(*color)));
    let mut axis = highest - lowest;
    for _ in 0..AXIS_STEPS {
        let turned = colors.iter().map(|color| (*color - middle) * (*color - middle).dot(axis)).sum::<Vec4>();
        axis = turned.try_normalize().unwrap_or(axis);
    }
    let axis = axis.normalize_or_zero();
    let (from, to) = colors.iter().map(|color| (*color - middle).dot(axis)).fold((0.0f32, 0.0f32), |(from, to), along| (from.min(along), to.max(along)));
    let [mut first, mut second] = [from, to].map(|along| nearest_end((middle + axis * along).clamp(Vec4::ZERO, Vec4::splat(255.0))));
    let real = |(channels, shared): ([u32; 4], u32)| Vec4::from_array(channels.map(|channel| (channel * 2 + shared) as f32));
    let way = real(second) - real(first);
    let scale = if way == Vec4::ZERO { 0.0 } else { 64.0 / way.length_squared() };
    let start = real(first);
    let mut indices = colors.map(|color| {
        let share = (color - start).dot(way) * scale;
        let near = ((share * 15.0 / 64.0).round().clamp(0.0, 15.0)) as usize;
        let candidates = near.saturating_sub(1)..=(near + 1).min(15);
        let miss = |index: &usize| (INDEX_SHARES[*index] as f32 - share).abs();
        candidates.min_by(|one, other| miss(one).total_cmp(&miss(other))).unwrap_or(near) as u128
    });
    if indices[0] > 7 {
        std::mem::swap(&mut first, &mut second);
        indices = indices.map(|index| 15 - index);
    }
    let mut bits: u128 = 1 << 6;
    let mut used = 7;
    let mut write = |number: u128, width: u32| {
        bits |= number << used;
        used += width;
    };
    for channel in 0..4 {
        write(first.0[channel].into(), 7);
        write(second.0[channel].into(), 7);
    }
    write(first.1.into(), 1);
    write(second.1.into(), 1);
    write(indices[0], 3);
    indices[1..].iter().for_each(|index| write(*index, 4));
    bits.to_le_bytes()
}

/// Adds the smaller copies that keep distant ground from flickering, and packs them all.
pub fn packed_picture(mut picture: Image, packing: PicturePacking) -> PackedPicture {
    let mut pixels = Pixels {
        width: picture.width() as usize,
        height: picture.height() as usize,
        bytes: picture.data.take().unwrap_or_default(),
    };
    if packing.is_half_size {
        pixels = pixels.half();
    }
    let real_height = pixels.height;
    if packing.is_compact {
        pixels = pixels.with_full_blocks();
    }
    let (packed_width, packed_height) = (pixels.width, pixels.height);
    let mut packed = Vec::with_capacity(packed_width * packed_height * if packing.is_compact { 4 } else { 16 } / 3 + 64);
    let mut copies = 1;
    loop {
        if packing.is_compact {
            pixels.write_blocks(&mut packed);
        } else {
            packed.extend(&pixels.bytes);
        }
        if pixels.width == 1 && pixels.height == 1 {
            break;
        }
        pixels = pixels.half();
        copies += 1;
    }
    picture.data = Some(packed);
    picture.texture_descriptor.size = Extent3d {
        width: packed_width as u32,
        height: packed_height as u32,
        depth_or_array_layers: 1,
    };
    picture.texture_descriptor.mip_level_count = copies;
    if packing.is_compact {
        picture.texture_descriptor.format = if picture.texture_descriptor.format.is_srgb() { TextureFormat::Bc7RgbaUnormSrgb } else { TextureFormat::Bc7RgbaUnorm };
    }
    picture.asset_usage = RenderAssetUsages::RENDER_WORLD;
    picture.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: packing.sharpness_on_slopes,
        ..ImageSamplerDescriptor::linear()
    });
    PackedPicture {
        picture,
        height_share: real_height as f32 / packed_height as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::TextureDimension;

    /// What a graphics card makes of a block, so the packing can be checked without one.
    fn unpacked_block(packed: &[u8]) -> [[u8; 4]; 16] {
        let bits = u128::from_le_bytes(packed.try_into().unwrap());
        let mut used = 7;
        let mut read = |width: u32| {
            let number = (bits >> used) & ((1 << width) - 1);
            used += width;
            number as u32
        };
        let ends: [[u32; 2]; 4] = std::array::from_fn(|_| [read(7), read(7)]);
        let shared = [read(1), read(1)];
        std::array::from_fn(|index| {
            let share = INDEX_SHARES[read(if index == 0 { 3 } else { 4 }) as usize];
            ends.map(|end| {
                let [first, second] = [0, 1].map(|side| end[side] * 2 + shared[side]);
                (((64 - share) * first + share * second + 32) >> 6) as u8
            })
        })
    }

    fn picture(width: u32, height: u32, color_at: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).flat_map(|(x, y)| color_at(x, y)).collect();
        Image::new(size, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
    }

    const PLAIN: PicturePacking = PicturePacking {
        is_compact: false,
        is_half_size: false,
        sharpness_on_slopes: 1,
    };

    #[test]
    fn smaller_copies_keep_the_average_colour() {
        let source = picture(8, 4, |x, _| if x % 2 == 0 { [200, 0, 40, 255] } else { [100, 0, 40, 255] });
        let packed = packed_picture(source.clone(), PLAIN).picture;
        assert_eq!(packed.texture_descriptor.mip_level_count, 4);
        let pixels = packed.data.unwrap();
        assert_eq!(pixels.len(), (8 * 4 + 4 * 2 + 2 + 1) * 4);
        assert_eq!(pixels[pixels.len() - 4..], [150, 0, 40, 255]);
        let half = packed_picture(source, PicturePacking { is_half_size: true, ..PLAIN }).picture;
        assert_eq!((half.width(), half.height()), (4, 2));
    }

    #[test]
    fn a_packed_picture_looks_like_the_original() {
        let source = picture(64, 30, |x, y| [(x * 3 + 20) as u8, (y * 4 + x) as u8, 90, if x < 32 { 255 } else { (y * 8) as u8 }]);
        let original = source.data.clone().unwrap();
        let packed = packed_picture(source, PicturePacking { is_compact: true, ..PLAIN });
        assert_eq!((packed.picture.width(), packed.picture.height()), (64, 32));
        assert_eq!(packed.height_share, 30.0 / 32.0);
        let blocks = packed.picture.data.unwrap();
        for (number, block) in blocks[..16 * 8 * BLOCK_BYTES].chunks(BLOCK_BYTES).enumerate() {
            for (index, color) in unpacked_block(block).into_iter().enumerate() {
                let (x, y) = (number % 16 * 4 + index % 4, number / 16 * 4 + index / 4);
                let start = (y.min(29) * 64 + x) * 4;
                for channel in 0..4 {
                    assert!(color[channel].abs_diff(original[start + channel]) <= 6, "{x} {y} {channel}");
                }
            }
        }
    }

    #[test]
    fn a_plain_block_stays_exact_to_one_step() {
        let block = unpacked_block(&packed_block(&[[131, 20, 255, 255]; 16]));
        assert!(block.iter().all(|color| color.iter().zip([131u8, 20, 255, 255]).all(|(packed, wanted)| packed.abs_diff(wanted) <= 1)));
    }
}
