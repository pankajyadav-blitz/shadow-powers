use crate::arena::ARENAS;
use crate::cast::{describe_fighter, weapon_label};
use crate::menus::easel::Spot;
use crate::menus::friends::describe_other_wifis;
use crate::menus::painting::{Look, Sheet, hue};
use crate::menus::pieces::{CINNABAR, ENEMY, Entry, HEADING, Ink, Known, LIGHT_BRASS, NIGHT, Page, QUIET, TEAM_MATE, YOU, ease_out, model_of, smooth};
use crate::menus::{LONG_AGO, Menu, level_label, mode_label, position};
use crate::session::{Wifi, WifiGame, whom_the_start_waits_for};
use bevy::prelude::*;
use fight_core::players::TEAM_COUNT;
use fight_core::{BotLevel, FighterChoice, team_of};
use fight_net::{BattleMode, GAME_PORT, NetStage, Occupant, local_addresses};

const DOOR_SECONDS: f32 = 0.55;
const DOOR_EDGE: f32 = 1.02;
const DOOR_TURN: f32 = 86.0;
const DOOR_EYE: f32 = 40.0;
const ABOVE_FRAME: f32 = 3.4;
const SILL_HEIGHT: f32 = 4.6;
const SEAT_HEIGHT: f32 = 23.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LobbyAction {
    Ready,
    ChangeChoices,
    ChangeSides,
    ChangeMode,
    ChangeComputerLevel,
    Leave,
}

pub fn lobby_actions(wifi: &Wifi) -> Vec<LobbyAction> {
    let Some(game) = wifi.game.as_ref().filter(|game| game.stage() != NetStage::Joining) else {
        return vec![LobbyAction::Leave];
    };
    let mut actions = vec![LobbyAction::Ready, LobbyAction::ChangeChoices];
    if seat_on_other_team(game).is_some() {
        actions.push(LobbyAction::ChangeSides);
    }
    if game.is_host() {
        actions.push(LobbyAction::ChangeMode);
        if computer_level(game).is_some() {
            actions.push(LobbyAction::ChangeComputerLevel);
        }
    }
    actions.push(LobbyAction::Leave);
    actions
}

pub fn is_ready(game: &WifiGame) -> bool {
    matches!(game.seats().get(game.local_player()), Some(Occupant::Person { is_ready: true, .. }))
}

pub fn seat_on_other_team(game: &WifiGame) -> Option<usize> {
    let own_team = team_of(game.local_player());
    let seats = game.seats();
    (0..seats.len()).find(|seat| team_of(*seat) != own_team && matches!(seats[*seat], Occupant::Computer { .. })).or_else(|| (game.mode() == BattleMode::Teams).then_some(game.local_player() ^ 1))
}

pub fn computer_level(game: &WifiGame) -> Option<BotLevel> {
    game.seats().iter().find_map(|seat| match seat {
        Occupant::Computer { level, .. } => Some(*level),
        _ => None,
    })
}

pub fn set_next_computer_level(game: &mut WifiGame) {
    let Some(level) = computer_level(game) else { return };
    let next = BotLevel::ALL[(position(&BotLevel::ALL, &level) + 1) % BotLevel::ALL.len()];
    for (seat, occupant) in game.seats().into_iter().enumerate() {
        if let Occupant::Computer { choice, .. } = occupant {
            game.set_computer(seat, next, choice);
        }
    }
}

pub fn seat_choice(occupant: &Occupant) -> Option<FighterChoice> {
    match occupant {
        Occupant::Empty => None,
        Occupant::Person { choice, .. } | Occupant::Computer { choice, .. } => Some(*choice),
    }
}

pub fn describe_seat(occupant: &Occupant, is_mine: bool) -> String {
    let fighter = |choice: &FighterChoice| describe_fighter(choice.fighter).name;
    match occupant {
        Occupant::Empty => "free place".into(),
        Occupant::Computer { choice, .. } => format!("computer ({})", fighter(choice)),
        Occupant::Person {
            name, choice, is_ready, is_host, ..
        } => {
            let name = if is_mine { "You" } else { name };
            let state = match (is_host, is_ready) {
                (true, _) => "starts the fight",
                (false, true) => "ready",
                (false, false) => "not ready",
            };
            format!("{name} ({}, {state})", fighter(choice))
        }
    }
}

