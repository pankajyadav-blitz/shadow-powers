use crate::discovery::{DISCOVERY_PORT, GAME_PORT, HostAnnouncer};
use crate::event_ledger::FightUpdate;
use crate::link::{Link, MatchProgress};
use crate::lobby::{BattleMode, ComputerFighter, HOST_PERSON, Lobby, Occupant, Person};
use crate::packet::{
    Announcement, LobbyMessage, Message, PlayMessage, Received, RequestMessage, SeatWish,
    StartMessage, decode, encode, shortened_name,
};
use crate::rollback::RollbackSession;
use crate::socket::{PacketSocket, UdpPacketSocket};
use crate::version::GameVersion;
use fight_core::random::SeededRandom;
use fight_core::units::TICKS_PER_SECOND;
use fight_core::{Bot, BotLevel, FighterChoice, Match, MatchSetup, PlayerInput};
use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::net::{Ipv6Addr, SocketAddr};
use std::time::Duration;

const HELLO_INTERVAL: Duration = Duration::from_millis(100);
const JOIN_GIVEN_UP_AFTER: Duration = Duration::from_millis(4000);
/// The friend on the other Wi-Fi still has to type our code.
const FAR_JOIN_GIVEN_UP_AFTER: Duration = Duration::from_secs(300);
const KNOCK_INTERVAL: Duration = Duration::from_millis(250);
/// Means nothing to the game; it makes the own router let the answers of that friend in.
const KNOCK: &[u8] = b"knock knock";
const INVITED_FRIENDS_MAXIMUM: usize = 8;
const LOBBY_INTERVAL: Duration = Duration::from_millis(100);
const START_INTERVAL: Duration = Duration::from_millis(40);
const PLAY_INTERVAL: Duration = Duration::from_millis(15);
const STALLED_AFTER: Duration = Duration::from_millis(500);
const LOST_IN_FIGHT_AFTER: Duration = Duration::from_millis(3000);
/// A slow computer can stand still for seconds while it loads, and in the lobby nobody has to wait for it.
const LOST_IN_LOBBY_AFTER: Duration = Duration::from_millis(10_000);
const PACKETS_READ_PER_POLL: usize = 512;
const FAREWELLS_SENT: usize = 3;
const DEPARTED_JOINERS_KEPT: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerProfile {
    pub name: String,
    pub choice: FighterChoice,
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
        seat: usize,
        name: String,
    },
    LobbyChanged,
    MatchStarted {
        setup: MatchSetup,
        arena: u8,
        local_player: usize,
        names: Vec<String>,
    },
    MatchFinished {
        winner: usize,
    },
    ConnectionStalled,
    ConnectionResumed,
    PlayerLeft {
        seat: usize,
        name: String,
    },
    HostLeft,
    HostLost,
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

#[derive(Clone, Copy)]
enum Departure {
    Left,
    Lost,
}

struct Joining {
    host: SocketAddr,
    joiner_key: u64,
    began: Option<Duration>,
    last_hello: Option<Duration>,
}

enum Phase {
    Joining(Joining),
    InLobby,
    Playing,
    Closed,
}

struct Round {
    start: StartMessage,
    session: RollbackSession,
    is_finish_reported: bool,
    is_desync_reported: bool,
}

pub struct NetGame<S: PacketSocket> {
    socket: S,
    announcer: Option<HostAnnouncer>,
    host_key: u64,
    is_host: bool,
    phase: Phase,
    profile: PlayerProfile,
    is_ready: bool,
    wish: SeatWish,
    person: u32,
    newest_person: u32,
    lobby: Lobby,
    lobby_revision: u32,
    own_revision: u32,
    match_number: u32,
    links: Vec<Link>,
    departed_joiners: VecDeque<u64>,
    invited_friends: VecDeque<SocketAddr>,
    last_knock: Option<Duration>,
    round: Option<Round>,
    waiting_since: Option<Duration>,
    is_stalled: bool,
    events: Vec<NetEvent>,
    random: SeededRandom,
    last_lobby_sent: Option<Duration>,
    last_start_sent: Option<Duration>,
    last_play_sent: Option<Duration>,
}

