use crate::cast::{describe_fighter, weapon_label, weapon_skill_words, weapon_weight_words};
use crate::menus::Press;
use crate::menus::easel::{Spot, Stroke};
use crate::menus::painting::{InkLook, Look, Sheet, hue};
use crate::menus::pieces::{BRASS, CINNABAR, HEADING, Ink, Known, LIGHT_BRASS, Page, QUIET, TEXT, ease_out, picture_of, smooth};
use bevy::prelude::*;
use fight_core::{FighterName, StrikeKind, Weapon};

pub const KINDS: [&str; 5] = ["All", "Light", "Balanced", "Heavy", "Long"];
const COLUMNS: usize = 7;
const TAKEN_SECONDS: f32 = 0.34;
const CASE: Spot = Spot::new(3.5, 6.0, 33.0, 20.0);

pub fn kind_of(weapon: Weapon) -> &'static str {
    weapon_weight_words(weapon).and_then(|words| words.split_once(':')).map_or("Balanced", |(kind, _)| kind)
}

fn silk_of(weapon: Weapon) -> u32 {
    match kind_of(weapon) {
        "Light" => 0x2c4f86,
        "Heavy" => 0x4a4244,
        "Long" => 0x27664f,
        _ => 0x8f2a1e,
    }
}

fn is_in_kind(weapon: usize, kind: usize) -> bool {
    kind == 0 || kind_of(Weapon::ALL[weapon]) == KINDS[kind]
}

/// The rows are the trays, and after them the kinds above the trays. Trays of other kinds are stepped over.
pub fn row_after(row: usize, press: Press, kind: usize) -> usize {
    let trays = Weapon::ALL.len();
    let nearest_in = |line: std::ops::Range<usize>, column: usize| line.filter(|tray| *tray < trays && is_in_kind(*tray, kind)).min_by_key(|tray| (tray % COLUMNS).abs_diff(column));
    if row >= trays {
        let at = row - trays;
        return match press {
            Press::Left => trays + (at + KINDS.len() - 1) % KINDS.len(),
            Press::Right => trays + (at + 1) % KINDS.len(),
            Press::Down => (0..trays / COLUMNS).find_map(|line| nearest_in(line * COLUMNS..(line + 1) * COLUMNS, at)).unwrap_or(row),
            _ => row,
        };
    }
    let (line, column) = (row / COLUMNS, row % COLUMNS);
    match press {
        Press::Left => (0..row).rev().find(|tray| is_in_kind(*tray, kind)).unwrap_or(row),
        Press::Right => (row + 1..trays).find(|tray| is_in_kind(*tray, kind)).unwrap_or(row),
        Press::Up => (0..line).rev().find_map(|line| nearest_in(line * COLUMNS..(line + 1) * COLUMNS, column)).unwrap_or(trays + kind),
        Press::Down => (line + 1..trays.div_ceil(COLUMNS)).find_map(|line| nearest_in(line * COLUMNS..(line + 1) * COLUMNS, column)).unwrap_or(row),
        _ => row,
    }
}

#[derive(Clone, Copy, Debug)]
struct Facts {
    damage: f32,
    reach_in_metres: f32,
    speed_percent: f32,
}

/// The middle of the three quick blows and the heavy one.
fn facts_of(weapon: Weapon) -> Facts {
    let blows = [StrikeKind::Attack { step: 0 }, StrikeKind::Attack { step: 1 }, StrikeKind::Attack { step: 2 }, StrikeKind::HeavyAttack].map(|kind| kind.spec(weapon));
    let average = |amount: fn(&fight_core::StrikeSpec) -> i32| blows.iter().map(|blow| amount(blow) as f32).sum::<f32>() / blows.len() as f32;
    Facts { damage: average(|blow| blow.damage_milli) / 1000.0, reach_in_metres: average(|blow| blow.reach_um) / 1e6, speed_percent: average(|blow| blow.speed_percent) }
}

fn owners_of(weapon: Weapon) -> String {
    let owners: Vec<&str> = FighterName::ALL.into_iter().map(describe_fighter).filter(|fighter| fighter.own_weapon == weapon).map(|fighter| fighter.name).collect();
    owners.join(", ")
}