/// The addresses a friend can type, as long as this computer is the one that opened the game.
pub fn own_addresses(wifi: &Wifi) -> Vec<String> {
    let Some(game) = wifi.game.as_ref().filter(|game| game.is_host()) else { return Vec::new() };
    local_addresses()
        .iter()
        .map(|address| match game.port() {
            Some(port) if port != GAME_PORT => format!("{address}:{port}"),
            _ => address.to_string(),
        })
        .collect()
}

fn side_words(own_seat: usize, seat: usize) -> (&'static str, u32) {
    if seat == own_seat {
        ("You", YOU)
    } else if team_of(seat) == team_of(own_seat) {
        ("Team mate", TEAM_MATE)
    } else {
        ("Enemy", ENEMY)
    }
}

/// Opens the doors of whoever came in and stamps whoever is ready.
pub fn watch_seats(menu: &mut Menu, wifi: &Wifi) {
    let Some(game) = &wifi.game else { return };
    let own_seat = game.local_player();
    for (seat, occupant) in game.seats().iter().enumerate() {
        let is_taken = *occupant != Occupant::Empty;
        let is_ready = match occupant {
            Occupant::Empty => false,
            Occupant::Computer { .. } => true,
            Occupant::Person { is_ready, is_host, .. } => *is_ready || *is_host,
        };
        let (was_taken, was_ready) = std::mem::replace(&mut menu.seats_seen[seat], (is_taken, is_ready));
        if is_taken != was_taken {
            menu.moments.doors[seat] = if is_taken { menu.clock } else { LONG_AGO };
            if let Occupant::Person { name, .. } = occupant
                && seat != own_seat
            {
                let team = if team_of(seat) == team_of(own_seat) { "your team" } else { "the enemy team" };
                menu.say(format!("{name} joined {team}"));
            }
        }
        if is_ready != was_ready {
            menu.moments.stamps[seat] = menu.clock;
        }
    }
}

fn describe_action(action: LobbyAction, game: &WifiGame) -> String {
    match action {
        LobbyAction::Ready if game.is_host() => match whom_the_start_waits_for(game) {
            Some(who) => format!("Start the fight (waiting for {who})"),
            None => "Start the fight".into(),
        },
        LobbyAction::Ready if is_ready(game) => "Ready! Your friend starts the fight".into(),
        LobbyAction::Ready => "I am ready".into(),
        LobbyAction::ChangeChoices => "Change my choices".into(),
        LobbyAction::ChangeSides => "Go to the other team".into(),
        LobbyAction::ChangeMode => format!("Fight: {}", mode_label(game.mode())),
        LobbyAction::ChangeComputerLevel => format!("Computer fighters: {}", computer_level(game).map_or("none", level_label)),
        LobbyAction::Leave => "Leave".into(),
    }
}

/// The own team stands on the left, and the player next to the middle.
fn seats_in_order(seat_count: usize, own_seat: usize) -> Vec<usize> {
    let mut seats: Vec<usize> = (0..seat_count).collect();
    seats.sort_by_key(|seat| match (team_of(*seat) == team_of(own_seat), *seat == own_seat) {
        (true, false) => (0, *seat),
        (true, true) => (1, *seat),
        _ => (2, *seat),
    });
    seats
}

pub fn draw(page: &mut Page, known: &Known) {
    let (width, height) = (page.size.x, page.size.y);
    let arena = known.wifi.game.as_ref().map_or(known.menu.arena, |game| usize::from(game.arena()).min(ARENAS.len() - 1));
    page.place(arena, |look| {
        look.around(Vec2::new(0.5, 0.4), Vec2::splat(0.7), (hue(NIGHT, 0.2), 0.0), (hue(NIGHT, 0.85), 1.0)).down((hue(NIGHT, 0.0), 0.5), (hue(NIGHT, 1.0), 0.76))
    });
    page.air(arena, page.whole());
    let Some(game) = &known.wifi.game else { return };
    if game.stage() == NetStage::Joining {
        page.write_middle(width * 0.5, height * 0.42, "Joining…", Ink::carved(3.4, HEADING));
    } else {
        let seats = game.seats();
        let (wide, gap) = if seats.len() > 2 { (16.0, 1.5) } else { (18.0, 4.0) };
        let order = seats_in_order(seats.len(), game.local_player());
        let versus = 5.6;
        let whole = wide * seats.len() as f32 + gap * seats.len() as f32 + versus;
        let mut x = (width - whole) * 0.5;
        let top = 8.4 + (height - 47.6) * 0.5;
        for (place, seat) in order.into_iter().enumerate() {
            if place == seats.len() / 2 {
                page.write_middle(x + versus * 0.5, top + SEAT_HEIGHT * 0.38, "VS", Ink::carved(4.0, LIGHT_BRASS).shadowed(0.3, 0.8));
                x += versus + gap;
            }
            draw_seat(page, known.menu, game, seat, &seats[seat], Spot::new(x, top, wide, SEAT_HEIGHT));
            x += wide + gap;
        }
    }
    draw_orders(page, known, game);
    draw_news(page, known, game, arena);
}

