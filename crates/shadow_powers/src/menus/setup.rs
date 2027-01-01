use crate::arena::ARENAS;
use crate::cast::{describe_fighter, power_label, weapon_label, weapon_skill_words};
use crate::menus::easel::{Hand, Spot, Stroke};
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{ARENA_CARDS, BRASS, CINNABAR, ENEMY, HEADING, Ink, Known, LIGHT_BRASS, NIGHT, Page, QUIET, TEAM_MATE, TEXT, YOU, ease_out, model_of, picture_of, smooth};
use crate::menus::{Menu, Purpose, Screen, is_hosting, level_label, mode_label};
use crate::story::{STORY_FIGHTS, story_opponent};
use bevy::prelude::*;
use fight_core::{BotLevel, FighterChoice, FighterName, Weapon};
use fight_net::BattleMode;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Mode,
    Fighter(usize),
    Weapon(usize),
    Arena,
    Level,
}

pub const MODES: [BattleMode; 2] = [BattleMode::Duel, BattleMode::Teams];
pub const FRIEND: usize = 2;
const OWN_CHOICE: [Step; 2] = [Step::Fighter(0), Step::Weapon(0)];
const SHELF_HEIGHT: f32 = 13.4;
const SIDE_COLORS: [u32; 4] = [YOU, ENEMY, TEAM_MATE, ENEMY];

pub fn steps_of(purpose: Purpose, mode: BattleMode, is_host: bool) -> Vec<Step> {
    let own = OWN_CHOICE.to_vec();
    match (purpose, mode) {
        (Purpose::Computer, BattleMode::Duel) => [&[Step::Mode], &own[..], &[Step::Fighter(1), Step::Weapon(1), Step::Arena, Step::Level]].concat(),
        (Purpose::Computer, BattleMode::Teams) => {
            let others = [Step::Fighter(FRIEND), Step::Fighter(1), Step::Fighter(3), Step::Arena, Step::Level];
            [&[Step::Mode], &own[..], &others].concat()
        }
        (Purpose::CreateWifiGame, _) => [&[Step::Mode], &own[..], &[Step::Arena]].concat(),
        (Purpose::Lobby, _) if is_host => [&own[..], &[Step::Arena]].concat(),
        (Purpose::Story(_) | Purpose::JoinWifiGame(_) | Purpose::Lobby, _) => own,
    }
}

/// How many options a step has, and in how many columns they lie.
pub fn options_of(step: Step) -> (usize, usize) {
    match step {
        Step::Mode => (MODES.len(), 2),
        Step::Fighter(_) => (FighterName::ALL.len(), 13),
        Step::Weapon(_) => (Weapon::ALL.len(), 14),
        Step::Arena => (ARENAS.len(), 6),
        Step::Level => (BotLevel::ALL.len(), BotLevel::ALL.len()),
    }
}

/// The short name for the line of steps, and the question above the options.
fn words_of(step: Step, mode: BattleMode) -> (&'static str, &'static str) {
    match (step, mode) {
        (Step::Mode, _) => ("Kind", "How do you want to fight?"),
        (Step::Fighter(0), _) => ("Fighter", "Choose your fighter"),
        (Step::Weapon(0), _) => ("Weapon", "Choose your weapon"),
        (Step::Fighter(FRIEND), _) => ("Friend", "Choose your friend’s fighter"),
        (Step::Fighter(1), BattleMode::Teams) => ("Opponent 1", "Choose opponent 1’s fighter"),
        (Step::Fighter(1), _) => ("Opponent", "Choose the opponent’s fighter"),
        (Step::Fighter(_), _) => ("Opponent 2", "Choose opponent 2’s fighter"),
        (Step::Weapon(_), _) => ("Their weapon", "Choose the opponent’s weapon"),
        (Step::Arena, _) => ("Arena", "Choose the arena"),
        (Step::Level, _) => ("Level", "Choose the level"),
    }
}

fn finish_words(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Computer => "Start the fight",
        Purpose::Story(_) => "Go to the fight",
        Purpose::CreateWifiGame => "Create the game",
        Purpose::JoinWifiGame(_) => "Join the game",
        Purpose::Lobby => "Back to the room",
    }
}

/// Which fighters stand in the line, and where along it (in shares of its width).
fn places_shown(purpose: Purpose, mode: BattleMode) -> &'static [(usize, f32)] {
    match (purpose, mode) {
        (Purpose::Story(_), _) | (Purpose::Computer, BattleMode::Duel) => &[(0, 0.29), (1, 0.71)],
        (Purpose::Computer, BattleMode::Teams) => &[(FRIEND, 0.13), (0, 0.33), (1, 0.67), (3, 0.87)],
        _ => &[(0, 0.5)],
    }
}

