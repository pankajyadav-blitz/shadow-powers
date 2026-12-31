use crate::discovery::{DISCOVERY_PORT, GAME_PORT, HostAnnouncer};
use crate::event_ledger::FightUpdate;
use crate::packet::{LobbyMessage, Message, PingStamp, PlayMessage, Received, decode, encode};
use crate::rollback::RollbackSession;
use crate::socket::{PacketSocket, UdpPacketSocket};
use crate::version::GameVersion;
use fight_core::random::SeededRandom;
use fight_core::units::TICKS_PER_SECOND;
use fight_core::{FighterChoice, Match, MatchSetup, PlayerInput};
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

const HELLO_INTERVAL: Duration = Duration::from_millis(100);
const JOIN_GIVEN_UP_AFTER: Duration = Duration::from_millis(4000);
const LOBBY_INTERVAL: Duration = Duration::from_millis(100);
const START_INTERVAL: Duration = Duration::from_millis(40);
const PLAY_INTERVAL: Duration = Duration::from_millis(15);
const STALLED_AFTER: Duration = Duration::from_millis(500);
const LOST_AFTER: Duration = Duration::from_millis(3000);
const PACKETS_READ_PER_POLL: usize = 512;
const FAREWELLS_SENT: usize = 3;
const HOST_PLAYER: usize = 0;
const JOINING_PLAYER: usize = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerProfile {
    pub name: String,
    pub choice: FighterChoice,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LobbyPlayer {
    pub name: String,
    pub choice: Option<FighterChoice>,
    pub is_ready: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetStage {
    Joining,
    WaitingForPlayer,
    Lobby,
    Playing,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinFailure {
    HostNotFound,
    HostIsFull,
    OtherVersion {
        ours: GameVersion,
        theirs: GameVersion,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum NetEvent {
    PlayerJoined {
        name: String,
    },
    LobbyChanged,
    MatchStarted {
        setup: MatchSetup,
        arena: u8,
        local_player: usize,
    },
    MatchFinished {
        winner: usize,
    },
    ConnectionStalled,
    ConnectionResumed,
    PlayerLeft,
    PlayerLost,
    JoinFailed(JoinFailure),
    Desynchronized {
        tick: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceOutcome {
    Advanced,
    WaitingForPeer,
    NotPlaying,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetStatus {
    pub ping_ms: Option<u32>,
    pub ticks_ahead: f32,
    pub is_waiting_for_peer: bool,
    pub is_stalled: bool,
    pub rollback_count: u32,
    pub deepest_rollback_ticks: u32,
}

struct Peer {
    address: SocketAddr,
    connection: u64,
    joiner_key: u64,
    name: String,
    lobby: Option<LobbyMessage>,
    last_heard: Duration,
    latest_ping_stamp: Option<(u32, Duration)>,
    ping_ms: Option<f32>,
    is_stalled: bool,
}

struct Joining {
    host: SocketAddr,
    joiner_key: u64,
    began: Option<Duration>,
    last_hello: Option<Duration>,
}

struct Round {
    match_number: u32,
    setup: MatchSetup,
    arena: u8,
    session: RollbackSession,
    has_heard_play: bool,
    is_finish_reported: bool,
    is_desync_reported: bool,
    newest_peer_tick: u32,
    ticks_ahead: f32,
    peer_wants_reply: bool,
}

pub struct NetGame<S: PacketSocket> {
    socket: S,
    announcer: Option<HostAnnouncer>,
    is_host: bool,
    stage: NetStage,
    profile: PlayerProfile,
    is_ready: bool,
    arena: u8,
    lobby_revision: u32,
    match_number: u32,
    joining: Option<Joining>,
    peer: Option<Peer>,
    round: Option<Round>,
    is_waiting_for_peer: bool,
    events: Vec<NetEvent>,
    random: SeededRandom,
    last_lobby_sent: Option<Duration>,
    last_start_sent: Option<Duration>,
    last_play_sent: Option<Duration>,
}

impl NetGame<UdpPacketSocket> {
    pub fn host_on_wifi(profile: PlayerProfile, arena: u8) -> io::Result<Self> {
        let socket = UdpPacketSocket::open(GAME_PORT).or_else(|_| UdpPacketSocket::open(0))?;
        Self::host_and_announce(socket, profile, arena, DISCOVERY_PORT)
    }

    pub fn host_and_announce(
        socket: UdpPacketSocket,
        profile: PlayerProfile,
        arena: u8,
        discovery_port: u16,
    ) -> io::Result<Self> {
        let announcer = HostAnnouncer::new(
            random_seed(),
            profile.name.clone(),
            socket.port()?,
            discovery_port,
        )?;
        let mut net_game = Self::host(socket, profile, arena, random_seed());
        net_game.announcer = Some(announcer);
        Ok(net_game)
    }

    pub fn join_on_wifi(host: SocketAddr, profile: PlayerProfile) -> io::Result<Self> {
        Ok(Self::join(
            UdpPacketSocket::open(0)?,
            host,
            profile,
            random_seed(),
        ))
    }
}

impl<S: PacketSocket> NetGame<S> {
    pub fn host(socket: S, profile: PlayerProfile, arena: u8, seed: u64) -> Self {
        Self::new(
            socket,
            true,
            NetStage::WaitingForPlayer,
            profile,
            arena,
            seed,
        )
    }

    pub fn join(socket: S, host: SocketAddr, profile: PlayerProfile, seed: u64) -> Self {
        let mut net_game = Self::new(socket, false, NetStage::Joining, profile, 0, seed);
        let joiner_key = net_game.random.next_u64();
        net_game.joining = Some(Joining {
            host,
            joiner_key,
            began: None,
            last_hello: None,
        });
        net_game
    }

    fn new(
        socket: S,
        is_host: bool,
        stage: NetStage,
        profile: PlayerProfile,
        arena: u8,
        seed: u64,
    ) -> Self {
        Self {
            socket,
            announcer: None,
            is_host,
            stage,
            profile,
            is_ready: false,
            arena,
            lobby_revision: 1,
            match_number: 1,
            joining: None,
            peer: None,
            round: None,
            is_waiting_for_peer: false,
            events: Vec::new(),
            random: SeededRandom::new(seed),
            last_lobby_sent: None,
            last_start_sent: None,
            last_play_sent: None,
        }
    }

    pub fn stage(&self) -> NetStage {
        self.stage
    }

    pub fn local_player(&self) -> usize {
        if self.is_host {
            HOST_PLAYER
        } else {
            JOINING_PLAYER
        }
    }

    pub fn announced_port(&self) -> Option<u16> {
        self.announcer.as_ref().map(|announcer| announcer.game_port())
    }

    pub fn arena(&self) -> u8 {
        self.arena
    }

    pub fn me(&self) -> LobbyPlayer {
        LobbyPlayer {
            name: self.profile.name.clone(),
            choice: Some(self.profile.choice),
            is_ready: self.is_ready,
        }
    }

    pub fn peer(&self) -> Option<LobbyPlayer> {
        self.peer.as_ref().map(|peer| LobbyPlayer {
            name: peer.name.clone(),
            choice: peer.lobby.as_ref().map(|lobby| lobby.choice),
            is_ready: peer
                .lobby
                .as_ref()
                .is_some_and(|lobby| lobby.is_ready && lobby.match_number == self.match_number),
        })
    }

    pub fn current_match(&self) -> Option<&Match> {
        self.round.as_ref().map(|round| round.session.current())
    }

    pub fn confirmed_winner(&self) -> Option<usize> {
        self.round
            .as_ref()
            .and_then(|round| round.session.confirmed_winner())
    }

    pub fn latest_checksum(&self) -> Option<(u32, u64)> {
        self.round
            .as_ref()
            .and_then(|round| round.session.latest_checksum())
    }

    pub fn status(&self) -> NetStatus {
        NetStatus {
            ping_ms: self
                .peer
                .as_ref()
                .and_then(|peer| peer.ping_ms)
                .map(|ping_ms| ping_ms.round() as u32),
            ticks_ahead: self.round.as_ref().map_or(0.0, |round| round.ticks_ahead),
            is_waiting_for_peer: self.is_waiting_for_peer,
            is_stalled: self.peer.as_ref().is_some_and(|peer| peer.is_stalled),
            rollback_count: self
                .round
                .as_ref()
                .map_or(0, |round| round.session.rollback_count()),
            deepest_rollback_ticks: self
                .round
                .as_ref()
                .map_or(0, |round| round.session.deepest_rollback_ticks()),
        }
    }

    pub fn tick_length(&self) -> Duration {
        const SLOWDOWN_PER_TICK_AHEAD: f32 = 0.01;
        const SLOWDOWN_MAXIMUM: f32 = 0.03;
        let ticks_ahead = if self.stage == NetStage::Playing {
            self.round.as_ref().map_or(0.0, |round| round.ticks_ahead)
        } else {
            0.0
        };
        let slowdown = ((ticks_ahead - 0.5) * SLOWDOWN_PER_TICK_AHEAD).clamp(0.0, SLOWDOWN_MAXIMUM);
        Duration::from_secs_f32((1.0 + slowdown) / TICKS_PER_SECOND as f32)
    }

    pub fn set_choice(&mut self, choice: FighterChoice) {
        if self.profile.choice != choice {
            self.profile.choice = choice;
            self.is_ready = false;
            self.publish_lobby();
        }
    }

    pub fn set_arena(&mut self, arena: u8) {
        if self.is_host && self.arena != arena {
            self.arena = arena;
            self.publish_lobby();
        }
    }

    pub fn set_ready(&mut self, is_ready: bool) {
        if self.is_ready != is_ready {
            self.is_ready = is_ready;
            self.publish_lobby();
        }
    }

    pub fn return_to_lobby(&mut self) {
        if self.stage == NetStage::Playing && self.confirmed_winner().is_some() {
            self.stage = NetStage::Lobby;
            self.match_number += 1;
            self.is_ready = false;
            self.publish_lobby();
        }
    }

    pub fn leave(&mut self, now: Duration) {
        for _ in 0..FAREWELLS_SENT {
            self.send_play(now);
            self.send_to_peer(&Message::Leave);
        }
        self.peer = None;
        self.stage = NetStage::Closed;
    }

    pub fn take_fight_updates(&mut self) -> Vec<FightUpdate> {
        self.round
            .as_mut()
            .map(|round| round.session.take_updates())
            .unwrap_or_default()
    }

    pub fn poll(&mut self, now: Duration) -> Vec<NetEvent> {
        if self.stage == NetStage::Closed {
            return std::mem::take(&mut self.events);
        }
        for _ in 0..PACKETS_READ_PER_POLL {
            let Some((from, bytes)) = self.socket.receive() else {
                break;
            };
            self.read_packet(now, from, &bytes);
        }
        self.watch_connection(now);
        self.keep_joining(now);
        self.start_when_both_ready(now);
        self.send_regular_packets(now);
        self.report_round_progress();
        if let Some(announcer) = &mut self.announcer
            && self.stage != NetStage::Closed
        {
            announcer.announce(now, self.peer.is_none());
        }
        std::mem::take(&mut self.events)
    }

    pub fn advance(&mut self, now: Duration, input: PlayerInput) -> AdvanceOutcome {
        self.is_waiting_for_peer = false;
        let Some(round) = self
            .round
            .as_mut()
            .filter(|_| self.stage == NetStage::Playing && self.peer.is_some())
        else {
            return AdvanceOutcome::NotPlaying;
        };
        if !round.session.advance(input) {
            self.is_waiting_for_peer = true;
            return AdvanceOutcome::WaitingForPeer;
        }
        self.send_play(now);
        self.report_round_progress();
        AdvanceOutcome::Advanced
    }

    fn read_packet(&mut self, now: Duration, from: SocketAddr, bytes: &[u8]) {
        match decode(bytes) {
            Received::Foreign => {}
            Received::OtherVersion { version, is_hello } => {
                if self.is_host && is_hello {
                    self.socket
                        .send(from, &encode(0, &Message::Refused { joiner_key: 0 }));
                } else if self
                    .joining
                    .as_ref()
                    .is_some_and(|joining| joining.host == from)
                {
                    self.fail_to_join(JoinFailure::OtherVersion {
                        ours: GameVersion::current(),
                        theirs: version,
                    });
                }
            }
            Received::Packet {
                message: Message::Hello { joiner_key, name },
                ..
            } if self.is_host => self.greet(now, from, joiner_key, name),
            Received::Packet {
                connection,
                message: Message::Welcome { joiner_key, name },
            } => self.accept_welcome(now, from, connection, joiner_key, name),
            Received::Packet {
                message: Message::Refused { joiner_key },
                ..
            } => {
                if self
                    .joining
                    .as_ref()
                    .is_some_and(|joining| joining.host == from && joining.joiner_key == joiner_key)
                {
                    self.fail_to_join(JoinFailure::HostIsFull);
                }
            }
            Received::Packet {
                connection,
                message,
            } => {
                if self
                    .peer
                    .as_ref()
                    .is_some_and(|peer| peer.address == from && peer.connection == connection)
                {
                    self.read_peer_message(now, message);
                }
            }
        }
    }

    fn greet(&mut self, now: Duration, from: SocketAddr, joiner_key: u64, name: String) {
        let is_known = self
            .peer
            .as_ref()
            .is_some_and(|peer| peer.address == from && peer.joiner_key == joiner_key);
        if self.peer.is_some() && !is_known {
            self.socket
                .send(from, &encode(0, &Message::Refused { joiner_key }));
            return;
        }
        if is_known && let Some(peer) = &mut self.peer {
            peer.last_heard = now;
        } else {
            let connection = self.random.next_u64() | 1;
            self.meet_peer(now, from, connection, joiner_key, name);
        }
        self.send_to_peer(&Message::Welcome {
            joiner_key,
            name: self.profile.name.clone(),
        });
    }

    fn accept_welcome(
        &mut self,
        now: Duration,
        from: SocketAddr,
        connection: u64,
        joiner_key: u64,
        name: String,
    ) {
        if self
            .joining
            .take_if(|joining| joining.host == from && joining.joiner_key == joiner_key)
            .is_some()
        {
            self.meet_peer(now, from, connection, joiner_key, name);
        }
    }

    fn meet_peer(
        &mut self,
        now: Duration,
        address: SocketAddr,
        connection: u64,
        joiner_key: u64,
        name: String,
    ) {
        self.events
            .push(NetEvent::PlayerJoined { name: name.clone() });
        self.peer = Some(Peer {
            address,
            connection,
            joiner_key,
            name,
            lobby: None,
            last_heard: now,
            latest_ping_stamp: None,
            ping_ms: None,
            is_stalled: false,
        });
        self.round = None;
        self.match_number = 1;
        self.is_ready = false;
        self.stage = NetStage::Lobby;
        self.publish_lobby();
    }

    fn fail_to_join(&mut self, failure: JoinFailure) {
        self.joining = None;
        self.stage = NetStage::Closed;
        self.events.push(NetEvent::JoinFailed(failure));
    }

    fn read_peer_message(&mut self, now: Duration, message: Message) {
        let Some(peer) = &mut self.peer else { return };
        peer.last_heard = now;
        if std::mem::take(&mut peer.is_stalled) {
            self.events.push(NetEvent::ConnectionResumed);
        }
        match message {
            Message::Lobby(lobby) => {
                peer.note_ping(now, lobby.ping);
                self.read_lobby(lobby);
            }
            Message::Start {
                match_number,
                setup,
                arena,
            } => {
                if !self.is_host
                    && self.stage == NetStage::Lobby
                    && match_number == self.match_number
                {
                    self.arena = arena;
                    self.begin_match(setup);
                }
            }
            Message::Play(play) => {
                peer.note_ping(now, play.ping);
                self.read_play(play);
            }
            Message::Leave => self.lose_peer(NetEvent::PlayerLeft),
            _ => {}
        }
    }

    fn read_lobby(&mut self, lobby: LobbyMessage) {
        let Some(peer) = &mut self.peer else { return };
        if peer
            .lobby
            .as_ref()
            .is_some_and(|known| known.revision >= lobby.revision)
        {
            return;
        }
        if !self.is_host {
            self.arena = lobby.arena;
        }
        peer.lobby = Some(lobby);
        self.events.push(NetEvent::LobbyChanged);
    }

    fn read_play(&mut self, play: PlayMessage) {
        let Some(round) = self
            .round
            .as_mut()
            .filter(|round| round.match_number == play.match_number)
        else {
            return;
        };
        round.has_heard_play = true;
        round.peer_wants_reply |= !play.inputs.is_empty();
        round.session.note_peer_received(play.received_until);
        round.session.receive_inputs(play.first_tick, &play.inputs);
        if let Some((tick, checksum)) = play.checksum {
            round.session.receive_checksum(tick, checksum);
        }
        if play.current_tick > round.newest_peer_tick {
            round.newest_peer_tick = play.current_tick;
            let offset = (round.seen_ticks_ahead() as f32 - f32::from(play.ticks_ahead)) / 2.0;
            round.ticks_ahead += (offset - round.ticks_ahead) * 0.08;
        }
    }

    fn watch_connection(&mut self, now: Duration) {
        let Some(peer) = &mut self.peer else { return };
        let silence = now.saturating_sub(peer.last_heard);
        if silence >= LOST_AFTER {
            self.lose_peer(NetEvent::PlayerLost);
        } else if silence >= STALLED_AFTER && !peer.is_stalled {
            peer.is_stalled = true;
            self.events.push(NetEvent::ConnectionStalled);
        }
    }

    fn lose_peer(&mut self, event: NetEvent) {
        self.peer = None;
        self.is_ready = false;
        self.is_waiting_for_peer = false;
        self.stage = if self.is_host {
            NetStage::WaitingForPlayer
        } else {
            NetStage::Closed
        };
        self.events.push(event);
    }

    fn keep_joining(&mut self, now: Duration) {
        let Some(joining) = &mut self.joining else {
            return;
        };
        let began = *joining.began.get_or_insert(now);
        if now.saturating_sub(began) >= JOIN_GIVEN_UP_AFTER {
            return self.fail_to_join(JoinFailure::HostNotFound);
        }
        if is_due(joining.last_hello, now, HELLO_INTERVAL) {
            joining.last_hello = Some(now);
            self.socket.send(
                joining.host,
                &encode(
                    0,
                    &Message::Hello {
                        joiner_key: joining.joiner_key,
                        name: self.profile.name.clone(),
                    },
                ),
            );
        }
    }

    fn start_when_both_ready(&mut self, now: Duration) {
        if !self.is_host || self.stage != NetStage::Lobby || !self.is_ready {
            return;
        }
        let ready_choice = self
            .peer
            .as_ref()
            .and_then(|peer| peer.lobby.as_ref())
            .filter(|lobby| lobby.is_ready && lobby.match_number == self.match_number)
            .map(|lobby| lobby.choice);
        if let Some(peer_choice) = ready_choice {
            let setup = MatchSetup {
                choices: [self.profile.choice, peer_choice],
                seed: self.random.next_u64(),
            };
            self.begin_match(setup);
            self.send_start(now);
        }
    }

    fn begin_match(&mut self, setup: MatchSetup) {
        let local_player = self.local_player();
        self.round = Some(Round {
            match_number: self.match_number,
            setup,
            arena: self.arena,
            session: RollbackSession::new(&setup, local_player),
            has_heard_play: false,
            is_finish_reported: false,
            is_desync_reported: false,
            newest_peer_tick: 0,
            ticks_ahead: 0.0,
            peer_wants_reply: false,
        });
        self.stage = NetStage::Playing;
        self.events.push(NetEvent::MatchStarted {
            setup,
            arena: self.arena,
            local_player,
        });
    }

    fn report_round_progress(&mut self) {
        let Some(round) = &mut self.round else { return };
        if let Some(winner) = round.session.confirmed_winner()
            && !std::mem::replace(&mut round.is_finish_reported, true)
        {
            self.events.push(NetEvent::MatchFinished { winner });
        }
        if let Some(tick) = round.session.desynchronized_tick()
            && !std::mem::replace(&mut round.is_desync_reported, true)
        {
            self.events.push(NetEvent::Desynchronized { tick });
        }
    }

    fn send_regular_packets(&mut self, now: Duration) {
        if self.stage == NetStage::Lobby && is_due(self.last_lobby_sent, now, LOBBY_INTERVAL) {
            self.repeat_unanswered_welcome();
            self.send_lobby(now);
        }
        let Some(round) = &self.round else { return };
        if self.is_host
            && self.stage == NetStage::Playing
            && !round.has_heard_play
            && is_due(self.last_start_sent, now, START_INTERVAL)
        {
            self.send_start(now);
        }
        let Some(round) = &self.round else { return };
        let is_owed = self.stage == NetStage::Playing || round.peer_wants_reply;
        if is_owed && is_due(self.last_play_sent, now, PLAY_INTERVAL) {
            self.send_play(now);
        }
    }

    fn repeat_unanswered_welcome(&mut self) {
        if let Some(peer) = self
            .peer
            .as_ref()
            .filter(|peer| self.is_host && peer.lobby.is_none())
        {
            let joiner_key = peer.joiner_key;
            self.send_to_peer(&Message::Welcome {
                joiner_key,
                name: self.profile.name.clone(),
            });
        }
    }

    fn publish_lobby(&mut self) {
        self.lobby_revision += 1;
        self.last_lobby_sent = None;
    }

    fn send_lobby(&mut self, now: Duration) {
        self.last_lobby_sent = Some(now);
        let lobby = LobbyMessage {
            revision: self.lobby_revision,
            match_number: self.match_number,
            choice: self.profile.choice,
            is_ready: self.is_ready,
            arena: self.arena,
            ping: self.ping_stamp(now),
        };
        self.send_to_peer(&Message::Lobby(lobby));
    }

    fn send_start(&mut self, now: Duration) {
        self.last_start_sent = Some(now);
        if let Some(round) = &self.round {
            self.send_to_peer(&Message::Start {
                match_number: round.match_number,
                setup: round.setup,
                arena: round.arena,
            });
        }
    }

    fn send_play(&mut self, now: Duration) {
        let ping = self.ping_stamp(now);
        let Some(round) = &mut self.round else { return };
        self.last_play_sent = Some(now);
        round.peer_wants_reply = false;
        let (first_tick, inputs) = round.session.unreceived_inputs();
        let play = PlayMessage {
            match_number: round.match_number,
            first_tick,
            inputs: inputs.to_vec(),
            received_until: round.session.received_until(),
            current_tick: round.session.current().tick(),
            ticks_ahead: round
                .seen_ticks_ahead()
                .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            checksum: round.session.latest_checksum(),
            ping,
        };
        self.send_to_peer(&Message::Play(play));
    }

    fn ping_stamp(&self, now: Duration) -> PingStamp {
        let echoed_ms = self
            .peer
            .as_ref()
            .and_then(|peer| peer.latest_ping_stamp)
            .map(|(stamp_ms, received_at)| {
                stamp_ms.wrapping_add(now.saturating_sub(received_at).as_millis() as u32)
            });
        PingStamp {
            sent_at_ms: now.as_millis() as u32,
            echoed_ms,
        }
    }

    fn send_to_peer(&mut self, message: &Message) {
        if let Some(peer) = &self.peer {
            self.socket
                .send(peer.address, &encode(peer.connection, message));
        }
    }
}

impl Peer {
    fn note_ping(&mut self, now: Duration, ping: PingStamp) {
        if self
            .latest_ping_stamp
            .is_none_or(|(stamp_ms, _)| ping.sent_at_ms >= stamp_ms)
        {
            self.latest_ping_stamp = Some((ping.sent_at_ms, now));
        }
        if let Some(echoed_ms) = ping.echoed_ms {
            let measured_ms = (now.as_millis() as u32)
                .saturating_sub(echoed_ms)
                .min(LOST_AFTER.as_millis() as u32) as f32;
            self.ping_ms = Some(self.ping_ms.map_or(measured_ms, |ping_ms| {
                ping_ms + (measured_ms - ping_ms) * 0.1
            }));
        }
    }
}

impl Round {
    fn seen_ticks_ahead(&self) -> i32 {
        self.session.current().tick() as i32 - self.newest_peer_tick as i32
    }
}

pub fn random_seed() -> u64 {
    RandomState::new().hash_one("fight")
}

fn is_due(last: Option<Duration>, now: Duration, interval: Duration) -> bool {
    last.is_none_or(|last| now.saturating_sub(last) >= interval)
}
