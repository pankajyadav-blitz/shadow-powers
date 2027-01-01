use crate::arena::ARENAS;
use crate::cast::describe_fighter;
use crate::menus::easel::{Spot, Stroke};
use crate::menus::level_label;
use crate::menus::painting::{Look, RoadLook, hue};
use crate::menus::pieces::{CINNABAR, HEADING, Ink, Known, LIGHT_BRASS, NIGHT, Page, QUIET, TEXT, ease_out, model_of, smooth};
use crate::story::STORY_FIGHTS;
use bevy::prelude::*;

const SCROLL_HEIGHT: f32 = 14.6;
const FIRST_STOP: f32 = 7.0;
const STOP_DISTANCE: f32 = 10.5;
const PART_TWO: usize = 13;
const GATE_GAP: f32 = 5.0;
const WALK_SECONDS: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StopState {
    Won,
    Next,
    Shut,
}

pub fn state_of(fight: usize, fights_won: usize) -> StopState {
    match fight.cmp(&fights_won) {
        std::cmp::Ordering::Less => StopState::Won,
        std::cmp::Ordering::Equal => StopState::Next,
        std::cmp::Ordering::Greater => StopState::Shut,
    }
}

/// Keep in step with `stop` in story_road.wesl.
fn spot_of(fight: usize) -> Vec2 {
    let gap = if fight >= PART_TWO { GATE_GAP } else { 0.0 };
    Vec2::new(FIRST_STOP + fight as f32 * STOP_DISTANCE + gap, 6.2 + (fight as f32 * 1.15).sin() * 1.9)
}

/// How far the scroll is rolled so that a fight lies in the middle.
fn offset_for(fight: usize, width: f32) -> f32 {
    let whole = spot_of(STORY_FIGHTS.len() - 1).x + FIRST_STOP;
    (spot_of(fight).x - width * 0.5).clamp(0.0, (whole - width).max(0.0))
}

pub fn draw(page: &mut Page, known: &Known) {
    let menu = known.menu;
    let won = known.progress.fights_won;
    let fight = &STORY_FIGHTS[menu.row];
    let state = state_of(menu.row, won);
    let (width, height) = (page.size.x, page.size.y);
    let arrival = page.share(menu.moments.chosen, 0.0, 0.35);
    let old_arena = STORY_FIGHTS[menu.old_row].arena;
    let shades = |look: Look| look.down((hue(NIGHT, 0.0), 0.4), (hue(NIGHT, 1.0), 0.72)).across((hue(NIGHT, 0.91), 0.2), (hue(NIGHT, 0.0), 0.95));
    page.place(old_arena, shades);
    if old_arena != fight.arena && arrival > 0.0 {
        let picture = page.picture("arenas", crate::menus::pieces::ARENA_CARDS[fight.arena].picture);
        let (x, y) = (width * 0.02, height * 0.02);
        page.paint(Spot::new(-x, -y, width + x * 2.0, height + y * 2.0), shades(Look::clear().covered_by(&picture, Vec2::splat(0.5), 1.0)).cover(arrival));
    }
    page.air(fight.arena, page.whole());

    let model = model_of(fight.opponent);
    let foe = page.picture("portraits", model);
    let tall = height - 47.6 + 32.0;
    let mut look = Look::clear().standing(&foe, 23.0, 1.0, tall).fading(0.72, 0.9);
    look = if state == StopState::Shut { look.lit(0.0, 0.0).dropping(hue(0xd8a75a, 0.95), Vec2::ZERO, 0.45) } else { look.dropping(hue(0, 0.75), Vec2::ZERO, 1.6) };
    page.paint(Spot::new(width - 42.0 + (1.0 - ease_out(arrival)) * 3.0, 4.6, 46.0, tall), look.cover(ease_out(arrival)));

    page.write(4.0, 7.2, "The Last Lantern", Ink::carved(1.7, LIGHT_BRASS));
    page.write(4.0, 9.2, &format!("Fight {} of {}, won {won}", menu.row + 1, STORY_FIGHTS.len()), Ink::plain(1.2, QUIET));
    page.write(4.0, 12.4, describe_fighter(fight.opponent).name, Ink::carved(4.6, HEADING));
    let guardian = if fight.is_guardian { "Guardian. " } else { "" };
    page.write(4.0, 17.5, &format!("{guardian}{}, {} level", ARENAS[fight.arena].name, level_label(fight.level)), Ink::plain(1.45, TEXT));
    let words = match state {
        StopState::Won => "You have won this fight. You can fight it again.",
        StopState::Next => "",
        StopState::Shut => "Win the fights before this one first.",
    };
    page.write(4.0, 19.9, words, Ink::plain(1.25, if state == StopState::Shut { 0xffb89f } else { QUIET }));
    page.plate(Spot::new(4.0, 22.7, 11.0, 3.1), Some("J"), "Fight", true, state != StopState::Shut);
    draw_scroll(page, menu.row, menu.old_row, menu.moments.chosen, won);
}