pub fn draw(page: &mut Page, known: &Known) {
    page.wall();
    let menu = known.menu;
    let shown = Weapon::ALL[if menu.row < Weapon::ALL.len() { menu.row } else { menu.old_row.min(Weapon::ALL.len() - 1) }];
    let taken = page.clock - menu.moments.taken;
    if !page.is_calm && (TAKEN_SECONDS..TAKEN_SECONDS + 1.0).contains(&taken) {
        page.is_moving = true;
        let size = Vec2::new(84.0, 74.0);
        let look = InkLook { color: hue(silk_of(shown), 1.0), size, age_seconds: taken - TAKEN_SECONDS, seed: menu.row as f32 };
        page.strokes.push(Stroke::Ink { spot: Spot::around(CASE.middle().0, CASE.y + 13.6, size.x, size.y), look });
    }
    draw_case(page, shown, menu.moments.chosen, taken);
    draw_facts(page, shown);

    let (width, height) = (page.size.x, page.size.y);
    let wall = Spot::new(39.5, 5.6, width - 42.5, height - 8.6);
    let mut x = wall.x;
    for (number, kind) in KINDS.into_iter().enumerate() {
        let (is_shown, is_at) = (number == menu.weapon_kind, menu.row == Weapon::ALL.len() + number);
        let ink = Ink::strong(1.25, if is_shown { 0xffffff } else { QUIET });
        let wide = page.width(kind, ink);
        if is_at {
            let stroke = page.paints.stroke.clone();
            page.paint(Spot::new(x - 0.9, wall.y - 0.1, wide + 1.8, 2.3), Look::brush(&stroke, hue(CINNABAR, 1.0), 1.0));
        }
        page.write(x, wall.y + 0.25, kind, ink);
        if is_shown {
            page.plain(Spot::new(x, wall.y + 2.0, wide, 0.18), hue(BRASS, 1.0));
        }
        x += wide + 1.7;
    }
    let lines = Weapon::ALL.len().div_ceil(COLUMNS);
    let gap = 0.65;
    let top = wall.y + 3.0;
    let (wide, high) = ((wall.w - gap * (COLUMNS - 1) as f32) / COLUMNS as f32, (wall.bottom() - top - gap * (lines - 1) as f32) / lines as f32);
    for (number, weapon) in Weapon::ALL.into_iter().enumerate() {
        let spot = Spot::new(wall.x + (number % COLUMNS) as f32 * (wide + gap), top + (number / COLUMNS) as f32 * (high + gap), wide, high);
        let raised = if number == menu.row { ease_out(page.share(menu.moments.chosen, 0.0, 0.2)) } else { 0.0 };
        let is_locked = !known.progress.has_weapon(weapon);
        draw_tray(page, weapon, spot, raised, is_in_kind(number, menu.weapon_kind), is_locked, menu.choices[0].weapon == weapon);
    }
}

