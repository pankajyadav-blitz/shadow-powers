use crate::arena::ArenaStage;
use crate::fighter_surfaces::Wardrobe;
use crate::warriors::WarriorLibrary;
use bevy::prelude::*;
use fight_core::{Bot, BotLevel, Buttons, FightEvent, FighterChoice, Match, MatchPhase, MatchSetup, PlayerInput, team_of};
use fight_net::{
    AdvanceOutcome, BattleMode, FightUpdate, FoundHost, GAME_PORT, GameVersion, HostFinder, HostRoute, InternetBoard, JoinFailure, JoinKey, MeetingPoint, NetEvent, NetGame,
    NetStage, Occupant, PlayerProfile, TEAM_WORD_LENGTH_MINIMUM, TeamSecret, UdpPacketSocket, meeting_addresses, own_far_address, random_seed,
};
use std::net::{Ipv6Addr, SocketAddr};
use std::time::Duration;

const LOCAL_TICK: Duration = Duration::from_nanos(16_666_667);
const TICKS_PER_FRAME_MAXIMUM: u32 = 5;

pub const FIGHT_KEYS: [(KeyCode, Buttons); 15] = [
    (KeyCode::KeyW, Buttons::FORWARD),
    (KeyCode::KeyS, Buttons::BACK),
    (KeyCode::KeyA, Buttons::LEFT),
    (KeyCode::KeyD, Buttons::RIGHT),
    (KeyCode::Space, Buttons::JUMP),
    (KeyCode::KeyC, Buttons::DUCK),
    (KeyCode::KeyO, Buttons::DODGE),
    (KeyCode::KeyQ, Buttons::BLOCK),
    (KeyCode::KeyE, Buttons::POWER),
    (KeyCode::KeyJ, Buttons::ATTACK),
    (KeyCode::KeyK, Buttons::KICK),
    (KeyCode::KeyL, Buttons::THROW),
    (KeyCode::KeyU, Buttons::TOOL),
    (KeyCode::KeyI, Buttons::PROTECT),
    (KeyCode::Tab, Buttons::TARGET),
];

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionSystems;

#[cfg_attr(feature = "rehearsal", derive(Clone))]
pub struct Session {
    pub before: Match,
    pub after: Match,
    pub share: f32,
    pub local_player: usize,
    /// What people call themselves; empty for computer fighters.
    pub names: Vec<String>,
    pub is_paused: bool,
    pub is_on_wifi: bool,
    pub winning_team: Option<usize>,
    bots: Vec<Option<Bot>>,
    leftover: Duration,
    pressed: Buttons,
}

impl Session {
    fn new(setup: &MatchSetup, local_player: usize, names: Vec<String>) -> Self {
        let opening = Match::new(setup);
        Self {
            before: opening.clone(),
            after: opening,
            share: 0.0,
            local_player,
            names,
            is_paused: false,
            is_on_wifi: false,
            winning_team: None,
            bots: setup.choices.iter().map(|_| None).collect(),
            leftover: Duration::ZERO,
            pressed: Buttons::NONE,
        }
    }

    pub fn is_won(&self) -> bool {
        self.winning_team == Some(team_of(self.local_player))
    }

    /// The camera follows a friend who still stands once the own fighter is beaten.
    pub fn watched_player(&self) -> usize {
        let fighters = self.after.fighters();
        if !fighters[self.local_player].is_defeated() {
            return self.local_player;
        }
        fighters
            .iter()
            .find(|fighter| team_of(fighter.player) == team_of(self.local_player) && !fighter.is_defeated())
            .map_or(self.local_player, |friend| friend.player)
    }

    fn inputs(&mut self, own_input: PlayerInput) -> Vec<PlayerInput> {
        self.bots
            .iter_mut()
            .map(|bot| bot.as_mut().map_or(own_input, |bot| bot.next_input(&self.after)))
            .collect()
    }

    pub fn advance_alone(&mut self, own_input: PlayerInput, moments: &mut Vec<FightEvent>) {
        let inputs = self.inputs(own_input);
        self.before = self.after.clone();
        self.after.advance(&inputs, moments);
        if let MatchPhase::MatchOver { winner } = self.after.phase() {
            self.winning_team = Some(winner);
        }
    }

    #[cfg(any(test, feature = "rehearsal"))]
    pub fn let_computer_play(&mut self, level: Option<BotLevel>, seed: u64) {
        self.bots[self.local_player] = level.map(|level| Bot::new(self.local_player, level, seed));
    }

