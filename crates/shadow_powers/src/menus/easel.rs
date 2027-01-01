//! Pages are painted as a list of strokes. Only strokes that differ from the last picture touch the window.

use crate::interface::Fonts;
use crate::menus::painting::{AirLook, AirPaint, CardLook, CardPaint, CutLook, CutPaint, InkLook, InkPaint, Look, PaintBox, Painted, RoadLook, RoadPaint, Tile};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::text::{FontSize, FontSource, LetterSpacing, LineBreak, LineHeight};
use bevy::ui::{UiTargetCamera, Val2};
use std::collections::HashMap;

const REM_SHARE_OF_HEIGHT: f32 = 0.021;
const REM_SHARE_OF_WIDTH: f32 = 0.0118;
const SMALLEST_REM: f32 = 7.0;
const LETTER_GAP: f32 = 0.01;

/// Everything in the menus is measured in rem, so pages look alike in every window.
pub fn rem_pixels(width: f32, height: f32) -> f32 {
    (height * REM_SHARE_OF_HEIGHT).min(width * REM_SHARE_OF_WIDTH).max(SMALLEST_REM)
}

/// A rectangle in rem, counted from the top left corner of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Spot {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn around(middle_x: f32, middle_y: f32, w: f32, h: f32) -> Self {
        Self::new(middle_x - w * 0.5, middle_y - h * 0.5, w, h)
    }

    pub fn moved(self, x: f32, y: f32) -> Self {
        Self::new(self.x + x, self.y + y, self.w, self.h)
    }

    pub fn inset(self, edge: f32) -> Self {
        Self::new(self.x + edge, self.y + edge, self.w - edge * 2.0, self.h - edge * 2.0)
    }

    pub fn scaled(self, share: f32) -> Self {
        let (middle_x, middle_y) = self.middle();
        Self::around(middle_x, middle_y, self.w * share, self.h * share)
    }

    pub fn middle(self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
}

/// The three hands the menus are written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hand {
    /// Rozha One: names and choices.
    Carved,
    Strong,
    Plain,
}

const HAND_FILES: [&str; 3] = ["fonts/RozhaOne-Regular.ttf", "fonts/BarlowCondensed-SemiBold.ttf", "fonts/BarlowCondensed-Medium.ttf"];

/// How wide every letter is, so words can be centred and broken into lines before they are drawn.
#[derive(Resource)]
pub struct Letters([HashMap<char, f32>; 3]);

impl Letters {
    pub fn read() -> Self {
        Self(HAND_FILES.map(|file| {
            let face = ttf_parser::Face::parse(crate::bundled_assets::bundled_bytes(file), 0).expect("a bundled font is valid");
            let size = f32::from(face.units_per_em());
            let letters = (' '..'\u{17f}').chain("–—‘’“”…₹•".chars());
            letters.filter_map(|letter| Some((letter, f32::from(face.glyph_hor_advance(face.glyph_index(letter)?)?) / size))).collect()
        }))
    }

    pub fn width(&self, words: &str, hand: Hand, size: f32) -> f32 {
        let widths = &self.0[hand as usize];
        words.chars().map(|letter| (widths.get(&letter).copied().unwrap_or(0.5) + LETTER_GAP) * size).sum()
    }