fn choice_at(menu: &Menu, purpose: Purpose, place: usize) -> FighterChoice {
    match purpose {
        Purpose::Story(fight) if place == 1 => story_opponent(&STORY_FIGHTS[fight]),
        _ => menu.choices[place],
    }
}

pub fn draw(page: &mut Page, known: &Known) {
    let menu = known.menu;
    let Screen::Choosing { purpose, step } = menu.screen else { return };
    let is_host = is_hosting(known.wifi) || purpose == Purpose::CreateWifiGame;
    let steps = steps_of(purpose, menu.mode, is_host);
    let Some(now) = steps.get(step).copied() else { return };
    let arena = if let Purpose::Story(fight) = purpose { STORY_FIGHTS[fight].arena } else { menu.arena };
    page.place(arena, |look| look.down((hue(NIGHT, 0.8), 0.0), (hue(NIGHT, 0.2), 0.38)).down((hue(NIGHT, 0.0), 0.38), (hue(NIGHT, 1.0), 0.68)));
    page.air(arena, page.whole());
    draw_steps(page, menu.mode, &steps, step);
    draw_line(page, menu, purpose, now);

    let (width, height) = (page.size.x, page.size.y);
    let shelf = Spot::new(0.0, height - 2.6 - SHELF_HEIGHT, width, SHELF_HEIGHT);
    page.paint(Spot::new(-1.0, shelf.y, width + 2.0, shelf.h), Look::lacquer(50.0).casting(hue(0, 0.9), 0.0, 2.4));
    page.paint(Spot::new(0.0, shelf.y - 0.24, width, 0.24), Look::brass(15.0));
    let room = Spot::new(3.0, shelf.y + 1.0, width - 6.0 - 15.5, SHELF_HEIGHT - 2.0);
    draw_options(page, known, now, room, is_host);

    let aside = Spot::new(width - 16.5, shelf.y, 13.5, SHELF_HEIGHT);
    let is_last = step + 1 == steps.len();
    let words = aside_words(menu, now);
    let lines = page.letters.lines(&words, Hand::Plain, 1.15, aside.w, 0.0).len() as f32;
    page.write_lines_middle(aside.middle().0, shelf.y + 1.1 + (5.3 - lines * 1.35).max(0.0) * 0.5, aside.w, &words, Ink::plain(1.15, QUIET).spaced(1.17));
    page.plate(Spot::new(aside.x, shelf.bottom() - 5.0, aside.w, 3.1), None, if is_last { finish_words(purpose) } else { "Next" }, menu.is_at_plate, true);
    if menu.is_at_plate {
        page.write_middle(aside.middle().0, shelf.bottom() - 1.55, "Press J", Ink::plain(1.02, LIGHT_BRASS));
    }
}

fn aside_words(menu: &Menu, now: Step) -> String {
    match now {
        Step::Mode => match menu.mode {
            BattleMode::Duel => "One opponent, nobody helps".into(),
            BattleMode::Teams => "A friend fights at your side".into(),
        },
        Step::Fighter(slot) => {
            let fighter = menu.choices[slot].fighter;
            format!("{}. Super: {}", power_label(fighter.power()), power_label(fighter.super_power()))
        }
        Step::Weapon(slot) => {
            let (skill, words) = weapon_skill_words(menu.choices[slot].weapon);
            format!("{skill}: {words}")
        }
        Step::Arena => ARENA_CARDS[menu.arena].words.into(),
        Step::Level => "How well the computer fights".into(),
    }
}

/// The question on the left and the way through all steps on the right.
fn draw_steps(page: &mut Page, mode: BattleMode, steps: &[Step], now: usize) {
    page.write(3.0, 1.5, words_of(steps[now], mode).1, Ink::carved(2.2, HEADING));
    let ink_for = |number: usize| Ink::strong(1.08, if number == now { 0xffffff } else if number < now { QUIET } else { 0xa8957d });
    let widths: f32 = steps.iter().enumerate().map(|(number, step)| page.width(words_of(*step, mode).0, ink_for(number)) + 1.35).sum();
    let mut x = page.size.x - 3.0 - widths - 2.1 * (steps.len() - 1) as f32;
    for (number, step) in steps.iter().enumerate() {
        if number > 0 {
            page.plain(Spot::new(x + 0.5, 2.55, 1.1, 0.12), hue(0x6d5026, 1.0));
            x += 2.1;
        }
        let (fill, edge) = match number.cmp(&now) {
            std::cmp::Ordering::Less => (BRASS, 0x7a5a2e),
            std::cmp::Ordering::Equal => (CINNABAR, LIGHT_BRASS),
            std::cmp::Ordering::Greater => (0x1b1010, 0x7a5a2e),
        };
        page.diamond(x + 0.5, 2.6, 0.8, hue(fill, 1.0), hue(edge, 1.0));
        x = page.write(x + 1.35, 1.9, words_of(*step, mode).0, ink_for(number));
    }
}