    /// Fights on without drawing until something worth looking at happens.
    #[cfg(feature = "rehearsal")]
    pub fn skip_until(&mut self, is_wanted: impl Fn(&FightEvent) -> bool) -> Vec<FightEvent> {
        let mut moments = Vec::new();
        for _ in 0..60_000 {
            moments.clear();
            self.advance_alone(PlayerInput::NONE, &mut moments);
            if moments.iter().any(&is_wanted) {
                return moments;
            }
            if self.winning_team.is_some() {
                break;
            }
        }
        Vec::new()
    }

    /// Like `skip_until`, but stops a little earlier, so the way there can be seen.
    #[cfg(feature = "rehearsal")]
    pub fn skip_until_shortly_before(&mut self, is_wanted: impl Fn(&FightEvent) -> bool, lead_ticks: usize) -> bool {
        let mut recent = std::collections::VecDeque::from([self.clone()]);
        while self.winning_team.is_none() {
            let mut moments = Vec::new();
            self.advance_alone(PlayerInput::NONE, &mut moments);
            if moments.iter().any(&is_wanted) {
                *self = recent.pop_front().expect("the start is always there");
                return true;
            }
            recent.push_back(self.clone());
            if recent.len() > lead_ticks {
                recent.pop_front();
            }
        }
        false
    }
}

/// The running fight and what happened in it during this frame.
#[derive(Resource, Default)]
pub struct FightRoom {
    #[cfg(feature = "rehearsal")]
    pub skipped_moments: Vec<FightEvent>,
    pub session: Option<Session>,
    pub moments: Vec<FightEvent>,
    /// The fighters still stand in the line-up. With friends the other computers wait for this one.
    pub is_held: bool,
}

impl FightRoom {
    pub fn is_paused(&self) -> bool {
        self.session.as_ref().is_some_and(|session| session.is_paused)
    }

    /// The player takes the first place; computers of this level take all the others.
    pub fn start_against_computers(&mut self, choices: Vec<FighterChoice>, level: BotLevel) {
        let seed = random_seed();
        let mut session = Session::new(&MatchSetup { choices, seed }, 0, Vec::new());
        for (player, bot) in session.bots.iter_mut().enumerate().skip(1) {
            *bot = Some(Bot::new(player, level, seed ^ (0x5bd1 * player as u64)));
        }
        self.session = Some(session);
        self.moments.clear();
    }
}

pub type WifiGame = NetGame<UdpPacketSocket>;

#[derive(Default)]
pub enum WifiNews {
    #[default]
    Nothing,
    MatchStarted {
        arena: usize,
    },
    Closed(String),
}

/// Everything about playing with friends on the same Wi-Fi.
#[derive(Resource, Default)]
pub struct Wifi {
    pub game: Option<WifiGame>,
    pub finder: Option<HostFinder>,
    pub hosts: Vec<FoundHost>,
    pub news: WifiNews,
    pub farewell: Option<String>,
    pub is_stalled: bool,
    /// Where friends on another Wi-Fi reach this computer, if the provider allows it.
    pub far_address: Option<Ipv6Addr>,
    pub meeting_point: Option<MeetingPoint<InternetBoard>>,
    team_secret: Option<TeamSecret>,
}

impl Wifi {
    fn prepare(&mut self, team_word: &str) {
        self.meeting_point = None;
        self.finder = None;
        self.far_address = own_far_address();
        self.team_secret = is_team_word_complete(team_word).then(|| TeamSecret::from_word(team_word));
    }

    fn join_key(&self) -> Option<JoinKey> {
        self.team_secret.as_ref().map(TeamSecret::join_key)
    }

    fn meet_friends_with_the_word(&mut self, port: u16) {
        if let Some(secret) = &self.team_secret {
            #[cfg(not(feature = "rehearsal"))]
            let open_board = InternetBoard::open;
            #[cfg(feature = "rehearsal")]
            let open_board = crate::rehearsal::open_notice_board;
            self.meeting_point = Some(MeetingPoint::on_board(secret, meeting_addresses(self.far_address, port), open_board));
        }
    }

    pub fn host(&mut self, profile: PlayerProfile, arena: usize, mode: BattleMode, team_word: &str) -> Result<(), String> {
        self.prepare(team_word);
        let game = NetGame::host_on_wifi(profile, arena as u8, mode, self.far_address, self.join_key()).map_err(|error| format!("This computer does not let the game use the network. Close other copies of the game or restart the computer, then try again. ({error})"))?;
        self.meet_friends_with_the_word(game.port().unwrap_or(GAME_PORT));
        self.game = Some(game);
        Ok(())
    }

