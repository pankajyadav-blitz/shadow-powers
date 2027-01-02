use crate::calm::CalmWish;
use crate::canvas::{Canvas, light, paint};
use crate::cast::{describe_fighter, power_label, protection_label, tool_label};
use crate::effects::place_of;
use crate::menus::Menu;
use crate::menus::easel::{Easel, Spot, Stroke};
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{BRASS, CINNABAR, HEADING, Ink, LIGHT_BRASS, Page, QUIET, Sight, Studio, TEXT, model_of};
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

const WEAK_HEALTH_SHARE: f32 = 0.25;
const CLOCK_WIDTH: f32 = 7.4;
const EDGE: f32 = 1.8;

#[derive(Resource)]
pub struct HudEasel(Easel);

#[derive(Default)]
struct SideNews {
    combo_hits: u32,
    combo_seconds: f32,
    remark: &'static str,
    remark_seconds: f32,
}

#[derive(Resource, Default)]
pub struct Announcer {
    words: String,
    seconds_left: f32,
    seconds: f32,
    sides: [SideNews; TEAM_COUNT],
    shown_health: [f32; PLAYERS_MAXIMUM],
}

impl Announcer {
    /// Large words stand in the middle of the window.
    pub fn is_speaking(&self) -> bool {
        self.seconds_left > 0.0 && !self.words.is_empty()
    }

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
        .insert_resource(HudEasel(Easel::new(1)))
        .add_systems(Update, (hear_announcements, follow_health, draw_hud).chain().after(crate::menus::MenuSystems))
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

fn hear_announcements(time: Res<Time>, room: Res<FightRoom>, mut wifi: ResMut<Wifi>, mut announcer: ResMut<Announcer>) {
    let Some(session) = &room.session else {
        if !announcer.words.is_empty() {
            *announcer = Announcer::default();
        }
        return;
    };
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

/// Lost health stays visible for a moment.
fn follow_health(time: Res<Time>, room: Res<FightRoom>, mut announcer: ResMut<Announcer>) {
    let Some(session) = &room.session else { return };
    let blend = 1.0 - (-3.0 * time.delta_secs()).exp();
    for (shown, fighter) in announcer.shown_health.iter_mut().zip(session.after.fighters()) {
        let health = health_share(fighter);
        *shown = (*shown + (health - *shown) * blend).max(health);
    }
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

#[expect(clippy::too_many_arguments, reason = "the display tells about everything in a fight")]
pub fn draw_hud(
    time: Res<Time>,
    room: Res<FightRoom>,
    menu: Res<Menu>,
    wifi: Res<Wifi>,
    keys: Res<ButtonInput<KeyCode>>,
    announcer: Res<Announcer>,
    stage: Res<WarriorStage>,
    calm: Res<CalmWish>,
    window: Single<&Window>,
    mut easel: ResMut<HudEasel>,
    mut studio: Studio,
) {
    let Some(session) = room.session.as_ref().filter(|_| menu.is_showing_fight()) else {
        return studio.clear(&mut easel.0);
    };
    let sight = Sight::of(&window, time.elapsed_secs(), 0.0, calm.0);
    studio.paint(&mut easel.0, sight, |page| {
        for side in 0..TEAM_COUNT {
            let mut y = 1.1;
            for player in players_on(session, side) {
                let is_large = !session.after.is_team_fight() || player == session.local_player;
                y += draw_player(page, session, player, side, y, is_large, announcer.shown_health[player], stage.color_of(player)) + 0.7;
            }
            draw_news(page, &announcer.sides[side], side);
        }
        draw_clock(page, session);
        draw_connection(page, &wifi);
        if room.is_paused() {
            return;
        }
        draw_announcement(page, &announcer);
        let own = &session.after.fighters()[session.local_player];
        draw_keys(page, own, &keys, &MOVE_KEYS, 1.6, 3.5);
        let width = ATTACK_KEYS[0].len() as f32 * 5.7;
        draw_keys(page, own, &keys, &ATTACK_KEYS, page.size.x - 1.6 - width, 5.7);
    });
}

/// The same place on the other side of the window.
fn on_side(page: &Page, side: usize, spot: Spot) -> Spot {
    if side == 0 { spot } else { Spot::new(page.size.x - spot.right(), spot.y, spot.w, spot.h) }
}

fn write_on_side(page: &mut Page, side: usize, x: f32, y: f32, words: &str, ink: Ink) -> f32 {
    let width = page.width(words, ink);
    let start = if side == 0 { x } else { page.size.x - x - width };
    page.write(start, y, words, ink);
    x + width
}

/// What the person who plays this fighter is called.
fn player_words(session: &Session, player: usize) -> String {
    let role = role_of(session, player);
    let has_name = session.names.get(player).is_some_and(|name| !name.is_empty());
    match role {
        Role::You => role.title().into(),
        _ if has_name => format!("{}: {}", role.title(), short_name(session, player)),
        _ => format!("{}: Computer", role.title()),
    }
}

/// Returns how high the entry is.
fn draw_player(page: &mut Page, session: &Session, player: usize, side: usize, y: f32, is_large: bool, shown_health: f32, power_color: LinearRgba) -> f32 {
    let fighter = &session.after.fighters()[player];
    let role = role_of(session, player);
    let is_target = role == Role::Target && session.after.is_team_fight();
    let (crest, name_size, bar_height, energy_height) = if is_large { (5.0, 1.9, 1.45, 0.62) } else { (3.5, 1.3, 0.85, 0.42) };
    let cover = if fighter.is_defeated() { 0.45 } else { 1.0 };
    let picture = page.picture("crests", model_of(fighter.name));
    let disc = on_side(page, side, Spot::new(EDGE, y, crest, crest));
    page.paint(disc, Look::clear().covered_by(&picture, Vec2::splat(0.5), 1.0).cover(cover).dropping(hue(0, 0.8), Vec2::new(0.0, 0.2), 0.5));

    let x = EDGE + crest + 0.7;
    let whole = page.size.x * 0.5 - CLOCK_WIDTH * 0.5 - 0.9 - x;
    let width = if is_large { whole } else { whole * 0.66 };
    let ink = Ink::carved(name_size, TEXT).spaced(1.1).shadowed(0.07, 0.9).faded(cover);
    let end = write_on_side(page, side, x, y - 0.25, describe_fighter(fighter.name).name, ink);
    let color = if is_target { LIGHT_BRASS } else { role.ink() };
    let words = if fighter.is_defeated() { "beaten".into() } else { player_words(session, player) };
    let role_size = name_size * 0.62;
    write_on_side(page, side, end + 0.6, y - 0.25 + name_size * 0.97 - role_size * 1.05, &words, Ink::strong(role_size, color).shadowed(0.06, 0.9).faded(cover));

    let bar_y = y + name_size * 1.15;
    let bar = on_side(page, side, Spot::new(x, bar_y, width, bar_height));
    page.paint(bar, Look::plain(hue(0x0e0808, 0.82)).line(-0.13, 0.13, hue(0xb98a42, cover)).casting(hue(0, 0.6), 0.2, 0.6));
    // Both bars shrink toward the clock.
    let filled = |share: f32| {
        let long = width * share.clamp(0.0, 1.0);
        on_side(page, side, Spot::new(x + width - long, bar_y, long, bar_height)).inset(0.0)
    };
    let (lost, left) = (filled(shown_health), filled(health_share(fighter)));
    page.plain(lost, hue(0xb0261a, 1.0));
    let is_weak = health_share(fighter) < WEAK_HEALTH_SHARE;
    let fill = if is_weak { 0xe2543a } else { 0xf0cf96 };
    page.paint(left, Look::plain(hue(fill, 1.0)).down((hue(0xffffff, 0.38), 0.0), (hue(0xffffff, 0.0), 0.5)).down((hue(0x5a2a08, 0.0), 0.5), (hue(0x5a2a08, 0.42), 1.0)));

    let energy_share = fighter.energy_milli as f32 / FULL_ENERGY_MILLI as f32;
    let energy_y = bar_y + bar_height + 0.42;
    let energy_width = width * 0.56;
    let energy = on_side(page, side, Spot::new(x, energy_y, energy_width, energy_height));
    page.paint(energy, Look::plain(hue(0x0e0808, 0.82)).line(-0.09, 0.09, hue(0x8a672f, cover)));
    let stored = Srgba::from(Color::LinearRgba(power_color));
    let strongest = stored.red.max(stored.green).max(stored.blue).max(0.01);
    let color = Vec4::new(stored.red / strongest, stored.green / strongest, stored.blue / strongest, 1.0);
    let charged = on_side(page, side, Spot::new(x, energy_y, energy_width * energy_share.clamp(0.0, 1.0), energy_height));
    let mut glow = Look::plain(color).down((hue(0xffffff, 0.45), 0.0), (hue(0xffffff, 0.0), 0.7));
    if energy_share >= 1.0 {
        glow = glow.casting(color.with_w(0.7), 0.0, 0.7);
    }
    page.paint(charged, glow);
    let mark = on_side(page, side, Spot::new(x + energy_width * POWER_COST_MILLI as f32 / FULL_ENERGY_MILLI as f32, energy_y, 0.1, energy_height));
    page.plain(mark, hue(HEADING, 0.7));
    let team = team_of(player);
    let leads_enemies = team != team_of(session.local_player) && players_on(session, side).into_iter().next() == Some(player);
    if is_large || leads_enemies {
        for round in 0..WINS_NEEDED {
            let is_won = session.after.wins(team) > round;
            let place = on_side(page, side, Spot::new(x + whole - 1.5 - round as f32 * 1.7, energy_y - 0.08, 1.0, 1.0)).middle();
            let (fill, edge) = if is_won { (LIGHT_BRASS, 0xffffff) } else { (0x140c0c, BRASS) };
            page.diamond(place.0, place.1, 0.95, hue(fill, 1.0), hue(edge, 1.0));
        }
    }
    energy_y + energy_height - y
}

fn draw_clock(page: &mut Page, session: &Session) {
    let middle = page.size.x * 0.5;
    let plaque = Spot::new(middle - CLOCK_WIDTH * 0.5, 0.9, CLOCK_WIDTH, 5.0);
    page.paint(plaque, Look::lacquer(30.0).line(0.0, 0.2, hue(0xb98a42, 1.0)).line(0.34, 0.07, hue(0xe2b76a, 0.5)).rounded(0.3).casting(hue(0, 0.7), 0.3, 0.8));
    let seconds = session.after.round_seconds_left();
    let color = if seconds <= 10 { 0xff9a7c } else { HEADING };
    page.write_middle(middle, 1.2, &seconds.to_string(), Ink::carved(3.5, color).spaced(1.15));
}

fn draw_news(page: &mut Page, news: &SideNews, side: usize) {
    let hits = fading(news.combo_seconds);
    if hits > 0.0 {
        let words = news.combo_hits.to_string();
        let end = write_on_side(page, side, 4.0, 16.4, &words, Ink::carved(4.4, LIGHT_BRASS).shadowed(0.12, 0.9).faded(hits));
        write_on_side(page, side, end + 0.5, 18.7, "hits", Ink::carved(1.7, TEXT).shadowed(0.08, 0.9).faded(hits));
    }
    let remark = fading(news.remark_seconds);
    if remark > 0.0 {
        write_on_side(page, side, 4.0, 21.8, news.remark, Ink::carved(2.0, 0xffb98a).shadowed(0.1, 0.9).faded(remark));
    }
}

fn draw_announcement(page: &mut Page, announcer: &Announcer) {
    let entering = ((announcer.seconds - announcer.seconds_left) / 0.12).clamp(0.0, 1.0);
    let cover = fading(announcer.seconds_left) * entering;
    if !announcer.is_speaking() {
        return;
    }
    let middle = page.size.x * 0.5;
    let mut ink = Ink::carved(6.2, HEADING).shadowed(0.16, 0.95).faded(cover);
    ink.size *= ((page.size.x - 16.0) / page.width(&announcer.words, ink)).min(1.0);
    let (width, y) = (page.width(&announcer.words, ink), 12.6);
    let stroke = page.paints.stroke.clone();
    page.paint(Spot::new(middle - width * 0.5 - 4.5, y - 0.4, width + 9.0, ink.size * 1.5), Look::brush(&stroke, hue(CINNABAR, 0.86 * cover), entering));
    page.write_middle(middle, y + (6.2 - ink.size) * 0.4, &announcer.words, ink);
}

fn draw_connection(page: &mut Page, wifi: &Wifi) {
    let words = match &wifi.game {
        Some(_) if wifi.is_stalled => "Waiting for a friend's computer…".into(),
        Some(game) => game.status().ping_ms.map(|ping| format!("Wi-Fi {ping} ms")).unwrap_or_default(),
        None => return,
    };
    page.write_middle(page.size.x * 0.5, 6.3, &words, Ink::plain(1.05, QUIET).shadowed(0.06, 0.9));
}

fn draw_keys(page: &mut Page, own: &Fighter, keys: &ButtonInput<KeyCode>, rows: &[&[(&str, &str, Buttons)]], x: f32, step: f32) {
    let line_height = 3.55;
    let top = page.size.y - 0.9 - rows.len() as f32 * line_height;
    for (line, row) in rows.iter().enumerate() {
        for (place, (letter, action, button)) in row.iter().enumerate() {
            let (words, is_possible) = if [Buttons::POWER, Buttons::PROTECT, Buttons::TOOL].contains(button) { describe_key(*button, own) } else { ((*action).into(), true) };
            let middle = x + (place as f32 + 0.5) * step;
            let y = top + line as f32 * line_height;
            let is_down = FIGHT_KEYS.iter().any(|(key, other)| other == button && keys.pressed(*key));
            let ink = Ink::strong(if letter.len() > 1 { 0.9 } else { 1.3 }, if is_down { 0xffffff } else { LIGHT_BRASS }).spaced(1.0).shadowed(0.0, 0.0);
            let wide = (page.width(letter, ink) + 0.9).max(2.1);
            let cap = Spot::around(middle, y + 1.05 + if is_down { 0.1 } else { 0.0 }, wide, 2.1);
            let edge = if is_down { LIGHT_BRASS } else { 0x7a5a2e };
            for (spot, color, radius) in [(cap.moved(0.0, if is_down { 0.03 } else { 0.14 }), hue(0x4b3518, 0.9), 0.28), (cap, hue(edge, 1.0), 0.28), (cap.inset(0.08), if is_down { hue(CINNABAR, 1.0) } else { hue(0x0e0909, 0.92) }, 0.22)] {
                page.strokes.push(Stroke::Plain { spot, turn: 0.0, color, radius });
            }
            page.write_middle(middle, cap.middle().1 - ink.row() * 0.5, letter, ink);
            let label = if is_possible { Ink::strong(0.92, TEXT) } else { Ink::plain(0.92, QUIET).faded(0.6) };
            page.write_middle(middle, y + 2.22, &words, label.spaced(1.1).shadowed(0.05, 0.95));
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
    let Some(session) = room.session.as_ref().filter(|_| menu.is_showing_fight()) else {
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
