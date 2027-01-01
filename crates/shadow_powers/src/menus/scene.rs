use crate::cast::describe_fighter;
use crate::menus::easel::{Hand, Spot, Stroke, Writing};
use crate::menus::painting::{Look, hue};
use crate::menus::pieces::{INK_ON_BRASS, Ink, Known, NIGHT, Page, QUIET, TEXT, ease_out, model_of};
use crate::menus::{LANTERN_COUNT, Screen};
use crate::story::OPENING;
use bevy::prelude::*;
use fight_core::FighterName;

const LETTERS_PER_SECOND: f32 = 2.0 / 0.024;
/// How many lanterns burn while the opening is told.
const LANTERNS_LIT: [usize; 4] = [LANTERN_COUNT, 0, 0, 1];

pub fn letters_shown(seconds: f32) -> usize {
    (seconds.max(0.0) * LETTERS_PER_SECOND) as usize
}

/// A line starts with the name of whoever says it; all other lines are told.
pub fn speaker_of(line: &'static str) -> (Option<FighterName>, &'static str) {
    line.split_once(": ")
        .and_then(|(name, words)| Some((Some(*FighterName::ALL.iter().find(|fighter| describe_fighter(**fighter).name == name)?), words)))
        .unwrap_or((None, line))
}

pub fn draw(page: &mut Page, known: &Known) {
    let menu = known.menu;
    let Screen::Scene { lines, line, arena, .. } = &menu.screen else { return };
    let (speaker, words) = speaker_of(lines[*line]);
    let (width, height) = (page.size.x, page.size.y);
    page.place(*arena, |look| look.down((hue(NIGHT, 0.73), 0.0), (hue(NIGHT, 0.53), 0.54)).down((hue(NIGHT, 0.0), 0.5), (hue(NIGHT, 0.93), 0.88)));
    page.air(*arena, page.whole());
    let panel = Spot::new(6.0, height - 15.4, width - 12.0, 11.8);

    if let Some(speaker) = speaker {
        let own = menu.choices[0].fighter;
        if own != speaker {
            let listener = page.picture("portraits", model_of(own));
            let look = Look::clear().standing(&listener, 15.0, 1.0, 33.0).lit(0.38, 1.0);
            page.paint(Spot::new(0.0, panel.y - 28.0, 30.0, 29.0), look);
        }
        let is_new = *line == 0 || speaker_of(lines[*line - 1]).0 != Some(speaker);
        let share = if is_new { ease_out(page.share(menu.moments.line_started, 0.0, 0.35)) } else { 1.0 };
        let face = page.picture("portraits", model_of(speaker));
        let tall = 40.0 + (height - 47.6);
        let look = Look::clear().standing(&face, 20.0, 1.0, tall).dropping(hue(0, 0.9), Vec2::ZERO, 2.0).cover(share);
        page.paint(Spot::new(width - 43.0 + (1.0 - share) * 3.0, panel.bottom() + 3.0 - tall, 40.0, tall), look);
    } else if let Some(lit) = OPENING.iter().position(|told| told == &lines[*line]).map(|told| LANTERNS_LIT[told]) {
        for lantern in 0..LANTERN_COUNT {
            let sway = page.sway(8.0, lantern as f32 * 2.0) * 0.052;
            let middle = width * 0.5 + (lantern as f32 - (LANTERN_COUNT - 1) as f32 * 0.5) * 9.0;
            let kindling = page.share(menu.moments.line_started, 0.15 * lantern as f32, 0.4);
            page.lantern(middle - 2.5, 12.0, 5.0, if lantern < lit { kindling } else { 0.0 }, sway);
        }
    }

    page.paint(panel, Look::lacquer(60.0).down((hue(0xffffff, 0.055), 0.0), (hue(0xffffff, 0.0), 0.25)).casting(hue(0, 0.75), 1.0, 2.6));
    for y in [panel.y, panel.bottom() - 0.24] {
        page.paint(Spot::new(panel.x, y, panel.w, 0.24), Look::brass(15.0));
    }
    let shown = if page.is_calm || menu.is_line_whole { usize::MAX } else { letters_shown(menu.clock - menu.moments.line_started) };
    let (ink, text_width) = if speaker.is_some() { (Ink::plain(2.0, TEXT), 70.0_f32.min(panel.w - 6.0)) } else { (Ink::carved(2.0, 0xffeecb).spaced(1.35), 70.0_f32.min(panel.w - 6.0)) };
    let rows = page.letters.lines(words, ink.hand, ink.size, text_width, 0.0);
    let mut gone = 0;
    for (number, row) in rows.iter().enumerate() {
        let x = if speaker.is_some() { panel.x + 3.0 } else { width * 0.5 - page.width(row, ink) * 0.5 };
        let visible: String = row.chars().take(shown.saturating_sub(gone)).collect();
        gone += row.chars().count() + 1;
        page.strokes.push(Stroke::Words(Writing {
            x,
            y: panel.y + 2.1 + number as f32 * ink.row(),
            words: visible,
            hand: if speaker.is_some() { Hand::Plain } else { Hand::Carved },
            size: ink.size,
            color: ink.color,
            line_height: ink.line_height,
            shadow: Vec2::new(0.06, 0.45),
            turn: 0.0,
            width: 0.0,
        }));
    }
    page.is_moving |= shown < gone;
    page.write_right(panel.right() - 2.0, panel.bottom() - 2.3, &format!("{} of {}", line + 1, lines.len()), Ink::plain(1.1, QUIET));
    if let Some(speaker) = speaker {
        let name = describe_fighter(speaker).name;
        let ink = Ink::carved(2.0, INK_ON_BRASS).on_silk();
        let plate = Spot::new(panel.x + 2.4, panel.y - 1.7, page.width(name, ink) + 3.2, 3.1);
        page.paint(plate, Look::brass(15.0).line(0.0, 0.12, hue(0x5d3c12, 0.67)).rounded(0.2).casting(hue(0, 0.65), 0.4, 0.8));
        page.write(plate.x + 1.6, plate.y + 0.5, name, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::STORY_FIGHTS;

    #[test]
    fn every_spoken_line_belongs_to_a_fighter() {
        for line in STORY_FIGHTS.iter().flat_map(|fight| fight.before.iter().chain(fight.after)) {
            let (speaker, words) = speaker_of(line);
            let starts_with_a_name = line.split_once(": ").is_some_and(|(name, _)| !name.contains(' '));
            assert_eq!(speaker.is_some(), starts_with_a_name, "{line}");
            assert!(!words.is_empty());
        }
        assert!(OPENING.iter().all(|line| speaker_of(line).0.is_none()));
        assert_eq!(OPENING.len(), LANTERNS_LIT.len());
    }

    #[test]
    fn every_line_fits_its_panel() {
        let letters = crate::menus::easel::Letters::read();
        for line in STORY_FIGHTS.iter().flat_map(|fight| fight.before.iter().chain(fight.after)).chain(OPENING) {
            let (speaker, words) = speaker_of(line);
            let hand = if speaker.is_some() { Hand::Plain } else { Hand::Carved };
            assert!(letters.lines(words, hand, 2.0, 66.0, 0.0).len() <= 3, "{line}");
        }
    }
}