fn draw_seat(page: &mut Page, menu: &Menu, game: &WifiGame, seat: usize, occupant: &Occupant, spot: Spot) {
    let (side, side_color) = side_words(game.local_player(), seat);
    page.paint(spot, Look::brass(14.0).rounded(0.5).line(-0.2, 0.2, hue(side_color, 1.0)).casting(hue(0, 0.8), 1.4, 2.4));
    let inside = spot.inset(DOOR_EDGE);
    page.paint(inside, Look::plain(hue(0x0d0707, 1.0)));
    let choice = seat_choice(occupant);
    let opened = if choice.is_some() { smooth(page.share(menu.moments.doors[seat], 0.0, DOOR_SECONDS)) } else { 0.0 };
    if let Some(choice) = choice {
        let cloth = page.picture("powers", model_of(choice.fighter));
        page.paint(inside, Look::clear().covered_by(&cloth, Vec2::new(0.5, 0.3), 1.0).dusk(0.6, 2.2, 0.0));
    }
    draw_doors(page, inside, opened);
    if choice.is_none() {
        page.write_middle(spot.middle().0, spot.bottom() - 8.2, "free place", Ink::plain(1.2, QUIET));
    }
    for inset in [DOOR_EDGE - 0.1, DOOR_EDGE + 0.55] {
        page.paint(spot, Look::clear().line(inset, 0.1, hue(0xe2b76a, if inset > DOOR_EDGE { 0.6 * opened } else { 1.0 })));
    }
    if let Some(choice) = choice {
        let risen = ease_out(page.share(menu.moments.doors[seat], 0.22, 0.5));
        let window = Spot::new(inside.x, spot.y - ABOVE_FRAME, inside.w, SEAT_HEIGHT + ABOVE_FRAME - SILL_HEIGHT - 0.7);
        let portrait = page.picture("portraits", model_of(choice.fighter));
        if risen > 0.0 {
            let look = Look::clear().standing(&portrait, window.w * 0.5, 0.3 + (1.0 - risen) * window.h, 26.0).down((hue(0x0b0606, 0.0), 0.68), (hue(0x0b0606, 0.55), 1.0));
            page.paint(window, look);
        }
    }
    let sill = Spot::new(spot.x - 0.15, spot.bottom() - SILL_HEIGHT - 0.7, spot.w + 0.3, SILL_HEIGHT);
    page.panel(sill, 0.14);
    if let Some(choice) = choice {
        page.write(sill.x + 1.0, sill.y + 0.5, describe_fighter(choice.fighter).name, Ink::carved(1.8, HEADING));
        page.write(sill.x + 1.0, sill.y + 2.75, weapon_label(choice.weapon), Ink::plain(1.08, QUIET));
    }
    let who = match occupant {
        Occupant::Person { name, .. } if seat != game.local_player() => format!("{side}: {name}"),
        Occupant::Computer { .. } => format!("{side}: Computer"),
        _ => side.into(),
    };
    page.write_middle(spot.middle().0, spot.bottom() + 0.45, &who, Ink::strong(1.2, side_color).shadowed(0.06, 0.9));
    if menu.seats_seen[seat].1 && choice.is_some() {
        let pressed = page.share(menu.moments.stamps[seat], 0.1, 0.28).powi(2);
        if pressed > 0.0 {
            let size = 1.25 * (2.2 - 1.2 * pressed);
            page.stamp(spot.right() - 0.3 + (size - 1.25), spot.y + 1.6, "Ready", size, 0.12, (CINNABAR, 0xffe9d8));
        }
    }
}

