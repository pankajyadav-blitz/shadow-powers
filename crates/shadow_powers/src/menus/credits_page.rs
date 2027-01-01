use crate::credits::CREDITS;
use crate::menus::Screen;
use crate::menus::easel::Spot;
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{Ink, Known, Page, QUIET, ease_out};
use bevy::prelude::*;

const ROLLING_SECONDS: f32 = 0.45;
const TITLE: u32 = 0x7c2113;
const WORDS: u32 = 0x2a1a10;

/// Silk hangings, every second one a little lower.
pub fn draw(page: &mut Page, known: &Known) {
    page.wall();
    let Screen::Credits { saved } = &known.menu.screen else { return };
    let gap = 1.9;
    let wide = (page.size.x - 7.0 - gap * (CREDITS.len() - 1) as f32) / CREDITS.len() as f32;
    let high = page.size.y - 16.6;
    for (number, credit) in CREDITS.iter().enumerate() {
        let rolled = ease_out(page.share(page.opened_at, 0.15 + number as f32 * 0.06, ROLLING_SECONDS));
        let x = 3.5 + number as f32 * (wide + gap);
        let y = if number % 2 == 1 { 8.2 } else { 6.8 };
        page.scroll(Spot::new(x, y, wide, (high * rolled).max(1.0)), 0.7, 0.8);
        let words_shown = ((rolled - 0.8) * 5.0).max(0.0);
        if words_shown > 0.0 {
            let middle = x + wide * 0.5;
            let crest = page.picture("crests", credit.crest);
            page.paint(Spot::around(middle, y + 4.2, 4.6, 4.6), Look::clear().covered_by(&crest, Vec2::splat(0.5), 1.0).cover(words_shown).dropping(hue(0, 0.4), Vec2::new(0.0, 0.3), 0.4));
            let end = page.write_lines_middle(middle, y + 7.4, wide - 1.6, credit.title, Ink::carved(1.6, TITLE).on_silk().faded(words_shown));
            page.write_lines_middle(middle, end + 0.6, wide - 1.9, credit.words, Ink::plain(1.17, WORDS).spaced(1.25).on_silk().faded(words_shown));
        }
    }
    let middle = page.size.x * 0.5;
    let ink = Ink::plain(1.05, QUIET);
    let lines = page.letters.lines(saved, ink.hand, ink.size, page.size.x - 8.0, 0.0).len() as f32;
    page.write_lines_middle(middle, page.size.y - 6.2 - lines * ink.row(), page.size.x - 8.0, saved, ink);
    page.plate(Spot::new(middle - 5.5, page.size.y - 5.9, 11.0, 2.9), None, "Go back", true, true);
}
