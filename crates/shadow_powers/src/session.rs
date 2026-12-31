use bevy::prelude::*;
use fight_core::{Bot, BotLevel, Buttons, FightEvent, FighterChoice, Match, MatchPhase, MatchSetup, PlayerInput};
use fight_net::{AdvanceOutcome, FightUpdate, FoundHost, HostFinder, JoinFailure, NetEvent, NetGame, NetStage, PlayerProfile, UdpPacketSocket, random_seed};
use std::net::SocketAddr;
use std::time::Duration;

const LOCAL_TICK: Duration = Duration::from_nanos(16_666_667);
const TICKS_PER_FRAME_MAXIMUM: u32 = 5;

pub const FIGHT_KEYS: [(KeyCode, Buttons); 9] = [
    (KeyCode::KeyA, Buttons::LEFT),
    (KeyCode::KeyD, Buttons::RIGHT),
    (KeyCode::KeyW, Buttons::JUMP),
    (KeyCode::KeyS, Buttons::DUCK),
    (KeyCode::KeyQ, Buttons::BLOCK),
    (KeyCode::KeyJ, Buttons::ATTACK),
    (KeyCode::KeyK, Buttons::KICK),
    (KeyCode::KeyE, Buttons::POWER),
    (KeyCode::KeyL, Buttons::THROW),
];

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionSystems;

pub struct Session {
    pub before: Match,
    pub after: Match,
    pub share: f32,
    pub local_player: usize,
    pub is_paused: bool,
    pub winner: Option<usize>,
    bot: Option<Bot>,
    #[cfg(feature = "rehearsal")]
    pub stand_in: Option<Bot>,
    leftover: Duration,
    pressed: Buttons,
}

impl Session {
    fn new(setup: &MatchSetup, local_player: usize, bot: Option<Bot>) -> Self {
        let opening = Match::new(setup);
        Self {
            before: opening.clone(),
            after: opening,
            share: 0.0,
            local_player,
            is_paused: false,
            winner: None,
            bot,
            #[cfg(feature = "rehearsal")]
            stand_in: None,
            leftover: Duration::ZERO,
            pressed: Buttons::NONE,
        }
    }

    /// Fights on without drawing until something worth looking at happens.
    #[cfg(feature = "rehearsal")]
    pub fn skip_until(&mut self, is_wanted: impl Fn(&FightEvent) -> bool) -> Vec<FightEvent> {
        let mut moments = Vec::new();
        for _ in 0..40_000 {
            let (Some(stand_in), Some(bot)) = (&mut self.stand_in, &mut self.bot) else { break };
            let inputs = [stand_in.next_input(&self.after), bot.next_input(&self.after)];
            self.before = self.after.clone();
            moments.clear();
            self.after.advance(inputs, &mut moments);
            if moments.iter().any(&is_wanted) {
                return moments;
            }
            if matches!(self.after.phase(), MatchPhase::MatchOver { .. }) {
                break;
            }
        }
        Vec::new()
    }

    pub fn is_against_bot(&self) -> bool {
        self.bot.is_some()
    }
}

/// The running fight and what happened in it during this frame.
#[derive(Resource, Default)]
pub struct FightRoom {
    #[cfg(feature = "rehearsal")]
    pub skipped_moments: Vec<FightEvent>,
    pub session: Option<Session>,
    pub moments: Vec<FightEvent>,
}

impl FightRoom {
    pub fn is_paused(&self) -> bool {
        self.session.as_ref().is_some_and(|session| session.is_paused)
    }

    pub fn start_against_bot(&mut self, mine: FighterChoice, theirs: FighterChoice, level: BotLevel) {
        let seed = random_seed();
        let setup = MatchSetup { choices: [mine, theirs], seed };
        self.session = Some(Session::new(&setup, 0, Some(Bot::new(1, level, seed ^ 0x5bd1))));
        self.moments.clear();
    }
}

#[derive(Default)]
pub enum WifiNews {
    #[default]
    Nothing,
    MatchStarted {
        choices: [FighterChoice; 2],
        arena: usize,
    },
    Closed(String),
}

/// Everything about playing with a friend on the same Wi-Fi.
#[derive(Resource, Default)]
pub struct Wifi {
    pub game: Option<NetGame<UdpPacketSocket>>,
    pub finder: Option<HostFinder>,
    pub hosts: Vec<FoundHost>,
    pub news: WifiNews,
    pub is_stalled: bool,
}

