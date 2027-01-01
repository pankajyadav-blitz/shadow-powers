//! Decides which page is open, lets it paint itself when something changed, and keeps the arena and the fighters ready.

use crate::arena::{ARENAS, ArenaStage};
use crate::calm::CalmWish;
use crate::interface::IsLoaded;
use crate::menus::cards::{Boards, paint_boards};
use crate::menus::cut::Blade;
use crate::menus::easel::{Easel, Letters};
use crate::menus::pieces::{Beam, Known, Page, Pictures, Sight, Studio, Tab, draw_beam, draw_hints, draw_message};
use crate::menus::setup::{Step, steps_of};
use crate::menus::{AfterScene, MESSAGE_SECONDS, Menu, SceneEnd, Screen, arena_page, credits_page, fighters_page, friends, home, is_hosting, lineup, result_page, room_page, scene, setup, sheets, story_map, title, weapons_page};
use crate::picture::WorldCamera;
use crate::progress::Progress;
use crate::session::{FightRoom, Wifi};
use crate::story::{STORY_FIGHTS, story_opponent};
use crate::updates::NewerVersion;
use crate::view::{Framing, View};
use crate::warriors::{Presence, WarriorOrder, WarriorStage};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use fight_core::players::TEAM_COUNT;
use fight_core::{FighterChoice, FighterName, PLAYERS_MAXIMUM, team_of};

const HINTS_COME_SECONDS: f32 = 0.3;
const BEAM_SECONDS: f32 = 0.35;

/// In the order in which the blade cuts forward.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum PageKind {
    Nothing,
    Title,
    Home,
    Story,
    Fighters,
    Weapons,
    Arenas,
    Friends,
    Find,
    Address,
    Setup,
    Scene,
    Room,
    Lineup,
    Pause,
    Result,
    Notice,
    Credits,
}

impl PageKind {
    fn of(menu: &Menu) -> Self {
        match menu.screen {
            Screen::Title => Self::Title,
            Screen::Home => Self::Home,
            Screen::StoryMap => Self::Story,
            Screen::Scene { .. } => Self::Scene,
            Screen::Choosing { .. } => Self::Setup,
            Screen::Fighters => Self::Fighters,
            Screen::Weapons => Self::Weapons,
            Screen::Arenas => Self::Arenas,
            Screen::WifiMenu => Self::Friends,
            Screen::WifiSearch => Self::Find,
            Screen::WifiAddress => Self::Address,
            Screen::Lobby => Self::Room,
            Screen::Notice(_) => Self::Notice,
            Screen::Credits { .. } => Self::Credits,
            Screen::Result => Self::Result,
            Screen::Fight if menu.is_lining_up() => Self::Lineup,
            Screen::Fight if menu.is_open_in_fight => Self::Pause,
            Screen::Fight => Self::Nothing,
        }
    }

    fn has_beam(self) -> bool {
        self.tab().is_some() || matches!(self, Self::Credits)
    }

    fn tab(self) -> Option<Tab> {
        match self {
            Self::Home => Some(Tab::Home),
            Self::Story => Some(Tab::Story),
            Self::Fighters => Some(Tab::Fighters),
            Self::Weapons => Some(Tab::Weapons),
            Self::Arenas => Some(Tab::Arenas),
            Self::Friends | Self::Find | Self::Address => Some(Tab::Friends),
            _ => None,
        }
    }

    fn paint(self, page: &mut Page, known: &Known, boards: &Boards) {
        match self {
            Self::Nothing => {}
            Self::Title => title::draw(page, known),
            Self::Home => home::draw(page, known),
            Self::Story => story_map::draw(page, known),
            Self::Scene => scene::draw(page, known),
            Self::Setup => setup::draw(page, known),
            Self::Fighters => fighters_page::draw(page, known, boards),
            Self::Weapons => weapons_page::draw(page, known),
            Self::Arenas => arena_page::draw(page, known),
            Self::Friends => friends::draw(page, known),
            Self::Find => friends::draw_search(page, known),
            Self::Address => friends::draw_address(page, known),
            Self::Room => room_page::draw(page, known),
            Self::Lineup => lineup::draw(page, known),
            Self::Notice => sheets::draw_notice(page, known),
            Self::Pause => sheets::draw_pause(page, known),
            Self::Result => result_page::draw(page, known),
            Self::Credits => credits_page::draw(page, known),
        }
    }

