use crate::cast::describe_fighter;
use crate::menus::cards::{CardState, Boards, Pose, draw_card};
use crate::menus::easel::{Spot, Stroke};
use crate::menus::painting::{InkLook, Look, hue};
use crate::menus::pieces::{Ink, Known, Page, QUIET, ease_out, model_of, smooth};
use bevy::prelude::*;
use fight_core::FighterName;
use std::f32::consts::PI;

const WALK_SECONDS: f32 = 0.42;
const TURN_SECONDS: f32 = 0.5;
const LANDED_SECONDS: f32 = 0.36;
const NEIGHBOUR_DISTANCE: f32 = 15.5;
const STEP_DISTANCE: f32 = 8.3;
const NEIGHBOUR_TURN: f32 = 40.0;
const LEANING_TURN: f32 = 62.0;
const FURTHEST_SHOWN: f32 = 4.49;

/// How many cards away from the middle, on the shorter way around.
fn steps_away(number: usize, middle: f32, count: usize) -> f32 {
    let count = count as f32;
    (number as f32 - middle + count * 1.5).rem_euclid(count) - count * 0.5
}

/// Where the middle of the row is while it slides from one card to the next.
fn sliding_middle(old: usize, new: usize, share: f32, count: usize) -> f32 {
    old as f32 + steps_away(new, old as f32, count) * share
}

/// The chosen card jumps toward the player, falls and settles.
fn landing(age: f32) -> (Vec3, f32) {
    let between = |from: (Vec3, f32), to: (Vec3, f32), share: f32| (from.0.lerp(to.0, share), from.1 + (to.1 - from.1) * share);
    let rest = (Vec3::ZERO, 0.0);
    let high = (Vec3::new(0.0, -0.3, 9.0), 9.0);
    let low = (Vec3::new(0.0, 0.4, -1.0), -2.0);
    match age {
        ..0.0 | 0.62.. => rest,
        ..0.235 => between(rest, high, ease_out(age / 0.235)),
        ..0.385 => between(high, low, ((age - 0.235) / 0.15).powi(2)),
        _ => between(low, rest, smooth((age - 0.385) / 0.235)),
    }
}

