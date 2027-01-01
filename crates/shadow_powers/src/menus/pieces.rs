//! What all pages share: writing, plates, brush marks, hanging cloth, the beam at the top and the keys at the bottom.

use crate::bundled_assets::bundled_path;
use crate::menus::easel::{Easel, Hand, Letters, Spot, Stroke, Workshop, Writing, rem_pixels};
use crate::menus::painting::{AirLook, Look, PaintBox, Sheet, hue, only_for_drawing};
use crate::progress::Progress;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use fight_core::{FighterName, Weapon};
use std::collections::HashMap;

pub const TEXT: u32 = 0xf1e6d3;
pub const QUIET: u32 = 0xbba890;
pub const LIGHT_BRASS: u32 = 0xf7dfa8;
pub const BRASS: u32 = 0xcf9c4e;
pub const HEADING: u32 = 0xfff1d8;
pub const CINNABAR: u32 = 0xa9301d;
pub const NIGHT: u32 = 0x0b0707;
pub const INK_ON_BRASS: u32 = 0x241304;
pub const YOU: u32 = 0x86b0f2;
pub const TEAM_MATE: u32 = 0x74c79d;
pub const ENEMY: u32 = 0xee7560;
pub const PAGE_HEIGHT: f32 = 47.6;
pub const BEAM_HEIGHT: f32 = 4.2;
const MARK_SECONDS: f32 = 0.32;

/// Card pictures live only as long as a page shows them.
#[derive(Resource, Default)]
pub struct Pictures(HashMap<(&'static str, &'static str), Handle<Image>>);

impl Pictures {
    fn get(&mut self, assets: &AssetServer, folder: &'static str, name: &'static str) -> Handle<Image> {
        let load = || assets.load_builder().with_settings(only_for_drawing).load(bundled_path(&format!("cards/{folder}/{name}.webp")));
        self.0.entry((folder, name)).or_insert_with(load).clone()
    }

    pub fn forget(&mut self) {
        self.0.clear();
    }
}

#[derive(Clone, Copy)]
pub struct Ink {
    pub hand: Hand,
    pub size: f32,
    pub color: Vec4,
    pub line_height: f32,
    shadow: Vec2,
}

impl Ink {
    fn new(hand: Hand, size: f32, color: u32) -> Self {
        Self { hand, size, color: hue(color, 1.0), line_height: if hand == Hand::Carved { 1.0 } else { 1.3 }, shadow: Vec2::new(0.06, 0.45) }
    }

    pub fn carved(size: f32, color: u32) -> Self {
        Self::new(Hand::Carved, size, color)
    }

    pub fn strong(size: f32, color: u32) -> Self {
        Self::new(Hand::Strong, size, color)
    }

    pub fn plain(size: f32, color: u32) -> Self {
        Self::new(Hand::Plain, size, color)
    }

    pub fn spaced(self, line_height: f32) -> Self {
        Self { line_height, ..self }
    }

    pub fn faded(mut self, cover: f32) -> Self {
        self.color.w *= cover;
        self
    }

    pub fn shadowed(self, distance: f32, cover: f32) -> Self {
        Self { shadow: Vec2::new(distance, cover), ..self }
    }

    pub fn on_silk(self) -> Self {
        self.shadowed(0.0, 0.0)
    }

    pub fn row(self) -> f32 {
        self.size * self.line_height
    }
}

pub fn ease_out(share: f32) -> f32 {
    1.0 - (1.0 - share).powi(3)
}

pub fn smooth(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

/// One page while it is painted.
pub struct Page<'a> {
    pub strokes: &'a mut Vec<Stroke>,
    pub paints: &'a PaintBox,
    pub letters: &'a Letters,
    pub pictures: &'a mut Pictures,
    pub assets: &'a AssetServer,
    /// Width and height of the window in rem.
    pub size: Vec2,
    pub clock: f32,
    pub opened_at: f32,
    /// Somebody who asked their computer for less movement gets none here either.
    pub is_calm: bool,
    /// Set while anything is still on its way, so the page is painted again.
    pub is_moving: bool,
}

