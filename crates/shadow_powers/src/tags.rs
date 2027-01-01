use crate::cast::describe_fighter;
use crate::interface::{Fonts, LIGHT, PANEL, SOFT, full_screen};
use crate::menus::{Menu, Screen};
use crate::picture::WorldCamera;
use crate::progress::NAME_LENGTH_MAXIMUM;
use crate::session::{FightRoom, Session};
use crate::sides::{Role, TARGET_MARK, role_of};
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
const HURT: LinearRgba = LinearRgba::rgb(0.55, 0.0, 0.01);
const HEALED: Color = Color::srgb(0.45, 1.0, 0.55);

#[derive(Component)]
struct Overlay;

#[derive(Component)]
struct Tag(usize);

#[derive(Component)]
enum TagPart {
    Role(usize),
    Name(usize),
    Plate(usize),
    Health(usize),
}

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
    app.init_resource::<Feelings>().add_systems(
        PostUpdate,
        (hang_tags, show_numbers, place_tags, fill_tags, float_numbers, color_veil)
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

fn hang_tags(mut commands: Commands, menu: Res<Menu>, room: Res<FightRoom>, fonts: Res<Fonts>, overlays: Query<Entity, With<Overlay>>, mut feelings: ResMut<Feelings>) {
    let session = room.session.as_ref().filter(|_| menu.screen == Screen::Fight);
    let Some(session) = session else {
        for entity in &overlays {
            commands.entity(entity).despawn();
        }
        return;
    };
    if !overlays.is_empty() {
        return;
    }
    *feelings = Feelings::default();
    commands.spawn((Overlay, HurtVeil, full_screen(), BackgroundGradient::default(), GlobalZIndex(-2)));
    for player in 0..session.after.fighters().len() {
        commands
            .spawn((
                Overlay,
                Tag(player),
                Node {
                    position_type: PositionType::Absolute,
                    width: px(0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Visibility::Hidden,
                GlobalZIndex(-1),
            ))
            .with_children(|tag| {
                tag.spawn((TagPart::Role(player), fonts.heading("", 2.0, LIGHT)));
                tag.spawn((
                    TagPart::Plate(player),
                    Node {
                        padding: UiRect::axes(vh(0.9), vh(0.1)),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(vh(0.7)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(Color::NONE),
                ))
                .with_child((TagPart::Name(player), fonts.heading("", 2.9, LIGHT)));
                tag.spawn((
                    Node {
                        width: vh(8),
                        height: vh(0.8),
                        margin: UiRect::top(vh(0.3)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                ))
                .with_child((TagPart::Health(player), Node { height: percent(100), ..default() }, BackgroundColor(LIGHT)));
            });
    }
}

fn place_tags(
    room: Res<FightRoom>,
    stage: Res<WarriorStage>,
    window: Single<&Window>,
    camera: Single<(&Camera, &Transform), With<WorldCamera>>,
    mut tags: Query<(&Tag, &mut Node, &mut Visibility)>,
) {
    let Some(session) = &room.session else { return };
    let (camera, eye) = *camera;
    let (width, height) = (window.width(), window.height());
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
    for (tag, mut node, mut visibility) in &mut tags {
        *visibility = if let Some(spot) = spots[tag.0] {
            node.left = px(spot.x);
            node.bottom = px(height - spot.y);
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn fill_tags(
    room: Res<FightRoom>,
    mut writings: Query<(&TagPart, &mut Text, &mut TextColor)>,
    mut plates: Query<(&TagPart, &mut Node, &mut BackgroundColor, Option<&mut BorderColor>), Without<Text>>,
) {
    let Some(session) = &room.session else { return };
    let color_of = |role: Role| Color::LinearRgba(if role == Role::Target { TARGET_MARK } else { role.color() });
    for (part, mut text, mut color) in &mut writings {
        let (words, wanted) = match *part {
            TagPart::Role(player) => {
                let role = role_of(session, player);
                let is_plain = role == Role::Target && !session.after.is_team_fight();
                (if is_plain { String::new() } else { role.words().into() }, color_of(role))
            }
            TagPart::Name(player) => (short_name(session, player), LIGHT),
            _ => continue,
        };
        if text.0 != words {
            text.0 = words;
        }
        color.0 = wanted;
    }
    for (part, mut node, mut background, border) in &mut plates {
        match *part {
            TagPart::Plate(player) => {
                let role = role_of(session, player);
                background.0 = if role == Role::You { color_of(role).with_alpha(0.55) } else { PANEL };
                if let Some(mut border) = border {
                    *border = BorderColor::all(color_of(role));
                }
            }
            TagPart::Health(player) => {
                let fighter = &session.after.fighters()[player];
                node.width = percent(fighter.health_milli.max(0) as f32 / fighter.full_health_milli() as f32 * 100.0);
                background.0 = Color::LinearRgba(role_of(session, player).color());
            }
            _ => {}
        }
    }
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
    let Some(session) = room.session.as_ref().filter(|_| menu.screen == Screen::Fight) else { return };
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