fn draw_scroll(page: &mut Page, shown: usize, old: usize, chosen_at: f32, won: usize) {
    let (width, height) = (page.size.x, page.size.y);
    let top = height - 2.9 - SCROLL_HEIGHT;
    let walked = smooth(page.share(chosen_at, 0.0, WALK_SECONDS));
    let offset = offset_for(old, width) + (offset_for(shown, width) - offset_for(old, width)) * walked;
    let silk = Look::silk(0xd9c6a0, 11.0)
        .down((hue(0, 0.2), 0.0), (hue(0, 0.0), 0.12))
        .down((hue(0, 0.0), 0.88), (hue(0, 0.27), 1.0))
        .across((hue(0, 0.4), 0.0), (hue(0, 0.0), 0.09))
        .across((hue(0, 0.0), 0.91), (hue(0, 0.4), 1.0))
        .line(-0.26, 0.26, hue(0xb98a42, 1.0))
        .casting(hue(0, 0.9), 0.0, 2.6);
    page.paint(Spot::new(-1.0, top, width + 2.0, SCROLL_HEIGHT), silk);
    let road = RoadLook { size: Vec2::new(width, SCROLL_HEIGHT), offset, fights_won: won as f32, fight_count: STORY_FIGHTS.len() as f32, second_part: PART_TWO as f32, unused_a: 0.0, unused_b: 0.0 };
    page.strokes.push(Stroke::Road { spot: Spot::new(0.0, top, width, SCROLL_HEIGHT), look: road });
    let gate = Spot::new(spot_of(PART_TWO).x - 9.1 - offset, top + 1.0, 2.4, SCROLL_HEIGHT - 2.0);
    if gate.right() > 0.0 && gate.x < width {
        page.paint(gate, Look::plain(hue(0x1a0f0f, 1.0)).line(0.12, 0.06, hue(0xb98a42, 0.8)));
        let ink = Ink::carved(1.2, 0xf3e3c4);
        let long = page.width("Part two", ink);
        page.write_upward(gate.middle().0, gate.middle().1 + long * 0.5, "Part two", ink);
    }
    for (number, fight) in STORY_FIGHTS.iter().enumerate() {
        let place = spot_of(number) - Vec2::X * offset;
        if place.x > -4.0 && place.x < width + 4.0 {
            draw_stop(page, place + Vec2::Y * top, fight.opponent, fight.is_guardian, state_of(number, won), number == shown);
        }
    }
}

fn draw_stop(page: &mut Page, place: Vec2, opponent: fight_core::FighterName, is_guardian: bool, state: StopState, is_shown: bool) {
    let size = if is_guardian { 6.6 } else { 4.5 };
    let spot = Spot::around(place.x, place.y, size, size);
    let is_shut = state == StopState::Shut;
    let mut ring = Look::brass(11.0).down((hue(0xffffff, 0.33), 0.0), (hue(0xffffff, 0.0), 0.45)).down((hue(0, 0.0), 0.45), (hue(0, 0.4), 1.0)).rounded(size * 0.5).casting(hue(0, 0.5), 0.4, 0.5);
    if is_shut {
        ring = ring.brightness(0.55, 0.0);
    }
    if is_shown {
        page.paint(spot.inset(-0.52), Look::clear().rounded(size).line(0.0, 0.22, hue(CINNABAR, 1.0)));
    }
    page.paint(spot, ring);
    let disc = spot.inset(0.36);
    let model = model_of(opponent);
    let (cloth, face) = (page.picture("powers", model), page.picture("faces", model));
    let ground = if is_shut { Look::plain(hue(0x6f6455, 1.0)) } else { Look::plain(hue(0x6f6455, 1.0)).covered_by(&cloth, Vec2::splat(0.5), 1.0) };
    page.paint(disc, ground.rounded(disc.w * 0.5).dusk(0.7, 0.7, 0.0));
    let head = Look::clear().wide(&face, disc.w * 0.5, disc.h * 0.03, disc.w * 1.55).rounded(disc.w * 0.5);
    page.paint(disc, if is_shut { head.lit(0.0, 0.0).cover(0.82) } else { head });
    page.write_middle(place.x, spot.bottom() + 0.25, describe_fighter(opponent).name, Ink::strong(1.08, 0x2a1a10).spaced(1.0).on_silk());
    match state {
        StopState::Won => page.stamp(spot.right() + 0.7, spot.y - 0.4, "Won", 0.92, 0.14, (CINNABAR, 0xffe9d8)),
        StopState::Next => page.stamp(spot.right() + 0.7, spot.y - 0.4, "Next", 0.92, 0.14, (0xf0c775, 0x2a1606)),
        StopState::Shut => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_one_fight_is_next_until_the_story_is_over() {
        for won in 0..=STORY_FIGHTS.len() {
            let states: Vec<StopState> = (0..STORY_FIGHTS.len()).map(|fight| state_of(fight, won)).collect();
            assert_eq!(states.iter().filter(|state| **state == StopState::Won).count(), won);
            assert_eq!(states.iter().filter(|state| **state == StopState::Next).count(), usize::from(won < STORY_FIGHTS.len()));
        }
        assert_eq!((state_of(4, 5), state_of(5, 5), state_of(6, 5)), (StopState::Won, StopState::Next, StopState::Shut));
    }

    #[test]
    fn stops_lie_one_after_the_other_on_the_scroll() {
        for fight in 1..STORY_FIGHTS.len() {
            assert!(spot_of(fight).x - spot_of(fight - 1).x >= STOP_DISTANCE);
        }
        for fight in 0..STORY_FIGHTS.len() {
            assert!((3.5..SCROLL_HEIGHT - 5.0).contains(&spot_of(fight).y));
            let shown = spot_of(fight).x - offset_for(fight, 84.7);
            assert!((3.0..82.0).contains(&shown), "{fight} {shown}");
        }
    }
}