    /// `first_indent` keeps room at the start of the first line.
    pub fn lines(&self, words: &str, hand: Hand, size: f32, width: f32, first_indent: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        let mut room = width - first_indent;
        for word in words.split_whitespace() {
            let line = lines.last_mut().expect("never empty");
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if self.width(&longer, hand, size) <= room || (line.is_empty() && room >= width) {
                *line = longer;
            } else {
                lines.push(word.into());
                room = width;
            }
        }
        lines
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Writing {
    pub x: f32,
    pub y: f32,
    pub words: String,
    pub hand: Hand,
    pub size: f32,
    pub color: Vec4,
    pub line_height: f32,
    /// Distance in rem and cover.
    pub shadow: Vec2,
    pub turn: f32,
    /// Only needed for words that are turned around their middle.
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stroke {
    Painted { spot: Spot, turn: f32, look: Box<Look> },
    Plain { spot: Spot, turn: f32, color: Vec4, radius: f32 },
    Words(Writing),
    Card { spot: Spot, look: Box<CardLook>, backdrop: Handle<Image>, portrait: Handle<Image>, boards: Handle<Image> },
    Ink { spot: Spot, look: InkLook },
    Air { spot: Spot, look: AirLook },
    Road { spot: Spot, look: RoadLook },
    Cut { spot: Spot, look: CutLook, old_page: Handle<Image> },
}

impl Stroke {
    fn place(&self) -> (Spot, f32) {
        match self {
            Self::Painted { spot, turn, look } => (look.outline(*spot), *turn),
            Self::Plain { spot, turn, .. } => (*spot, *turn),
            Self::Words(writing) => (Spot::new(writing.x, writing.y, writing.width, 0.0), writing.turn),
            Self::Card { spot, .. } | Self::Ink { spot, .. } | Self::Air { spot, .. } | Self::Road { spot, .. } | Self::Cut { spot, .. } => (*spot, 0.0),
        }
    }

    fn is_same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

struct Hung {
    entity: Entity,
    stroke: Stroke,
    paint: Option<UntypedHandle>,
}

/// One layer of the window, for example the page or the beam above it.
pub struct Easel {
    pub strokes: Vec<Stroke>,
    hung: Vec<Hung>,
    root: Option<Entity>,
    level: i32,
    camera: Option<Entity>,
    rem: f32,
    is_repainted: bool,
}

impl Easel {
    pub fn new(level: i32) -> Self {
        Self { strokes: Vec::new(), hung: Vec::new(), root: None, level, camera: None, rem: 0.0, is_repainted: false }
    }

    /// Starts a new picture; the strokes that follow replace the old ones.
    pub fn repaint(&mut self, rem: f32) -> &mut Vec<Stroke> {
        self.strokes.clear();
        self.is_repainted = true;
        if self.rem != rem {
            self.rem = rem;
            self.hung.iter_mut().for_each(|hung| hung.stroke = Stroke::Plain { spot: Spot::new(-1.0, -1.0, 0.0, 0.0), turn: f32::NAN, color: Vec4::ZERO, radius: 0.0 });
        }
        &mut self.strokes
    }

    pub fn is_empty(&self) -> bool {
        self.hung.is_empty() && self.strokes.is_empty()
    }

    pub fn look_from(&mut self, camera: Option<Entity>) {
        self.camera = camera;
    }
}

#[derive(SystemParam)]
pub struct Workshop<'w, 's> {
    commands: Commands<'w, 's>,
    fonts: Res<'w, Fonts>,
    paints: Res<'w, PaintBox>,
    painted: ResMut<'w, Assets<Painted>>,
    cards: ResMut<'w, Assets<CardPaint>>,
    inks: ResMut<'w, Assets<InkPaint>>,
    airs: ResMut<'w, Assets<AirPaint>>,
    roads: ResMut<'w, Assets<RoadPaint>>,
    cuts: ResMut<'w, Assets<CutPaint>>,
}

/// Changes the paint that already hangs there, or mixes a new one.
fn mix<M: UiMaterial>(paints: &mut Assets<M>, old: Option<UntypedHandle>, paint: M) -> Handle<M> {
    let Some(old) = old.and_then(|old| old.try_typed::<M>().ok()) else { return paints.add(paint) };
    if let Some(mut kept) = paints.get_mut(&old) {
        *kept = paint;
    }
    old
}

fn hang_paint<M: UiMaterial>(hang: &mut EntityCommands, paint: Handle<M>) -> UntypedHandle {
    let kept = paint.clone().untyped();
    hang.insert(MaterialNode(paint));
    kept
}

fn color_of(color: Vec4) -> Color {
    Color::srgba(color.x, color.y, color.z, color.w)
}

impl Workshop<'_, '_> {
    /// Brings one layer to what its strokes say.
    pub fn hang(&mut self, easel: &mut Easel) {
        if !std::mem::take(&mut easel.is_repainted) {
            return;
        }
        if easel.strokes.is_empty() {
            easel.hung.clear();
            if let Some(root) = easel.root.take() {
                self.commands.entity(root).despawn();
            }
            return;
        }
        let root = *easel.root.get_or_insert_with(|| {
            let mut root = self.commands.spawn((crate::interface::full_screen(), GlobalZIndex(easel.level)));
            if let Some(camera) = easel.camera {
                root.insert(UiTargetCamera(camera));
            }
            root.id()
        });
        for gone in easel.hung.drain(easel.strokes.len().min(easel.hung.len())..) {
            self.commands.entity(gone.entity).despawn();
        }
        for (number, stroke) in easel.strokes.drain(..).enumerate() {
            let old = easel.hung.get_mut(number);
            if old.as_ref().is_some_and(|old| old.stroke == stroke) {
                continue;
            }
            match old {
                Some(old) if old.stroke.is_same_kind(&stroke) && old.paint.is_some() == !matches!(stroke, Stroke::Plain { .. } | Stroke::Words(_)) => {
                    let paint = self.apply(old.entity, &stroke, Some(&old.stroke), old.paint.take(), easel.rem);
                    (old.stroke, old.paint) = (stroke, paint);
                }
                old => {
                    let entity = self.commands.spawn((ZIndex(number as i32), ChildOf(root))).id();
                    let paint = self.apply(entity, &stroke, None, None, easel.rem);
                    let hung = Hung { entity, stroke, paint };
                    match old {
                        Some(old) => self.commands.entity(std::mem::replace(old, hung).entity).despawn(),
                        None => easel.hung.push(hung),
                    }
                }
            }
        }
    }

    fn apply(&mut self, entity: Entity, stroke: &Stroke, old: Option<&Stroke>, paint: Option<UntypedHandle>, rem: f32) -> Option<UntypedHandle> {
        if old.is_none_or(|old| old.place() != stroke.place()) {
            let (spot, turn) = stroke.place();
            let is_writing = matches!(stroke, Stroke::Words(_));
            // A line thinner than one pixel would be rounded away.
            let size = |length: f32| if is_writing { Val::Auto } else { px(if length > 0.0 { (length * rem).max(1.0) } else { 0.0 }) };
            let radius = if let Stroke::Plain { radius, .. } = stroke { *radius } else { 0.0 };
            self.commands.entity(entity).insert((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(spot.x * rem),
                    top: px(spot.y * rem),
                    width: size(spot.w),
                    height: size(spot.h),
                    border_radius: BorderRadius::all(px(radius * rem)),
                    ..default()
                },
                UiTransform { translation: Val2::ZERO, scale: Vec2::ONE, rotation: Rot2::radians(turn) },
            ));
        }
        let mut hang = self.commands.entity(entity);
        match stroke {
            Stroke::Plain { color, .. } => {
                hang.insert(BackgroundColor(color_of(*color)));
                None
            }
            Stroke::Words(writing) => {
                let is_recolored_only = matches!(old, Some(Stroke::Words(old)) if Writing { color: writing.color, x: writing.x, y: writing.y, shadow: writing.shadow, ..old.clone() } == *writing);
                let shadow = Color::srgba(0.0, 0.0, 0.0, writing.shadow.y * writing.color.w);
                hang.insert((TextColor(color_of(writing.color)), TextShadow { offset: Vec2::new(0.0, writing.shadow.x * rem), color: shadow }));
                if !is_recolored_only {
                    let font = match writing.hand {
                        Hand::Carved => &self.fonts.carved,
                        Hand::Strong => &self.fonts.strong,
                        Hand::Plain => &self.fonts.plain,
                    };
                    hang.insert((
                        Text::new(writing.words.clone()),
                        TextFont { font: FontSource::Handle(font.clone()), font_size: FontSize::Px(writing.size * rem), ..default() },
                        LineHeight::RelativeToFont(writing.line_height),
                        LetterSpacing::Px(writing.size * rem * LETTER_GAP),
                        TextLayout { linebreak: LineBreak::NoWrap, ..default() },
                    ));
                }
                None
            }
            Stroke::Painted { spot, look, .. } => {
                let material = Painted {
                    look: look.paint_at(*spot),
                    tile: self.paints.tile(look.tile).clone(),
                    picture: look.picture.clone().unwrap_or_else(|| self.paints.white.clone()),
                };
                Some(hang_paint(&mut hang, mix(&mut self.painted, paint, material)))
            }
            Stroke::Card { look, backdrop, portrait, boards, .. } => {
                let material = CardPaint {
                    look: **look,
                    brass: self.paints.tile(Tile::Brass).clone(),
                    lacquer: self.paints.tile(Tile::Lacquer).clone(),
                    backdrop: backdrop.clone(),
                    portrait: portrait.clone(),
                    boards: boards.clone(),
                };
                Some(hang_paint(&mut hang, mix(&mut self.cards, paint, material)))
            }
            Stroke::Ink { look, .. } => {
                Some(hang_paint(&mut hang, mix(&mut self.inks, paint, InkPaint { look: *look })))
            }
            Stroke::Air { look, .. } => {
                Some(hang_paint(&mut hang, mix(&mut self.airs, paint, AirPaint { look: *look })))
            }
            Stroke::Road { look, .. } => {
                Some(hang_paint(&mut hang, mix(&mut self.roads, paint, RoadPaint { look: *look })))
            }
            Stroke::Cut { look, old_page, .. } => {
                Some(hang_paint(&mut hang, mix(&mut self.cuts, paint, CutPaint { look: *look, old_page: old_page.clone() })))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rem_is_the_same_share_of_every_window() {
        assert!((rem_pixels(1536.0, 864.0) - 18.12).abs() < 0.05);
        assert!((rem_pixels(1920.0, 1200.0) - 22.66).abs() < 0.05);
        assert_eq!(rem_pixels(100.0, 100.0), SMALLEST_REM);
    }

    #[test]
    fn long_words_are_broken_into_lines_that_fit() {
        let letters = Letters::read();
        let words = "Block only covers the front. Walk around the opponent and hit from the side or back.";
        let lines = letters.lines(words, Hand::Plain, 1.3, 20.0, 4.0);
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), words);
        assert!(lines.iter().all(|line| letters.width(line, Hand::Plain, 1.3) <= 20.0));
        assert!(letters.width(&lines[0], Hand::Plain, 1.3) <= 16.0);
    }
}