    pub fn join(&mut self, host: SocketAddr, profile: PlayerProfile) -> Result<(), String> {
        let listed = self.hosts.iter().find(|found| found.address == host);
        let route = listed.map_or_else(|| HostRoute::from(host), FoundHost::route);
        let game = NetGame::join_on_wifi(self.finder.take(), self.far_address, route, profile, self.join_key())
            .map_err(|error| format!("This computer does not let the game use the network. Close other copies of the game or restart the computer, then try again. ({error})"))?;
        self.game = Some(game);
        Ok(())
    }

    pub fn search(&mut self, team_word: &str) {
        self.prepare(team_word);
        self.finder = HostFinder::open(self.far_address).inspect_err(|error| warn!("the Wi-Fi cannot be searched: {error}")).ok();
        let port = self.finder.as_ref().and_then(|finder| finder.port().ok());
        self.meet_friends_with_the_word(port.unwrap_or(GAME_PORT));
    }

    pub fn leave(&mut self, now: Duration) {
        if let Some(mut game) = self.game.take() {
            game.leave(now);
        }
        self.finder = None;
        self.meeting_point = None;
        self.hosts.clear();
        self.is_stalled = false;
        self.farewell = None;
    }
}

pub fn plugin(app: &mut App) {
    // The version is worked out from a few played fights, once; doing it now keeps the lobby from stopping for a moment.
    std::thread::spawn(GameVersion::current);
    app.init_resource::<FightRoom>()
        .init_resource::<Wifi>()
        .add_systems(Update, (keep_wifi_alive, advance_fight).chain().in_set(SessionSystems));
}

pub fn is_team_word_complete(team_word: &str) -> bool {
    team_word.len() >= TEAM_WORD_LENGTH_MINIMUM
}

/// The one who opened the game starts it, but only when everybody else is there and ready.
pub fn whom_the_start_waits_for(game: &WifiGame) -> Option<String> {
    let seats = game.seats();
    let friends: Vec<(&String, bool)> = seats
        .iter()
        .filter_map(|seat| match seat {
            Occupant::Person {
                name, is_ready, is_host: false, ..
            } => Some((name, *is_ready)),
            _ => None,
        })
        .collect();
    if friends.is_empty() || seats.contains(&Occupant::Empty) {
        return Some("a friend to join".into());
    }
    friends.iter().find(|(_, is_ready)| !is_ready).map(|(name, _)| format!("{name} to be ready"))
}

fn why_joining_failed(failure: JoinFailure) -> String {
    match failure {
        JoinFailure::HostNotFound => "That game did not answer. Guest and office Wi-Fis often keep computers apart, and an older version of the game can stay silent too. A phone hotspot for everybody helps.".into(),
        JoinFailure::HostIsFull => "That game has no free place.".into(),
        JoinFailure::TeamWordNeeded => "That game is only for friends with the team word. Type the same Team word as your friend, then join again.".into(),
        JoinFailure::WrongTeamWord => "Your team word is not the one of that game. Type the same Team word as your friend, then join again.".into(),
        JoinFailure::OtherVersion { .. } => "Your friend has another version of the game. Install the newest one on every computer.".into(),
    }
}