impl NetGame<UdpPacketSocket> {
    pub fn host_on_wifi(
        profile: PlayerProfile,
        arena: u8,
        mode: BattleMode,
        far_address: Option<Ipv6Addr>,
    ) -> io::Result<Self> {
        let mut socket = UdpPacketSocket::open(GAME_PORT).or_else(|_| UdpPacketSocket::open(0))?;
        if let Some(far_address) = far_address {
            // Friends on the same Wi-Fi can still join without it.
            let _ = socket.reach_afar(far_address, GAME_PORT);
        }
        Self::host_and_announce(socket, profile, arena, mode, DISCOVERY_PORT)
    }

    pub fn host_and_announce(
        socket: UdpPacketSocket,
        profile: PlayerProfile,
        arena: u8,
        mode: BattleMode,
        discovery_port: u16,
    ) -> io::Result<Self> {
        let announcer = HostAnnouncer::new(socket.port()?, discovery_port)?;
        let mut net_game = Self::host(socket, profile, arena, mode, random_seed());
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

    /// The host has to invite our own far address, otherwise its router keeps us out.
    pub fn join_from_afar(
        host: SocketAddr,
        profile: PlayerProfile,
        own_address: Ipv6Addr,
    ) -> io::Result<Self> {
        let mut socket = UdpPacketSocket::open(0)?;
        socket.reach_afar(own_address, GAME_PORT)?;
        Ok(Self::join(socket, host, profile, random_seed()))
    }
}

impl<S: PacketSocket> NetGame<S> {
    pub fn host(socket: S, profile: PlayerProfile, arena: u8, mode: BattleMode, seed: u64) -> Self {
        let host = Person {
            number: HOST_PERSON,
            name: shortened_name(&profile.name).into(),
            choice: profile.choice,
            is_ready: false,
            ping_ms: None,
        };
        Self {
            is_host: true,
            phase: Phase::InLobby,
            lobby: Lobby::hosted_by(host, mode, arena),
            ..Self::new(socket, profile, seed)
        }
    }

    pub fn join(socket: S, host: SocketAddr, profile: PlayerProfile, seed: u64) -> Self {
        let mut net_game = Self::new(socket, profile, seed);
        net_game.phase = Phase::Joining(Joining {
            host,
            joiner_key: net_game.random.next_u64(),
            began: None,
            last_hello: None,
        });
        net_game
    }

    fn new(socket: S, profile: PlayerProfile, seed: u64) -> Self {
        let mut random = SeededRandom::new(seed);
        Self {
            socket,
            announcer: None,
            host_key: random.next_u64(),
            is_host: false,
            phase: Phase::Closed,
            profile,
            is_ready: false,
            wish: SeatWish::default(),
            person: HOST_PERSON,
            newest_person: HOST_PERSON,
            lobby: Lobby::new(BattleMode::Duel, 0),
            lobby_revision: 0,
            own_revision: 1,
            match_number: 0,
            links: Vec::new(),
            departed_joiners: VecDeque::new(),
            invited_friends: VecDeque::new(),
            last_knock: None,
            round: None,
            waiting_since: None,
            is_stalled: false,
            events: Vec::new(),
            random,
            last_lobby_sent: None,
            last_start_sent: None,
            last_play_sent: None,
        }
    }

    pub fn is_joining_from_afar(&self) -> bool {
        matches!(&self.phase, Phase::Joining(joining) if joining.host.is_ipv6())
    }

    pub fn stage(&self) -> NetStage {
        match self.phase {
            Phase::Joining(_) => NetStage::Joining,
            Phase::InLobby if self.links.is_empty() => NetStage::WaitingForPlayer,
            Phase::InLobby => NetStage::Lobby,
            Phase::Playing => NetStage::Playing,
            Phase::Closed => NetStage::Closed,
        }
    }

    pub fn is_host(&self) -> bool {
        self.is_host
    }

    pub fn mode(&self) -> BattleMode {
        self.lobby.mode
    }

    pub fn arena(&self) -> u8 {
        self.lobby.arena
    }

    pub fn local_player(&self) -> usize {
        match (&self.phase, &self.round) {
            (Phase::Playing, Some(round)) => usize::from(round.start.local_player),
            _ => self.lobby.seat_of(self.person).unwrap_or_default(),
        }
    }

    pub fn seats(&self) -> Vec<Occupant> {
        self.up_to_date_lobby().occupants()
    }

    pub(crate) fn announcement(&self) -> Announcement {
        Announcement {
            host_key: self.host_key,
            host_name: shortened_name(&self.profile.name).into(),
            game_port: self.announced_port().unwrap_or(GAME_PORT),
            is_open: self.lobby.has_free_seat(),
            people: self.lobby.people().count() as u8,
            seats: self.lobby.mode.seat_count() as u8,
        }
    }

