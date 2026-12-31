use crate::cast::{describe_fighter, power_label, slot_colors};
use crate::interface::{ACCENT, Fonts, LIGHT, PANEL, SOFT, full_screen};
use crate::menus::{Menu, Screen};
use crate::session::{FIGHT_KEYS, FightRoom, Wifi};
use bevy::prelude::*;
use fight_core::fight::WINS_NEEDED;
use fight_core::fighter::{FULL_ENERGY_MILLI, POWER_COST_MILLI};
use fight_core::{Buttons, FightEvent};

const MOVE_KEYS: [[(&str, &str, Buttons); 3]; 2] = [
    [("Q", "Block", Buttons::BLOCK), ("W", "Jump", Buttons::JUMP), ("E", "Ability", Buttons::POWER)],
    [("A", "Left", Buttons::LEFT), ("S", "Duck", Buttons::DUCK), ("D", "Right", Buttons::RIGHT)],
];
const ATTACK_KEYS: [[(&str, &str, Buttons); 3]; 1] = [[("J", "Punch", Buttons::ATTACK), ("K", "Kick", Buttons::KICK), ("L", "Throw", Buttons::THROW)]];

#[derive(Component)]
struct Hud;

#[derive(Component)]
enum Gauge {
    Health(usize),
    LostHealth(usize),
    Energy(usize),
}

#[derive(Component)]
enum Label {
    Wins(usize),
    Clock,
    Combo(usize),
    Announcement,
    Ability,
    Connection,
}

#[derive(Component)]
struct KeyCap(Buttons);

#[derive(Resource, Default)]
struct Announcer {
    words: String,
    seconds_left: f32,
    seconds: f32,
    combo_hits: [u32; 2],
    combo_seconds: [f32; 2],
    shown_health: [f32; 2],
}