impl Wifi {
    pub fn host(&mut self, profile: PlayerProfile, arena: usize) -> Result<(), String> {
        let game = NetGame::host_on_wifi(profile, arena as u8).map_err(|error| format!("Could not open the game on this Wi-Fi: {error}"))?;
        self.game = Some(game);
        Ok(())
    }

    pub fn join(&mut self, host: SocketAddr, profile: PlayerProfile) -> Result<(), String> {
        let game = NetGame::join_on_wifi(host, profile).map_err(|error| format!("Could not use this Wi-Fi: {error}"))?;
        self.game = Some(game);
        self.finder = None;
        Ok(())
    }

    pub fn search(&mut self) -> Result<(), String> {
        self.finder = Some(HostFinder::open().map_err(|error| format!("Could not search this Wi-Fi: {error}"))?);
        Ok(())
    }

    pub fn leave(&mut self, now: Duration) {
        if let Some(mut game) = self.game.take() {
            game.leave(now);
        }
        self.finder = None;
        self.hosts.clear();
        self.is_stalled = false;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<FightRoom>()
        .init_resource::<Wifi>()
        .add_systems(Update, (keep_wifi_alive, advance_fight).chain().in_set(SessionSystems));
}

fn why_joining_failed(failure: JoinFailure) -> String {
    match failure {
        JoinFailure::HostNotFound => "That game did not answer. Check that both computers are on the same Wi-Fi and that the firewall allows the game.".into(),
        JoinFailure::HostIsFull => "That game already has two players.".into(),
        JoinFailure::OtherVersion { .. } => "Your friend has another version of the game. Download the same one on both computers.".into(),
    }
}

fn keep_wifi_alive(time: Res<Time<Real>>, mut wifi: ResMut<Wifi>, mut room: ResMut<FightRoom>) {
    let now = time.elapsed();
    if let Some(finder) = &mut wifi.finder {
        let hosts = finder.poll(now).to_vec();
        wifi.hosts = hosts;
    }
    let Some(game) = &mut wifi.game else { return };
    let mut news = WifiNews::Nothing;
    let mut is_stalled = None;
    for event in game.poll(now) {
        match event {
            NetEvent::MatchStarted { setup, arena, local_player } => {
                room.session = Some(Session::new(&setup, local_player, None));
                news = WifiNews::MatchStarted {
                    choices: setup.choices,
                    arena: usize::from(arena),
                };
            }
            NetEvent::MatchFinished { winner } => {
                if let Some(session) = &mut room.session {
                    session.winner = Some(winner);
                }
            }
            NetEvent::ConnectionStalled => is_stalled = Some(true),
            NetEvent::ConnectionResumed => is_stalled = Some(false),
            NetEvent::PlayerLeft => news = WifiNews::Closed("Your friend left the game.".into()),
            NetEvent::PlayerLost => news = WifiNews::Closed("The connection to your friend was lost.".into()),
            NetEvent::JoinFailed(failure) => news = WifiNews::Closed(why_joining_failed(failure)),
            NetEvent::Desynchronized { tick } => {
                error!("the two computers disagree about the fight at tick {tick}");
                news = WifiNews::Closed("The two games no longer matched, so the fight was stopped.".into());
            }
            NetEvent::PlayerJoined { .. } | NetEvent::LobbyChanged => {}
        }
    }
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

fn advance_fight(time: Res<Time<Real>>, keys: Res<ButtonInput<KeyCode>>, mut wifi: ResMut<Wifi>, mut room: ResMut<FightRoom>) {
    let room = &mut *room;
    room.moments.clear();
    #[cfg(feature = "rehearsal")]
    room.moments.append(&mut room.skipped_moments);
    let FightRoom { session, moments, .. } = room;
    let Some(session) = session else { return };
    for (key, button) in FIGHT_KEYS {
        if keys.just_pressed(key) {
            session.pressed |= button;
        }
    }
    if session.is_paused {
        session.pressed = Buttons::NONE;
        return;
    }
    let net_game = wifi.game.as_mut().filter(|game| game.stage() == NetStage::Playing);
    if session.bot.is_none() && net_game.is_none() {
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
        if let Some(bot) = &mut session.bot {
            let rival = bot.next_input(&session.after);
            #[cfg(feature = "rehearsal")]
            let input = session.stand_in.as_mut().map_or(input, |stand_in| stand_in.next_input(&session.after));
            session.before = session.after.clone();
            session.after.advance([input, rival], moments);
            if let MatchPhase::MatchOver { winner } = session.after.phase() {
                session.winner = Some(winner);
            }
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
