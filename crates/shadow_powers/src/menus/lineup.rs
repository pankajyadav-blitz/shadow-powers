use crate::arena::ARENAS;
use crate::cast::{describe_fighter, weapon_label};
use crate::menus::easel::Spot;
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{HEADING, Ink, Known, LIGHT_BRASS, NIGHT, Page, QUIET, TEXT, ease_out, model_of};
use crate::sides::role_of;
use bevy::prelude::*;
use fight_core::team_of;

/// Everybody who fights, before the fight: who they are, whose side they are on, and who plays them.
pub fn draw(page: &mut Page, known: &Known) {
    let Some(session) = &known.room.session else { return };
    let (width, height) = (page.size.x, page.size.y);
    page.place(known.arena_of_fight, |look| look.down((hue(NIGHT, 0.75), 0.0), (hue(NIGHT, 0.2), 0.35)).down((hue(NIGHT, 0.0), 0.4), (hue(NIGHT, 0.97), 0.82)));
    page.air(known.arena_of_fight, page.whole());
    page.write_middle(width * 0.5, 2.2, ARENAS[known.arena_of_fight].name, Ink::carved(2.4, HEADING).shadowed(0.1, 0.9));

    let own = session.local_player;
    let mut players: Vec<usize> = (0..session.after.fighters().len()).collect();
    players.sort_by_key(|player| (team_of(*player) != team_of(own), if team_of(*player) == team_of(own) { *player == own } else { false }, *player));
    let places: &[f32] = if players.len() > 2 { &[0.13, 0.35, 0.65, 0.87] } else { &[0.27, 0.73] };
    let ground = height - 11.6;
    let tall = ground - 7.4;
    for (number, (player, along)) in players.iter().zip(places).enumerate() {
        let fighter = &session.after.fighters()[*player];
        let is_enemy = team_of(*player) != team_of(own);
        let role = role_of(session, *player);
        let color = role.ink();
        let arrival = ease_out(page.share(page.opened_at, 0.08 * number as f32, 0.45));
        let middle = 4.0 + (width - 8.0) * along + (1.0 - arrival) * if is_enemy { 8.0 } else { -8.0 };
        let glow = hue(color, 0.5);
        page.paint(Spot::around(middle, ground - 0.3, 18.0, 3.4), Look::clear().around(Vec2::splat(0.5), Vec2::splat(0.5), (glow, 0.0), (glow.with_w(0.0), 1.0)));
        let picture = page.picture("fighters", model_of(fighter.name));
        let look = Look::clear().standing(&picture, 13.0, 1.0, tall).mirrored(is_enemy).lit(1.05, 1.0).cover(arrival).dropping(hue(color, 0.55), Vec2::ZERO, 0.9);
        page.paint(Spot::new(middle - 13.0, ground - tall - 1.0, 26.0, tall + 2.0), look);

        page.write_middle(middle, ground + 1.2, role.title(), Ink::strong(1.35, color).faded(arrival));
        page.write_middle(middle, ground + 2.7, describe_fighter(fighter.name).name, Ink::carved(2.7, TEXT).faded(arrival));
        let person = session.names.get(*player).filter(|name| !name.is_empty());
        let player_name = person.cloned().unwrap_or_else(|| if *player == own { String::new() } else { "Computer".into() });
        let words = if player_name.is_empty() { weapon_label(fighter.weapon).to_string() } else { format!("{player_name}, {}", weapon_label(fighter.weapon).to_lowercase()) };
        page.write_middle(middle, ground + 5.9, &words, Ink::plain(1.25, QUIET).faded(arrival));
    }
    page.write_middle(width * 0.5, ground - tall * 0.55, "VS", Ink::carved(6.0, LIGHT_BRASS).shadowed(0.35, 0.85));
    if !known.menu.is_fight_ready() {
        page.is_moving = true;
        let cover = 0.65 + 0.35 * (page.clock * 3.0).sin();
        page.write_middle(width * 0.5, height - 2.0, "Getting the arena ready…", Ink::plain(1.02, QUIET).faded(cover));
    }
}
