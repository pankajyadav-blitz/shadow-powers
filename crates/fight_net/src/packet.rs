use crate::lobby::{BattleMode, ComputerFighter, Lobby, Person, Seat};
use crate::version::GameVersion;
use fight_core::{
    BotLevel, Buttons, FighterChoice, FighterName, MatchSetup, PLAYERS_MAXIMUM, PlayerInput, Weapon,
};
use std::net::{IpAddr, SocketAddr};

const MAGIC: [u8; 4] = *b"SHDW";
const CHECKSUM_BYTES: usize = 4;
const NAME_BYTES_MAXIMUM: usize = 32;
/// Questions are padded to this length, so that no answer to a stranger is longer than the question.
pub const QUESTION_BYTES: usize = 128;
pub const PACKET_BYTES_MAXIMUM: usize = 1200;
pub const FINISH_SEALED_BYTES_MAXIMUM: usize = 128;
pub const MEETING_ADDRESSES_MAXIMUM: usize = 6;
pub const INPUTS_PER_STREAM_MAXIMUM: usize = 64;

/// Everything that is sent before two computers share a key. Whoever listens can read it.
#[derive(Clone, Debug, PartialEq)]
pub enum Greeting {
    Announcement(Announcement),
    Knock,
    Hello(Hello),
    Reply(Reply),
    Finish {
        connection: u64,
        sealed: Vec<u8>,
    },
    Refused {
        attempt: u64,
        reason: Refusal,
    },
    /// Only ever stands in encrypted notices.
    Meeting(Meeting),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Announcement {
    pub host_key: u64,
    pub host_name: String,
    pub is_open: bool,
    pub people: u8,
    pub seats: u8,
    pub needs_word: bool,
    pub cookie: Cookie,
}

pub type Cookie = [u8; 16];
pub type Opening = [u8; 48];
pub type SealedReply = [u8; 96];

#[derive(Clone, Debug, PartialEq)]
pub struct Hello {
    pub attempt: u64,
    pub cookie: Cookie,
    pub opening: Opening,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub attempt: u64,
    pub connection: u64,
    pub sealed: SealedReply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    IsFull,
    WrongTeamWord,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    pub sender: u64,
    pub addresses: Vec<SocketAddr>,
    pub announcement: Option<Announcement>,
}

/// What a guest tells about itself once nobody else can read it.
#[derive(Clone, Debug, PartialEq)]
pub struct Introduction {
    pub joiner_key: u64,
    pub name: String,
    pub choice: FighterChoice,
}

/// Everything that is sent encrypted between two linked computers.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Welcome { person: u32, lobby: LobbyMessage },
    Lobby(LobbyMessage),
    Request(RequestMessage),
    Start(StartMessage),
    Play(PlayMessage),
    Leave,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LobbyMessage {
    pub revision: u32,
    pub lobby: Box<Lobby>,
    pub ping: PingStamp,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RequestMessage {
    pub revision: u32,
    pub latest_match: u32,
    pub choice: FighterChoice,
    pub is_ready: bool,
    pub wish: SeatWish,
    pub ping: PingStamp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeatWish {
    pub number: u32,
    pub seat: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StartMessage {
    pub match_number: u32,
    pub setup: MatchSetup,
    pub arena: u8,
    pub local_player: u8,
    pub names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayMessage {
    pub match_number: u32,
    pub streams: Vec<InputStream>,
    pub received_until: Vec<u32>,
    pub is_finished: bool,
    pub current_tick: u32,
    pub ticks_ahead: i16,
    pub centiticks_ahead_of_slowest: i16,
    pub checksum: Option<(u32, u64)>,
    pub ping: PingStamp,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InputStream {
    pub player: u8,
    pub first_tick: u32,
    pub inputs: Vec<PlayerInput>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PingStamp {
    pub sent_at_ms: u32,
    pub echoed_ms: Option<u32>,
}

#[derive(Debug, PartialEq)]
pub enum Received<'a> {
    Foreign,
    OtherVersion {
        version: GameVersion,
        is_hello: bool,
    },
    Greeting(Greeting),
    Sealed(SealedPacket<'a>),
}

#[derive(Debug, PartialEq)]
pub struct SealedPacket<'a> {
    pub connection: u64,
    pub counter: u64,
    pub header: &'a [u8],
    pub sealed: &'a [u8],
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, number: u8) {
        self.0.push(number);
    }

    fn bool(&mut self, is_true: bool) {
        self.u8(u8::from(is_true));
    }

    fn u16(&mut self, number: u16) {
        self.0.extend(number.to_le_bytes());
    }

    fn u32(&mut self, number: u32) {
        self.0.extend(number.to_le_bytes());
    }

    fn u64(&mut self, number: u64) {
        self.0.extend(number.to_le_bytes());
    }

    fn name(&mut self, name: &str) {
        let name = shortened_name(name);
        self.u8(name.len() as u8);
        self.0.extend(name.as_bytes());
    }

    fn choice(&mut self, choice: FighterChoice) {
        self.u8(choice.fighter as u8);
        self.u8(choice.weapon as u8);
        self.u16(choice.allowed_health_percent() as u16);
    }

    fn address(&mut self, address: SocketAddr) {
        self.bool(address.is_ipv6());
        match address.ip() {
            IpAddr::V4(ip) => self.0.extend(ip.octets()),
            IpAddr::V6(ip) => self.0.extend(ip.octets()),
        }
        self.u16(address.port());
    }

    fn announcement(&mut self, announcement: &Announcement) {
        self.u64(announcement.host_key);
        self.name(&announcement.host_name);
        self.bool(announcement.is_open);
        self.u8(announcement.people);
        self.u8(announcement.seats);
        self.bool(announcement.needs_word);
        self.0.extend(announcement.cookie);
    }

    fn meeting(&mut self, meeting: &Meeting) {
        self.u64(meeting.sender);
        let addresses = &meeting.addresses;
        let count = addresses.len().min(MEETING_ADDRESSES_MAXIMUM);
        self.u8(count as u8);
        for address in &addresses[..count] {
            self.address(*address);
        }
        self.bool(meeting.announcement.is_some());
        if let Some(announcement) = &meeting.announcement {
            self.announcement(announcement);
        }
    }

    fn ping(&mut self, ping: PingStamp) {
        self.u32(ping.sent_at_ms);
        self.bool(ping.echoed_ms.is_some());
        self.u32(ping.echoed_ms.unwrap_or(0));
    }

    fn person(&mut self, person: &Person) {
        self.u32(person.number);
        self.name(&person.name);
        self.choice(person.choice);
        self.bool(person.is_ready);
        self.bool(person.ping_ms.is_some());
        self.u32(person.ping_ms.unwrap_or(0));
    }

    fn lobby(&mut self, message: &LobbyMessage) {
        self.u32(message.revision);
        self.u8(match message.lobby.mode {
            BattleMode::Duel => 0,
            BattleMode::Teams => 1,
        });
        self.u8(message.lobby.arena);
        for seat in &message.lobby.seats {
            self.u8(seat.computer.level as u8);
            self.choice(seat.computer.choice);
            self.bool(seat.person.is_some());
            if let Some(person) = &seat.person {
                self.person(person);
            }
        }
        self.ping(message.ping);
    }

    fn request(&mut self, request: &RequestMessage) {
        self.u32(request.revision);
        self.u32(request.latest_match);
        self.choice(request.choice);
        self.bool(request.is_ready);
        self.u32(request.wish.number);
        self.u8(request.wish.seat);
        self.ping(request.ping);
    }

    fn start(&mut self, start: &StartMessage) {
        self.u32(start.match_number);
        self.u8(start.setup.choices.len() as u8);
        for (choice, name) in start.setup.choices.iter().zip(&start.names) {
            self.choice(*choice);
            self.name(name);
        }
        self.u64(start.setup.seed);
        self.u8(start.arena);
        self.u8(start.local_player);
    }

    fn play(&mut self, play: &PlayMessage) {
        self.u32(play.match_number);
        self.u8(play.streams.len() as u8);
        for stream in &play.streams {
            self.u8(stream.player);
            self.u32(stream.first_tick);
            self.u8(stream.inputs.len() as u8);
            for input in &stream.inputs {
                self.u16(input.held.bits());
                self.u16(input.pressed_since_last_tick.bits());
            }
        }
        self.u8(play.received_until.len() as u8);
        for received_until in &play.received_until {
            self.u32(*received_until);
        }
        self.bool(play.is_finished);
        self.u32(play.current_tick);
        self.u16(play.ticks_ahead as u16);
        self.u16(play.centiticks_ahead_of_slowest as u16);
        self.bool(play.checksum.is_some());
        let (tick, checksum) = play.checksum.unwrap_or_default();
        self.u32(tick);
        self.u64(checksum);
        self.ping(play.ping);
    }
}

pub fn shortened_name(name: &str) -> &str {
    let mut length = name.len().min(NAME_BYTES_MAXIMUM);
    while !name.is_char_boundary(length) {
        length -= 1;
    }
    &name[..length]
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn array<const COUNT: usize>(&mut self) -> Option<[u8; COUNT]> {
        self.bytes(COUNT)?.try_into().ok()
    }

    fn u8(&mut self) -> Option<u8> {
        self.array::<1>().map(|[byte]| byte)
    }

    fn bool(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn name(&mut self) -> Option<String> {
        let length = usize::from(self.u8()?);
        if length > NAME_BYTES_MAXIMUM {
            return None;
        }
        let name = str::from_utf8(self.bytes(length)?).ok()?;
        (!name.contains(char::is_control)).then(|| name.to_owned())
    }

    fn address(&mut self) -> Option<SocketAddr> {
        let ip = if self.bool()? {
            IpAddr::from(self.array::<16>()?)
        } else {
            IpAddr::from(self.array::<4>()?)
        };
        Some(SocketAddr::new(ip, self.u16()?))
    }

    fn announcement(&mut self) -> Option<Announcement> {
        Some(Announcement {
            host_key: self.u64()?,
            host_name: self.name()?,
            is_open: self.bool()?,
            people: self.u8()?,
            seats: self.u8()?,
            needs_word: self.bool()?,
            cookie: self.array()?,
        })
    }

    fn meeting(&mut self) -> Option<Meeting> {
        let sender = self.u64()?;
        let addresses = self.several(MEETING_ADDRESSES_MAXIMUM, Reader::address)?;
        let announcement = if self.bool()? {
            Some(self.announcement()?)
        } else {
            None
        };
        Some(Meeting {
            sender,
            addresses,
            announcement,
        })
    }

    fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }

    fn choice(&mut self) -> Option<FighterChoice> {
        let fighter = *FighterName::ALL.get(usize::from(self.u8()?))?;
        let weapon = *Weapon::ALL.get(usize::from(self.u8()?))?;
        let health_percent = i32::from(self.u16()?);
        let choice = FighterChoice {
            fighter,
            weapon,
            health_percent,
        };
        (choice.allowed_health_percent() == health_percent).then_some(choice)
    }

    fn ping(&mut self) -> Option<PingStamp> {
        let sent_at_ms = self.u32()?;
        let has_echo = self.bool()?;
        let echoed_ms = self.u32()?;
        Some(PingStamp {
            sent_at_ms,
            echoed_ms: has_echo.then_some(echoed_ms),
        })
    }

    fn several<T>(
        &mut self,
        count_maximum: usize,
        read_one: impl Fn(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        let count = usize::from(self.u8()?);
        if count > count_maximum {
            return None;
        }
        (0..count).map(|_| read_one(self)).collect()
    }

    fn person(&mut self) -> Option<Person> {
        let number = self.u32()?;
        let name = self.name()?;
        let choice = self.choice()?;
        let is_ready = self.bool()?;
        let has_ping = self.bool()?;
        let ping_ms = self.u32()?;
        Some(Person {
            number,
            name,
            choice,
            is_ready,
            ping_ms: has_ping.then_some(ping_ms),
        })
    }

    fn seat(&mut self) -> Option<Seat> {
        let computer = ComputerFighter {
            level: *BotLevel::ALL.get(usize::from(self.u8()?))?,
            choice: self.choice()?,
        };
        let is_taken = self.bool()?;
        let person = if is_taken { Some(self.person()?) } else { None };
        Some(Seat { person, computer })
    }

    fn lobby(&mut self) -> Option<LobbyMessage> {
        Some(LobbyMessage {
            revision: self.u32()?,
            lobby: Box::new(Lobby {
                mode: match self.u8()? {
                    0 => BattleMode::Duel,
                    1 => BattleMode::Teams,
                    _ => return None,
                },
                arena: self.u8()?,
                seats: [self.seat()?, self.seat()?, self.seat()?, self.seat()?],
            }),
            ping: self.ping()?,
        })
    }

    fn request(&mut self) -> Option<RequestMessage> {
        Some(RequestMessage {
            revision: self.u32()?,
            latest_match: self.u32()?,
            choice: self.choice()?,
            is_ready: self.bool()?,
            wish: SeatWish {
                number: self.u32()?,
                seat: self.u8()?,
            },
            ping: self.ping()?,
        })
    }

    fn start(&mut self) -> Option<StartMessage> {
        let match_number = self.u32()?;
        let fighters = self.several(PLAYERS_MAXIMUM, |reader| {
            Some((reader.choice()?, reader.name()?))
        })?;
        let (choices, names): (Vec<FighterChoice>, Vec<String>) = fighters.into_iter().unzip();
        let start = StartMessage {
            match_number,
            setup: MatchSetup {
                choices,
                seed: self.u64()?,
            },
            arena: self.u8()?,
            local_player: self.u8()?,
            names,
        };
        let player_count = start.setup.choices.len();
        (player_count >= 2 && usize::from(start.local_player) < player_count).then_some(start)
    }

    fn input(&mut self) -> Option<PlayerInput> {
        Some(PlayerInput {
            held: Buttons::from_bits(self.u16()?),
            pressed_since_last_tick: Buttons::from_bits(self.u16()?),
        })
    }

    fn play(&mut self) -> Option<PlayMessage> {
        let match_number = self.u32()?;
        let streams = self.several(PLAYERS_MAXIMUM, |reader| {
            Some(InputStream {
                player: reader.u8()?,
                first_tick: reader.u32()?,
                inputs: reader.several(INPUTS_PER_STREAM_MAXIMUM, Reader::input)?,
            })
        })?;
        let received_until = self.several(PLAYERS_MAXIMUM, Reader::u32)?;
        let is_finished = self.bool()?;
        let current_tick = self.u32()?;
        let ticks_ahead = self.u16()? as i16;
        let centiticks_ahead_of_slowest = self.u16()? as i16;
        let has_checksum = self.bool()?;
        let checksum = (self.u32()?, self.u64()?);
        Some(PlayMessage {
            match_number,
            streams,
            received_until,
            is_finished,
            current_tick,
            ticks_ahead,
            centiticks_ahead_of_slowest,
            checksum: has_checksum.then_some(checksum),
            ping: self.ping()?,
        })
    }
}

/// Older and newer versions answer this kind with their own version, whatever follows.
const HELLO_KIND: u8 = 1;
const SEALED_KIND: u8 = 5;
const KNOCK: u8 = 0;
const ASKS_TO_JOIN: u8 = 1;

pub fn encode(greeting: &Greeting) -> Vec<u8> {
    encode_as(GameVersion::current(), greeting)
}

fn header(version: GameVersion, kind: u8) -> Writer {
    let mut writer = Writer(MAGIC.to_vec());
    writer.u16(version.protocol);
    writer.u32(version.rules_fingerprint);
    writer.u8(kind);
    writer
}

fn encode_as(version: GameVersion, greeting: &Greeting) -> Vec<u8> {
    let kind = match greeting {
        Greeting::Announcement(_) => 0,
        Greeting::Knock | Greeting::Hello(_) => HELLO_KIND,
        Greeting::Reply(_) => 2,
        Greeting::Refused { .. } => 3,
        Greeting::Finish { .. } => 4,
        Greeting::Meeting(_) => 6,
    };
    let mut writer = header(version, kind);
    match greeting {
        Greeting::Announcement(announcement) => writer.announcement(announcement),
        Greeting::Knock => writer.u8(KNOCK),
        Greeting::Hello(hello) => {
            writer.u8(ASKS_TO_JOIN);
            writer.u64(hello.attempt);
            writer.0.extend(hello.cookie);
            writer.0.extend(hello.opening);
        }
        Greeting::Reply(reply) => {
            writer.u64(reply.attempt);
            writer.u64(reply.connection);
            writer.0.extend(reply.sealed);
        }
        Greeting::Refused { attempt, reason } => {
            writer.u64(*attempt);
            writer.u8(match reason {
                Refusal::IsFull => 0,
                Refusal::WrongTeamWord => 1,
            });
        }
        Greeting::Finish { connection, sealed } => {
            writer.u64(*connection);
            writer.0.extend(sealed);
        }
        Greeting::Meeting(meeting) => writer.meeting(meeting),
    }
    if kind == HELLO_KIND {
        writer.0.resize(QUESTION_BYTES - CHECKSUM_BYTES, 0);
    }
    let checksum = checksum_of(&writer.0);
    writer.u32(checksum);
    writer.0
}

pub fn sealed_header(connection: u64, counter: u64) -> Vec<u8> {
    let mut writer = header(GameVersion::current(), SEALED_KIND);
    writer.u64(connection);
    writer.u64(counter);
    writer.0
}

pub fn encode_introduction(introduction: &Introduction) -> Vec<u8> {
    let mut writer = Writer(Vec::new());
    writer.u64(introduction.joiner_key);
    writer.name(&introduction.name);
    writer.choice(introduction.choice);
    writer.0
}

pub fn decode_introduction(bytes: &[u8]) -> Option<Introduction> {
    let mut reader = Reader(bytes);
    let introduction = Introduction {
        joiner_key: reader.u64()?,
        name: reader.name()?,
        choice: reader.choice()?,
    };
    reader.0.is_empty().then_some(introduction)
}

pub fn encode_message(message: &Message) -> Vec<u8> {
    let mut writer = Writer(Vec::new());
    match message {
        Message::Welcome { person, lobby } => {
            writer.u8(0);
            writer.u32(*person);
            writer.lobby(lobby);
        }
        Message::Lobby(lobby) => {
            writer.u8(1);
            writer.lobby(lobby);
        }
        Message::Request(request) => {
            writer.u8(2);
            writer.request(request);
        }
        Message::Start(start) => {
            writer.u8(3);
            writer.start(start);
        }
        Message::Play(play) => {
            writer.u8(4);
            writer.play(play);
        }
        Message::Leave => writer.u8(5),
    }
    writer.0
}

pub fn decode_message(bytes: &[u8]) -> Option<Message> {
    let mut reader = Reader(bytes);
    let message = match reader.u8()? {
        0 => Message::Welcome {
            person: reader.u32()?,
            lobby: reader.lobby()?,
        },
        1 => Message::Lobby(reader.lobby()?),
        2 => Message::Request(reader.request()?),
        3 => Message::Start(reader.start()?),
        4 => Message::Play(reader.play()?),
        5 => Message::Leave,
        _ => return None,
    };
    reader.0.is_empty().then_some(message)
}

pub fn decode(bytes: &[u8]) -> Received<'_> {
    if bytes.len() > PACKET_BYTES_MAXIMUM {
        return Received::Foreign;
    }
    read_sealed(bytes)
        .or_else(|| read_greeting(bytes))
        .unwrap_or(Received::Foreign)
}

fn read_header(reader: &mut Reader) -> Option<(GameVersion, u8)> {
    if reader.array()? != MAGIC {
        return None;
    }
    let version = GameVersion {
        protocol: reader.u16()?,
        rules_fingerprint: reader.u32()?,
    };
    Some((version, reader.u8()?))
}

fn read_sealed(bytes: &[u8]) -> Option<Received<'_>> {
    let mut reader = Reader(bytes);
    if read_header(&mut reader)? != (GameVersion::current(), SEALED_KIND) {
        return None;
    }
    let connection = reader.u64()?;
    let counter = reader.u64()?;
    let sealed = reader.rest();
    Some(Received::Sealed(SealedPacket {
        connection,
        counter,
        header: &bytes[..bytes.len() - sealed.len()],
        sealed,
    }))
}

fn read_greeting(bytes: &[u8]) -> Option<Received<'_>> {
    let (checked, checksum) = bytes.split_last_chunk::<CHECKSUM_BYTES>()?;
    if u32::from_le_bytes(*checksum) != checksum_of(checked) {
        return None;
    }
    let mut reader = Reader(checked);
    let (version, kind) = read_header(&mut reader)?;
    if version != GameVersion::current() {
        return Some(Received::OtherVersion {
            version,
            is_hello: kind == HELLO_KIND,
        });
    }
    if kind == HELLO_KIND && bytes.len() != QUESTION_BYTES {
        return None;
    }
    let greeting = match kind {
        0 => Greeting::Announcement(reader.announcement()?),
        HELLO_KIND => {
            let question = match reader.u8()? {
                KNOCK => Greeting::Knock,
                ASKS_TO_JOIN => Greeting::Hello(Hello {
                    attempt: reader.u64()?,
                    cookie: reader.array()?,
                    opening: reader.array()?,
                }),
                _ => return None,
            };
            reader.rest();
            question
        }
        2 => Greeting::Reply(Reply {
            attempt: reader.u64()?,
            connection: reader.u64()?,
            sealed: reader.array()?,
        }),
        3 => Greeting::Refused {
            attempt: reader.u64()?,
            reason: match reader.u8()? {
                0 => Refusal::IsFull,
                1 => Refusal::WrongTeamWord,
                _ => return None,
            },
        },
        4 => Greeting::Finish {
            connection: reader.u64()?,
            sealed: Some(reader.rest())
                .filter(|sealed| sealed.len() <= FINISH_SEALED_BYTES_MAXIMUM)?
                .to_vec(),
        },
        6 => Greeting::Meeting(reader.meeting()?),
        _ => return None,
    };
    reader.0.is_empty().then_some(Received::Greeting(greeting))
}

fn checksum_of(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5, |checksum: u32, byte| {
        (checksum ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fight_core::random::SeededRandom;

    fn strong_choice() -> FighterChoice {
        FighterChoice {
            fighter: FighterName::Kaal,
            weapon: Weapon::Greatsword,
            health_percent: 140,
        }
    }

    fn greetings() -> Vec<Greeting> {
        let announcement = Announcement {
            host_key: 5,
            host_name: "Pankaj".into(),
            is_open: true,
            people: 1,
            seats: 4,
            needs_word: true,
            cookie: [7; 16],
        };
        let meeting = Meeting {
            sender: 8,
            addresses: vec![
                SocketAddr::from(([192, 168, 1, 4], 27_800)),
                SocketAddr::from(([0x2001, 1, 0, 0, 0, 0, 0, 9], 27_801)),
            ],
            announcement: Some(announcement.clone()),
        };
        vec![
            Greeting::Announcement(announcement),
            Greeting::Knock,
            Greeting::Hello(Hello {
                attempt: 3,
                cookie: [1; 16],
                opening: [2; 48],
            }),
            Greeting::Reply(Reply {
                attempt: 3,
                connection: 9,
                sealed: [4; 96],
            }),
            Greeting::Finish {
                connection: 9,
                sealed: vec![5; 80],
            },
            Greeting::Refused {
                attempt: 3,
                reason: Refusal::WrongTeamWord,
            },
            Greeting::Meeting(meeting.clone()),
            Greeting::Meeting(Meeting {
                announcement: None,
                ..meeting
            }),
        ]
    }

    fn messages() -> Vec<Message> {
        let choice = strong_choice();
        let ping = PingStamp {
            sent_at_ms: 9,
            echoed_ms: Some(4),
        };
        let mut lobby = Lobby::hosted_by(
            Person {
                number: 0,
                name: "Pankaj".into(),
                choice,
                is_ready: true,
                ping_ms: None,
            },
            BattleMode::Teams,
            4,
        );
        lobby.welcome(Person {
            number: 7,
            name: "दोस्त".into(),
            choice,
            is_ready: false,
            ping_ms: Some(12),
        });
        let lobby_message = LobbyMessage {
            revision: 1,
            lobby: Box::new(lobby),
            ping,
        };
        vec![
            Message::Welcome {
                person: 7,
                lobby: lobby_message.clone(),
            },
            Message::Lobby(lobby_message),
            Message::Request(RequestMessage {
                revision: 6,
                latest_match: 2,
                choice,
                is_ready: true,
                wish: SeatWish { number: 1, seat: 3 },
                ping,
            }),
            Message::Start(StartMessage {
                match_number: 2,
                setup: MatchSetup {
                    choices: vec![choice; 3],
                    seed: u64::MAX,
                },
                arena: 1,
                local_player: 2,
                names: vec!["Pankaj".into(), String::new(), "दोस्त".into()],
            }),
            Message::Play(PlayMessage {
                match_number: 2,
                streams: vec![InputStream {
                    player: 3,
                    first_tick: 70,
                    inputs: vec![
                        PlayerInput::holding(Buttons::LEFT),
                        PlayerInput::tapping(Buttons::TARGET),
                    ],
                }],
                received_until: vec![66, 70, 0, 72],
                is_finished: false,
                current_tick: 72,
                ticks_ahead: -3,
                centiticks_ahead_of_slowest: 250,
                checksum: Some((60, 12345)),
                ping,
            }),
            Message::Leave,
        ]
    }

    #[test]
    fn the_largest_packets_fit_into_one_network_frame() {
        let name = "x".repeat(NAME_BYTES_MAXIMUM);
        let mut messages = messages();
        for message in &mut messages {
            match message {
                Message::Play(play) => {
                    play.streams = vec![
                        InputStream {
                            player: 0,
                            first_tick: 0,
                            inputs: vec![PlayerInput::NONE; INPUTS_PER_STREAM_MAXIMUM],
                        };
                        PLAYERS_MAXIMUM
                    ];
                }
                Message::Lobby(message) | Message::Welcome { lobby: message, .. } => {
                    for (number, seat) in message.lobby.seats.iter_mut().enumerate() {
                        seat.person = Some(Person {
                            number: number as u32,
                            name: name.clone(),
                            choice: seat.computer.choice,
                            is_ready: true,
                            ping_ms: Some(1),
                        });
                    }
                }
                Message::Start(start) => {
                    start.setup.choices = vec![start.setup.choices[0]; PLAYERS_MAXIMUM];
                    start.names = vec![name.clone(); PLAYERS_MAXIMUM];
                }
                _ => {}
            }
            let sealed = encode_message(message).len() + 16 + sealed_header(1, 1).len();
            assert!(sealed <= PACKET_BYTES_MAXIMUM, "{sealed}");
        }
    }

    #[test]
    fn a_start_without_a_valid_seat_is_ignored() {
        for (player_count, local_player) in [(0, 0), (1, 0), (2, 2), (4, 4)] {
            let choice = FighterChoice::new(FighterName::Leo, Weapon::Fists);
            let start = Message::Start(StartMessage {
                match_number: 1,
                setup: MatchSetup {
                    choices: vec![choice; player_count],
                    seed: 1,
                },
                arena: 1,
                local_player,
                names: vec![String::new(); player_count],
            });
            assert_eq!(decode_message(&encode_message(&start)), None);
        }
    }

    #[test]
    fn everything_survives_the_wire() {
        for message in messages() {
            assert_eq!(decode_message(&encode_message(&message)), Some(message));
        }
        for greeting in greetings() {
            assert_eq!(decode(&encode(&greeting)), Received::Greeting(greeting));
        }
    }

    #[test]
    fn no_answer_to_a_stranger_is_longer_than_the_question() {
        let long_name = "x".repeat(99);
        for mut greeting in greetings() {
            match &mut greeting {
                Greeting::Announcement(announcement) => {
                    announcement.host_name.clone_from(&long_name);
                }
                Greeting::Meeting(_) => continue,
                _ => {}
            }
            let length = encode(&greeting).len();
            assert!(length <= QUESTION_BYTES, "{length}");
        }
        assert_eq!(encode(&Greeting::Knock).len(), QUESTION_BYTES);
    }

    #[test]
    fn long_names_are_cut_at_a_character_and_odd_ones_refused() {
        let introduce = |name: &str| {
            decode_introduction(&encode_introduction(&Introduction {
                joiner_key: 1,
                name: name.into(),
                choice: FighterChoice::new(FighterName::Leo, Weapon::Fists),
            }))
        };
        let name = introduce(&"दो".repeat(20)).unwrap().name;
        assert!(name.len() <= NAME_BYTES_MAXIMUM && !name.is_empty());
        assert_eq!(introduce("two\nlines"), None);
    }

    #[test]
    fn damaged_and_cut_greetings_are_ignored() {
        let mut random = SeededRandom::new(8);
        for greeting in greetings() {
            let bytes = encode(&greeting);
            for length in 0..bytes.len() {
                assert_eq!(decode(&bytes[..length]), Received::Foreign);
            }
            for index in 0..bytes.len() {
                let mut damaged = bytes.clone();
                damaged[index] ^= 1 << random.between(0, 7);
                assert!(!matches!(decode(&damaged), Received::Greeting(_)));
            }
        }
    }

    fn mutate(bytes: &mut Vec<u8>, random: &mut SeededRandom) {
        for _ in 0..random.between(1, 6) {
            let index = random.between(0, bytes.len() as i32) as usize;
            match random.between(0, 4) {
                0 => bytes.truncate(index),
                1 => bytes.insert(index, random.next_u64() as u8),
                2 => bytes.extend_from_within(index..),
                3 if index < bytes.len() => {
                    bytes[index] = [0, 1, 127, 255][random.between(0, 3) as usize];
                }
                _ if index < bytes.len() => bytes[index] ^= 1 << random.between(0, 7),
                _ => {}
            }
        }
    }

    #[test]
    fn no_parser_falls_over_any_bytes() {
        let mut random = SeededRandom::new(77);
        let introduction = encode_introduction(&Introduction {
            joiner_key: 1,
            name: "Pankaj".into(),
            choice: strong_choice(),
        });
        let sealed = [sealed_header(7, 9), vec![3; 60]].concat();
        let mut understood = 0;
        for _ in 0..300_000 {
            let mut noise: Vec<u8> = (0..random.between(0, 90))
                .map(|_| random.next_u64() as u8)
                .collect();
            assert_eq!(decode(&noise), Received::Foreign);
            noise.insert(0, random.between(0, 5) as u8);
            decode_message(&noise);
            decode_introduction(&noise);
        }
        for _ in 0..40_000 {
            for message in messages() {
                let mut bytes = encode_message(&message);
                mutate(&mut bytes, &mut random);
                if let Some(message) = decode_message(&bytes) {
                    understood += 1;
                    assert!(encode_message(&message).len() <= PACKET_BYTES_MAXIMUM);
                }
            }
            for greeting in greetings() {
                let mut bytes = encode(&greeting);
                bytes.truncate(bytes.len() - CHECKSUM_BYTES);
                mutate(&mut bytes, &mut random);
                let checksum = checksum_of(&bytes);
                bytes.extend(checksum.to_le_bytes());
                understood += i32::from(matches!(decode(&bytes), Received::Greeting(_)));
            }
            for known in [&introduction, &sealed] {
                let mut bytes = known.clone();
                mutate(&mut bytes, &mut random);
                decode_introduction(&bytes);
                decode(&bytes);
            }
        }
        assert!(
            understood > 1000,
            "the changes have to reach deep into the parsers"
        );
    }

    #[test]
    fn another_version_is_recognised() {
        let version = GameVersion {
            protocol: 99,
            rules_fingerprint: 1,
        };
        for greeting in greetings() {
            let is_hello = matches!(greeting, Greeting::Hello(_) | Greeting::Knock);
            assert_eq!(
                decode(&encode_as(version, &greeting)),
                Received::OtherVersion { version, is_hello }
            );
        }
    }
}