/// The open case with its silk lining; the lid is thrown back.
fn draw_case(page: &mut Page, weapon: Weapon, chosen_at: f32, taken: f32) {
    let silk = silk_of(weapon);
    let eye = |spot: Spot| Vec3::new(CASE.middle().0 - spot.x, CASE.y + CASE.h * 0.2 - spot.y, 70.0);
    let lid = Spot::new(CASE.x + 1.0, CASE.y, CASE.w - 2.0, 7.5);
    let tray = Spot::new(CASE.x, CASE.y + 7.2, CASE.w, 12.8);
    let opened = ease_out(page.share(page.opened_at, 0.28, 0.7));
    let degrees = 178.0 - (178.0 - 24.0) * opened;
    let frame = |look: Look| look.line(0.4, 0.5, hue(0x1a0f0f, 1.0)).line(0.9, 0.12, hue(0xb98a42, 1.0));
    let brass = Look::brass(16.0).line(0.0, 0.1, hue(0xffe7ae, 0.47)).casting(hue(0, 0.75), 1.2, 2.2);
    let draw_lid = |page: &mut Page| {
        let sheet = Sheet::turned(Vec3::new(lid.w * 0.5, lid.h, 0.0), Quat::from_rotation_x(degrees.to_radians()), Vec3::ZERO, eye(lid));
        page.on_turned_sheet(lid, Look::brass(16.0).line(0.0, 0.1, hue(0xffe7ae, 0.47)), sheet, 9.0);
        if opened > 0.35 {
            let lining = frame(Look::silk(silk, 10.0).down((hue(0, 0.62), 0.05), (hue(0, 0.0), 1.0)).dusk(0.75, 2.6, 0.9)).on_sheet(sheet, 9.0);
            page.paint(lid, lining);
        }
    };
    if opened >= 0.5 {
        draw_lid(page);
    }
    page.paint(tray, brass);
    let lean = (page.sway(9.0, 0.0), page.sway(7.0, 1.0));
    page.paint(
        tray.inset(0.4),
        Look::silk(silk, 10.0)
            .down((hue(0, 0.0), 0.3), (hue(0, 0.6), 1.05))
            .around(Vec2::new(0.5 + lean.0 * 0.12, 0.2), Vec2::new(0.6, 0.9), (hue(0xffeec2, 0.42), 0.0), (hue(0xffeec2, 0.0), 1.0))
            .dusk(0.8, 2.4, 0.62)
            .line(0.0, 0.5, hue(0x1a0f0f, 1.0))
            .line(0.5, 0.12, hue(0xb98a42, 1.0)),
    );
    let laid = ease_out(page.share(chosen_at, 0.0, 0.36));
    let (lift, glow) = if page.is_calm || !(0.0..0.6).contains(&taken) {
        (0.0, 0.0)
    } else {
        page.is_moving = true;
        let share = if taken < 0.21 { ease_out(taken / 0.21) } else { 1.0 - ((taken - 0.21) / 0.15).clamp(0.0, 1.0).powi(2) };
        (share, share)
    };
    let picture = page.picture("weapons_lying", picture_of(weapon));
    let grown = (1.0 + (1.0 - laid) * 0.14) * (1.0 + lift * 0.2);
    let spot = tray.moved(lean.0 * 0.3, lean.1 * 0.25 - lift * 3.4).scaled(grown);
    let depth = 0.9 + lift * 3.0 + (1.0 - laid) * 2.0;
    let look = Look::clear().holding(&picture, Vec2::new(0.88, 0.72), Vec2::splat(0.5)).lit(1.05 + glow * 0.45 + (1.0 - laid) * 0.5, 1.0).cover(laid).dropping(hue(0, 0.75), Vec2::new(0.25, depth), 0.5 + lift);
    page.paint(spot, look.with_margin(2.0));
    if opened < 0.5 {
        draw_lid(page);
    }
}

fn draw_facts(page: &mut Page, weapon: Weapon) {
    let (x, width) = (CASE.x, CASE.w);
    page.write(x, 27.0, weapon_label(weapon), Ink::carved(2.7, HEADING));
    let facts = facts_of(weapon);
    let most = Weapon::ALL.into_iter().map(facts_of).fold(Facts { damage: 0.0, reach_in_metres: 0.0, speed_percent: 0.0 }, |most, facts| Facts {
        damage: most.damage.max(facts.damage),
        reach_in_metres: most.reach_in_metres.max(facts.reach_in_metres),
        speed_percent: most.speed_percent.max(facts.speed_percent),
    });
    let bars = [
        ("Damage", facts.damage / most.damage, format!("{:.1}", facts.damage)),
        ("Reach", facts.reach_in_metres / most.reach_in_metres, format!("{:.2} m", facts.reach_in_metres)),
        ("Speed", facts.speed_percent / most.speed_percent, format!("{:.0} %", facts.speed_percent)),
    ];
    let mut y = 30.5;
    for (label, share, words) in bars {
        page.write(x, y, label, Ink::plain(1.18, QUIET));
        let bar = Spot::new(x + 6.0, y + 0.5, width - 11.5, 0.62);
        page.paint(bar, Look::plain(hue(0, 0.6)).line(0.0, 0.05, hue(0x6d5026, 1.0)));
        page.paint(Spot::new(bar.x, bar.y, bar.w * share, bar.h), Look::brass(9.0).down((hue(0xffffff, 0.4), 0.0), (hue(0xffffff, 0.0), 1.0)));
        page.write_right(x + width, y, &words, Ink::strong(1.18, TEXT));
        y += 1.75;
    }
    y += 0.5;
    let ink = Ink::plain(1.24, TEXT).spaced(1.25);
    let (skill, words) = weapon_skill_words(weapon);
    y = page.write_labelled(x, y, width, (&format!("{skill}:"), LIGHT_BRASS), words, ink) + 0.22;
    if let Some((kind, words)) = weapon_weight_words(weapon).and_then(|words| words.split_once(": ")) {
        y = page.write_labelled(x, y, width, (&format!("{kind}:"), LIGHT_BRASS), words, ink) + 0.22;
    }
    let owners = owners_of(weapon);
    if !owners.is_empty() {
        page.write_labelled(x, y, width, ("Made for:", LIGHT_BRASS), &owners, ink);
    }
}