impl Page<'_> {
    pub fn picture(&mut self, folder: &'static str, name: &'static str) -> Handle<Image> {
        self.pictures.get(self.assets, folder, name)
    }

    /// From 0 to 1 within so many seconds after a moment.
    pub fn share(&mut self, since: f32, delay: f32, seconds: f32) -> f32 {
        if self.is_calm {
            return 1.0;
        }
        let share = ((self.clock - since - delay) / seconds).clamp(0.0, 1.0);
        self.is_moving |= share < 1.0;
        share
    }

    /// Slow movement that never ends, from -1 to 1.
    pub fn sway(&mut self, seconds: f32, phase: f32) -> f32 {
        if self.is_calm {
            return 0.0;
        }
        self.is_moving = true;
        (self.clock / seconds * std::f32::consts::TAU + phase).sin()
    }

    pub fn paint(&mut self, spot: Spot, look: Look) {
        self.paint_turned(spot, 0.0, look);
    }

    pub fn paint_turned(&mut self, spot: Spot, turn: f32, look: Look) {
        self.strokes.push(Stroke::Painted { spot, turn, look: Box::new(look) });
    }

    pub fn plain(&mut self, spot: Spot, color: Vec4) {
        self.strokes.push(Stroke::Plain { spot, turn: 0.0, color, radius: 0.0 });
    }

    pub fn diamond(&mut self, x: f32, y: f32, size: f32, fill: Vec4, edge: Vec4) {
        let turn = std::f32::consts::FRAC_PI_4;
        self.strokes.push(Stroke::Plain { spot: Spot::around(x, y, size, size), turn, color: edge, radius: 0.0 });
        self.strokes.push(Stroke::Plain { spot: Spot::around(x, y, size - 0.24, size - 0.24), turn, color: fill, radius: 0.0 });
    }

    pub fn width(&self, words: &str, ink: Ink) -> f32 {
        self.letters.width(words, ink.hand, ink.size)
    }

    /// Returns where the words end.
    pub fn write(&mut self, x: f32, y: f32, words: &str, ink: Ink) -> f32 {
        let width = self.width(words, ink);
        self.strokes.push(Stroke::Words(Writing {
            x,
            y,
            words: words.into(),
            hand: ink.hand,
            size: ink.size,
            color: ink.color,
            line_height: ink.line_height,
            shadow: ink.shadow,
            turn: 0.0,
            width,
        }));
        x + width
    }

    pub fn write_middle(&mut self, middle: f32, y: f32, words: &str, ink: Ink) {
        let width = self.width(words, ink);
        self.write(middle - width * 0.5, y, words, ink);
    }

    pub fn write_right(&mut self, right: f32, y: f32, words: &str, ink: Ink) {
        let width = self.width(words, ink);
        self.write(right - width, y, words, ink);
    }

    /// Returns the y below the last line.
    pub fn write_lines(&mut self, x: f32, y: f32, width: f32, words: &str, ink: Ink) -> f32 {
        let lines = self.letters.lines(words, ink.hand, ink.size, width, 0.0);
        self.write(x, y, &lines.join("\n"), ink);
        y + ink.row() * lines.len() as f32
    }

    pub fn write_lines_middle(&mut self, middle: f32, y: f32, width: f32, words: &str, ink: Ink) -> f32 {
        let lines = self.letters.lines(words, ink.hand, ink.size, width, 0.0);
        for (number, line) in lines.iter().enumerate() {
            self.write_middle(middle, y + ink.row() * number as f32, line, ink);
        }
        y + ink.row() * lines.len() as f32
    }

    /// A strong word in front, then the rest of the sentence in the same lines.
    pub fn write_labelled(&mut self, x: f32, y: f32, width: f32, (label, label_color): (&str, u32), words: &str, ink: Ink) -> f32 {
        let start = self.write(x, y, label, Ink { hand: Hand::Strong, color: hue(label_color, 1.0), ..ink }) + ink.size * 0.25;
        let lines = self.letters.lines(words, ink.hand, ink.size, width, start - x);
        self.write(start, y, &lines[0], ink);
        if lines.len() > 1 {
            self.write(x, y + ink.row(), &lines[1..].join("\n"), ink);
        }
        y + ink.row() * lines.len() as f32
    }

    /// Words that read from bottom to top.
    pub fn write_upward(&mut self, middle_x: f32, bottom: f32, words: &str, ink: Ink) {
        let width = self.width(words, ink);
        self.strokes.push(Stroke::Words(Writing {
            x: middle_x - width * 0.5,
            y: bottom - width * 0.5 - ink.row() * 0.5,
            words: words.into(),
            hand: ink.hand,
            size: ink.size,
            color: ink.color,
            line_height: ink.line_height,
            shadow: Vec2::ZERO,
            turn: -std::f32::consts::FRAC_PI_2,
            width,
        }));
    }

    pub fn whole(&self) -> Spot {
        Spot::new(0.0, 0.0, self.size.x, self.size.y)
    }

    /// The lacquered wall behind pages without an arena.
    pub fn wall(&mut self) {
        let look = Look::lacquer(60.0)
            .around(Vec2::new(0.5, 0.4), Vec2::new(0.9, 0.75), (hue(0x5b3a24, 0.33), 0.0), (hue(0x5b3a24, 0.0), 0.6))
            .around(Vec2::new(0.5, 0.45), Vec2::new(1.2, 1.0), (hue(0x060303, 0.0), 0.45), (hue(0x060303, 0.82), 1.0));
        self.paint(self.whole(), look);
    }

    /// The arena behind a page, with the shades of that page on top.
    pub fn place(&mut self, arena: usize, shades: impl Fn(Look) -> Look) {
        let picture = self.picture("arenas", ARENA_CARDS[arena].picture);
        let (x, y) = (self.size.x * 0.02, self.size.y * 0.02);
        let look = shades(Look::clear().covered_by(&picture, Vec2::splat(0.5), 1.0));
        self.paint(Spot::new(-x, -y, self.size.x + x * 2.0, self.size.y + y * 2.0), look);
    }

    pub fn air(&mut self, arena: usize, spot: Spot) {
        self.strokes.push(Stroke::Air { spot, look: air_look(ARENA_CARDS[arena].air, spot, self.is_calm) });
    }

    /// A brush mark that is drawn from left to right when something is chosen, and taken back afterwards.
    pub fn mark(&mut self, spot: Spot, changed_at: f32, is_chosen: bool) {
        let share = smooth(self.share(changed_at, 0.0, MARK_SECONDS));
        let reach = if is_chosen { share } else { 1.0 - share };
        if reach > 0.0 {
            let look = Look::brush(&self.paints.stroke, hue(CINNABAR, 1.0), reach);
            self.paint(spot, look);
        }
    }

    /// One choice of a list. `was_chosen` is the one the mark comes from.
    pub fn entry(&mut self, spot: Spot, entry: &Entry) {
        let baseline = spot.y + (spot.h - entry.size * 1.15) * 0.5;
        if entry.is_chosen || entry.was_chosen {
            self.mark(Spot::new(spot.x - 0.4, spot.y - 0.1, spot.w + 1.4, spot.h + 0.2), entry.changed_at, entry.is_chosen);
        }
        let share = if entry.is_chosen { ease_out(self.share(entry.changed_at, 0.0, 0.25)) } else { 0.0 };
        if entry.is_chosen {
            self.diamond(spot.x - 0.55, spot.y + spot.h * 0.5, 0.75, hue(BRASS, 1.0), hue(LIGHT_BRASS, 1.0));
        }
        let cover = if entry.is_open { 1.0 } else { 0.45 };
        let name = Ink::carved(entry.size, TEXT).spaced(1.15).faded(cover);
        let start = if entry.is_centered { spot.x + (spot.w - self.width(entry.name, name)) * 0.5 } else { spot.x + entry.indent + share * 0.5 };
        let end = self.write(start, baseline, entry.name, name);
        if !entry.words.is_empty() && (entry.is_chosen || entry.always_tells) {
            let words = Ink::plain(entry.words_size, if entry.is_chosen { 0xffe9d6 } else { QUIET }).faded(if entry.is_chosen { share } else { 1.0 });
            let start = entry.words_at.map_or(end + 1.2, |words_at| (spot.x + words_at).max(end + 0.8));
            self.write(start, baseline + entry.size * 0.93 - entry.words_size * 1.0, entry.words, words);
        }
    }

    /// A brass plate with dark letters.
    pub fn plate(&mut self, spot: Spot, key: Option<&str>, words: &str, is_chosen: bool, is_open: bool) {
        let mut look = Look::brass(15.0)
            .down((hue(0xffe9b8, 0.69), 0.0), (hue(0xeac47d, 0.5), 0.45))
            .down((hue(0xb9853f, 0.0), 0.45), (hue(0xb9853f, 0.35), 1.0))
            .line(0.0, 0.14, hue(0x5d3c12, 0.67))
            .line(0.14, 0.08, hue(0xffecbd, 0.33))
            .rounded(0.22)
            .casting(hue(0x000000, 0.6), 0.7, 0.9);
        if !is_open {
            look = look.brightness(0.55, 0.2);
        } else if is_chosen {
            look = look.brightness(1.14, 1.05).line(-0.34, 0.16, hue(LIGHT_BRASS, 1.0));
        }
        self.paint(Spot::new(spot.x, spot.y + 0.3, spot.w, spot.h), Look::plain(hue(0x4b2f0e, 1.0)).rounded(0.22));
        self.paint(spot, look);
        let ink = Ink::carved(1.45, INK_ON_BRASS).spaced(1.1).shadowed(0.05, 0.0);
        let key_width = if key.is_some() { 2.25 } else { 0.0 };
        let start = spot.x + (spot.w - self.width(words, ink) - key_width) * 0.5;
        if let Some(key) = key {
            self.key(start, spot.y + spot.h * 0.5 - 0.78, key, 1.55, 1.0);
        }
        self.write(start + key_width, spot.y + (spot.h - ink.row()) * 0.5, words, ink);
    }

    /// A key of the keyboard; returns its width.
    pub fn key(&mut self, x: f32, y: f32, letter: &str, height: f32, cover: f32) -> f32 {
        let ink = Ink::strong(height * 0.62, LIGHT_BRASS).spaced(1.0).shadowed(0.0, 0.0).faded(cover);
        let width = (self.width(letter, ink) + height * 0.46).max(height);
        self.strokes.push(Stroke::Plain { spot: Spot::new(x, y + 0.12, width, height), turn: 0.0, color: hue(0x4b3518, cover), radius: 0.2 });
        self.strokes.push(Stroke::Plain { spot: Spot::new(x, y, width, height), turn: 0.0, color: hue(0x7a5a2e, cover), radius: 0.2 });
        self.strokes.push(Stroke::Plain { spot: Spot::new(x, y, width, height).inset(0.06), turn: 0.0, color: hue(0x0e0909, cover), radius: 0.15 });
        self.write_middle(x + width * 0.5, y + (height - ink.row()) * 0.5, letter, ink);
        width
    }

    /// The brass rods at the top and the bottom of hanging cloth.
    pub fn rods(&mut self, spot: Spot, beyond: f32, thickness: f32) {
        for middle in [spot.y, spot.bottom()] {
            let rod = Spot::new(spot.x - beyond, middle - thickness * 0.5, spot.w + beyond * 2.0, thickness);
            let look = Look::brass(14.0)
                .down((hue(0xffe9b4, 0.4), 0.0), (hue(0xffe9b4, 0.0), 0.35))
                .down((hue(0x1d0d03, 0.0), 0.35), (hue(0x1d0d03, 0.6), 1.0))
                .rounded(thickness * 0.5)
                .casting(hue(0, 0.6), 0.4, 0.7);
            self.paint(rod, look);
        }
    }

    /// A banner with the painted cloth of a fighter.
    pub fn banner(&mut self, spot: Spot, fighter: FighterName) {
        let cloth = self.picture("powers", model_of(fighter));
        let look = Look::clear()
            .covered_by(&cloth, Vec2::new(0.5, 0.3), 1.0)
            .line(0.0, 0.5, hue(0, 0.4))
            .line(0.5, 0.12, hue(0xe2b76a, 0.47))
            .casting(hue(0, 0.7), 1.2, 2.2);
        self.paint(spot, look);
        self.rods(spot, 1.2, 1.0);
    }

    /// Light silk with dark writing on it.
    pub fn scroll(&mut self, spot: Spot, beyond: f32, thickness: f32) {
        let look = Look::silk(0xdccaa6, 11.0)
            .across((hue(0, 0.2), 0.0), (hue(0, 0.0), 0.09))
            .across((hue(0, 0.0), 0.91), (hue(0, 0.2), 1.0))
            .casting(hue(0, 0.7), 1.2, 2.2);
        self.paint(spot, look);
        self.rods(spot, beyond, thickness);
    }

    /// A lacquered panel between two brass lines.
    pub fn panel(&mut self, spot: Spot, edge: f32) {
        self.paint(spot, Look::lacquer(50.0).casting(hue(0, 0.75), 1.4, 2.6));
        for y in [spot.y, spot.bottom() - edge] {
            self.paint(Spot::new(spot.x, y, spot.w, edge), Look::brass(15.0));
        }
    }

    pub fn lantern(&mut self, x: f32, y: f32, width: f32, glow: f32, sway: f32) {
        let height = width * LANTERN_HEIGHT;
        let (sine, cosine) = sway.sin_cos();
        // The lantern swings around its hook, not around its middle.
        let middle = (x + width * 0.5 - sine * height * 0.5, y + cosine * height * 0.5);
        let dark = self.picture("paint", "lantern_dark");
        self.paint_turned(Spot::around(middle.0, middle.1, width, height), sway, Look::clear().covered_by(&dark, Vec2::splat(0.5), 1.0));
        if glow > 0.0 {
            let lit = self.picture("paint", "lantern_lit");
            let room = width * LANTERN_GLOW_ROOM;
            self.paint_turned(Spot::around(middle.0, middle.1, room, room), sway, Look::clear().covered_by(&lit, Vec2::splat(0.5), 1.0).cover(glow));
        }
    }

    pub fn padlock(&mut self, middle_x: f32, top: f32, width: f32) {
        let picture = self.picture("paint", "padlock");
        self.paint(Spot::new(middle_x - width * 0.5, top, width, width * 1.235), Look::clear().covered_by(&picture, Vec2::splat(0.5), 1.0));
    }

    /// A small red stamp, a little turned.
    pub fn stamp(&mut self, right: f32, y: f32, words: &str, size: f32, turn: f32, (paper, letters): (u32, u32)) {
        let ink = Ink::carved(size, letters).shadowed(0.0, 0.0);
        let width = self.width(words, ink) + size * 1.0;
        let height = size * 1.75;
        let spot = Spot::new(right - width, y, width, height);
        let look = Look::plain(hue(paper, 1.0)).rounded(0.18).line(0.0, 0.08, hue(0xffd9c0, 0.4)).casting(hue(0, 0.5), 0.25, 0.4);
        self.paint_turned(spot, turn, look);
        let words_width = self.width(words, ink);
        self.strokes.push(Stroke::Words(Writing {
            x: spot.x + (width - words_width) * 0.5,
            y: y + (height - ink.row()) * 0.5,
            words: words.into(),
            hand: ink.hand,
            size: ink.size,
            color: ink.color,
            line_height: 1.0,
            shadow: Vec2::ZERO,
            turn,
            width: words_width,
        }));
    }

    pub fn on_turned_sheet(&mut self, spot: Spot, look: Look, sheet: Sheet, margin: f32) {
        self.paint(spot, look.on_sheet(sheet, margin));
    }
}

