//! Fighter cards as solid things in space. Their boards carry words, so those are written into one picture first.

use crate::cast::{describe_fighter, power_label, protection_label, protection_words, tool_label, weapon_label};
use crate::menus::easel::{Easel, Spot, Stroke, rem_pixels};
use crate::menus::painting::{CardLook, Look, Sheet, hue};
use crate::menus::pieces::{BRASS, CINNABAR, HEADING, Ink, Page, QUIET, Sight, Studio, TEXT, model_of};
use bevy::asset::RenderAssetUsages;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use fight_core::FighterName;

const EYE_DISTANCE: f32 = 78.0;
const SHEET_SIZE: Vec2 = Vec2::new(83.2, 61.2);
const SILL: Vec2 = Vec2::new(20.7, 5.0);
const SILLS_IN_A_ROW: usize = 4;
const SEAL: Spot = Spot::new(41.6, 30.6, 4.0, 2.2);
const PADLOCK: Spot = Spot::new(46.6, 30.6, 3.4, 4.2);
const REAR: Spot = Spot::new(0.0, 36.0, 17.96, 24.96);
/// Long enough for every small picture on the boards to arrive.
const AWAKE_SECONDS: f32 = 1.2;

fn sill_spot(number: usize) -> Spot {
    Spot::new((number % SILLS_IN_A_ROW) as f32 * (SILL.x + 0.1), (number / SILLS_IN_A_ROW) as f32 * (SILL.y + 0.1), SILL.x, SILL.y)
}

fn share_of_sheet(spot: Spot) -> Vec4 {
    Vec4::new(spot.x / SHEET_SIZE.x, spot.y / SHEET_SIZE.y, spot.w / SHEET_SIZE.x, spot.h / SHEET_SIZE.y)
}

/// The written parts of all cards, painted by a camera of their own while the fighters are on show.
#[derive(Resource)]
pub struct Boards {
    easel: Easel,
    camera: Option<Entity>,
    pub picture: Option<Handle<Image>>,
    rear_of: Option<FighterName>,
    rem: f32,
    awake_until: f32,
}

impl Default for Boards {
    fn default() -> Self {
        Self { easel: Easel::new(0), camera: None, picture: None, rear_of: None, rem: 0.0, awake_until: 0.0 }
    }
}