    pub fn announced_port(&self) -> Option<u16> {
        self.announcer.as_ref().map(HostAnnouncer::game_port)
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
        let session = self.round.as_ref().map(|round| &round.session);
        NetStatus {
            ping_ms: self.links.iter().filter_map(Link::ping_ms).max(),
            ticks_ahead: self.ticks_ahead_of_slowest(),
            is_waiting_for_peer: self.waiting_since.is_some(),
            is_stalled: self.is_stalled,
            rollback_count: session.map_or(0, RollbackSession::rollback_count),
            deepest_rollback_ticks: session.map_or(0, RollbackSession::deepest_rollback_ticks),
        }
    }

    pub fn tick_length(&self) -> Duration {
        const SLOWDOWN_PER_TICK_AHEAD: f32 = 0.01;
        const SLOWDOWN_MAXIMUM: f32 = 0.05;
        let is_fighting = self.is_playing() && self.confirmed_winner().is_none();
        let ticks_ahead = if is_fighting {
            self.ticks_ahead_of_slowest()
        } else {
            0.0
        };
        let slowdown = ((ticks_ahead - 0.5) * SLOWDOWN_PER_TICK_AHEAD).clamp(0.0, SLOWDOWN_MAXIMUM);
        Duration::from_secs_f32((1.0 + slowdown) / TICKS_PER_SECOND as f32)
    }

    fn ticks_ahead_of_slowest(&self) -> f32 {
        self.links
            .iter()
            .filter_map(|link| link.progress.as_ref())
            .map(MatchProgress::ticks_ahead)
            .reduce(f32::max)
            .unwrap_or_default()
    }

    fn is_playing(&self) -> bool {
        matches!(self.phase, Phase::Playing)
    }

    fn is_in_lobby(&self) -> bool {
        matches!(self.phase, Phase::InLobby)
    }

    pub fn set_choice(&mut self, choice: FighterChoice) {
        if self.profile.choice != choice {
            self.profile.choice = choice;
            self.is_ready = false;
            self.publish();
        }
    }

    pub fn set_ready(&mut self, is_ready: bool) {
        if self.is_ready != is_ready && !self.is_playing() {
            self.is_ready = is_ready;
            self.publish();
        }
    }

    pub fn move_to_seat(&mut self, seat: usize) {
        if self.is_host {
            self.give_seat(HOST_PERSON, seat);
        } else if let Ok(seat) = u8::try_from(seat) {
            self.wish = SeatWish {
                number: self.wish.number + 1,
                seat,
            };
            self.publish();
        }
    }

    pub fn set_mode(&mut self, mode: BattleMode) {
        if self.is_host {
            self.change_lobby(|lobby| lobby.change_mode(mode));
        }
    }

    pub fn set_arena(&mut self, arena: u8) {
        if self.is_host {
            self.change_lobby(|lobby| lobby.arena = arena);
        }
    }

    pub fn set_computer(&mut self, seat: usize, level: BotLevel, choice: FighterChoice) {
        if self.is_host {
            self.change_lobby(|lobby| {
                if let Some(seat) = lobby.seats.get_mut(seat) {
                    seat.computer = ComputerFighter { level, choice };
                }
            });
        }
    }

    pub fn invite_from_afar(&mut self, friend: SocketAddr) {
        if self.is_host && !self.invited_friends.contains(&friend) {
            self.invited_friends.push_back(friend);
            if self.invited_friends.len() > INVITED_FRIENDS_MAXIMUM {
                self.invited_friends.pop_front();
            }
            self.last_knock = None;
        }
    }

    fn knock_at_invited_friends(&mut self, now: Duration) {
        if is_due(self.last_knock, now, KNOCK_INTERVAL) {
            self.last_knock = Some(now);
            for friend in &self.invited_friends {
                self.socket.send(*friend, KNOCK);
            }
        }
    }

    fn change_lobby(&mut self, change: impl FnOnce(&mut Lobby)) -> bool {
        let before = self.lobby.clone();
        change(&mut self.lobby);
        let is_changed = self.lobby != before;
        if is_changed {
            self.publish();
        }
        is_changed
    }

