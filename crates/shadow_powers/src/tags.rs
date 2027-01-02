use crate::cast::describe_fighter;
use crate::hud::Announcer;
use crate::interface::{Fonts, LIGHT, SOFT, full_screen};
use crate::menus::Menu;
use crate::menus::easel::{Easel, Spot, Stroke};
use crate::menus::painting::hue;
use crate::menus::pieces::{HEADING, Ink, Page, Sight, Studio, TEXT};
use crate::picture::WorldCamera;
use crate::progress::NAME_LENGTH_MAXIMUM;
use crate::session::{FightRoom, Session};
use crate::sides::{Role, role_of};
use crate::warriors::WarriorStage;
use bevy::prelude::*;
use bevy::ui::UiSystems;
use fight_core::{FightEvent, HitZone, PLAYERS_MAXIMUM};

const ABOVE_HEAD: f32 = 0.34;
const ABOVE_TARGET_MARK: f32 = 0.62;
/// Shares of the window height.
const TAG_WIDTH: f32 = 0.13;
const TAG_HEIGHT: f32 = 0.085;
const HIGHEST_TAG: f32 = 0.27;
const NUMBER_SECONDS: f32 = 0.85;
const HEAVY_DAMAGE: f32 = 11.0;
const HEALING_PAUSE_SECONDS: f32 = 0.4;
const MOST_HEALED_AT_ONCE_MILLI: i32 = 12_000;
const WEAK_HEALTH_SHARE: f32 = 0.25;
const TARGET_INK: u32 = 0xffc94a;
const HURT: LinearRgba = LinearRgba::rgb(0.55, 0.0, 0.01);
const HEALED: Color = Color::srgb(0.45, 1.0, 0.55);

#[derive(Component)]
struct Overlay;

#[derive(Resource)]
pub struct TagEasel(Easel);

#[derive(Component)]
struct FloatingNumber {
    place: Vec3,
    drift: f32,
    age_seconds: f32,
    is_large: bool,
}

/// Red at the edges of the picture when the own fighter is hurt.
#[derive(Component)]
struct HurtVeil;

#[derive(Resource, Default)]
struct Feelings {
    hurt: f32,
    shown_hurt: f32,
    seen_health_milli: [i32; PLAYERS_MAXIMUM],
    healed_milli: [i32; PLAYERS_MAXIMUM],
    healing_pause_seconds: [f32; PLAYERS_MAXIMUM],
    numbers_shown: u32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Feelings>().insert_resource(TagEasel(Easel::new(-1))).add_systems(
        PostUpdate,
        (hang_veil, show_numbers, draw_tags, float_numbers, color_veil)
            .chain()
            .before(UiSystems::Prepare),
    );
}

pub fn short_name(session: &Session, player: usize) -> String {
    match session.names.get(player).filter(|name| !name.is_empty()) {
        Some(name) => name.chars().take(NAME_LENGTH_MAXIMUM).collect(),
        None => describe_fighter(session.after.fighters()[player].name).name.into(),
    }
}

/// Only what belongs to a running fight is shown over it.
fn hang_veil(mut commands: Commands, menu: Res<Menu>, room: Res<FightRoom>, overlays: Query<Entity, With<Overlay>>, mut feelings: ResMut<Feelings>) {
    if room.session.is_none() || !menu.is_showing_fight() {
        for entity in &overlays {
            commands.entity(entity).despawn();
        }
    } else if overlays.is_empty() {
        *feelings = Feelings::default();
        commands.spawn((Overlay, HurtVeil, full_screen(), BackgroundGradient::default(), GlobalZIndex(-2)));
    }
}

