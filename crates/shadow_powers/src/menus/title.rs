use crate::menus::pieces::{Ink, Known, NIGHT, Page, TEXT, model_of};
use crate::menus::easel::Spot;
use crate::menus::painting::{Look, hue};
use crate::menus::{LANTERN_COUNT, LANTERN_SECONDS};
use bevy::prelude::*;
use fight_core::FighterName;

pub fn draw(page: &mut Page, known: &Known) {
    let (width, height) = (page.size.x, page.size.y);
    page.place(0, |look| {
        look.down((hue(NIGHT, 0.0), 0.66), (hue(NIGHT, 1.0), 0.98))
            .across((hue(NIGHT, 0.95), 0.12), (hue(NIGHT, 0.27), 0.62))
            .around(Vec2::new(0.7, 0.45), Vec2::new(0.6, 0.8), (hue(NIGHT, 0.0), 0.0), (hue(NIGHT, 0.8), 1.0))
    });
    page.air(0, page.whole());
    let (drift, lift) = (page.sway(11.0, 0.0), page.sway(8.0, 1.0));
    let king = page.picture("fighters", model_of(FighterName::Kaal));
    let king_look = Look::clear().standing(&king, 20.0, 3.0, 54.0).lit(0.3, 1.1).dropping(hue(0xd0201a, 0.9), Vec2::ZERO, 2.6);
    page.paint(Spot::new(width - 37.5 - drift * 0.5, height - 54.0 - lift * 0.3, 40.0, 60.0), king_look);
    let hero = page.picture("fighters", model_of(known.menu.choices[0].fighter));
    let hero_look = Look::clear().standing(&hero, 17.5, 3.0, 42.0).dropping(hue(0, 0.95), Vec2::ZERO, 2.2);
    page.paint(Spot::new(width - 50.0 + drift * 0.7, height - 40.0 + lift * 0.35, 35.0, 48.0), hero_look);

    let name = page.picture("paint", "wordmark");
    page.paint(Spot::new(5.0, 7.0, 40.0, 17.31), Look::clear().covered_by(&name, Vec2::splat(0.5), 1.0).dropping(hue(0, 0.9), Vec2::new(0.0, 0.9), 1.1));
    for lantern in 0..LANTERN_COUNT {
        let sway = page.sway(8.0, lantern as f32 * 2.0) * 0.052;
        let glow = known.menu.lit_at.map_or(0.0, |lit_at| page.share(lit_at, lantern as f32 * LANTERN_SECONDS, 0.18));
        page.lantern(6.6 + lantern as f32 * 5.2, 26.9, 3.1, glow, sway);
    }
    let breath = 0.72 + 0.28 * page.sway(2.2, 0.0);
    page.write(6.6, 33.5, "Press any key", Ink::carved(1.9, TEXT).faded(breath));
}