    fn give_seat(&mut self, person: u32, seat: usize) -> bool {
        if self.lobby.seat_of(person) == Some(seat) {
            return false;
        }
        let may_swap = self.is_in_lobby()
            && self.lobby.mode == BattleMode::Teams
            && self.up_to_date_lobby().has_unready_person(seat);
        self.change_lobby(|lobby| {
            if may_swap {
                lobby.swap_with_person(person, seat);
            } else {
                lobby.move_person(person, seat);
            }
        })
    }

    fn up_to_date_lobby(&self) -> Lobby {
        let mut lobby = self.lobby.clone();
        if let Some(me) = lobby.person_mut(self.person) {
            me.choice = self.profile.choice;
            me.is_ready = self.is_ready;
            me.ping_ms = None;
        }
        for link in &self.links {
            if let Some(person) = lobby.person_mut(link.person) {
                person.ping_ms = link.ping_ms();
            }
        }
        lobby
    }

    pub fn return_to_lobby(&mut self) {
        if self.is_playing() && self.confirmed_winner().is_some() {
            self.phase = Phase::InLobby;
            self.waiting_since = None;
            self.publish();
        }
    }

    pub fn leave(&mut self, now: Duration) {
        for _ in 0..FAREWELLS_SENT {
            self.send_play(now);
            self.send_to_all(&Message::Leave);
        }
        self.close();
    }

    fn close(&mut self) {
        self.links.clear();
        self.is_ready = false;
        self.waiting_since = None;
        self.is_stalled = false;
        self.phase = Phase::Closed;
    }

    pub fn take_fight_updates(&mut self) -> Vec<FightUpdate> {
        self.round
            .as_mut()
            .map(|round| round.session.take_updates())
            .unwrap_or_default()
    }

    pub fn poll(&mut self, now: Duration) -> Vec<NetEvent> {
        if matches!(self.phase, Phase::Closed) {
            return std::mem::take(&mut self.events);
        }
        for _ in 0..PACKETS_READ_PER_POLL {
            let Some((from, bytes)) = self.socket.receive() else {
                break;
            };
            self.read_packet(now, from, &bytes);
        }
        if let Some(round) = &mut self.round {
            round.session.apply_received_inputs();
        }
        self.part_with_silent_links(now);
        self.watch_for_stalls(now);
        self.keep_joining(now);
        self.knock_at_invited_friends(now);
        self.start_when_everybody_is_ready(now);
        self.send_regular_packets(now);
        self.report_round_progress();
        let announcement = self.announcement();
        if let Some(announcer) = &mut self.announcer {
            announcer.announce(now, announcement);
        }
        std::mem::take(&mut self.events)
    }

    pub fn advance(&mut self, now: Duration, input: PlayerInput) -> AdvanceOutcome {
        let Some(round) = self
            .round
            .as_mut()
            .filter(|_| matches!(self.phase, Phase::Playing))
        else {
            return AdvanceOutcome::NotPlaying;
        };
        if !round.session.advance(input) {
            self.waiting_since.get_or_insert(now);
            return AdvanceOutcome::WaitingForPeer;
        }
        self.waiting_since = None;
        self.send_play(now);
        self.report_round_progress();
        AdvanceOutcome::Advanced
    }

    fn read_packet(&mut self, now: Duration, from: SocketAddr, bytes: &[u8]) {
        let awaited_joiner_key = match &self.phase {
            Phase::Joining(joining) if joining.host == from => Some(joining.joiner_key),
            _ => None,
        };
        match decode(bytes) {
            Received::Foreign => {}
            Received::OtherVersion { version, is_hello } => {
                if self.is_host && is_hello {
                    self.refuse(from, 0);
                } else if awaited_joiner_key.is_some() {
                    self.fail_to_join(JoinFailure::OtherVersion {
                        ours: GameVersion::current(),
                        theirs: version,
                    });
                }
            }
            Received::Packet {
                connection,
                message,
            } => match message {
                Message::Hello {
                    joiner_key,
                    name,
                    choice,
                } => {
                    if self.is_host {
                        self.greet(now, from, joiner_key, PlayerProfile { name, choice });
                    }
                }
                Message::Welcome {
                    joiner_key,
                    person,
                    lobby,
                } => {
                    if awaited_joiner_key == Some(joiner_key) {
                        self.person = person;
                        self.links
                            .push(Link::new(from, connection, joiner_key, HOST_PERSON, now));
                        self.phase = Phase::InLobby;
                        self.read_lobby(lobby);
                        self.publish();
                    }
                }
                Message::Refused { joiner_key } => {
                    if awaited_joiner_key == Some(joiner_key) {
                        self.fail_to_join(JoinFailure::HostIsFull);
                    }
                }
                _ => {
                    let sender = self
                        .links
                        .iter()
                        .position(|link| link.address == from && link.connection == connection);
                    if let Some(index) = sender {
                        self.read_linked_message(now, index, message);
                    }
                }
            },
        }
    }

