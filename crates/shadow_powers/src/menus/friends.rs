use crate::menus::easel::{Hand, Spot};
use crate::menus::home::dark_left;
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{BRASS, Entry, HEADING, Ink, Known, Page, QUIET, model_of};
use crate::progress::Progress;
use crate::session::{Wifi, is_team_word_complete};
use bevy::prelude::*;
use fight_net::{FoundHost, TEAM_WORD_LENGTH_MINIMUM};

const PANEL_X: f32 = 4.0;
const PANEL_Y: f32 = 7.6;
const PANEL_WIDTH: f32 = 42.0;
const DARK_INK: u32 = 0x2a1a10;
const FRIENDS_SHOWN: usize = 5;
const LETTER: [&str; 3] = [
    "Up to four friends. On the same Wi-Fi the games find each other.",
    "On different Wi-Fis too, once everybody has typed the same team word (6 letters or more). The game remembers it.",
    "With a team word nobody else can join your games. If Windows asks about the network, allow the game.",
];

pub fn describe_other_wifis(wifi: &Wifi, progress: &Progress) -> String {
    let word = &progress.team_word;
    match &wifi.meeting_point {
        _ if !is_team_word_complete(word) => "Other Wi-Fis: type a team word first.".into(),
        None => "Other Wi-Fis: cannot be searched.".into(),
        Some(meeting_point) if !meeting_point.is_reachable() => "Other Wi-Fis: connecting…".into(),
        Some(_) if wifi.far_address.is_none() => format!("Friends in this building with the team word {word} are found. Other Wi-Fis: not possible here, because this one has no IPv6."),
        Some(_) => format!("Other Wi-Fis: everybody with the team word {word} is found."),
    }
}

fn describe_team_word(progress: &Progress) -> String {
    let word = &progress.team_word;
    if is_team_word_complete(word) {
        format!("Other Wi-Fis: everybody with the team word {word} is found.")
    } else if word.is_empty() {
        "Other Wi-Fis: type a team word first.".into()
    } else {
        format!("The team word needs {} more letters.", TEAM_WORD_LENGTH_MINIMUM - word.len())
    }
}

/// A typed line with a brass rule below it; the cursor only shows where letters go now.
fn draw_typed(page: &mut Page, spot: Spot, typed: &str, placeholder: &str, is_typing: bool, size: f32) {
    page.plain(Spot::new(spot.x, spot.bottom() - 0.14, spot.w, 0.14), hue(BRASS, if is_typing { 1.0 } else { 0.6 }));
    let y = spot.y + (spot.h - size * 1.3) * 0.5;
    let end = if typed.is_empty() && !is_typing { page.write(spot.x + 0.5, y, placeholder, Ink::plain(size, 0x8d7c68)) } else { page.write(spot.x + 0.5, y, typed, Ink::strong(size, 0xffffff)) };
    if is_typing {
        page.plain(Spot::new(end + 0.12, y + size * 0.15, 0.13, size), hue(HEADING, 1.0));
    }
}

pub fn draw(page: &mut Page, known: &Known) {
    let menu = known.menu;
    page.place(menu.arena, dark_left);
    page.air(menu.arena, page.whole());
    page.panel(Spot::new(PANEL_X, PANEL_Y, PANEL_WIDTH, 27.0), 0.24);
    let x = PANEL_X + 2.6;
    page.write(x, PANEL_Y + 2.2, "Play on Wi-Fi", Ink::carved(2.8, HEADING));
    for (row, name) in ["Create a game", "Join a game", "Your name", "Team word"].into_iter().enumerate() {
        let spot = Spot::new(x + 0.5, PANEL_Y + 7.4 + row as f32 * 4.2, PANEL_WIDTH - 6.6, 3.3);
        let is_typed = row >= 2;
        let marked = if is_typed { Spot::new(spot.x, spot.y, 11.5, spot.h) } else { spot };
        page.entry(marked, &Entry { name, is_chosen: row == menu.row, was_chosen: row == menu.old_row, changed_at: menu.moments.chosen, indent: 0.5, ..default() });
        if is_typed {
            let (typed, placeholder) = if row == 2 { (&known.progress.player_name, "Player") } else { (&known.progress.team_word, "none") };
            draw_typed(page, Spot::new(spot.x + 13.2, spot.y, spot.w - 13.2, spot.h), typed, placeholder, row == menu.row, 1.55);
        }
    }

    let ink = Ink::plain(1.38, DARK_INK).spaced(1.35).on_silk();
    let width = 27.0;
    let scroll_x = page.size.x - 7.0 - width;
    let far = describe_team_word(known.progress);
    let rows_of = |words: &str, hand: Hand| page.letters.lines(words, hand, 1.38, width - 5.2, 0.0).len() as f32;
    let height = 7.4 + ink.row() * (LETTER.iter().map(|words| rows_of(words, Hand::Plain)).sum::<f32>() + rows_of(&far, Hand::Strong)) + 3.0;
    page.scroll(Spot::new(scroll_x, 9.0, width, height), 1.2, 1.0);
    let mut y = 12.0;
    for words in LETTER {
        y = page.write_lines(scroll_x + 2.6, y, width - 5.2, words, ink) + 1.0;
    }
    page.plain(Spot::new(scroll_x + 2.6, y, width - 5.2, 0.06), hue(0x7a5a2e, 0.55));
    page.write_lines(scroll_x + 2.6, y + 1.0, width - 5.2, &far, Ink::strong(1.38, DARK_INK).spaced(1.35).on_silk());
}