fn draw_tray(page: &mut Page, weapon: Weapon, spot: Spot, raised: f32, is_wanted: bool, is_locked: bool, is_own: bool) {
    let spot = spot.moved(0.0, -0.25 * raised);
    let (brightness, saturation) = if is_wanted { (1.0, 1.0) } else { (0.28, 0.4) };
    let mut tray = Look::silk(silk_of(weapon), 7.0)
        .down((hue(0, 0.0), 0.55), (hue(0, 0.7), 1.0))
        .dusk(0.72, 1.3, 0.44)
        .line(0.0, 0.34, hue(0x1a0f0f, 1.0))
        .line(0.34, 0.1, hue(0xa87c3a, 1.0))
        .brightness(brightness, saturation);
    if raised > 0.0 {
        tray = tray.line(-0.16, 0.16, hue(LIGHT_BRASS, raised)).casting(hue(0xffd98a, 0.45 * raised), 0.0, 0.9);
    }
    page.paint(spot, tray);
    let picture = page.picture("weapons", picture_of(weapon));
    let shown = Spot::around(spot.middle().0, spot.y + spot.h * 0.43 - 0.35 * raised, spot.w, spot.h).scaled(1.0 + 0.13 * raised);
    let light = if is_locked { 0.25 } else { 1.0 };
    let look = Look::clear().holding(&picture, Vec2::new(0.74, 0.62), Vec2::splat(0.5)).lit(light, saturation).brightness(brightness, 1.0).dropping(hue(0, 0.7), Vec2::new(0.15, 0.4), 0.25);
    page.paint_turned(shown, -0.052 * smooth(raised), look);
    if is_locked && is_wanted {
        page.padlock(spot.middle().0, spot.y + spot.h * 0.3, 1.8);
    }
    let mut ink = Ink::strong(1.0, TEXT).spaced(1.0).shadowed(0.06, 0.9).faded(if is_wanted { 1.0 } else { 0.35 });
    ink.size *= ((spot.w - 1.0) / page.width(weapon_label(weapon), ink)).min(1.0);
    page.write_middle(spot.middle().0, spot.bottom() - 1.65, weapon_label(weapon), ink);
    if is_own {
        page.stamp(spot.right() + 0.25, spot.y - 0.35, "Yours", 0.95, 0.09, (CINNABAR, 0xffe9d8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_over_the_trays_stays_within_the_chosen_kind() {
        let trays = Weapon::ALL.len();
        for kind in 0..KINDS.len() {
            assert!((0..trays).any(|tray| is_in_kind(tray, kind)), "{}", KINDS[kind]);
            for row in (0..trays + KINDS.len()).filter(|row| *row >= trays || is_in_kind(*row, kind)) {
                for press in [Press::Up, Press::Down, Press::Left, Press::Right] {
                    let next = row_after(row, press, kind);
                    assert!(next < trays + KINDS.len() && (next >= trays || is_in_kind(next, kind)), "{row} {press:?} {next}");
                }
            }
        }
        assert_eq!(row_after(3, Press::Up, 0), trays);
        assert_eq!(row_after(trays + 2, Press::Down, 0), 2);
        assert_eq!(row_after(0, Press::Down, 0), COLUMNS);
    }

    #[test]
    fn every_weapon_has_facts_worth_showing() {
        for weapon in Weapon::ALL {
            let facts = facts_of(weapon);
            assert!(facts.damage > 1.0 && facts.reach_in_metres > 0.5 && facts.speed_percent > 20.0, "{weapon:?} {facts:?}");
        }
        let sword = facts_of(Weapon::Sword);
        assert!((sword.damage - 10.5).abs() < 0.01 && (sword.reach_in_metres - 1.71).abs() < 0.01);
    }
}
