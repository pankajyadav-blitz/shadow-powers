use crate::menus::easel::Spot;
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{Entry, HEADING, Ink, Known, NIGHT, Page, QUIET, TEXT};
use crate::menus::Screen;
use bevy::prelude::*;

const FIGHTING_TIPS: [&str; 7] = [
    "Head hits hurt most, leg hits hurt less but slow the opponent down.",
    "Block just before a hit lands: that is a parry, and your next hit is stronger.",
    "Dodge with O and a direction. A dodge at the last moment gives energy.",
    "Block only covers the front. Walk around the opponent and hit from the side or back.",
    "Protection stops powers. Duck under thrown weapons, jump over ground powers.",
    "In a team fight, Tab changes the opponent you aim at.",
    "Every weapon has its own skill. Read it when you choose, and fight that way.",
];
const SHEET_WIDTH: f32 = 46.0;

pub fn draw_notice(page: &mut Page, known: &Known) {
    let Screen::Notice(words) = &known.menu.screen else { return };
    page.place(known.menu.arena, |look| look.down((hue(NIGHT, 0.72), 0.0), (hue(NIGHT, 0.72), 1.0)));
    page.air(known.menu.arena, page.whole());
    let ink = Ink::plain(1.55, TEXT).spaced(1.35);
    let lines = page.letters.lines(words, ink.hand, ink.size, SHEET_WIDTH - 6.8, 0.0).len() as f32;
    let height = 15.9 + lines * ink.row();
    let (x, y) = ((page.size.x - SHEET_WIDTH) * 0.5, (page.size.y - height) * 0.5);
    page.panel(Spot::new(x, y, SHEET_WIDTH, height), 0.24);
    let middle = page.size.x * 0.5;
    page.write_middle(middle, y + 3.0, "Notice", Ink::carved(3.0, HEADING));
    let end = page.write_lines_middle(middle, y + 7.6, SHEET_WIDTH - 6.8, words, ink);
    page.plate(Spot::new(middle - 5.5, end + 1.9, 11.0, 3.2), None, "Go back", true, true);
}

/// The fight itself stays visible behind the sheet.
pub fn draw_pause(page: &mut Page, known: &Known) {
    let menu = known.menu;
    let is_paused = known.room.is_paused();
    let middle = page.size.x * 0.5;
    if is_paused {
        page.paint(page.whole(), Look::clear().down((hue(NIGHT, 0.5), 0.0), (hue(NIGHT, 0.93), 0.8)));
    }
    let height = if is_paused { 15.6 } else { 17.8 };
    let sheet = Spot::new(middle - 15.5, if is_paused { 7.6 } else { 10.5 }, 31.0, height);
    page.panel(sheet, 0.24);
    page.write_middle(middle, sheet.y + 2.1, if is_paused { "Paused" } else { "The fight goes on" }, Ink::carved(if is_paused { 3.0 } else { 2.6 }, HEADING));
    let mut y = sheet.y + 7.0;
    if !is_paused {
        page.write_middle(middle, y - 1.0, "A fight against friends cannot be paused.", Ink::plain(1.3, QUIET));
        y += 1.9;
    }
    for (row, name) in ["Continue", "Leave the fight"].into_iter().enumerate() {
        let entry = Entry { name, is_centered: true, is_chosen: row == menu.row, was_chosen: row == menu.old_row, changed_at: menu.moments.chosen, ..default() };
        page.entry(Spot::new(sheet.x + 3.0, y + row as f32 * 3.6, 25.0, 3.3), &entry);
    }
    if is_paused {
        let step = 2.15;
        for (number, tip) in FIGHTING_TIPS.into_iter().enumerate() {
            let y = page.size.y - 4.2 - (FIGHTING_TIPS.len() - number) as f32 * step;
            page.write_middle(middle, y, tip, Ink::plain(1.28, if number % 2 == 0 { TEXT } else { QUIET }).shadowed(0.06, 0.9));
        }
    }
}