    fn hints(self, known: &Known) -> &'static [(&'static [&'static str], &'static str)] {
        const PICK: (&[&str], &str) = (&["J"], "pick");
        const BACK: (&[&str], &str) = (&["Esc"], "back");
        const TABS: (&[&str], &str) = (&["Q", "E"], "change page");
        const WALK: (&[&str], &str) = (&["W", "A", "S", "D"], "move");
        const CHOOSE: (&[&str], &str) = (&["W", "S"], "choose");
        const ARROWS: (&[&str], &str) = (&["Up", "Down"], "choose");
        const ENTER: (&[&str], &str) = (&["Enter"], "pick");
        match self {
            Self::Nothing | Self::Title => &[],
            Self::Home => &[CHOOSE, PICK, TABS, (&["F11"], "window"), (&["F7"], "music"), (&["F8"], "sounds"), (&["F10"], "picture")],
            Self::Story => &[(&["A", "D"], "walk the path"), (&["J"], "fight"), TABS, BACK],
            Self::Scene => &[(&["J"], "go on"), (&["Esc"], "leave the story")],
            Self::Setup => &[WALK, PICK, BACK],
            Self::Fighters => &[(&["A", "D"], "next fighter"), (&["J"], "choose"), (&["F"], "turn over"), TABS, BACK],
            Self::Weapons => &[WALK, (&["J"], "take it"), TABS, BACK],
            Self::Arenas => &[(&["A", "D"], "next arena"), (&["J"], "fight here"), TABS, BACK],
            Self::Friends if known.menu.is_naming() => &[ARROWS, (&["Enter"], "remember"), BACK],
            Self::Friends => &[ARROWS, ENTER, TABS, BACK],
            Self::Find => &[ARROWS, ENTER, BACK],
            Self::Address => &[(&["Enter"], "join"), BACK],
            Self::Room => &[WALK, PICK, (&["Esc"], "leave")],
            Self::Lineup => &[(&["J"], "fight now")],
            Self::Notice | Self::Credits => &[(&["J"], "go back")],
            Self::Pause if known.room.is_paused() => &[CHOOSE, PICK, (&["Esc"], "continue")],
            Self::Pause => &[ARROWS, ENTER, (&["Esc"], "continue")],
            Self::Result => &[CHOOSE, PICK],
        }
    }
}

#[derive(Resource)]
pub struct Canvases {
    page: Easel,
    halves: Easel,
    frame: Easel,
    sparks: Easel,
    kind: PageKind,
    old_kind: PageKind,
    opened_at: f32,
    is_moving: bool,
    is_frame_moving: bool,
    window_size: Vec2,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Canvases {
        page: Easel::new(5),
        halves: Easel::new(6),
        frame: Easel::new(7),
        sparks: Easel::new(8),
        kind: PageKind::Nothing,
        old_kind: PageKind::Nothing,
        opened_at: 0.0,
        is_moving: false,
        is_frame_moving: false,
        window_size: Vec2::ZERO,
    })
    .insert_resource(Letters::read())
    .init_resource::<Pictures>()
    .init_resource::<Boards>()
    .add_systems(PostUpdate, rest_world_camera);
}

/// What a page may tell about.
#[derive(SystemParam)]
pub struct Knowledge<'w> {
    room: Res<'w, FightRoom>,
    wifi: Res<'w, Wifi>,
    progress: Res<'w, Progress>,
    newer: Res<'w, NewerVersion>,
    calm: Res<'w, CalmWish>,
    arena: Res<'w, ArenaStage>,
}