/// The own fighter waits on the right while a game is looked for.
fn draw_waiting(page: &mut Page, known: &Known) {
    let menu = known.menu;
    page.place(menu.arena, dark_left);
    page.air(menu.arena, page.whole());
    let hero = page.picture("fighters", model_of(menu.choices[0].fighter));
    let tall = page.size.y - 47.6 + 42.0;
    let drift = page.sway(10.0, 0.0) * 0.3;
    page.paint(Spot::new(page.size.x - 36.0 + drift, page.size.y + 3.0 - tall, 36.0, tall), Look::clear().standing(&hero, 17.0, 1.0, tall - 1.0).dropping(hue(0, 0.7), Vec2::ZERO, 2.0));
}

fn describe_host(host: &FoundHost) -> String {
    let place = if host.is_on_another_wifi() { "another Wi-Fi".into() } else { host.address.ip().to_string() };
    let state = if !host.is_same_version {
        ", another version"
    } else if !host.is_open {
        ", full"
    } else if host.needs_word {
        ", team word"
    } else {
        ""
    };
    format!("{} of {} people ({place}){state}", host.people, host.seats)
}

pub fn draw_search(page: &mut Page, known: &Known) {
    draw_waiting(page, known);
    let (menu, wifi) = (known.menu, known.wifi);
    page.panel(Spot::new(PANEL_X, PANEL_Y, PANEL_WIDTH, 32.4), 0.24);
    let x = PANEL_X + 2.6;
    page.write(x, PANEL_Y + 2.2, "Join a game", Ink::carved(2.8, HEADING));
    let state = if wifi.finder.is_none() {
        "This computer cannot search the Wi-Fi. Type the address instead."
    } else if wifi.hosts.is_empty() {
        "Looking for games on this Wi-Fi…"
    } else {
        "Games found:"
    };
    page.write(x, PANEL_Y + 6.2, state, Ink::plain(1.3, QUIET));
    let count = wifi.hosts.len() + 1;
    let row = menu.row.min(count - 1);
    let first = (row + 1).saturating_sub(FRIENDS_SHOWN);
    for (line, number) in (first..count.min(first + FRIENDS_SHOWN)).enumerate() {
        let words = wifi.hosts.get(number).map(describe_host).unwrap_or_default();
        let entry = Entry {
            name: wifi.hosts.get(number).map_or("Type the address myself", |host| &host.name),
            words: &words,
            size: 1.7,
            words_size: 1.2,
            words_at: Some(9.6),
            always_tells: true,
            indent: 0.5,
            is_open: wifi.hosts.get(number).is_none_or(|host| host.is_open && host.is_same_version),
            is_chosen: number == row,
            was_chosen: number == menu.old_row,
            changed_at: menu.moments.chosen,
            ..default()
        };
        page.entry(Spot::new(x + 0.5, PANEL_Y + 8.8 + line as f32 * 3.7, PANEL_WIDTH - 6.6, 3.1), &entry);
    }
    page.write_lines(x, PANEL_Y + 28.2, PANEL_WIDTH - 5.2, &describe_other_wifis(wifi, known.progress), Ink::plain(1.12, QUIET));
}

pub fn draw_address(page: &mut Page, known: &Known) {
    draw_waiting(page, known);
    page.panel(Spot::new(PANEL_X, PANEL_Y, PANEL_WIDTH, 22.0), 0.24);
    let x = PANEL_X + 2.6;
    page.write(x, PANEL_Y + 2.2, "Type the address", Ink::carved(2.8, HEADING));
    page.write(x, PANEL_Y + 6.4, "The friend who opened the game sees it in the lobby, for example 192.168.1.20", Ink::plain(1.2, QUIET));
    let field = Spot::new(x, PANEL_Y + 8.9, PANEL_WIDTH - 5.2, 4.6);
    page.paint(field, Look::plain(hue(0x0c0707, 1.0)).line(-0.2, 0.14, hue(HEADING, 1.0)));
    draw_typed(page, field, &known.menu.typed_address, "", true, 2.4);
    page.plate(Spot::new(x, PANEL_Y + 15.6, 11.0, 3.2), None, "Join", false, !known.menu.typed_address.is_empty());
}