    fn refuse(&mut self, joiner: SocketAddr, joiner_key: u64) {
        self.socket
            .send(joiner, &encode(0, &Message::Refused { joiner_key }));
    }

    fn greet(&mut self, now: Duration, from: SocketAddr, joiner_key: u64, profile: PlayerProfile) {
        if let Some(link) = self
            .links
            .iter_mut()
            .find(|link| link.address == from && link.joiner_key == joiner_key)
        {
            link.last_heard = now;
            return;
        }
        // A hello that was overtaken by its own farewell must not take a seat again.
        if self.departed_joiners.contains(&joiner_key) {
            return;
        }
        let number = self.newest_person + 1;
        let Some(seat) = self.lobby.welcome(Person {
            number,
            name: profile.name.clone(),
            choice: profile.choice,
            is_ready: false,
            ping_ms: None,
        }) else {
            return self.refuse(from, joiner_key);
        };
        self.newest_person = number;
        let connection = self.random.next_u64() | 1;
        self.links
            .push(Link::new(from, connection, joiner_key, number, now));
        self.events.push(NetEvent::PlayerJoined {
            seat,
            name: profile.name,
        });
        self.events.push(NetEvent::LobbyChanged);
        self.publish();
    }

    fn fail_to_join(&mut self, failure: JoinFailure) {
        self.phase = Phase::Closed;
        self.events.push(NetEvent::JoinFailed(failure));
    }

    fn read_linked_message(&mut self, now: Duration, index: usize, message: Message) {
        let link = &mut self.links[index];
        link.last_heard = now;
        match message {
            Message::Lobby(lobby) if !self.is_host => {
                link.note_ping(now, lobby.ping);
                self.read_lobby(lobby);
            }
            Message::Request(request) if self.is_host => {
                link.note_ping(now, request.ping);
                self.read_request(index, request);
            }
            Message::Start(start) if !self.is_host => {
                if self.is_in_lobby() && start.match_number > self.match_number {
                    self.begin_match(start, Vec::new());
                }
            }
            Message::Play(play) => {
                link.note_ping(now, play.ping);
                if let (Some(round), Some(progress)) = (&mut self.round, &mut link.progress)
                    && round.start.match_number == play.match_number
                {
                    progress.read_play(&play, &mut round.session);
                }
            }
            Message::Leave => self.part_with(index, Departure::Left),
            _ => {}
        }
    }

    fn read_lobby(&mut self, message: LobbyMessage) {
        if message.revision < self.lobby_revision {
            return;
        }
        let before = std::mem::replace(&mut self.lobby, *message.lobby);
        if message.revision == self.lobby_revision {
            return;
        }
        self.lobby_revision = message.revision;
        for (seat, person) in before.people() {
            if self.lobby.seat_of(person.number).is_none() {
                self.events.push(NetEvent::PlayerLeft {
                    seat,
                    name: person.name.clone(),
                });
            }
        }
        for (seat, person) in self.lobby.people() {
            if person.number != self.person && before.seat_of(person.number).is_none() {
                self.events.push(NetEvent::PlayerJoined {
                    seat,
                    name: person.name.clone(),
                });
            }
        }
        self.events.push(NetEvent::LobbyChanged);
    }

    fn read_request(&mut self, index: usize, request: RequestMessage) {
        let link = &mut self.links[index];
        if request.revision <= link.newest_request {
            return;
        }
        link.newest_request = request.revision;
        let number = link.person;
        // Readiness for a match that has already begun says nothing about the next one.
        let is_ready = request.is_ready && request.latest_match == link.latest_match;
        let is_new_wish = request.wish.number > link.handled_wish;
        link.handled_wish = link.handled_wish.max(request.wish.number);
        let mut is_changed = self.change_lobby(|lobby| {
            if let Some(person) = lobby.person_mut(number) {
                person.choice = request.choice;
                person.is_ready = is_ready;
            }
        });
        if is_new_wish {
            is_changed |= self.give_seat(number, usize::from(request.wish.seat));
        }
        if is_changed {
            self.events.push(NetEvent::LobbyChanged);
        }
    }