pub fn paint_pages(
    commands: Commands,
    mut menu: ResMut<Menu>,
    knowledge: Knowledge,
    mut canvases: ResMut<Canvases>,
    mut studio: Studio,
    mut blade: Blade,
    mut boards: ResMut<Boards>,
    cameras: Query<&mut Camera>,
    window: Single<&Window>,
) {
    let canvases = &mut *canvases;
    let window_size = window.size();
    let (clock, is_calm) = (menu.clock, knowledge.calm.0);
    let kind = PageKind::of(&menu);
    let is_opening = canvases.kind != kind;
    if is_opening {
        // The pause opens at once, because nobody wants to wait for it; out of the line-up the blade cuts into the fight.
        let was_page = !matches!(canvases.kind, PageKind::Nothing | PageKind::Pause);
        let is_cutting = !is_calm && was_page && kind != PageKind::Pause;
        if is_cutting && !blade.cut.has_picture() {
            blade.cut.drop_picture();
            blade.take_picture(&window);
            return;
        }
        if is_cutting {
            blade.cut.start(clock, kind < canvases.kind);
        } else {
            blade.cut.drop_picture();
        }
        (canvases.old_kind, canvases.kind) = (canvases.kind, kind);
        canvases.opened_at = clock;
        studio.pictures.forget();
    }
    let is_resized = canvases.window_size != window_size;
    canvases.window_size = window_size;
    let is_live = matches!(menu.screen, Screen::Lobby | Screen::WifiSearch) || (menu.screen == Screen::Home && knowledge.newer.is_changed());
    let is_due = is_opening || is_resized || is_live || menu.is_changed;
    menu.is_changed = false;
    let shown = (kind == PageKind::Fighters).then(|| FighterName::ALL[menu.row.min(FighterName::ALL.len() - 1)]);
    paint_boards(commands, &mut boards, shown, clock, &window, &mut blade.images, cameras, &mut studio);

    let known = Known { menu: &menu, room: &knowledge.room, wifi: &knowledge.wifi, progress: &knowledge.progress, newer_version: knowledge.newer.0.as_deref(), arena_of_fight: knowledge.arena.chosen };
    let opened_at = canvases.opened_at;
    let sight = Sight::of(&window, clock, canvases.opened_at, is_calm);
    if is_due || canvases.is_moving {
        canvases.is_moving = studio.paint(&mut canvases.page, sight, |page| kind.paint(page, &known, &boards));
    }
    if blade.cut.is_running() || !canvases.halves.is_empty() {
        studio.paint(&mut canvases.halves, sight, |page| blade.cut.draw_halves(page));
        studio.paint(&mut canvases.sparks, sight, |page| blade.cut.draw_sparks(page));
    }
    if is_due || canvases.is_frame_moving {
        let (old_kind, message) = (canvases.old_kind, known.menu.message.as_ref());
        canvases.is_frame_moving = studio.paint(&mut canvases.frame, sight, |page| {
            let lowering = crate::menus::pieces::smooth(page.share(opened_at, 0.0, BEAM_SECONDS));
            let lowered = match (old_kind.has_beam(), kind.has_beam()) {
                (true, true) => 1.0,
                (false, true) => lowering,
                (true, false) => 1.0 - lowering,
                (false, false) => 0.0,
            };
            if lowered > 0.0 {
                let own = known.menu.choices[0];
                let beam = Beam { tab: kind.tab(), old_tab: old_kind.tab().filter(|tab| kind.tab() != Some(*tab)), changed_at: opened_at, lowered };
                draw_beam(page, &beam, own.fighter, own.weapon);
            }
            let cover = page.share(opened_at, HINTS_COME_SECONDS, 0.25);
            draw_hints(page, kind.hints(&known), cover);
            if let Some((words, said_at)) = message {
                let age = clock - said_at;
                if age < MESSAGE_SECONDS + 0.25 {
                    page.is_moving = true;
                    let cover = (age / 0.25).min((MESSAGE_SECONDS + 0.25 - age) / 0.25).clamp(0.0, 1.0);
                    let y = if kind == PageKind::Fighters { page.size.y - 9.4 } else { 5.4 };
                    draw_message(page, words, y, cover);
                }
            }
        });
    }
}

/// Behind a full page nobody sees the world, so it is not drawn.
fn rest_world_camera(menu: Res<Menu>, is_loaded: Res<IsLoaded>, mut camera: Single<&mut Camera, With<WorldCamera>>, mut was_wanted: Local<Option<bool>>) {
    let is_wanted = !is_loaded.0 || menu.screen == Screen::Fight;
    if *was_wanted != Some(is_wanted) {
        *was_wanted = Some(is_wanted);
        camera.is_active = is_wanted;
    }
}

type Lineup = [Option<WarriorOrder>; PLAYERS_MAXIMUM];

/// Radians away from the camera.
const TURN_TO_THE_MIDDLE: f32 = 0.7;

