use crate::arena::ARENAS;
use crate::menus::easel::Spot;
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{ARENA_CARDS, CINNABAR, HEADING, Ink, Known, LIGHT_BRASS, NIGHT, Page, QUIET, TEXT, smooth};

const OPENING_SECONDS: f32 = 0.5;
/// The open panel is this many times as wide as a closed one.
const OPEN_SHARE: f32 = 15.0;

/// Shares of the width while one panel opens and another closes.
fn widths(old: usize, shown: usize, share: f32) -> [f32; ARENA_CARDS.len()] {
    let grown = |number: usize| {
        let part = if old == shown { f32::from(u8::from(number == shown)) } else if number == shown { share } else if number == old { 1.0 - share } else { 0.0 };
        1.0 + (OPEN_SHARE - 1.0) * part
    };
    let whole: f32 = (0..ARENA_CARDS.len()).map(grown).sum();
    std::array::from_fn(|number| grown(number) / whole)
}

pub fn draw(page: &mut Page, known: &Known) {
    page.wall();
    let menu = known.menu;
    let share = smooth(page.share(menu.moments.chosen, 0.0, OPENING_SECONDS));
    let folding = Spot::new(3.0, 6.2, page.size.x - 6.0, page.size.y - 13.8);
    let drift = (page.sway(13.0, 0.0), page.sway(9.0, 1.0));
    let mut x = folding.x;
    for (number, part) in widths(menu.old_row, menu.row, share).into_iter().enumerate() {
        let leaf = Spot::new(x, folding.y, folding.w * part, folding.h);
        x += leaf.w;
        let openness = if number == menu.row { share } else if number == menu.old_row { 1.0 - share } else { 0.0 };
        draw_leaf(page, number, leaf, openness, drift, menu.arena == number);
    }
    let y = page.size.y - 5.9;
    page.plate(Spot::new(3.0, y, 14.0, 3.1), Some("J"), "Fight here", true, true);
    if menu.arena == menu.row {
        page.write(18.8, y + 0.8, "Your fights take place here", Ink::plain(1.2, QUIET));
    }
}

fn draw_leaf(page: &mut Page, number: usize, leaf: Spot, openness: f32, drift: (f32, f32), is_own: bool) {
    let card = &ARENA_CARDS[number];
    let inner = leaf.inset(0.34);
    page.paint(leaf, Look::plain(hue(0x150b0b, 1.0)).casting(hue(0, 0.7), 1.0, 1.8));
    let light = 0.72 + 0.28 * openness;
    let shade = |look: Look| look.across((hue(0, 0.47 - 0.14 * openness), 0.0), (hue(0, 0.0), 0.3 - 0.2 * openness)).across((hue(0, 0.0), 0.75 + 0.15 * openness), (hue(0, 0.5 - 0.17 * openness), 1.0)).down((hue(NIGHT, 0.0), 0.58), (hue(NIGHT, 0.88), 1.0)).line(0.0, 0.12, hue(0xb98a42, 1.0));
    // The picture keeps its size, so a closed panel shows a strip of it.
    let tall = (inner.h + 2.0).max((page.size.x - 6.0) * OPEN_SHARE / (OPEN_SHARE + 11.0) / 1.6 + 2.0);
    let small = page.picture("arenas_small", card.picture);
    let (middle, top) = (inner.w * 0.5 + drift.0 * 0.9 * openness, (inner.h - tall) * 0.5 + drift.1 * 0.5 * openness);
    page.paint(inner, shade(Look::clear().standing(&small, middle, top, tall)).brightness(light, 1.0));
    if openness > 0.0 {
        let large = page.picture("arenas", card.picture);
        page.paint(inner, shade(Look::clear().standing(&large, middle, top, tall)).cover(openness));
    }
    if openness >= 1.0 {
        page.air(number, inner);
    }
    if openness < 0.5 {
        page.write_upward(leaf.middle().0, leaf.bottom() - 1.4, ARENAS[number].name, Ink::carved(1.4, TEXT).faded(1.0 - openness * 2.0));
    }
    let words = ((openness - 0.5) * 2.0).max(0.0);
    if words > 0.0 {
        page.write(leaf.x + 2.2, leaf.bottom() - 7.0, ARENAS[number].name, Ink::carved(3.4, HEADING).faded(words).shadowed(0.1, 0.9));
        page.write(leaf.x + 2.2, leaf.bottom() - 3.3, card.words, Ink::plain(1.4, TEXT).faded(words).shadowed(0.1, 0.9));
    }
    if is_own {
        let width = if openness > 0.3 { 4.0 } else { leaf.w - 0.6 };
        let size = (width / 3.3).min(1.0);
        page.stamp(leaf.right() - 0.45, leaf.y + 0.6, "Yours", size, 0.0, (CINNABAR, 0xffe9d8));
    }
    if openness >= 1.0 {
        page.paint(leaf, Look::clear().line(-0.1, 0.16, hue(LIGHT_BRASS, 0.9)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panels_always_fill_the_whole_screen() {
        for share in [0.0, 0.3, 1.0] {
            for (old, shown) in [(0, 0), (3, 4), (11, 0)] {
                let parts = widths(old, shown, share);
                assert!((parts.iter().sum::<f32>() - 1.0).abs() < 1e-4);
            }
        }
        let parts = widths(2, 7, 1.0);
        assert!((parts[7] / parts[2] - OPEN_SHARE).abs() < 1e-3);
    }
}