/// Everybody who will fight, in the order in which they will stand.
fn draw_line(page: &mut Page, menu: &Menu, purpose: Purpose, now: Step) {
    let (width, height) = (page.size.x, page.size.y);
    let ground = height - 16.6;
    let chosen_slot = match now {
        Step::Fighter(slot) | Step::Weapon(slot) => Some(slot),
        _ => None,
    };
    let places = places_shown(purpose, menu.mode);
    for (slot, along) in places {
        let middle = 4.0 + (width - 8.0) * along;
        let choice = choice_at(menu, purpose, *slot);
        let is_now = chosen_slot.is_none_or(|chosen| chosen == *slot);
        let tall = height - 47.6 + 23.4;
        let glow = if is_now { hue(0xffd98a, 0.46) } else { hue(0, 0.5) };
        page.paint(Spot::around(middle, ground - 3.9, 17.0, 3.2), Look::clear().around(Vec2::splat(0.5), Vec2::splat(0.5), (glow, 0.0), (Vec4::new(glow.x, glow.y, glow.z, 0.0), 1.0)));
        let figure = page.picture("fighters", model_of(choice.fighter));
        let share = if chosen_slot == Some(*slot) && matches!(now, Step::Fighter(_)) { ease_out(page.share(menu.moments.chosen, 0.0, 0.3)) } else { 1.0 };
        let mut look = Look::clear().standing(&figure, 12.0, 1.5, tall).mirrored(slot % 2 == 1).cover(share);
        look = if is_now { look.lit(1.05, 1.0).dropping(hue(0xffd98a, 0.4), Vec2::ZERO, 1.2) } else { look.lit(0.62, 1.0).dropping(hue(0, 0.7), Vec2::new(0.0, 0.8), 0.9) };
        let from = if slot % 2 == 1 { 1.0 } else { -1.0 };
        page.paint(Spot::new(middle - 12.0 + (1.0 - share) * 2.0 * from, ground - 3.2 - tall - 1.5, 24.0, tall + 3.0), look);

        let label = ["You", "Enemy", "Team mate", "Enemy"][*slot];
        let (label_ink, name_ink) = (Ink::strong(1.05, SIDE_COLORS[*slot]), Ink::carved(1.6, TEXT));
        let name = describe_fighter(choice.fighter).name;
        let start = middle - (page.width(label, label_ink) + 0.5 + page.width(name, name_ink)) * 0.5;
        let end = page.write(start, ground - 3.02, label, label_ink);
        page.write(end + 0.5, ground - 3.1, name, name_ink);
        page.write_middle(middle, ground - 1.5, weapon_label(choice.weapon), Ink::plain(1.08, QUIET).spaced(1.1));
    }
    if places.len() > 1 {
        page.write_middle(width * 0.5, ground - 13.0, "VS", Ink::carved(4.0, LIGHT_BRASS).shadowed(0.3, 0.8));
    }
}

fn draw_options(page: &mut Page, known: &Known, now: Step, room: Spot, is_host: bool) {
    let menu = known.menu;
    let (count, columns) = options_of(now);
    let lines = count.div_ceil(columns);
    let gap = 0.5;
    let high = if lines == 1 { 9.6 } else { 5.45 };
    let wide = (room.w - gap * (columns - 1) as f32) / columns as f32;
    let top = room.y + (room.h - high * lines as f32 - gap * (lines - 1) as f32) * 0.5;
    for number in 0..count {
        let is_chosen = number == menu.row && !menu.is_at_plate;
        let is_marked = number == menu.row;
        let is_shut = menu.is_locked(number, is_host, known.progress);
        let rise = if is_marked { smooth(page.share(menu.moments.chosen, 0.0, 0.15)) * 0.25 } else { 0.0 };
        let spot = Spot::new(room.x + (number % columns) as f32 * (wide + gap), top + (number / columns) as f32 * (high + gap) - rise, wide, high);
        draw_option(page, menu, now, number, spot, is_shut);
        if is_shut {
            page.padlock(spot.middle().0, spot.y + 1.0, 1.7);
        }
        let (edge, thickness) = if is_marked { (LIGHT_BRASS, 0.2) } else { (0x8a672f, 0.1) };
        let mut frame = Look::clear().line(0.0, thickness, hue(edge, 1.0));
        if is_chosen {
            frame = frame.casting(hue(0xffd98a, 0.5), 0.0, 0.9);
        }
        page.paint(spot, frame);
    }
}