fn standing(choice: FighterChoice, place: Vec3, heading: f32) -> Option<WarriorOrder> {
    Some(WarriorOrder {
        fighter: choice.fighter,
        weapon: choice.weapon,
        presence: Presence::Standing { place, heading },
    })
}

/// The two teams stand opposite each other and turn a little to the camera, so everyone can be seen.
fn face_to_face(choices: &[Option<FighterChoice>]) -> Lineup {
    std::array::from_fn(|slot| {
        let choice = choices.get(slot).copied().flatten()?;
        let side = if team_of(slot) == 0 { -1.0 } else { 1.0 };
        let place = if slot < TEAM_COUNT { Vec3::X * 0.7 } else { Vec3::new(1.65, 0.0, -0.25) };
        standing(choice, Vec3::new(place.x * side, 0.0, place.z), -TURN_TO_THE_MIDDLE * side)
    })
}

/// Pages need no fighters of their own, but the next fight should start at once: so its arena and fighters come early.
pub fn arrange_stage(menu: Res<Menu>, room: Res<FightRoom>, wifi: Res<Wifi>, is_loaded: Res<IsLoaded>, mut stage: ResMut<WarriorStage>, mut view: ResMut<View>, mut arena: ResMut<ArenaStage>) {
    let is_last_step = match menu.screen {
        Screen::Choosing { purpose, step } => Menu::is_playing_alone(purpose) && step + 1 == steps_of(purpose, menu.mode, false).len(),
        _ => false,
    };
    let (orders, framing) = match (&menu.screen, &room.session) {
        (Screen::Fight, Some(session)) => {
            let orders = std::array::from_fn(|slot| {
                let fighter = session.after.fighters().get(slot)?;
                Some(WarriorOrder {
                    fighter: fighter.name,
                    weapon: fighter.weapon,
                    presence: Presence::Fighting,
                })
            });
            (orders, Framing::Fight)
        }
        (Screen::Scene { next: SceneEnd(AfterScene::Fight(story_fight)), .. }, _) => (face_to_face(&[Some(menu.choices[0]), Some(story_opponent(&STORY_FIGHTS[*story_fight]))]), Framing::Fight),
        (Screen::Choosing { purpose: crate::menus::Purpose::Computer, .. }, _) if is_last_step => (face_to_face(&menu.choices.map(Some)[..menu.mode.seat_count()]), Framing::Fight),
        (Screen::Lobby, _) => {
            let seats: Vec<Option<FighterChoice>> = wifi.game.as_ref().map_or_else(Vec::new, |game| game.seats().iter().map(room_page::seat_choice).collect());
            (face_to_face(&seats), Framing::Fight)
        }
        _ if !is_loaded.0 => ([standing(menu.choices[0], Vec3::X * 0.8, 0.75), None, None, None], Framing::Title),
        _ => ([None; PLAYERS_MAXIMUM], Framing::Title),
    };
    if stage.orders != orders {
        stage.orders = orders;
    }
    view.framing = framing;
    let wanted_arena = match menu.screen {
        Screen::Choosing { .. } if is_last_step && menu.step(is_hosting(&wifi)) == Some(Step::Level) => menu.arena,
        Screen::Lobby => wifi.game.as_ref().map_or(menu.arena, |game| usize::from(game.arena()).min(ARENAS.len() - 1)),
        _ => arena.chosen,
    };
    if arena.chosen != wanted_arena {
        arena.chosen = wanted_arena;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_lies_before_or_after_the_others_for_the_blade() {
        assert!(PageKind::Home < PageKind::Story && PageKind::Setup < PageKind::Lineup && PageKind::Lineup < PageKind::Result);
    }

    #[test]
    fn systems_never_ask_for_the_same_thing_twice() {
        let mut world = World::new();
        IntoSystem::into_system(paint_pages).initialize(&mut world);
        IntoSystem::into_system(arrange_stage).initialize(&mut world);
        IntoSystem::into_system(crate::menus::read_keys).initialize(&mut world);
        IntoSystem::into_system(crate::menus::follow_news).initialize(&mut world);
        IntoSystem::into_system(crate::hud::draw_hud).initialize(&mut world);
        IntoSystem::into_system(crate::tags::draw_tags).initialize(&mut world);
    }
}