/// The boards exist only while the page with the cards is open. `shown` is the fighter whose facts are on the back.
pub fn paint_boards(
    mut commands: Commands,
    boards: &mut Boards,
    shown: Option<FighterName>,
    clock: f32,
    window: &Window,
    images: &mut Assets<Image>,
    mut cameras: Query<&mut Camera>,
    studio: &mut Studio,
) {
    let Some(shown) = shown else {
        if let Some(camera) = boards.camera.take() {
            commands.entity(camera).despawn();
            studio.clear(&mut boards.easel);
            (boards.picture, boards.rear_of) = (None, None);
        }
        return;
    };
    let rem = rem_pixels(window.width(), window.height()) * window.scale_factor();
    if boards.rem != rem && boards.camera.is_some() {
        commands.entity(boards.camera.take().expect("just seen")).despawn();
        studio.clear(&mut boards.easel);
        boards.rear_of = None;
    }
    if boards.camera.is_none() {
        boards.rem = rem;
        let size = (SHEET_SIZE * rem).ceil().as_uvec2();
        let mut picture = Image::new_uninit(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        picture.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
        let picture = images.add(picture);
        let camera = commands
            .spawn((
                Camera2d,
                Camera { order: -2, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
                RenderTarget::Image(ImageRenderTarget { handle: picture.clone(), scale_factor: 1.0 }),
                Msaa::Off,
                Tonemapping::None,
            ))
            .id();
        boards.picture = Some(picture);
        boards.camera = Some(camera);
        boards.easel.look_from(Some(camera));
    }
    if boards.rear_of != Some(shown) {
        boards.rear_of = Some(shown);
        boards.awake_until = clock + AWAKE_SECONDS;
        let sight = Sight { rem, size: SHEET_SIZE, clock, opened_at: clock, is_calm: true };
        studio.paint(&mut boards.easel, sight, |page| {
        for (number, fighter) in FighterName::ALL.into_iter().enumerate() {
            write_sill(page, sill_spot(number), fighter);
        }
        page.paint(SEAL, Look::plain(hue(CINNABAR, 1.0)).line(0.0, 0.1, hue(0xffd9c0, 0.4)));
        page.write_middle(SEAL.middle().0, SEAL.y + 0.5, "Yours", Ink::carved(1.2, 0xffe9d8).on_silk());
        page.padlock(PADLOCK.middle().0, PADLOCK.y, PADLOCK.w);
            write_rear(page, REAR, shown);
        });
    }
    if let Some(mut camera) = boards.camera.and_then(|camera| cameras.get_mut(camera).ok()) {
        let is_awake = clock < boards.awake_until;
        if camera.is_active != is_awake {
            camera.is_active = is_awake;
        }
    }
}

/// The name board at the foot of a card.
fn write_sill(page: &mut Page, spot: Spot, fighter: FighterName) {
    let wood = Look::lacquer(40.0).down((hue(0xffffff, 0.07), 0.0), (hue(0xffffff, 0.0), 0.3));
    page.paint(spot, wood);
    for y in [spot.y, spot.bottom() - 0.16] {
        page.plain(Spot::new(spot.x, y, spot.w, 0.16), hue(BRASS, 1.0));
    }
    let crest = page.picture("crests", model_of(fighter));
    page.paint(Spot::new(spot.x + 0.8, spot.y + 0.5, 4.0, 4.0), Look::clear().covered_by(&crest, Vec2::splat(0.5), 1.0));
    page.write(spot.x + 5.4, spot.y + 0.62, describe_fighter(fighter).name, Ink::carved(2.5, HEADING));
    page.write(spot.x + 5.4, spot.y + 3.2, power_label(fighter.super_power()), Ink::plain(1.15, QUIET));
}

/// What is written on the back of a card.
fn write_rear(page: &mut Page, spot: Spot, fighter: FighterName) {
    let description = describe_fighter(fighter);
    let cloth = page.picture("powers", description.model);
    page.paint(spot, Look::plain(hue(0x140c0c, 1.0)).covered_by(&cloth, Vec2::splat(0.5), 1.0).down((hue(0x140c0c, 0.91), 0.0), (hue(0x140c0c, 0.96), 1.0)));
    let crest = page.picture("crests", description.model);
    page.paint(Spot::new(spot.right() - 4.4, spot.y + 0.8, 3.4, 3.4), Look::clear().covered_by(&crest, Vec2::splat(0.5), 1.0));
    let (x, width) = (spot.x + 1.3, spot.w - 2.6);
    page.write(x, spot.y + 1.3, description.name, Ink::carved(2.1, HEADING));
    let mut y = spot.y + 4.3;
    let facts = [
        ("Power", power_label(fighter.power()), ""),
        ("Super power", power_label(fighter.super_power()), ""),
        ("Throws", tool_label(fighter.tool()), ""),
        ("Protection", protection_label(fighter.protection()), protection_words(fighter.protection())),
        ("Own weapon", weapon_label(description.own_weapon), ""),
    ];
    for (label, fact, more) in facts {
        page.write(x, y, label, Ink::plain(1.02, BRASS).spaced(1.25));
        y = page.write_lines(x, y + 1.25, width, fact, Ink::plain(1.3, TEXT).spaced(1.15));
        if !more.is_empty() {
            y = page.write_lines(x, y, width, more, Ink::plain(1.08, QUIET).spaced(1.2));
        }
        y += 0.5;
    }
}

/// How one card lies in space, counted from the middle of the row of cards.
#[derive(Clone, Copy)]
pub struct Pose {
    pub shift: Vec3,
    pub turn: Quat,
    pub lean: Vec2,
    pub light: f32,
}

#[derive(Clone, Copy)]
pub struct CardState {
    pub is_locked: bool,
    pub is_chosen: bool,
    pub glow: f32,
}

pub fn draw_card(page: &mut Page, boards: &Handle<Image>, middle: Vec2, fighter: FighterName, pose: Pose, state: CardState) {
    let eye = Vec3::new(0.0, 0.0, EYE_DISTANCE);
    // The fighter's head rises above the frame, and the boards lie in front of it.
    let corners = [(-13.0, -18.5), (13.0, -18.5), (-13.0, 17.5), (13.0, 17.5)];
    let seen = corners.into_iter().flat_map(|(x, y)| [0.0, 4.0].map(|z| pose.turn * Vec3::new(x, y, z) + pose.shift)).map(|place| place.truncate() * EYE_DISTANCE / (EYE_DISTANCE - place.z));
    let (least, most) = seen.fold((Vec2::MAX, Vec2::MIN), |(least, most), place| (least.min(place), most.max(place)));
    let number = FighterName::ALL.iter().position(|other| *other == fighter).unwrap_or(0);
    let (backdrop, portrait) = (page.picture("powers", model_of(fighter)), page.picture("portraits", model_of(fighter)));
    let size = most - least;
    page.strokes.push(Stroke::Card {
        spot: Spot::new(middle.x + least.x, middle.y + least.y, size.x, size.y),
        look: Box::new(CardLook {
            sheet: Sheet::turned(Vec3::ZERO, pose.turn, pose.shift, eye),
            bounds: least.extend(size.x).extend(size.y),
            lean: pose.lean.extend(pose.light).extend(0.0),
            marks: Vec4::new(f32::from(u8::from(state.is_locked)), f32::from(u8::from(state.is_chosen)), 0.0, 0.0),
            glow: hue(0xffd98a, 0.4 * state.glow),
            sill_place: share_of_sheet(sill_spot(number)),
            rear_place: share_of_sheet(REAR),
            seal_place: share_of_sheet(SEAL),
            padlock_place: share_of_sheet(PADLOCK),
        }),
        backdrop,
        portrait,
        boards: boards.clone(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_on_the_boards_lies_over_something_else() {
        let mut spots: Vec<Spot> = (0..FighterName::ALL.len()).map(sill_spot).collect();
        spots.extend([SEAL, PADLOCK, REAR]);
        for (number, one) in spots.iter().enumerate() {
            assert!(one.right() <= SHEET_SIZE.x && one.bottom() <= SHEET_SIZE.y, "{one:?}");
            for other in &spots[number + 1..] {
                let is_apart = one.right() <= other.x || other.right() <= one.x || one.bottom() <= other.y || other.bottom() <= one.y;
                assert!(is_apart, "{one:?} {other:?}");
            }
        }
    }
}