/// Where the tags stand so that none covers another.
fn places_of_tags(session: &Session, stage: &WarriorStage, (width, height): (f32, f32), (camera, eye): (&Camera, &Transform)) -> [Option<Vec2>; PLAYERS_MAXIMUM] {
    let fighters = session.after.fighters();
    let mut seen: Vec<(usize, Vec2, f32)> = fighters
        .iter()
        .filter(|fighter| !fighter.is_defeated())
        .filter_map(|fighter| {
            let points = stage.frames[fighter.player].as_ref()?.points;
            let is_marked = session.after.is_team_fight() && role_of(session, fighter.player) == Role::Target;
            let top = points.hips.lerp(points.head, 0.5).with_y(points.head.y.max(points.hips.y + 0.4));
            let place = top + Vec3::Y * if is_marked { ABOVE_TARGET_MARK } else { ABOVE_HEAD };
            let spot = camera.world_to_viewport(&GlobalTransform::from(*eye), place).ok()?;
            Some((fighter.player, spot, eye.translation.distance(place)))
        })
        .collect();
    seen.sort_by(|(_, _, one), (_, _, other)| one.total_cmp(other));
    let mut placed: Vec<Vec2> = Vec::new();
    let edge = height * TAG_WIDTH / 2.0;
    let mut spots = [None; PLAYERS_MAXIMUM];
    for (player, spot, _) in seen {
        let mut spot = Vec2::new(spot.x.clamp(edge, width - edge), spot.y.clamp(height * HIGHEST_TAG, height * 0.8));
        for _ in 0..placed.len() {
            if let Some(nearer) = placed
                .iter()
                .find(|nearer| (nearer.x - spot.x).abs() < height * TAG_WIDTH && (nearer.y - spot.y).abs() < height * TAG_HEIGHT)
            {
                let is_room_above = nearer.y - height * TAG_HEIGHT >= height * HIGHEST_TAG;
                spot.y = nearer.y + height * TAG_HEIGHT * if is_room_above { -1.01 } else { 1.01 };
            }
        }
        placed.push(spot);
        spots[player] = Some(spot);
    }
    spots
}

pub fn draw_tags(
    time: Res<Time>,
    room: Res<FightRoom>,
    menu: Res<Menu>,
    stage: Res<WarriorStage>,
    announcer: Res<Announcer>,
    window: Single<&Window>,
    camera: Single<(&Camera, &Transform), With<WorldCamera>>,
    mut easel: ResMut<TagEasel>,
    mut studio: Studio,
) {
    let Some(session) = room.session.as_ref().filter(|session| menu.is_showing_fight() && !session.is_paused && !announcer.is_speaking()) else {
        return studio.clear(&mut easel.0);
    };
    let places = places_of_tags(session, &stage, (window.width(), window.height()), *camera);
    let sight = Sight::of(&window, time.elapsed_secs(), 0.0, true);
    studio.paint(&mut easel.0, sight, |page| {
        for (player, place) in places.into_iter().enumerate() {
            if let Some(place) = place {
                draw_tag(page, session, player, place / sight.rem);
            }
        }
    });
}