/// Two lacquered doors that swing toward the player.
fn draw_doors(page: &mut Page, inside: Spot, opened: f32) {
    if opened >= 1.0 {
        return;
    }
    for is_right in [false, true] {
        let door = Spot::new(if is_right { inside.middle().0 } else { inside.x }, inside.y, inside.w * 0.5, inside.h);
        let (hinge, way) = if is_right { (door.w, 1.0) } else { (0.0, -1.0) };
        let turn = Quat::from_rotation_y((way * DOOR_TURN * opened).to_radians());
        let eye = Vec3::new(door.w * 0.5, door.h * 0.5, DOOR_EYE);
        let sheet = Sheet::turned(Vec3::new(hinge, 0.0, 0.0), turn, Vec3::ZERO, eye);
        let cover = 1.0 - ((opened - 0.8) / 0.2).max(0.0);
        let wood = Look::lacquer(30.0)
            .across((hue(0xffffff, 0.06), 0.0), (hue(0xffffff, 0.0), 0.3))
            .across((hue(0, 0.0), 0.3), (hue(0, 0.4), 1.0))
            .line(0.0, 0.14, hue(0xb98a42, 1.0))
            .cover(cover);
        page.on_turned_sheet(door, wood, sheet, 7.0);
        if opened == 0.0 {
            let knob = if is_right { door.x + 1.45 } else { door.right() - 1.45 };
            page.paint(Spot::around(knob, door.y + door.h * 0.48, 1.5, 1.5), Look::brass(7.0).rounded(0.75).casting(hue(0, 0.65), 0.2, 0.4));
        }
    }
}

fn draw_orders(page: &mut Page, known: &Known, game: &WifiGame) {
    let menu = known.menu;
    let actions = lobby_actions(known.wifi);
    let lines = actions.len().div_ceil(2) as f32;
    let step = 2.25;
    let spot = Spot::new(3.0, page.size.y - 3.3 - lines * step - 1.5, 46.0, lines * step + 1.5);
    page.panel(spot, 0.2);
    let wide = (spot.w - 4.5) * 0.5;
    for (number, action) in actions.iter().enumerate() {
        let words = describe_action(*action, game);
        let size = 1.28 * ((wide - 1.0) / page.width(&words, Ink::carved(1.28, HEADING))).min(1.0);
        let place = Spot::new(spot.x + 1.8 + (number % 2) as f32 * (wide + 1.2), spot.y + 0.75 + (number / 2) as f32 * step, wide, step - 0.1);
        page.entry(place, &Entry { name: &words, size, indent: 0.6, is_chosen: number == menu.row, was_chosen: number == menu.old_row, changed_at: menu.moments.chosen, ..default() });
    }
}

fn draw_news(page: &mut Page, known: &Known, game: &WifiGame, arena: usize) {
    let seats = game.seats();
    let mut news: Vec<(String, String)> = Vec::new();
    if game.stage() != NetStage::Joining {
        for team in 0..TEAM_COUNT {
            let members: Vec<String> = seats.iter().enumerate().filter(|(seat, _)| team_of(*seat) == team).map(|(seat, occupant)| describe_seat(occupant, seat == game.local_player())).collect();
            news.push((format!("Team {}:", team + 1), members.join("  and  ")));
        }
        news.push(("Arena:".into(), ARENAS[arena].name.into()));
        if game.is_host() && seats.contains(&Occupant::Empty) || seats.iter().any(|seat| matches!(seat, Occupant::Computer { .. })) && game.is_host() {
            if !known.menu.addresses.is_empty() {
                news.push(("Your address:".into(), known.menu.addresses.join("  or  ")));
            }
            news.push(("Your friends".into(), format!("pick Join a game. {}", describe_other_wifis(known.wifi, known.progress))));
        }
    }
    if game.is_protected_by_word() {
        news.push(("Only friends".into(), "with the team word can join.".into()));
    }
    let width = page.size.x - 54.0;
    let (ink, x) = (Ink::plain(1.1, QUIET).spaced(1.2), 51.0);
    let indent_of = |label: &str| page.width(label, Ink::strong(1.1, HEADING)) + 0.4;
    let rows: usize = news.iter().map(|(label, words)| page.letters.lines(words, ink.hand, ink.size, width, indent_of(label)).len()).sum();
    let mut y = page.size.y - 3.1 - rows as f32 * ink.row() - news.len() as f32 * 0.15;
    for (label, words) in &news {
        y = page.write_labelled(x, y, width, (label, 0xe8d8b8), words, ink) + 0.15;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_own_team_is_on_the_left_and_oneself_next_to_the_middle() {
        assert_eq!(seats_in_order(4, 0), [2, 0, 1, 3]);
        assert_eq!(seats_in_order(4, 3), [1, 3, 0, 2]);
        assert_eq!(seats_in_order(2, 1), [1, 0]);
    }
}