/// The lantern picture is this many times as high as it is wide; its light reaches this far.
const LANTERN_HEIGHT: f32 = 92.0 / 74.0;
const LANTERN_GLOW_ROOM: f32 = 128.0 / 74.0;

pub struct Entry<'a> {
    pub name: &'a str,
    pub words: &'a str,
    pub size: f32,
    pub words_size: f32,
    pub words_at: Option<f32>,
    pub always_tells: bool,
    pub indent: f32,
    pub is_centered: bool,
    pub is_open: bool,
    pub is_chosen: bool,
    pub was_chosen: bool,
    pub changed_at: f32,
}

impl Default for Entry<'_> {
    fn default() -> Self {
        Self {
            name: "",
            words: "",
            size: 1.95,
            words_size: 1.12,
            words_at: None,
            always_tells: false,
            indent: 1.2,
            is_centered: false,
            is_open: true,
            is_chosen: false,
            was_chosen: false,
            changed_at: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Air {
    Snow,
    Embers,
    Petals,
    Leaves,
    Rain,
    Dust,
}

pub struct ArenaCard {
    pub picture: &'static str,
    pub air: Air,
    pub words: &'static str,
}

const fn arena_card(picture: &'static str, air: Air, words: &'static str) -> ArenaCard {
    ArenaCard { picture, air, words }
}

/// In the order of `ARENAS`.
pub static ARENA_CARDS: [ArenaCard; 12] = [
    arena_card("blood_moon_temple", Air::Petals, "Red leaves fall under a huge moon."),
    arena_card("volcano_fortress", Air::Embers, "Chains, lava and hot embers in the air."),
    arena_card("moonlit_snow_temple", Air::Snow, "Quiet snow and blue lamps."),
    arena_card("himalaya_sunrise", Air::Snow, "Prayer flags above the clouds."),
    arena_card("mountain_sea_coast", Air::Dust, "A lighthouse and old ships in the mist."),
    arena_card("haryana_battlefield", Air::Dust, "War chariots in the evening dust."),
    arena_card("rajasthan_desert_fort", Air::Dust, "Camels pass behind the great gate."),
    arena_card("jungle_temple", Air::Leaves, "Sun rays through old trees."),
    arena_card("storm_monastery", Air::Rain, "Lightning strikes around the pagoda."),
    arena_card("varanasi_ghats", Air::Embers, "A thousand lamps on the river."),
    arena_card("bamboo_forest", Air::Leaves, "Green light between tall stems."),
    arena_card("crystal_cave", Air::Dust, "Crystals glow in the blue dark."),
];

fn air_look(air: Air, spot: Spot, is_calm: bool) -> AirLook {
    // Colour, half width and height, turning, swaying, wind, cells across and down.
    let (color, flake, turning, swaying, wind, cells) = match air {
        Air::Snow => (0xffffff, [0.14, 0.14], 0.0, 1.0, [-0.5, 3.6], [8.0, 6.0]),
        Air::Embers => (0xff9a4a, [0.13, 0.13], 0.0, 1.0, [0.6, -3.2], [7.0, 5.0]),
        Air::Petals => (0xff6a5a, [0.25, 0.1], 1.0, 1.4, [1.6, 2.8], [6.0, 4.0]),
        Air::Leaves => (0xa8c46a, [0.28, 0.11], 1.0, 1.4, [1.5, 3.2], [5.0, 3.0]),
        Air::Rain => (0xc9d6ff, [0.04, 0.85], 0.0, 0.0, [1.4, 42.0], [11.0, 6.0]),
        Air::Dust => (0xffe0b0, [0.11, 0.11], 0.0, 1.2, [0.9, -0.4], [6.0, 4.0]),
    };
    AirLook {
        color: hue(color, 0.92),
        flake: Vec4::new(flake[0], flake[1], turning, swaying),
        wind: Vec4::new(wind[0], wind[1], 0.0, if is_calm { 0.0 } else { 1.0 }),
        size: Vec4::new(spot.w, spot.h, 85.0 / cells[0] * 0.75, PAGE_HEIGHT / cells[1] * 0.75),
    }
}

pub fn model_of(fighter: FighterName) -> &'static str {
    crate::cast::describe_fighter(fighter).model
}

pub fn picture_of(weapon: Weapon) -> &'static str {
    crate::cast::weapon_model(weapon).unwrap_or("fists")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tab {
    Home,
    Story,
    Fighters,
    Weapons,
    Arenas,
    Friends,
}

pub const TABS: [(Tab, &str); 6] =
    [(Tab::Home, "Home"), (Tab::Story, "Story"), (Tab::Fighters, "Fighters"), (Tab::Weapons, "Weapons"), (Tab::Arenas, "Arenas"), (Tab::Friends, "Friends")];

/// What the beam shows: where the player is, who they are, and how far it has come down.
pub struct Beam {
    pub tab: Option<Tab>,
    pub old_tab: Option<Tab>,
    pub changed_at: f32,
    pub lowered: f32,
}

pub fn draw_beam(page: &mut Page, beam: &Beam, fighter: FighterName, weapon: Weapon) {
    let y = (beam.lowered - 1.0) * (BEAM_HEIGHT + 2.0);
    let middle = y + BEAM_HEIGHT * 0.5 - 0.1;
    page.paint(Spot::new(0.0, y, page.size.x, BEAM_HEIGHT), Look::lacquer(50.0).casting(hue(0, 0.67), 0.5, 1.2));
    page.paint(Spot::new(0.0, y + BEAM_HEIGHT - 0.26, page.size.x, 0.26), Look::brass(15.0));
    let icon = page.paints.icon.clone();
    page.paint(Spot::new(2.0, middle - 1.35, 2.7, 2.7), Look::clear().covered_by(&icon, Vec2::splat(0.5), 1.0));
    let (large, small) = (Ink::carved(1.45, LIGHT_BRASS), Ink::carved(1.0, LIGHT_BRASS));
    let mut x = page.write(5.3, middle - 0.72, "Rise", large) + 0.38;
    x = page.write(x, middle - 0.36, "of", small) + 0.38;
    x = page.write(x, middle - 0.72, "Fighters", large) + 1.7;
    x += page.key(x, middle - 0.78, "Q", 1.55, 1.0) + 0.7;
    let name_ink = |is_here: bool| Ink::strong(1.3, if is_here { 0xfff6e4 } else { QUIET });
    for (tab, name) in TABS {
        let is_here = beam.tab == Some(tab);
        let width = page.width(name, name_ink(is_here)) + 2.7;
        if is_here || beam.old_tab == Some(tab) {
            page.mark(Spot::new(x - 0.1, middle - 1.3, width + 0.2, 2.6), beam.changed_at, is_here);
        }
        page.write(x + 1.35, middle - 0.85, name, name_ink(is_here));
        x += width;
    }
    page.key(x + 0.7, middle - 0.78, "E", 1.55, 1.0);
    let (name, words) = (crate::cast::describe_fighter(fighter).name, format!("with the {}", crate::cast::weapon_label(weapon).to_lowercase()));
    let (strong, quiet) = (Ink::strong(1.15, TEXT), Ink::plain(1.15, QUIET));
    let start = page.size.x - 2.0 - page.width(name, strong) - page.width(&words, quiet) - 0.3;
    let crest = page.picture("crests", model_of(fighter));
    page.paint(Spot::new(start - 3.3, middle - 1.35, 2.7, 2.7), Look::clear().covered_by(&crest, Vec2::splat(0.5), 1.0));
    let end = page.write(start, middle - 0.75, name, strong);
    page.write(end + 0.3, middle - 0.75, &words, quiet);
}

/// The keys at the bottom of the window.
pub fn draw_hints(page: &mut Page, hints: &[(&[&str], &str)], cover: f32) {
    let ink = Ink::plain(1.02, QUIET).faded(cover);
    let key_ink = Ink::strong(1.35 * 0.62, LIGHT_BRASS);
    let key_width = |page: &Page, key: &str| (page.width(key, key_ink) + 1.35 * 0.46).max(1.35);
    let total: f32 = hints
        .iter()
        .map(|(keys, words)| keys.iter().map(|key| key_width(page, key) + 0.45).sum::<f32>() + page.width(words, ink))
        .sum::<f32>()
        + 1.5 * hints.len().saturating_sub(1) as f32;
    let mut x = (page.size.x - total) * 0.5;
    let y = page.size.y - 0.55 - 1.45;
    for (keys, words) in hints {
        for key in *keys {
            x += page.key(x, y, key, 1.35, cover) + 0.45;
        }
        x = page.write(x, y + 0.02, words, ink) + 1.5;
    }
}

/// A short message on a small lacquered board.
pub fn draw_message(page: &mut Page, words: &str, y: f32, cover: f32) {
    let ink = Ink::carved(1.45, 0xfff3dd).spaced(1.1).faded(cover);
    let width = page.width(words, ink) + 4.4;
    let board = Spot::new((page.size.x - width) * 0.5, y - (1.0 - cover) * 1.5, width, 2.7);
    page.paint(board, Look::lacquer(40.0).line(0.0, 0.14, hue(BRASS, 1.0)).rounded(0.2).casting(hue(0, 0.8), 0.5, 1.4).cover(cover));
    for x in [board.x, board.right()] {
        page.diamond(x, board.middle().1, 0.9, hue(CINNABAR, cover), hue(LIGHT_BRASS, cover));
    }
    page.write_middle(page.size.x * 0.5, board.y + 0.55, words, ink);
}

/// Everything a page may tell about.
pub struct Known<'a> {
    pub menu: &'a crate::menus::Menu,
    pub room: &'a crate::session::FightRoom,
    pub wifi: &'a crate::session::Wifi,
    pub progress: &'a Progress,
    pub newer_version: Option<&'a str>,
    pub arena_of_fight: usize,
}