    fn part_with_silent_links(&mut self, now: Duration) {
        let lost_after = if matches!(self.phase, Phase::Playing) {
            LOST_IN_FIGHT_AFTER
        } else {
            LOST_IN_LOBBY_AFTER
        };
        while let Some(index) = self
            .links
            .iter()
            .position(|link| link.silence(now) >= lost_after)
        {
            self.part_with(index, Departure::Lost);
        }
    }

    fn part_with(&mut self, index: usize, departure: Departure) {
        if !self.is_host {
            self.close();
            self.events.push(match departure {
                Departure::Left => NetEvent::HostLeft,
                Departure::Lost => NetEvent::HostLost,
            });
            return;
        }
        let link = self.links.remove(index);
        if self.departed_joiners.len() == DEPARTED_JOINERS_KEPT {
            self.departed_joiners.pop_front();
        }
        self.departed_joiners.push_back(link.joiner_key);
        if let (Some(round), Some(progress)) = (&mut self.round, link.progress) {
            for player in progress.players_heard {
                let bot = Bot::new(player, BotLevel::Hard, self.random.next_u64());
                round.session.let_computer_play(player, bot);
            }
        }
        if let Some((seat, person)) = self.lobby.say_goodbye(link.person) {
            self.events.push(NetEvent::PlayerLeft {
                seat,
                name: person.name,
            });
            self.events.push(NetEvent::LobbyChanged);
            self.publish();
        }
    }

    fn watch_for_stalls(&mut self, now: Duration) {
        // A guest is not told who is silent, but it notices that the fight stands still.
        let is_stalled = self
            .links
            .iter()
            .map(|link| link.silence(now))
            .chain(self.waiting_since.map(|since| now.saturating_sub(since)))
            .any(|silence| silence >= STALLED_AFTER);
        if std::mem::replace(&mut self.is_stalled, is_stalled) != is_stalled {
            self.events.push(if is_stalled {
                NetEvent::ConnectionStalled
            } else {
                NetEvent::ConnectionResumed
            });
        }
    }

    fn keep_joining(&mut self, now: Duration) {
        let Phase::Joining(joining) = &mut self.phase else {
            return;
        };
        let began = *joining.began.get_or_insert(now);
        let patience = if joining.host.is_ipv6() {
            FAR_JOIN_GIVEN_UP_AFTER
        } else {
            JOIN_GIVEN_UP_AFTER
        };
        if now.saturating_sub(began) >= patience {
            return self.fail_to_join(JoinFailure::HostNotFound);
        }
        if is_due(joining.last_hello, now, HELLO_INTERVAL) {
            joining.last_hello = Some(now);
            let hello = Message::Hello {
                joiner_key: joining.joiner_key,
                name: self.profile.name.clone(),
                choice: self.profile.choice,
            };
            self.socket.send(joining.host, &encode(0, &hello));
        }
    }

    fn start_when_everybody_is_ready(&mut self, now: Duration) {
        if !self.is_host || !self.is_in_lobby() || !self.is_ready {
            return;
        }
        let lobby = self.up_to_date_lobby();
        if !lobby.is_everybody_ready() {
            return;
        }
        let start = StartMessage {
            match_number: self.match_number + 1,
            setup: MatchSetup {
                choices: lobby.fighter_choices(),
                seed: self.random.next_u64(),
            },
            arena: lobby.arena,
            local_player: self.local_player() as u8,
            names: lobby.names(),
        };
        let computers = lobby
            .open_seats()
            .iter()
            .enumerate()
            .filter(|(_, seat)| seat.person.is_none())
            .map(|(player, seat)| {
                let bot = Bot::new(player, seat.computer.level, self.random.next_u64());
                (player, bot)
            })
            .collect();
        self.begin_match(start, computers);
        for link in &mut self.links {
            link.latest_match = self.match_number;
            if let Some(person) = self.lobby.person_mut(link.person) {
                person.is_ready = false;
            }
        }
        self.publish();
        self.send_start(now);
    }