fn draw_option(page: &mut Page, menu: &Menu, now: Step, number: usize, spot: Spot, is_shut: bool) {
    let is_marked = number == menu.row;
    let brightness = if is_shut { 0.18 } else { 1.0 };
    let name_color = if is_shut { 0x98846d } else if is_marked { LIGHT_BRASS } else { TEXT };
    let low_shade = |look: Look| look.down((hue(NIGHT, 0.0), 0.62), (hue(NIGHT, 0.92), 0.88));
    let name = |page: &mut Page, words: &str| {
        let mut ink = Ink::strong(1.0, name_color).spaced(1.0);
        ink.size *= ((spot.w - 0.3) / page.width(words, ink)).min(1.0);
        page.write_middle(spot.middle().0, spot.bottom() - 1.2, words, ink);
    };
    let wood = || Look::plain(hue(0x150c0c, 1.0)).down((hue(0xffffff, 0.05), 0.0), (hue(0xffffff, 0.0), 0.3));
    match now {
        Step::Fighter(_) => {
            let fighter = FighterName::ALL[number];
            let (cloth, face) = (page.picture("powers", model_of(fighter)), page.picture("faces", model_of(fighter)));
            page.paint(spot, Look::clear().covered_by(&cloth, Vec2::splat(0.5), 1.0).brightness(if is_shut { 0.4 } else { 1.0 }, 1.0));
            page.paint(spot, low_shade(Look::clear().wide(&face, spot.w * 0.5, 0.2, spot.w * 0.92).lit(brightness, 1.0)));
            name(page, describe_fighter(fighter).name);
        }
        Step::Weapon(_) => {
            let weapon = Weapon::ALL[number];
            let picture = page.picture("weapons", picture_of(weapon));
            page.paint(spot, low_shade(wood()));
            page.paint(spot, Look::clear().holding(&picture, Vec2::new(0.76, 0.62), Vec2::new(0.5, 0.2)).lit(brightness, 1.0).dropping(hue(0, 0.6), Vec2::new(0.1, 0.25), 0.2));
            name(page, weapon_label(weapon));
        }
        Step::Arena => {
            let picture = page.picture("arenas_small", ARENA_CARDS[number].picture);
            page.paint(spot, low_shade(Look::clear().covered_by(&picture, Vec2::splat(0.5), 1.0)));
            name(page, ARENAS[number].name);
        }
        Step::Level => {
            page.paint(spot, wood());
            for lantern in 0..BotLevel::ALL.len() {
                let x = spot.middle().0 + (lantern as f32 - 2.0) * 2.2 - 0.85;
                page.lantern(x, spot.y + 1.6, 1.7, if lantern <= number { 1.0 } else { 0.0 }, 0.0);
            }
            page.write_middle(spot.middle().0, spot.bottom() - 2.9, level_label(BotLevel::ALL[number]), Ink::carved(1.7, name_color));
        }
        Step::Mode => {
            page.paint(spot, wood());
            let sides: [&[usize]; 2] = if number == 0 { [&[0], &[1]] } else { [&[0, FRIEND], &[1, 3]] };
            let against = Ink::carved(1.3, BRASS);
            let middle = spot.middle().0;
            page.write_middle(middle, spot.y + 3.4, "against", against);
            let clear = page.width("against", against) * 0.5 + 0.6;
            for (side, slots) in sides.into_iter().enumerate() {
                let way = side as f32 * 2.0 - 1.0;
                for (place, slot) in slots.iter().enumerate() {
                    let face = page.picture("faces", model_of(menu.choices[*slot].fighter));
                    let x = middle + way * (clear + 2.9 + place as f32 * 5.9);
                    page.strokes.push(Stroke::Painted { spot: Spot::around(x, spot.y + 3.6, 5.6, 6.6), turn: 0.0, look: Box::new(Look::clear().holding(&face, Vec2::ONE, Vec2::new(0.5, 1.0)).mirrored(side == 1)) });
                }
            }
            page.write_middle(middle, spot.bottom() - 2.5, mode_label(MODES[number]), Ink::carved(1.7, name_color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_a_fight_asks_for_the_own_fighter_and_weapon_once() {
        let nowhere = "127.0.0.1:1".parse().unwrap();
        for purpose in [Purpose::Story(0), Purpose::Computer, Purpose::CreateWifiGame, Purpose::JoinWifiGame(nowhere), Purpose::Lobby] {
            for mode in MODES {
                for is_host in [false, true] {
                    let steps = steps_of(purpose, mode, is_host);
                    for own in OWN_CHOICE {
                        assert_eq!(steps.iter().filter(|step| **step == own).count(), 1, "{purpose:?} {mode:?}");
                    }
                    let asks_for_the_level = steps.contains(&Step::Level);
                    assert_eq!(asks_for_the_level, purpose == Purpose::Computer);
                }
            }
        }
    }

    #[test]
    fn everybody_in_a_team_fight_is_chosen() {
        let steps = steps_of(Purpose::Computer, BattleMode::Teams, false);
        assert!((0..4).all(|slot| steps.contains(&Step::Fighter(slot))));
        assert_eq!(places_shown(Purpose::Computer, BattleMode::Teams).len(), 4);
    }
}