/// From top to bottom: who it is for the player, the name on a dark plate, and the health; a pointed mark leads to the head.
fn draw_tag(page: &mut Page, session: &Session, player: usize, foot: Vec2) {
    let fighter = &session.after.fighters()[player];
    let role = role_of(session, player);
    let is_target = role == Role::Target && session.after.is_team_fight();
    let color = if is_target { TARGET_INK } else { role.ink() };
    let fighter_name = describe_fighter(fighter.name).name;
    let (name, more) = match session.names.get(player).filter(|name| !name.is_empty()) {
        Some(_) => (short_name(session, player), fighter_name),
        None => (fighter_name.into(), ""),
    };
    let (name_ink, more_ink) = (Ink::carved(1.3, HEADING).spaced(1.0).shadowed(0.0, 0.0), Ink::plain(0.95, TEXT).spaced(1.0).shadowed(0.0, 0.0));
    let gap = if more.is_empty() { 0.0 } else { 0.4 };
    let width = page.width(&name, name_ink) + gap + page.width(more, more_ink);
    let plate = Spot::new(foot.x - width * 0.5 - 0.6, foot.y - 2.75, width + 1.2, 1.75);
    let words = if is_target { "Target" } else { role.title() };
    page.write_middle(foot.x, plate.y - 1.35, words, Ink::strong(1.1, color).shadowed(0.07, 1.0));
    page.diamond(foot.x, foot.y - 0.35, 0.62, hue(color, 1.0), hue(0x140c0c, 0.9));
    page.strokes.push(Stroke::Plain { spot: plate.inset(-0.12), turn: 0.0, color: hue(color, 1.0), radius: 0.35 });
    page.strokes.push(Stroke::Plain { spot: plate, turn: 0.0, color: hue(if role == Role::You { 0x17304f } else { 0x140c0c }, 0.96), radius: 0.26 });
    let end = page.write(plate.x + 0.6, plate.y + 0.2, &name, name_ink);
    page.write(end + gap, plate.y + 0.5, more, more_ink);
    let bar = Spot::new(plate.x, plate.bottom() + 0.12, plate.w, 0.34);
    page.plain(bar, hue(0x0e0808, 0.9));
    let health = fighter.health_milli.max(0) as f32 / fighter.full_health_milli() as f32;
    page.plain(Spot::new(bar.x, bar.y, bar.w * health, bar.h), hue(color, 1.0));
}

