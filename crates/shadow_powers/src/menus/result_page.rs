use crate::cast::{describe_fighter, weapon_label};
use crate::menus::easel::Spot;
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{Entry, Ink, Known, LIGHT_BRASS, NIGHT, Page, TEXT, ease_out, model_of};
use crate::menus::{Menu, Purpose};
use crate::session::{FightRoom, Session};
use crate::bundled_assets::is_bundled;
use crate::story::STORY_FIGHTS;
use bevy::prelude::*;
use fight_core::{FighterName, team_of};

pub fn rows(menu: &Menu, room: &FightRoom) -> &'static [&'static str] {
    let has_won = room.session.as_ref().is_some_and(Session::is_won);
    match menu.purpose {
        Purpose::Story(_) if has_won => &["Continue the story"],
        Purpose::Story(_) | Purpose::Computer => &["Fight again", "Change fighters", "Main menu"],
        _ => &["Back to the lobby", "Leave"],
    }
}

/// The player themselves stand in front of their friend.
fn team(session: &Session, is_own: bool) -> Vec<FighterName> {
    let own_team = team_of(session.local_player);
    let mut members: Vec<_> = session.after.fighters().iter().filter(|fighter| (team_of(fighter.player) == own_team) == is_own).collect();
    members.sort_by_key(|fighter| fighter.player != session.local_player);
    members.into_iter().map(|fighter| fighter.name).collect()
}

fn names(fighters: &[FighterName]) -> String {
    fighters.iter().map(|fighter| describe_fighter(*fighter).name).collect::<Vec<_>>().join(" and ")
}

pub fn draw(page: &mut Page, known: &Known) {
    let (menu, room) = (known.menu, known.room);
    let Some(session) = &room.session else { return };
    let is_won = session.is_won();
    let (own, others) = (team(session, true), team(session, false));
    let (winners, losers) = if is_won { (&own, &others) } else { (&others, &own) };
    let (width, height) = (page.size.x, page.size.y);
    let arena = known.arena_of_fight;
    page.place(arena, |look| look.across((hue(NIGHT, 0.87), 0.0), (hue(NIGHT, 0.27), 0.5)).across((hue(NIGHT, 0.0), 0.5), (hue(NIGHT, 0.53), 1.0)).down((hue(NIGHT, 0.0), 0.6), (hue(NIGHT, 1.0), 0.96)));
    page.air(arena, page.whole());

    let more = height - 47.6;
    page.banner(Spot::new(9.0, 3.0, 24.0, 38.0 + more), winners[0]);
    let arrival = ease_out(page.share(page.opened_at, 0.1, 0.5));
    for (number, loser) in losers.iter().enumerate().rev() {
        let model = model_of(*loser);
        let room = Spot::new(width - 28.0 - number as f32 * 12.0, height - 20.0 + number as f32 * 3.0, 26.0, 20.0);
        if is_bundled(&format!("cards/kneels/{model}.webp")) {
            let picture = page.picture("kneels", model);
            page.paint(room, Look::clear().standing(&picture, 13.0, 1.0, 20.0).lit(0.8, 1.0));
        } else {
            let picture = page.picture("portraits", model);
            page.paint_turned(room, -0.157, Look::clear().standing(&picture, 13.0, 1.5, 30.0).lit(0.72, 0.6).fading(0.38, 0.62));
        }
    }
    for (number, winner) in winners.iter().enumerate().rev() {
        let picture = page.picture("fighters", model_of(*winner));
        let (middle, foot, tall) = if number == 0 { (21.0, 1.0, 43.0 + more) } else { (34.0, 2.5, 38.0 + more) };
        let look = Look::clear().standing(&picture, 20.0, 1.0, tall).lit(if number == 0 { 1.0 } else { 0.7 }, 1.0).dropping(hue(0, 0.8), Vec2::new(0.0, 1.0), 2.0).cover(arrival);
        page.paint(Spot::new(middle - 20.0 - (1.0 - arrival) * 3.0, height - foot - tall, 40.0, tall + 1.0), look);
    }

    let x = 43.0;
    let is_team_fight = session.after.is_team_fight();
    let (verdict, tall) = match (is_won, is_team_fight) {
        (true, false) => ("you_win", 6.4),
        (false, false) => ("you_lose", 6.4),
        (true, true) => ("your_team_wins", 4.9),
        (false, true) => ("your_team_loses", 4.9),
    };
    let words = page.picture("paint", verdict);
    let shown = ease_out(page.share(page.opened_at, 0.2, 0.5));
    page.paint(Spot::new(x + (1.0 - shown) * 3.0, 4.6, width - x - 2.0, tall + 1.0), Look::clear().holding(&words, Vec2::ONE, Vec2::new(0.0, 0.5)).cover(shown).dropping(hue(0x2a1406, 1.0), Vec2::new(0.0, 0.25), 0.1));
    let own_team = team_of(session.local_player);
    let (own_wins, other_wins) = (session.after.wins(own_team), session.after.wins(1 - own_team));
    let (name_size, score_size) = if is_team_fight { (1.6, 2.3) } else { (2.1, 3.0) };
    let (name_ink, score_ink) = (Ink::carved(name_size, TEXT), Ink::carved(score_size, LIGHT_BRASS));
    let y = 13.4;
    let baseline = (score_size - name_size) * 0.95;
    let end = page.write(x, y + baseline, &names(&own), name_ink);
    let end = page.write(end + 0.8, y, &format!("{own_wins} : {other_wins}"), score_ink);
    page.write(end + 0.8, y + baseline, &names(&others), name_ink);
    if let (Purpose::Story(fight), true) = (menu.purpose, is_won)
        && STORY_FIGHTS[fight].is_guardian
    {
        let opened = describe_fighter(STORY_FIGHTS[fight].opponent);
        let words = format!("{} and the {} are open for you now.", opened.name, weapon_label(opened.own_weapon).to_lowercase());
        page.write(x, 17.8, &words, Ink::plain(1.4, LIGHT_BRASS));
    }
    for (row, name) in rows(menu, room).iter().enumerate() {
        let entry = Entry { name, indent: 0.9, is_chosen: row == menu.row, was_chosen: row == menu.old_row, changed_at: menu.moments.chosen, ..default() };
        page.entry(Spot::new(x + 0.4, 20.6 + row as f32 * 3.65, 25.0, 3.3), &entry);
    }
}