impl Announcer {
    fn announce(&mut self, words: impl Into<String>, seconds: f32) {
        (self.words, self.seconds, self.seconds_left) = (words.into(), seconds, seconds);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Announcer>().add_systems(
        Update,
        (hang_hud, hear_announcements, update_gauges, update_labels, light_keys)
            .chain()
            .after(crate::menus::MenuSystems),
    );
}

fn gauge_fill(gauge: Gauge, color: Color, slot: usize) -> impl Bundle {
    let mut node = full_screen();
    if slot == 0 {
        node.right = px(0);
    } else {
        node.left = px(0);
    }
    (gauge, node, BackgroundColor(color))
}

fn hang_hud(mut commands: Commands, menu: Res<Menu>, room: Res<FightRoom>, fonts: Res<Fonts>, hud: Query<Entity, With<Hud>>, mut announcer: ResMut<Announcer>) {
    let is_wanted = menu.screen == Screen::Fight && room.session.is_some();
    if !is_wanted {
        for entity in &hud {
            commands.entity(entity).despawn();
        }
        return;
    }
    if !hud.is_empty() {
        return;
    }
    *announcer = Announcer {
        shown_health: [1.0; 2],
        ..default()
    };
    let session = room.session.as_ref().expect("checked above");
    let fighters = session.after.fighters();
    let colors = slot_colors([fighters[0].name, fighters[1].name]);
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
                for slot in [0, 1] {
                    if slot == 1 {
                        header
                            .spawn(Node {
                                width: vw(7),
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_child((Label::Clock, fonts.heading("60", 7.0, LIGHT)));
                    }
                    let (near_clock, away) = (AlignItems::FlexEnd, AlignItems::FlexStart);
                    header
                        .spawn(Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            flex_direction: FlexDirection::Column,
                            row_gap: vh(0.6),
                            align_items: if slot == 0 { away } else { near_clock },
                            ..default()
                        })
                        .with_children(|side| {
                            side.spawn((
                                Node {
                                    width: percent(100),
                                    height: vh(3.3),
                                    ..default()
                                },
                                BackgroundColor(PANEL),
                            ))
                            .with_children(|bar| {
                                bar.spawn(gauge_fill(Gauge::LostHealth(slot), Color::srgb(0.7, 0.15, 0.1), slot));
                                bar.spawn(gauge_fill(Gauge::Health(slot), Color::srgb(0.96, 0.83, 0.62), slot));
                            });
                            side.spawn(Node {
                                width: percent(100),
                                justify_content: JustifyContent::SpaceBetween,
                                flex_direction: if slot == 0 { FlexDirection::Row } else { FlexDirection::RowReverse },
                                ..default()
                            })
                            .with_children(|line| {
                                let name = describe_fighter(fighters[slot].name).name;
                                let is_mine = session.local_player == slot && !session.is_against_bot();
                                line.spawn(fonts.heading(if is_mine { format!("{name} (you)") } else { name.into() }, 3.4, LIGHT));
                                line.spawn((Label::Wins(slot), fonts.heading("", 3.4, ACCENT)));
                            });
                            side.spawn((
                                Node {
                                    width: percent(62),
                                    height: vh(1.3),
                                    ..default()
                                },
                                BackgroundColor(PANEL),
                            ))
                            .with_children(|bar| {
                                let color = Color::LinearRgba(colors[slot]);
                                bar.spawn(gauge_fill(Gauge::Energy(slot), color, 1 - slot));
                            });
                        });
                }
            });
        for slot in [0, 1] {
            let mut place = Node {
                position_type: PositionType::Absolute,
                top: percent(27),
                ..default()
            };
            if slot == 0 {
                place.left = vw(5);
            } else {
                place.right = vw(5);
            }
            screen.spawn(place).with_child((Label::Combo(slot), fonts.heading("", 6.0, LIGHT)));
        }
        screen
            .spawn(Node {
                position_type: PositionType::Absolute,
                top: percent(24),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_child((Label::Announcement, fonts.heading("", 15.0, LIGHT)));
        screen
            .spawn(Node {
                position_type: PositionType::Absolute,
                top: percent(17),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_child((Label::Connection, fonts.words("", 2.6, SOFT)));
        screen
            .spawn(Node {
                position_type: PositionType::Absolute,
                bottom: vh(2.4),
                width: percent(100),
                padding: UiRect::horizontal(vw(2.4)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexEnd,
                ..default()
            })
            .with_children(|footer| {
                draw_keys(footer, &fonts, &MOVE_KEYS);
                draw_keys(footer, &fonts, &ATTACK_KEYS);
            });
    });
}

fn draw_keys(footer: &mut ChildSpawnerCommands, fonts: &Fonts, rows: &[[(&str, &str, Buttons); 3]]) {
    footer
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: vh(0.9),
            ..default()
        })
        .with_children(|pad| {
            for row in rows {
                pad.spawn(Node { column_gap: vh(1), ..default() }).with_children(|line| {
                    for (letter, action, button) in row {
                        line.spawn(Node {
                            width: vh(8),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|key| {
                            key.spawn((
                                KeyCap(*button),
                                Node {
                                    width: vh(6.2),
                                    height: vh(5.6),
                                    border: UiRect::all(px(2)),
                                    border_radius: BorderRadius::all(vh(1)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(PANEL),
                                BorderColor::all(Color::srgba(1.0, 0.945, 0.863, 0.45)),
                            ))
                            .with_child(fonts.heading(*letter, 3.6, LIGHT));
                            let mut label = key.spawn(fonts.words(*action, 2.1, LIGHT));
                            if *button == Buttons::POWER {
                                label.insert(Label::Ability);
                            }
                        });
                    }
                });
            }
        });
}

fn hear_announcements(time: Res<Time>, room: Res<FightRoom>, mut announcer: ResMut<Announcer>) {
    let seconds = if room.is_paused() { 0.0 } else { time.delta_secs() };
    announcer.seconds_left = (announcer.seconds_left - seconds).max(0.0);
    for slot in [0, 1] {
        announcer.combo_seconds[slot] = (announcer.combo_seconds[slot] - seconds).max(0.0);
    }
    for moment in &room.moments {
        match *moment {
            FightEvent::RoundStarted { is_sudden_death: true, .. } => announcer.announce("Sudden death", 1.1),
            FightEvent::RoundStarted { round, .. } => {
                announcer.shown_health = [1.0; 2];
                announcer.announce(format!("Round {round}"), 1.1);
            }
            FightEvent::FightStarted => announcer.announce("Fight", 0.8),
            FightEvent::RoundEnded(outcome) if outcome.is_knockout => announcer.announce("K.O.", 1.8),
            FightEvent::RoundEnded(outcome) => announcer.announce(if outcome.winner.is_some() { "Time" } else { "Draw" }, 1.8),
            FightEvent::PowerStarted { power, .. } if power.is_super() => announcer.announce(power_label(power), 1.0),
            FightEvent::ThrowEscaped { .. } => announcer.announce("Escaped", 0.6),
            FightEvent::Hit { is_parried: true, .. } => announcer.announce("Parry", 0.5),
            FightEvent::Hit {
                attacker,
                combo_hits,
                is_blocked: false,
                ..
            } if combo_hits > 1 => {
                announcer.combo_hits[attacker] = combo_hits;
                announcer.combo_seconds[attacker] = 1.3;
            }
            _ => {}
        }
    }
}

fn update_gauges(time: Res<Time>, room: Res<FightRoom>, mut announcer: ResMut<Announcer>, mut gauges: Query<(&Gauge, &mut Node)>) {
    let Some(session) = &room.session else { return };
    let fighters = session.after.fighters();
    let health = [0, 1].map(|slot: usize| fighters[slot].health_milli.max(0) as f32 / fighters[slot].full_health_milli() as f32);
    let blend = 1.0 - (-3.0 * time.delta_secs()).exp();
    for (shown, health) in announcer.shown_health.iter_mut().zip(health) {
        *shown = (*shown + (health - *shown) * blend).max(health);
    }
    for (gauge, mut node) in &mut gauges {
        let share = match *gauge {
            Gauge::Health(slot) => health[slot],
            Gauge::LostHealth(slot) => announcer.shown_health[slot],
            Gauge::Energy(slot) => fighters[slot].energy_milli as f32 / FULL_ENERGY_MILLI as f32,
        };
        let width = percent(share.clamp(0.0, 1.0) * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}

fn fading(seconds_left: f32) -> f32 {
    (seconds_left / 0.25).clamp(0.0, 1.0)
}

fn update_labels(room: Res<FightRoom>, wifi: Res<Wifi>, announcer: Res<Announcer>, mut labels: Query<(&Label, &mut Text, &mut TextColor, &mut TextShadow)>) {
    let Some(session) = &room.session else { return };
    let fighters = session.after.fighters();
    for (label, mut text, mut color, mut shadow) in &mut labels {
        let mut opacity = None;
        let words = match *label {
            Label::Wins(slot) => {
                let wins = fighters[slot].wins.min(WINS_NEEDED) as usize;
                let marks = ["I".repeat(wins), "-".repeat(WINS_NEEDED as usize - wins)];
                marks
                    .concat()
                    .chars()
                    .map(|mark| if mark == 'I' { "WIN " } else { "" })
                    .collect::<String>()
                    .trim()
                    .to_string()
            }
            Label::Clock => session.after.round_seconds_left().to_string(),
            Label::Combo(slot) => {
                opacity = Some(fading(announcer.combo_seconds[slot]));
                format!("{} hits", announcer.combo_hits[slot])
            }
            Label::Announcement => {
                let entering = ((announcer.seconds - announcer.seconds_left) / 0.1).clamp(0.0, 1.0);
                opacity = Some(if room.is_paused() { 0.0 } else { fading(announcer.seconds_left) * entering });
                announcer.words.clone()
            }
            Label::Ability => {
                let energy = fighters[session.local_player].energy_milli;
                color.0 = if energy >= POWER_COST_MILLI { LIGHT } else { SOFT.with_alpha(0.45) };
                if energy >= FULL_ENERGY_MILLI { "Super" } else { "Ability" }.into()
            }
            Label::Connection => match &wifi.game {
                Some(_) if wifi.is_stalled => "Waiting for your friend's computer…".into(),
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

fn light_keys(keys: Res<ButtonInput<KeyCode>>, mut caps: Query<(&KeyCap, &mut BackgroundColor)>) {
    for (cap, mut background) in &mut caps {
        let is_down = FIGHT_KEYS.iter().any(|(key, button)| *button == cap.0 && keys.pressed(*key));
        let wanted = if is_down { ACCENT } else { PANEL };
        if background.0 != wanted {
            background.0 = wanted;
        }
    }
}