fn show_numbers(
    mut commands: Commands,
    time: Res<Time>,
    menu: Res<Menu>,
    room: Res<FightRoom>,
    stage: Res<WarriorStage>,
    fonts: Res<Fonts>,
    mut feelings: ResMut<Feelings>,
) {
    let Some(session) = room.session.as_ref().filter(|_| menu.is_showing_fight()) else { return };
    let mut float = |feelings: &mut Feelings, words: String, place: Vec3, size: f32, color: Color, is_large: bool| {
        feelings.numbers_shown += 1;
        let drift = [-1.0, 0.8, -0.65, 1.15][feelings.numbers_shown as usize % 4];
        commands
            .spawn((
                Overlay,
                FloatingNumber {
                    place,
                    drift,
                    age_seconds: 0.0,
                    is_large,
                },
                Node {
                    position_type: PositionType::Absolute,
                    width: px(0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_child(fonts.heading(words, size, color));
    };
    for moment in &room.moments {
        match *moment {
            FightEvent::RoundStarted { .. } => {
                feelings.seen_health_milli = [i32::MAX; PLAYERS_MAXIMUM];
                feelings.hurt = 0.0;
            }
            FightEvent::Hit {
                attacker,
                victim,
                damage_milli,
                zone,
                spot,
                height_um,
                is_blocked,
                is_parried: false,
                ..
            } => {
                let damage = damage_milli as f32 / 1000.0;
                if victim == session.local_player {
                    feelings.hurt = feelings.hurt.max((0.2 + damage * 0.045).min(1.0) * if is_blocked { 0.4 } else { 1.0 });
                }
                if damage < 0.5 {
                    continue;
                }
                let is_mine = attacker == session.local_player;
                let is_large = !is_blocked && (damage >= HEAVY_DAMAGE || zone == HitZone::Head);
                let color = if is_blocked {
                    SOFT.with_alpha(0.7)
                } else if victim == session.local_player {
                    Color::srgb(1.0, 0.36, 0.3)
                } else if is_mine && is_large {
                    Color::srgb(1.0, 0.8, 0.25)
                } else if is_mine {
                    LIGHT
                } else {
                    SOFT
                };
                let size = if is_blocked || (!is_mine && victim != session.local_player) { 2.8 } else { 3.6 + damage.min(20.0) * 0.16 };
                let place = crate::effects::place_of(spot, height_um);
                float(&mut feelings, format!("{damage:.0}"), place, size, color, is_large);
            }
            _ => {}
        }
    }
    for fighter in session.after.fighters() {
        let player = fighter.player;
        let gained = fighter.health_milli.saturating_sub(feelings.seen_health_milli[player]);
        feelings.seen_health_milli[player] = fighter.health_milli;
        // A bigger jump is a new round, not healing.
        feelings.healed_milli[player] += if gained < MOST_HEALED_AT_ONCE_MILLI { gained.max(0) } else { 0 };
        feelings.healing_pause_seconds[player] -= time.delta_secs();
        if feelings.healed_milli[player] < 1000 || feelings.healing_pause_seconds[player] > 0.0 {
            continue;
        }
        let healed = std::mem::take(&mut feelings.healed_milli[player]) as f32 / 1000.0;
        feelings.healing_pause_seconds[player] = HEALING_PAUSE_SECONDS;
        if let Some(frame) = &stage.frames[player] {
            float(&mut feelings, format!("+{healed:.0}"), frame.points.chest + Vec3::Y * 0.3, 3.4, HEALED, false);
        }
    }
}

fn float_numbers(
    mut commands: Commands,
    time: Res<Time>,
    room: Res<FightRoom>,
    window: Single<&Window>,
    camera: Single<(&Camera, &Transform), With<WorldCamera>>,
    mut numbers: Query<(Entity, &mut FloatingNumber, &mut Node, &mut Visibility, &Children)>,
    mut writings: Query<(&mut TextColor, &mut TextShadow, &mut UiTransform)>,
) {
    let (camera, eye) = *camera;
    let seconds = if room.is_paused() { 0.0 } else { time.delta_secs() };
    for (entity, mut number, mut node, mut visibility, children) in &mut numbers {
        number.age_seconds += seconds;
        let share = number.age_seconds / NUMBER_SECONDS;
        if share >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let eased = 1.0 - (1.0 - share).powi(3);
        let place = number.place + Vec3::Y * eased * 0.75 + eye.right() * number.drift * (0.35 + eased * 0.35);
        *visibility = if let Ok(spot) = camera.world_to_viewport(&GlobalTransform::from(*eye), place) {
            node.left = px(spot.x);
            node.bottom = px(window.height() - spot.y);
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let opacity = ((1.0 - share) * 2.5).min(1.0);
        let jump = (1.0 - number.age_seconds / 0.14).max(0.0) * if number.is_large { 1.1 } else { 0.5 };
        for child in children {
            if let Ok((mut color, mut shadow, mut transform)) = writings.get_mut(*child) {
                color.0.set_alpha(opacity);
                shadow.color.set_alpha(opacity * 0.8);
                transform.scale = Vec2::splat(1.0 + jump);
            }
        }
    }
}

fn color_veil(time: Res<Time>, room: Res<FightRoom>, mut feelings: ResMut<Feelings>, mut veils: Query<&mut BackgroundGradient, With<HurtVeil>>) {
    let Some(session) = &room.session else { return };
    let own = &session.after.fighters()[session.local_player];
    feelings.hurt = (feelings.hurt - time.delta_secs() * 1.6).max(0.0);
    let is_weak = own.health_milli > 0 && (own.health_milli as f32) < own.full_health_milli() as f32 * WEAK_HEALTH_SHARE;
    let heartbeat = if is_weak { 0.28 + 0.1 * (time.elapsed_secs() * 5.0).sin() } else { 0.0 };
    let wanted = feelings.hurt.max(heartbeat);
    if (wanted - feelings.shown_hurt).abs() < 0.004 {
        return;
    }
    feelings.shown_hurt = wanted;
    for mut veil in &mut veils {
        *veil = RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::FarthestCorner,
            vec![
                ColorStop::new(HURT.with_alpha(0.0), percent(52)),
                ColorStop::new(HURT.with_alpha(0.75 * wanted), percent(100)),
            ],
        )
        .into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fight_core::FighterName;

    #[test]
    fn every_fighter_name_fits_over_a_head() {
        for fighter in FighterName::ALL {
            assert!(describe_fighter(fighter).name.len() <= NAME_LENGTH_MAXIMUM, "{fighter:?}");
        }
    }
}
