use crate::canvas::{Canvas, light, paint};
use crate::cast::{describe_fighter, power_label, protection_label, tool_label};
use crate::effects::place_of;
use crate::interface::{ACCENT, Fonts, LIGHT, PANEL, SOFT, full_screen};
use crate::menus::{Menu, Screen};
use crate::session::{FIGHT_KEYS, FightRoom, Session, Wifi};
use crate::sides::{Role, TARGET_MARK, role_of};
use crate::tags::short_name;
use crate::warriors::WarriorStage;
use bevy::prelude::*;
use fight_core::fight::WINS_NEEDED;
use fight_core::fighter::{FULL_ENERGY_MILLI, POWER_COST_MILLI};
use fight_core::players::TEAM_COUNT;
use fight_core::protection::PROTECTION_COST_MILLI;
use fight_core::{Buttons, FightEvent, Fighter, HitZone, PLAYERS_MAXIMUM, team_of};
use std::f32::consts::FRAC_PI_2;

const MOVE_KEYS: [&[(&str, &str, Buttons)]; 3] = [
    &[("Q", "Block", Buttons::BLOCK), ("W", "Closer", Buttons::FORWARD), ("E", "Power", Buttons::POWER)],
    &[("A", "Circle", Buttons::LEFT), ("S", "Back", Buttons::BACK), ("D", "Circle", Buttons::RIGHT)],
    &[("Tab", "Target", Buttons::TARGET), ("C", "Duck", Buttons::DUCK), ("Space", "Jump", Buttons::JUMP)],
];
const ATTACK_KEYS: [&[(&str, &str, Buttons)]; 2] = [
    &[("U", "Weapon", Buttons::TOOL), ("I", "Protect", Buttons::PROTECT), ("O", "Dodge", Buttons::DODGE)],
    &[("J", "Punch", Buttons::ATTACK), ("K", "Kick", Buttons::KICK), ("L", "Throw", Buttons::THROW)],
];
const COMBO_SECONDS: f32 = 1.3;
const REMARK_SECONDS: f32 = 0.9;

#[derive(Component)]
struct Hud;

#[derive(Component)]
enum Gauge {
    Health(usize),
    LostHealth(usize),
    Energy(usize),
}

/// A side of the screen: the own team stands on the left, the opponents on the right.
#[derive(Component)]
enum Label {
    Wins(usize),
    Clock,
    Combo(usize),
    Remark(usize),
    Announcement,
    KeyAction(Buttons),
    Connection,
    PlayerName(usize),
}

#[derive(Component)]
struct KeyCap(Buttons);

#[derive(Default)]
struct SideNews {
    combo_hits: u32,
    combo_seconds: f32,
    remark: &'static str,
    remark_seconds: f32,
}

#[derive(Resource, Default)]
struct Announcer {
    words: String,
    seconds_left: f32,
    seconds: f32,
    sides: [SideNews; TEAM_COUNT],
    shown_health: [f32; PLAYERS_MAXIMUM],
}

impl Announcer {
    fn announce(&mut self, words: impl Into<String>, seconds: f32) {
        (self.words, self.seconds, self.seconds_left) = (words.into(), seconds, seconds);
    }

