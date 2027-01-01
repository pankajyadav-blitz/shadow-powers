use crate::arena::ARENAS;
use crate::cast::{describe_fighter, weapon_label};
use crate::menus::easel::Spot;
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{BRASS, Entry, Ink, Known, LIGHT_BRASS, NIGHT, Page, QUIET, TEXT, ease_out, model_of};
use crate::story::STORY_FIGHTS;
use crate::updates::INSTALL_COMMAND;
use bevy::prelude::*;
use fight_core::{FighterName, Weapon};

pub const ROW_COUNT: usize = 8;
const ROW_HEIGHT: f32 = 3.28;
const ROW_STEP: f32 = 3.4;

/// The dark side of most pages is on the left, where the words are.
pub fn dark_left(look: Look) -> Look {
    look.down((hue(NIGHT, 0.0), 0.55), (hue(NIGHT, 0.82), 1.0)).across((hue(NIGHT, 0.93), 0.04), (hue(NIGHT, 0.13), 0.75))
}

pub fn draw(page: &mut Page, known: &Known) {
    let menu = known.menu;
    page.place(menu.arena, dark_left);
    page.air(menu.arena, page.whole());
    let own = menu.choices[0];

    let (width, height) = (page.size.x, page.size.y);
    let banner = Spot::new(width - 32.0, 6.6, 23.0, height - 11.2);
    page.banner(banner, own.fighter);
    let hero = page.picture("fighters", model_of(own.fighter));
    let share = ease_out(page.share(page.opened_at, 0.1, 0.5));
    let tall = 40.5 * (height - 7.0) / 40.6;
    let drift = page.sway(10.0, 0.0) * 0.18;
    let look = Look::clear().standing(&hero, 19.0, 1.0, tall).dropping(hue(0, 0.75), Vec2::new(0.0, 1.0), 1.4).cover(share);
    page.paint(Spot::new(width - 20.5 - 19.0 + (1.0 - share) * 3.0 + drift, height - tall - 0.4, 38.0, tall + 3.0), look);

    let words = [
        format!("The Last Lantern: {} of {} fights won", known.progress.fights_won, STORY_FIGHTS.len()),
        "1 against 1 or 2 against 2".into(),
        "Up to four friends on Wi-Fi".into(),
        format!("{} fighters, each with two powers", FighterName::ALL.len()),
        format!("{} weapons, each with its own skill", Weapon::ALL.len()),
        format!("{} places to fight", ARENAS.len()),
        "Who made what".into(),
        "See you soon".into(),
    ];
    let names = ["Story", "Fight the computer", "Play with friends", "Fighters", "Weapon warehouse", "Arenas", "Credits", "Quit"];
    for (row, (name, words)) in names.into_iter().zip(&words).enumerate() {
        let entry = Entry {
            name,
            words,
            is_chosen: row == menu.row,
            was_chosen: row == menu.old_row,
            changed_at: menu.moments.chosen,
            ..default()
        };
        page.entry(Spot::new(4.0, 6.6 + row as f32 * ROW_STEP, 39.0, ROW_HEIGHT), &entry);
    }

    let mut x = 5.2;
    let y = height - 9.9;
    for (label, name) in [("Your fighter", describe_fighter(own.fighter).name), ("Your weapon", weapon_label(own.weapon)), ("Your arena", ARENAS[menu.arena].name)] {
        let (label_ink, name_ink) = (Ink::plain(1.05, BRASS), Ink::carved(1.45, TEXT).spaced(1.1));
        page.write(x, y, label, label_ink);
        page.write(x, y + 1.35, name, name_ink);
        x += page.width(name, name_ink).max(page.width(label, label_ink)) + 2.8;
    }
    if let Some(version) = known.newer_version {
        let share = page.share(page.opened_at, 0.3, 0.4);
        let start = page.write(5.2, height - 5.3, &format!("Version {version} is out."), Ink::strong(1.1, LIGHT_BRASS).faded(share)) + 0.5;
        page.write(start, height - 5.3, "Close the game and run this line to get it:", Ink::plain(1.1, TEXT).faded(share));
        page.write(5.2, height - 3.95, INSTALL_COMMAND, Ink::plain(0.98, QUIET).faded(share));
    }
}