pub fn draw(page: &mut Page, known: &Known, boards: &Boards) {
    page.wall();
    let Some(boards) = boards.picture.clone() else {
        page.is_moving = true;
        return;
    };
    let menu = known.menu;
    let count = FighterName::ALL.len();
    let (width, height) = (page.size.x, page.size.y);
    let middle = Vec2::new(width * 0.5, 23.4 + (height - 47.6) * 0.5);
    let taken = page.clock - menu.moments.taken;
    let shown = FighterName::ALL[menu.row];
    if !page.is_calm && (LANDED_SECONDS..LANDED_SECONDS + 1.0).contains(&taken) {
        page.is_moving = true;
        let size = Vec2::new(84.0, 74.0);
        let color = describe_fighter(shown).color;
        let stored = Srgba::from(Color::LinearRgba(color));
        let look = InkLook { color: Vec4::new(stored.red, stored.green, stored.blue, 1.0) * 0.8, size, age_seconds: taken - LANDED_SECONDS, seed: menu.row as f32 };
        page.strokes.push(Stroke::Ink { spot: Spot::around(middle.x, middle.y, size.x, size.y), look });
    }

    let leaning = if page.is_calm { 0.0 } else { (ease_out(((taken - LANDED_SECONDS) / 0.16).clamp(0.0, 1.0)) - smooth(((taken - LANDED_SECONDS - 0.42) / 0.42).clamp(0.0, 1.0))).max(0.0) };
    page.is_moving |= taken < 1.4;
    let slid = ease_out(page.share(menu.moments.chosen, 0.0, WALK_SECONDS));
    let front = sliding_middle(menu.old_row, menu.row, slid, count);
    let turned = smooth(page.share(menu.moments.turned, 0.0, TURN_SECONDS));
    let turned = if menu.is_turned { turned } else { 1.0 - turned };
    let refused = page.clock - menu.moments.refused;
    let shaking = if (0.0..0.32).contains(&refused) && !page.is_calm { (refused / 0.32 * PI * 3.0).sin() * 0.7 * (1.0 - refused / 0.4) } else { 0.0 };
    let lean = Vec2::new(page.sway(9.0, 0.0) * 0.5, page.sway(7.0, 1.0) * 0.45);

    let mut cards: Vec<(f32, usize)> = (0..count).map(|number| (steps_away(number, front, count), number)).filter(|(away, _)| away.abs() < FURTHEST_SHOWN).collect();
    cards.sort_by(|(one, _), (other, _)| other.abs().total_cmp(&one.abs()));
    for (away, number) in cards {
        let fighter = FighterName::ALL[number];
        let (steps, side) = (away.abs(), away.signum());
        // Between the middle and the first neighbour everything grows with the way there.
        let near = steps.min(1.0);
        let aside = side * (near * NEIGHBOUR_DISTANCE + (steps - 1.0).max(0.0) * STEP_DISTANCE + near * leaning * 3.0);
        let degrees = near * (NEIGHBOUR_TURN + (LEANING_TURN - NEIGHBOUR_TURN) * leaning);
        let mut turn = Quat::from_rotation_y((side * -degrees).to_radians()) * Quat::from_rotation_z((side * 3.0 * leaning * near).to_radians());
        let mut shift = Vec3::new(aside, 0.0, -near * 5.0 - steps * 3.0);
        if number == menu.row {
            let (jump, tilt) = if page.is_calm { (Vec3::ZERO, 0.0) } else { landing(taken) };
            shift += jump + Vec3::X * shaking;
            turn *= Quat::from_rotation_y(turned * PI) * Quat::from_rotation_x((tilt - lean.y * 7.0).to_radians()) * Quat::from_rotation_y((lean.x * 11.0).to_radians());
        } else {
            turn *= Quat::from_rotation_x((-lean.y * 4.0).to_radians()) * Quat::from_rotation_y((lean.x * 6.0).to_radians());
        }
        let light = 1.0 - near * (0.34 + 0.09 * steps);
        let state = CardState { is_locked: !known.progress.has_fighter(fighter), is_chosen: menu.choices[0].fighter == fighter, glow: 1.0 - near };
        draw_card(page, &boards, middle, fighter, Pose { shift, turn, lean, light }, state);
    }
    draw_seals(page, menu.row, height);
    let is_open = known.progress.has_fighter(shown);
    let words = if is_open { format!("Choose {}", describe_fighter(shown).name) } else { "Locked".into() };
    page.plate(Spot::new(width * 0.5 - 17.0, height - 5.4, 15.0, 2.9), Some("J"), &words, true, is_open);
    let x = width * 0.5 + 1.6;
    page.key(x, height - 4.75, "F", 1.55, 1.0);
    page.write(x + 2.15, height - 4.7, if menu.is_turned { "Turn the card back" } else { "Turn the card over" }, Ink::strong(1.15, QUIET));
}

/// The seals of all fighters, so one sees how far it is to somebody.
fn draw_seals(page: &mut Page, shown: usize, height: f32) {
    let count = FighterName::ALL.len();
    let (size, gap) = (2.5, 0.25);
    let whole = (size + gap) * count as f32 + 1.9;
    let mut x = (page.size.x - whole) * 0.5;
    for (number, fighter) in FighterName::ALL.into_iter().enumerate() {
        let is_shown = number == shown;
        let wide = if is_shown { size * 1.3 } else { size };
        let crest = page.picture("crests", model_of(fighter));
        let mut look = Look::clear().covered_by(&crest, Vec2::splat(0.5), 1.0).cover(if is_shown { 1.0 } else { 0.62 });
        if is_shown {
            x += 0.5;
            look = look.dropping(hue(0xffd98a, 0.5), Vec2::ZERO, 0.5);
        }
        page.paint(Spot::new(x, height - 7.6 - wide * 0.5, wide, wide), look.with_margin(0.6));
        x += wide + gap + if is_shown { 0.5 } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_of_cards_is_a_circle() {
        assert_eq!(steps_away(0, 0.0, 26), 0.0);
        assert_eq!(steps_away(25, 0.0, 26), -1.0);
        assert_eq!(steps_away(1, 25.0, 26), 2.0);
        assert_eq!(sliding_middle(25, 0, 1.0, 26), 26.0);
        assert_eq!(steps_away(0, 26.0, 26), 0.0);
        assert_eq!(sliding_middle(0, 25, 0.5, 26), -0.5);
    }

    #[test]
    fn a_landing_card_ends_where_it_started() {
        assert_eq!(landing(-1.0), (Vec3::ZERO, 0.0));
        assert_eq!(landing(0.7), (Vec3::ZERO, 0.0));
        assert!(landing(0.235).0.z > 8.0 && landing(0.38).0.z < 0.0);
    }
}