    fn remark(&mut self, side: usize, words: &'static str) {
        self.sides[side].remark = words;
        self.sides[side].remark_seconds = REMARK_SECONDS;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Announcer>()
        .add_systems(
            Update,
            (hang_hud, hear_announcements, update_gauges, update_labels, light_keys)
                .chain()
                .after(crate::menus::MenuSystems),
        )
        .add_systems(PostUpdate, mark_fighters.after(TransformSystems::Propagate).before(crate::canvas::CanvasSystems));
}

fn side_of(session: &Session, player: usize) -> usize {
    usize::from(team_of(player) != team_of(session.local_player))
}

fn players_on(session: &Session, side: usize) -> Vec<usize> {
    let mut players: Vec<usize> = (0..session.after.fighters().len()).filter(|player| side_of(session, *player) == side).collect();
    players.sort_by_key(|player| *player != session.local_player);
    players
}

fn gauge_fill(gauge: Gauge, color: Color, is_left: bool) -> impl Bundle {
    let mut node = full_screen();
    if is_left {
        node.left = px(0);
    } else {
        node.right = px(0);
    }
    (gauge, node, BackgroundColor(color))
}

fn title_of(session: &Session, player: usize) -> String {
    let fighter = describe_fighter(session.after.fighters()[player].name).name;
    match session.names.get(player).filter(|name| !name.is_empty()) {
        Some(_) if player == session.local_player => format!("{fighter} (you)"),
        Some(_) => format!("{fighter} ({})", short_name(session, player)),
        None if player != session.local_player && session.after.is_team_fight() && side_of(session, player) == 0 => format!("{fighter} (friend)"),
        None if session.is_on_wifi => format!("{fighter} (computer)"),
        None => fighter.into(),
    }
}

fn show_player(side_panel: &mut ChildSpawnerCommands, fonts: &Fonts, session: &Session, player: usize, side: usize, color: LinearRgba) {
    let is_team_fight = session.after.is_team_fight();
    let is_large = !is_team_fight || player == session.local_player;
    let is_left = side == 0;
    side_panel
        .spawn(Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: if is_left { AlignItems::FlexStart } else { AlignItems::FlexEnd },
            row_gap: vh(0.4),
            ..default()
        })
        .with_children(|entry| {
            let health_node = Node {
                width: percent(if is_large { 100 } else { 80 }),
                height: vh(if is_large { 3.2 } else { 2.3 }),
                ..default()
            };
            entry.spawn((health_node, BackgroundColor(PANEL))).with_children(|bar| {
                bar.spawn(gauge_fill(Gauge::LostHealth(player), Color::srgb(0.7, 0.15, 0.1), !is_left));
                bar.spawn(gauge_fill(Gauge::Health(player), Color::srgb(0.96, 0.83, 0.62), !is_left));
            });
            entry
                .spawn(Node {
                    column_gap: vw(0.8),
                    align_items: AlignItems::Center,
                    flex_direction: if is_left { FlexDirection::Row } else { FlexDirection::RowReverse },
                    ..default()
                })
                .with_children(|line| {
                    let energy_node = Node {
                        width: vw(if is_large { 17.0 } else { 9.0 }),
                        height: vh(1.2),
                        ..default()
                    };
                    line.spawn((energy_node, BackgroundColor(PANEL))).with_children(|bar| {
                        bar.spawn(gauge_fill(Gauge::Energy(player), Color::LinearRgba(color), is_left));
                    });
                    line.spawn((Label::PlayerName(player), fonts.heading(title_of(session, player), if is_large { 3.0 } else { 2.4 }, LIGHT)));
                });
        });
}