/// Everything a page is painted with.
#[derive(SystemParam)]
pub struct Studio<'w, 's> {
    letters: Res<'w, Letters>,
    paints: Res<'w, PaintBox>,
    pub pictures: ResMut<'w, Pictures>,
    assets: Res<'w, AssetServer>,
    workshop: Workshop<'w, 's>,
}

#[derive(Clone, Copy)]
pub struct Sight {
    pub rem: f32,
    /// In rem.
    pub size: Vec2,
    pub clock: f32,
    pub opened_at: f32,
    pub is_calm: bool,
}

impl Sight {
    pub fn of(window: &Window, clock: f32, opened_at: f32, is_calm: bool) -> Self {
        let rem = rem_pixels(window.width(), window.height());
        Self { rem, size: window.size() / rem, clock, opened_at, is_calm }
    }
}

impl Studio<'_, '_> {
    /// Returns whether the page wants to be painted again in the next frame.
    pub fn paint(&mut self, easel: &mut Easel, sight: Sight, draw: impl FnOnce(&mut Page)) -> bool {
        let mut page = Page {
            strokes: easel.repaint(sight.rem),
            paints: &self.paints,
            letters: &self.letters,
            pictures: &mut self.pictures,
            assets: &self.assets,
            size: sight.size,
            clock: sight.clock,
            opened_at: sight.opened_at,
            is_calm: sight.is_calm,
            is_moving: false,
        };
        draw(&mut page);
        let is_moving = page.is_moving;
        self.workshop.hang(easel);
        is_moving
    }

    pub fn clear(&mut self, easel: &mut Easel) {
        if !easel.is_empty() {
            easel.repaint(1.0);
            self.workshop.hang(easel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::ARENAS;
    use crate::bundled_assets::is_bundled;

    #[test]
    fn every_fighter_weapon_and_arena_has_its_pictures() {
        for fighter in FighterName::ALL {
            for folder in ["portraits", "faces", "fighters", "powers", "crests"] {
                assert!(is_bundled(&format!("cards/{folder}/{}.webp", model_of(fighter))), "{folder} {fighter:?}");
            }
        }
        for weapon in Weapon::ALL {
            for folder in ["weapons", "weapons_lying"] {
                assert!(is_bundled(&format!("cards/{folder}/{}.webp", picture_of(weapon))), "{folder} {weapon:?}");
            }
        }
        assert_eq!(ARENA_CARDS.len(), ARENAS.len());
        for (card, arena) in ARENA_CARDS.iter().zip(&ARENAS) {
            assert_eq!(card.picture, arena.name.to_lowercase().replace(' ', "_"));
            for folder in ["arenas", "arenas_small"] {
                assert!(is_bundled(&format!("cards/{folder}/{}.webp", card.picture)), "{folder} {}", card.picture);
            }
        }
    }
}