fn keep_wifi_alive(time: Res<Time<Real>>, mut wifi: ResMut<Wifi>, mut room: ResMut<FightRoom>) {
    let now = time.elapsed();
    let wifi = &mut *wifi;
    if let Some(finder) = &mut wifi.finder {
        wifi.hosts = finder.poll(now).to_vec();
    }
    match (&mut wifi.meeting_point, &mut wifi.game) {
        (Some(meeting_point), Some(game)) if game.is_host() => meeting_point.host(now, game),
        (Some(meeting_point), Some(game)) if game.is_joining_from_afar() => meeting_point.keep_asking_to_join(now),
        (Some(meeting_point), None) => {
            if wifi.finder.is_none() {
                wifi.hosts.clear();
            }
            for far_host in meeting_point.search(now) {
                if let Some(finder) = &mut wifi.finder {
                    finder.also_ask(far_host);
                }
                if !wifi.hosts.iter().any(|host| host.is_same_game(far_host)) {
                    wifi.hosts.push(far_host.clone());
                }
            }
        }
        _ => {}
    }
    let Some(game) = &mut wifi.game else { return };
    if game.is_host() && game.stage() != NetStage::Playing && whom_the_start_waits_for(game).is_some() {
        game.set_ready(false);
    }
    let mut news = WifiNews::Nothing;
    let mut is_stalled = None;
    let mut farewell = None;
    for event in game.poll(now) {
        match event {
            NetEvent::MatchStarted {
                setup,
                arena,
                local_player,
                names,
            } => {
                let mut session = Session::new(&setup, local_player, names);
                session.is_on_wifi = true;
                room.session = Some(session);
                news = WifiNews::MatchStarted { arena: usize::from(arena) };
            }
            NetEvent::MatchFinished { winner } => {
                if let Some(session) = &mut room.session {
                    session.winning_team = Some(winner);
                }
            }
            NetEvent::ConnectionStalled => is_stalled = Some(true),
            NetEvent::ConnectionResumed => is_stalled = Some(false),
            NetEvent::PlayerLeft { name, .. } => farewell = Some(name),
            NetEvent::HostLeft => news = WifiNews::Closed("The friend who opened the game has left.".into()),
            NetEvent::HostLost => news = WifiNews::Closed("The connection to the friend who opened the game was lost.".into()),
            NetEvent::JoinFailed(failure) => news = WifiNews::Closed(why_joining_failed(failure)),
            NetEvent::Desynchronized { tick } => {
                error!("the two computers disagree about the fight at tick {tick}");
                news = WifiNews::Closed("The games no longer matched, so the fight was stopped.".into());
            }
            NetEvent::PlayerJoined { .. } | NetEvent::LobbyChanged => {}
        }
    }
    wifi.farewell = farewell.or(wifi.farewell.take());
    wifi.is_stalled = is_stalled.unwrap_or(wifi.is_stalled);
    if !matches!(news, WifiNews::Nothing) {
        if matches!(news, WifiNews::Closed(_)) {
            wifi.leave(now);
        }
        wifi.news = news;
    }
}

fn held_buttons(keys: &ButtonInput<KeyCode>) -> Buttons {
    FIGHT_KEYS
        .into_iter()
        .filter(|(key, _)| keys.pressed(*key))
        .fold(Buttons::NONE, |held, (_, button)| held | button)
}

fn advance_fight(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<AssetServer>,
    arena: Res<ArenaStage>,
    library: Res<WarriorLibrary>,
    wardrobe: Res<Wardrobe>,
    mut wifi: ResMut<Wifi>,
    mut room: ResMut<FightRoom>,
) {
    let room = &mut *room;
    room.moments.clear();
    #[cfg(feature = "rehearsal")]
    room.moments.append(&mut room.skipped_moments);
    let FightRoom { session, moments, is_held, .. } = room;
    let Some(session) = session else { return };
    for (key, button) in FIGHT_KEYS {
        if keys.just_pressed(key) {
            session.pressed |= button;
        }
    }
    let is_everything_visible = arena.is_ready() && library.is_ready(&assets) && wardrobe.is_ready();
    if session.is_paused || *is_held || (!session.is_on_wifi && !is_everything_visible) {
        session.pressed = Buttons::NONE;
        return;
    }
    let net_game = wifi.game.as_mut().filter(|game| game.stage() == NetStage::Playing);
    if session.is_on_wifi && net_game.is_none() {
        return;
    }
    let tick_length = net_game.as_ref().map_or(LOCAL_TICK, |game| game.tick_length());
    session.leftover = (session.leftover + time.delta()).min(tick_length * TICKS_PER_FRAME_MAXIMUM);
    let held = held_buttons(&keys);
    let mut net_game = net_game;
    while session.leftover >= tick_length {
        session.leftover -= tick_length;
        let mut input = PlayerInput::holding(held);
        input.pressed_since_last_tick = session.pressed;
        if !session.is_on_wifi {
            session.advance_alone(input, moments);
        } else if let Some(game) = &mut net_game {
            if game.advance(time.elapsed(), input) != AdvanceOutcome::Advanced {
                continue;
            }
            if let Some(current) = game.current_match() {
                session.before = std::mem::replace(&mut session.after, current.clone());
            }
        }
        session.pressed = Buttons::NONE;
    }
    session.share = session.leftover.as_secs_f32() / tick_length.as_secs_f32();
    if let Some(game) = net_game {
        for update in game.take_fight_updates() {
            if let FightUpdate::Happened { event, .. } = update {
                moments.push(event);
            }
        }
    }
}