    fn begin_match(&mut self, start: StartMessage, computers: Vec<(usize, Bot)>) {
        let local_player = usize::from(start.local_player);
        let player_count = start.setup.choices.len();
        for link in &mut self.links {
            let players_heard = if self.is_host {
                self.lobby.seat_of(link.person).into_iter().collect()
            } else {
                (0..player_count)
                    .filter(|player| *player != local_player)
                    .collect()
            };
            link.progress = Some(MatchProgress::new(players_heard, player_count));
        }
        self.events.push(NetEvent::MatchStarted {
            setup: start.setup.clone(),
            arena: start.arena,
            local_player,
            names: start.names.clone(),
        });
        self.match_number = start.match_number;
        self.is_ready = false;
        self.waiting_since = None;
        self.phase = Phase::Playing;
        self.round = Some(Round {
            session: RollbackSession::new(&start.setup, local_player, computers),
            start,
            is_finish_reported: false,
            is_desync_reported: false,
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
        if is_due(self.last_lobby_sent, now, LOBBY_INTERVAL) {
            self.last_lobby_sent = Some(now);
            if self.is_host {
                self.send_lobby(now);
            } else {
                self.send_request(now);
            }
        }
        if self.is_host && self.is_playing() && is_due(self.last_start_sent, now, START_INTERVAL) {
            self.send_start(now);
        }
        let is_play_owed = self.is_playing()
            || self
                .links
                .iter()
                .filter_map(|link| link.progress.as_ref())
                .any(|progress| progress.is_reply_owed);
        if is_play_owed && is_due(self.last_play_sent, now, PLAY_INTERVAL) {
            self.send_play(now);
        }
    }

    fn publish(&mut self) {
        self.own_revision += 1;
        self.last_lobby_sent = None;
    }

    fn send_lobby(&mut self, now: Duration) {
        let lobby = Box::new(self.up_to_date_lobby());
        for link in &self.links {
            let message = LobbyMessage {
                revision: self.own_revision,
                lobby: lobby.clone(),
                ping: link.ping_stamp(now),
            };
            let has_answered = link.newest_request > 0;
            let message = if has_answered {
                Message::Lobby(message)
            } else {
                Message::Welcome {
                    joiner_key: link.joiner_key,
                    person: link.person,
                    lobby: message,
                }
            };
            link.send(&mut self.socket, &message);
        }
    }

    fn send_request(&mut self, now: Duration) {
        for link in &self.links {
            let request = RequestMessage {
                revision: self.own_revision,
                latest_match: self.match_number,
                choice: self.profile.choice,
                is_ready: self.is_ready,
                wish: self.wish,
                ping: link.ping_stamp(now),
            };
            link.send(&mut self.socket, &Message::Request(request));
        }
    }

    fn send_start(&mut self, now: Duration) {
        self.last_start_sent = Some(now);
        let Some(round) = &self.round else { return };
        for link in &self.links {
            let Some(progress) = &link.progress else {
                continue;
            };
            if let (false, [player]) = (progress.has_heard_play, &progress.players_heard[..]) {
                let start = StartMessage {
                    local_player: *player as u8,
                    ..round.start.clone()
                };
                link.send(&mut self.socket, &Message::Start(start));
            }
        }
    }

    fn send_play(&mut self, now: Duration) {
        let centiticks_ahead_of_slowest = if self.is_host {
            (self.ticks_ahead_of_slowest().max(0.0) * 100.0) as i16
        } else {
            0
        };
        let Some(round) = &self.round else { return };
        self.last_play_sent = Some(now);
        for link in &mut self.links {
            let Some(progress) = &mut link.progress else {
                continue;
            };
            progress.is_reply_owed = false;
            let play = PlayMessage {
                match_number: round.start.match_number,
                streams: progress.unreceived_streams(&round.session),
                received_until: round.session.all_received_until(),
                is_finished: round.session.confirmed_winner().is_some(),
                current_tick: round.session.current().tick(),
                ticks_ahead: progress.seen_ticks_ahead(&round.session),
                centiticks_ahead_of_slowest,
                checksum: round.session.latest_checksum(),
                ping: link.ping_stamp(now),
            };
            link.send(&mut self.socket, &Message::Play(play));
        }
    }

    fn send_to_all(&mut self, message: &Message) {
        for link in &self.links {
            link.send(&mut self.socket, message);
        }
    }
}

pub fn random_seed() -> u64 {
    RandomState::new().hash_one("fight")
}

fn is_due(last: Option<Duration>, now: Duration, interval: Duration) -> bool {
    last.is_none_or(|last| now.saturating_sub(last) >= interval)
}