fn centered_line(top: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top,
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn hang_hud(
    mut commands: Commands,
    menu: Res<Menu>,
    room: Res<FightRoom>,
    stage: Res<WarriorStage>,
    fonts: Res<Fonts>,
    hud: Query<Entity, With<Hud>>,
    mut announcer: ResMut<Announcer>,
) {
    let session = room.session.as_ref().filter(|_| menu.screen == Screen::Fight);
    let Some(session) = session else {
        for entity in &hud {
            commands.entity(entity).despawn();
        }
        return;
    };
    if !hud.is_empty() {
        return;
    }
    let first_words = std::mem::take(&mut announcer.words);
    *announcer = Announcer {
        shown_health: [1.0; PLAYERS_MAXIMUM],
        words: first_words,
        ..default()
    };
    commands.spawn((Hud, full_screen())).with_children(|screen| {
        screen
            .spawn(Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                padding: UiRect::axes(vw(2.4), vh(2.6)),
                column_gap: vw(1),
                ..default()
            })
            .with_children(|header| {
                for side in 0..TEAM_COUNT {
                    if side == 1 {
                        header
                            .spawn(Node {
                                width: vw(9),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|middle| {
                                middle.spawn((Label::Clock, fonts.heading("60", 6.4, LIGHT)));
                                middle
                                    .spawn((
                                        Node {
                                            column_gap: vw(1.4),
                                            padding: UiRect::axes(vw(0.8), vh(0.2)),
                                            border_radius: BorderRadius::all(vh(0.8)),
                                            ..default()
                                        },
                                        BackgroundColor(PANEL),
                                    ))
                                    .with_children(|wins| {
                                        for side in 0..TEAM_COUNT {
                                            wins.spawn((Label::Wins(side), fonts.heading("", 3.0, ACCENT)));
                                        }
                                    });
                            });
                    }
                    header
                        .spawn(Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            flex_direction: FlexDirection::Column,
                            row_gap: vh(0.9),
                            ..default()
                        })
                        .with_children(|side_panel| {
                            for player in players_on(session, side) {
                                show_player(side_panel, &fonts, session, player, side, stage.color_of(player));
                            }
                        });
                }
            });
        for side in 0..TEAM_COUNT {
            let mut place = Node {
                position_type: PositionType::Absolute,
                top: percent(31),
                flex_direction: FlexDirection::Column,
                align_items: if side == 0 { AlignItems::FlexStart } else { AlignItems::FlexEnd },
                ..default()
            };
            if side == 0 {
                place.left = vw(4);
            } else {
                place.right = vw(4);
            }
            screen.spawn(place).with_children(|news| {
                news.spawn((Label::Combo(side), fonts.heading("", 5.4, LIGHT)));
                news.spawn((Label::Remark(side), fonts.heading("", 3.6, ACCENT)));
            });
        }
        screen.spawn(centered_line(percent(24))).with_child((Label::Announcement, fonts.heading("", 13.0, LIGHT)));
        screen.spawn(centered_line(percent(19))).with_child((Label::Connection, fonts.words("", 2.4, SOFT)));
        screen
            .spawn(Node {
                position_type: PositionType::Absolute,
                bottom: vh(1.8),
                width: percent(100),
                padding: UiRect::horizontal(vw(1.8)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexEnd,
                ..default()
            })
            .with_children(|footer| {
                draw_keys(footer, &fonts, vh(7.4), &MOVE_KEYS);
                draw_keys(footer, &fonts, vh(11.0), &ATTACK_KEYS);
            });
    });
}

fn draw_keys(footer: &mut ChildSpawnerCommands, fonts: &Fonts, key_width: Val, rows: &[&[(&str, &str, Buttons)]]) {
    footer
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: vh(0.6),
            ..default()
        })
        .with_children(|pad| {
            for row in rows {
                pad.spawn(Node { column_gap: vh(0.6), ..default() }).with_children(|line| {
                    for (letter, action, button) in *row {
                        line.spawn(Node {
                            width: key_width,
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|key| {
                            key.spawn((
                                KeyCap(*button),
                                Node {
                                    width: vh(5.8),
                                    height: vh(4.8),
                                    border: UiRect::all(px(2)),
                                    border_radius: BorderRadius::all(vh(1)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(PANEL),
                                BorderColor::all(Color::srgba(1.0, 0.945, 0.863, 0.45)),
                            ))
                            .with_child(fonts.heading(*letter, if letter.len() > 1 { 2.0 } else { 3.1 }, LIGHT));
                            let mut label = key.spawn(fonts.words(*action, 1.8, LIGHT));
                            if [Buttons::POWER, Buttons::PROTECT, Buttons::TOOL].contains(button) {
                                label.insert(Label::KeyAction(*button));
                            }
                        });
                    }
                });
            }
        });
}

fn hear_announcements(time: Res<Time>, room: Res<FightRoom>, mut wifi: ResMut<Wifi>, mut announcer: ResMut<Announcer>) {
    let Some(session) = &room.session else { return };
    let seconds = if room.is_paused() { 0.0 } else { time.delta_secs() };
    announcer.seconds_left = (announcer.seconds_left - seconds).max(0.0);
    for side in &mut announcer.sides {
        side.combo_seconds = (side.combo_seconds - seconds).max(0.0);
        side.remark_seconds = (side.remark_seconds - seconds).max(0.0);
    }
    if let Some(name) = wifi.farewell.take() {
        announcer.announce(format!("{name} left, a computer takes over"), 2.2);
    }
    let fighters = session.after.fighters();
    for moment in &room.moments {
        match *moment {
            FightEvent::RoundStarted { is_sudden_death: true, .. } => announcer.announce("Sudden death", 1.1),
            FightEvent::RoundStarted { round, .. } => {
                announcer.shown_health = [1.0; PLAYERS_MAXIMUM];
                announcer.announce(format!("Round {round}"), 1.1);
            }
            FightEvent::FightStarted => announcer.announce("Fight", 0.8),
            FightEvent::RoundEnded(outcome) if outcome.is_knockout => announcer.announce("K.O.", 1.8),
            FightEvent::RoundEnded(outcome) => announcer.announce(if outcome.winner.is_some() { "Time" } else { "Draw" }, 1.8),
            FightEvent::Defeated { player } if session.after.is_team_fight() => {
                let words = if player == session.local_player {
                    "You are down, your friend fights on".into()
                } else {
                    format!("{} is down", describe_fighter(fighters[player].name).name)
                };
                announcer.announce(words, 1.6);
            }
            FightEvent::PowerStarted { power, .. } if power.is_super() => announcer.announce(power_label(power), 1.0),
            FightEvent::ThrowEscaped { player } => announcer.remark(side_of(session, player), "Escaped"),
            FightEvent::DodgedPerfectly { player } => announcer.remark(side_of(session, player), "Perfect dodge"),
            FightEvent::Reflected { player, .. } => announcer.remark(side_of(session, player), "Thrown back"),
            FightEvent::Absorbed { player, .. } => announcer.remark(side_of(session, player), "Absorbed"),
            FightEvent::PaidBack { player, .. } => announcer.remark(side_of(session, player), "Paid back"),
            FightEvent::Hit { victim, is_parried: true, .. } => announcer.remark(side_of(session, victim), "Parry"),
            FightEvent::Hit { victim, is_blocked: true, .. } => announcer.remark(side_of(session, victim), "Blocked"),
            FightEvent::Hit { attacker, zone, combo_hits, .. } => {
                let side = side_of(session, attacker);
                match zone {
                    HitZone::Head => announcer.remark(side, "Head hit"),
                    HitZone::Legs => announcer.remark(side, "Leg hit"),
                    HitZone::Body => {}
                }
                if combo_hits > 1 {
                    announcer.sides[side].combo_hits = combo_hits;
                    announcer.sides[side].combo_seconds = COMBO_SECONDS;
                }
            }
            _ => {}
        }
    }
}

fn health_share(fighter: &Fighter) -> f32 {
    fighter.health_milli.max(0) as f32 / fighter.full_health_milli() as f32
}

fn update_gauges(time: Res<Time>, room: Res<FightRoom>, mut announcer: ResMut<Announcer>, mut gauges: Query<(&Gauge, &mut Node)>) {
    let Some(session) = &room.session else { return };
    let fighters = session.after.fighters();
    let blend = 1.0 - (-3.0 * time.delta_secs()).exp();
    for (shown, fighter) in announcer.shown_health.iter_mut().zip(fighters) {
        let health = health_share(fighter);
        *shown = (*shown + (health - *shown) * blend).max(health);
    }
    for (gauge, mut node) in &mut gauges {
        let share = match *gauge {
            Gauge::Health(player) | Gauge::LostHealth(player) | Gauge::Energy(player) if player >= fighters.len() => 0.0,
            Gauge::Health(player) => health_share(&fighters[player]),
            Gauge::LostHealth(player) => announcer.shown_health[player],
            Gauge::Energy(player) => fighters[player].energy_milli as f32 / FULL_ENERGY_MILLI as f32,
        };
        let width = percent(share.clamp(0.0, 1.0) * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}

/// Lighter than the outline, so it can be read on the dark panel.
fn name_color(role: Role) -> LinearRgba {
    role.color().mix(&LinearRgba::WHITE, if role == Role::Target { 0.55 } else { 0.35 })
}

fn fading(seconds_left: f32) -> f32 {
    (seconds_left / 0.25).clamp(0.0, 1.0)
}

fn describe_key(button: Buttons, fighter: &Fighter) -> (String, bool) {
    match button {
        Buttons::PROTECT => (protection_label(fighter.name.protection()).into(), fighter.energy_milli >= PROTECTION_COST_MILLI),
        Buttons::TOOL => (format!("{} {}", tool_label(fighter.name.tool()), fighter.belt.carried), fighter.belt.carried > 0),
        _ if fighter.energy_milli >= FULL_ENERGY_MILLI => ("Super".into(), true),
        _ => ("Power".into(), fighter.energy_milli >= POWER_COST_MILLI),
    }
}

fn update_labels(room: Res<FightRoom>, wifi: Res<Wifi>, announcer: Res<Announcer>, mut labels: Query<(&Label, &mut Text, &mut TextColor, &mut TextShadow)>) {
    let Some(session) = &room.session else { return };
    let fighters = session.after.fighters();
    let own_team = team_of(session.local_player);
    for (label, mut text, mut color, mut shadow) in &mut labels {
        let mut opacity = None;
        let words = match *label {
            Label::Wins(side) => {
                let team = if side == 0 { own_team } else { 1 - own_team };
                let wins = session.after.wins(team);
                format!("{wins}/{WINS_NEEDED}")
            }
            Label::Clock => session.after.round_seconds_left().to_string(),
            Label::Combo(side) => {
                opacity = Some(fading(announcer.sides[side].combo_seconds));
                format!("{} hits", announcer.sides[side].combo_hits)
            }
            Label::Remark(side) => {
                opacity = Some(fading(announcer.sides[side].remark_seconds));
                announcer.sides[side].remark.into()
            }
            Label::Announcement => {
                let entering = ((announcer.seconds - announcer.seconds_left) / 0.1).clamp(0.0, 1.0);
                opacity = Some(if room.is_paused() { 0.0 } else { fading(announcer.seconds_left) * entering });
                announcer.words.clone()
            }
            Label::KeyAction(button) => {
                let (words, is_possible) = describe_key(button, &fighters[session.local_player]);
                color.0 = if is_possible { LIGHT } else { SOFT.with_alpha(0.45) };
                words
            }
            Label::PlayerName(player) => {
                let Some(fighter) = fighters.get(player) else { continue };
                color.0 = if fighter.is_defeated() {
                    SOFT.with_alpha(0.4)
                } else if session.after.is_team_fight() {
                    Color::LinearRgba(name_color(role_of(session, player)))
                } else {
                    LIGHT
                };
                title_of(session, player)
            }
            Label::Connection => match &wifi.game {
                Some(_) if wifi.is_stalled => "Waiting for a friend's computer…".into(),
                Some(game) => game.status().ping_ms.map(|ping| format!("Wi-Fi {ping} ms")).unwrap_or_default(),
                None => String::new(),
            },
        };
        if text.0 != words {
            text.0 = words;
        }
        if let Some(opacity) = opacity {
            color.0.set_alpha(opacity);
            shadow.color.set_alpha(opacity * 0.8);
        }
    }
}

fn floor_arrow(canvas: &mut Canvas, place: Vec3, ahead: Vec3, color: LinearRgba) {
    let across = ahead.cross(Vec3::Y) * 0.15;
    let notch = place + ahead * 0.06;
    for side in [across, -across] {
        canvas.sheet(&[(place + side, notch, paint(color, 0.9)), (place + ahead * 0.26, place + ahead * 0.26, paint(color, 0.9))]);
    }
}

fn target_mark(canvas: &mut Canvas, feet: Vec3, top: Vec3, clock: f32, size: f32) {
    for quarter in 0..4 {
        let arc: Vec<_> = (0..=8)
            .map(|step| {
                let (sine, cosine) = (clock * 1.4 + quarter as f32 * FRAC_PI_2 + step as f32 / 8.0 * 1.05).sin_cos();
                let way = Vec3::new(cosine, 0.0, sine);
                (feet + way * 0.68, feet + way * 0.8, paint(TARGET_MARK, 0.9))
            })
            .collect();
        canvas.sheet(&arc);
    }
    let tip = top + Vec3::Y * (0.3 + (clock * 4.0).sin() * 0.03);
    let (side, height) = (canvas.right * 0.13 * size, Vec3::Y * 0.2 * size);
    canvas.sheet(&[(tip, tip, paint(TARGET_MARK, 1.0)), (tip + height - side, tip + height + side, paint(TARGET_MARK, 1.0))]);
    canvas.disc(tip + height * 0.6, 0.24 * size, light(TARGET_MARK, 0.25));
}

/// Rings on the floor tell who is who; the arrow on the own ring points at the target.
fn mark_fighters(time: Res<Time>, room: Res<FightRoom>, menu: Res<Menu>, stage: Res<WarriorStage>, mut canvas: ResMut<Canvas>) {
    let Some(session) = room.session.as_ref().filter(|_| menu.screen == Screen::Fight) else {
        return;
    };
    let fighters = session.after.fighters();
    let is_team_fight = session.after.is_team_fight();
    for fighter in fighters.iter().filter(|fighter| !fighter.is_defeated()) {
        let Some(points) = stage.frames[fighter.player].as_ref().map(|frame| frame.points) else { continue };
        let role = role_of(session, fighter.player);
        let feet = points.hips.with_y(0.035);
        match role {
            Role::You => {
                canvas.floor_ring(feet, 0.62, 0.075, light(role.color(), 1.1));
                let ahead = (place_of(fighters[fighter.target].spot, 0) - feet).with_y(0.0).normalize_or_zero();
                floor_arrow(&mut canvas, feet + ahead * 0.72, ahead, role.color());
            }
            Role::Friend => canvas.floor_ring(feet, 0.58, 0.06, light(role.color(), 0.8)),
            Role::Target if is_team_fight => {
                let size = (points.hips.distance(canvas.eye) / 5.0).clamp(0.7, 2.0);
                let top = points.hips.lerp(points.head, 0.5).with_y(points.head.y.max(points.hips.y + 0.5));
                target_mark(&mut canvas, feet, top, time.elapsed_secs(), size);
            }
            Role::Opponent => canvas.floor_ring(feet, 0.55, 0.045, light(role.color(), 0.5)),
            Role::Target => {}
        }
    }
}

fn light_keys(keys: Res<ButtonInput<KeyCode>>, mut caps: Query<(&KeyCap, &mut BackgroundColor)>) {
    for (cap, mut background) in &mut caps {
        let is_down = FIGHT_KEYS.iter().any(|(key, button)| *button == cap.0 && keys.pressed(*key));
        let wanted = if is_down { ACCENT } else { PANEL };
        if background.0 != wanted {
            background.0 = wanted;
        }
    }
}
