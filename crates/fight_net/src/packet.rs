use crate::lobby::{BattleMode, ComputerFighter, Lobby, Person, Seat};
use crate::version::GameVersion;
use fight_core::{
    BotLevel, Buttons, FighterChoice, FighterName, MatchSetup, PLAYERS_MAXIMUM, PlayerInput, Weapon,
};

const MAGIC: [u8; 4] = *b"SHDW";
const SEAL_BYTES: usize = 4;
const NAME_BYTES_MAXIMUM: usize = 32;
pub const INPUTS_PER_STREAM_MAXIMUM: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Announcement(Announcement),
    Hello {
        joiner_key: u64,
        name: String,
        choice: FighterChoice,
    },
    Welcome {
        joiner_key: u64,
        person: u32,
        lobby: LobbyMessage,
    },
    Refused {
        joiner_key: u64,
    },
    Lobby(LobbyMessage),
    Request(RequestMessage),
    Start(StartMessage),
    Play(PlayMessage),
    Leave,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Announcement {
    pub host_key: u64,
    pub host_name: String,
    pub game_port: u16,
    pub is_open: bool,
    pub people: u8,
    pub seats: u8,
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
pub enum Received {
    Foreign,
    OtherVersion {
        version: GameVersion,
        is_hello: bool,
    },
    Packet {
        connection: u64,
        message: Message,
    },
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
        String::from_utf8(self.bytes(length)?.to_vec()).ok()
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

const HELLO_KIND: u8 = 1;

pub fn encode(connection: u64, message: &Message) -> Vec<u8> {
    encode_as(GameVersion::current(), connection, message)
}

pub fn encode_as(version: GameVersion, connection: u64, message: &Message) -> Vec<u8> {
    let mut writer = Writer(MAGIC.to_vec());
    writer.u16(version.protocol);
    writer.u32(version.rules_fingerprint);
    writer.u8(match message {
        Message::Announcement(_) => 0,
        Message::Hello { .. } => HELLO_KIND,
        Message::Welcome { .. } => 2,
        Message::Refused { .. } => 3,
        Message::Lobby(_) => 4,
        Message::Start(_) => 5,
        Message::Play(_) => 6,
        Message::Leave => 7,
        Message::Request(_) => 8,
    });
    writer.u64(connection);
    match message {
        Message::Announcement(announcement) => {
            writer.u64(announcement.host_key);
            writer.name(&announcement.host_name);
            writer.u16(announcement.game_port);
            writer.bool(announcement.is_open);
            writer.u8(announcement.people);
            writer.u8(announcement.seats);
        }
        Message::Hello {
            joiner_key,
            name,
            choice,
        } => {
            writer.u64(*joiner_key);
            writer.name(name);
            writer.choice(*choice);
        }
        Message::Welcome {
            joiner_key,
            person,
            lobby,
        } => {
            writer.u64(*joiner_key);
            writer.u32(*person);
            writer.lobby(lobby);
        }
        Message::Refused { joiner_key } => writer.u64(*joiner_key),
        Message::Lobby(lobby) => writer.lobby(lobby),
        Message::Request(request) => writer.request(request),
        Message::Start(start) => writer.start(start),
        Message::Play(play) => writer.play(play),
        Message::Leave => {}
    }
    let seal = seal_of(&writer.0);
    writer.u32(seal);
    writer.0
}

pub fn decode(bytes: &[u8]) -> Received {
    read_packet(bytes).unwrap_or(Received::Foreign)
}

fn read_packet(bytes: &[u8]) -> Option<Received> {
    let (sealed, seal) = bytes.split_at_checked(bytes.len().checked_sub(SEAL_BYTES)?)?;
    let mut reader = Reader(sealed);
    if reader.array()? != MAGIC || Reader(seal).u32()? != seal_of(sealed) {
        return None;
    }
    let version = GameVersion {
        protocol: reader.u16()?,
        rules_fingerprint: reader.u32()?,
    };
    let kind = reader.u8()?;
    if version != GameVersion::current() {
        return Some(Received::OtherVersion {
            version,
            is_hello: kind == HELLO_KIND,
        });
    }
    let connection = reader.u64()?;
    let message = read_message(kind, &mut reader)?;
    reader.0.is_empty().then_some(Received::Packet {
        connection,
        message,
    })
}

fn read_message(kind: u8, reader: &mut Reader) -> Option<Message> {
    Some(match kind {
        0 => Message::Announcement(Announcement {
            host_key: reader.u64()?,
            host_name: reader.name()?,
            game_port: reader.u16()?,
            is_open: reader.bool()?,
            people: reader.u8()?,
            seats: reader.u8()?,
        }),
        HELLO_KIND => Message::Hello {
            joiner_key: reader.u64()?,
            name: reader.name()?,
            choice: reader.choice()?,
        },
        2 => Message::Welcome {
            joiner_key: reader.u64()?,
            person: reader.u32()?,
            lobby: reader.lobby()?,
        },
        3 => Message::Refused {
            joiner_key: reader.u64()?,
        },
        4 => Message::Lobby(reader.lobby()?),
        5 => Message::Start(reader.start()?),
        6 => Message::Play(reader.play()?),
        7 => Message::Leave,
        8 => Message::Request(reader.request()?),
        _ => return None,
    })
}

fn seal_of(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5, |seal: u32, byte| {
        (seal ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fight_core::random::SeededRandom;

    fn samples() -> Vec<Message> {
        let choice = FighterChoice {
            fighter: FighterName::Kaal,
            weapon: Weapon::Greatsword,
            health_percent: 140,
        };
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
            Message::Announcement(Announcement {
                host_key: 5,
                host_name: "Pankaj".into(),
                game_port: 27800,
                is_open: true,
                people: 1,
                seats: 4,
            }),
            Message::Hello {
                joiner_key: 3,
                name: "दोस्त".into(),
                choice,
            },
            Message::Welcome {
                joiner_key: 3,
                person: 7,
                lobby: lobby_message.clone(),
            },
            Message::Refused { joiner_key: 3 },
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
        let mut messages = samples();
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
            assert!(encode(1, message).len() < 1200);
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
            assert_eq!(decode(&encode(1, &start)), Received::Foreign);
        }
    }

    #[test]
    fn every_message_survives_the_wire() {
        for message in samples() {
            assert_eq!(
                decode(&encode(7, &message)),
                Received::Packet {
                    connection: 7,
                    message
                }
            );
        }
    }

    #[test]
    fn long_names_are_cut_at_a_character() {
        let Received::Packet {
            message: Message::Hello { name, .. },
            ..
        } = decode(&encode(
            0,
            &Message::Hello {
                joiner_key: 1,
                name: "दो".repeat(20),
                choice: FighterChoice::new(FighterName::Leo, Weapon::Fists),
            },
        ))
        else {
            panic!()
        };
        assert!(name.len() <= NAME_BYTES_MAXIMUM && !name.is_empty());
    }

    #[test]
    fn damaged_and_random_packets_are_ignored() {
        let mut random = SeededRandom::new(8);
        for message in samples() {
            let bytes = encode(7, &message);
            for length in 0..bytes.len() {
                assert_eq!(decode(&bytes[..length]), Received::Foreign);
            }
            for index in 0..bytes.len() {
                let mut damaged = bytes.clone();
                damaged[index] ^= 1 << random.between(0, 7);
                assert_eq!(decode(&damaged), Received::Foreign);
            }
        }
        for _ in 0..200_000 {
            let mut noise: Vec<u8> = (0..random.between(0, 90))
                .map(|_| random.next_u64() as u8)
                .collect();
            assert_eq!(decode(&noise), Received::Foreign);
            noise.splice(0..0, encode(7, &Message::Leave)[..19].iter().copied());
            noise[10] = random.between(0, 10) as u8;
            let seal = seal_of(&noise);
            noise.extend(seal.to_le_bytes());
            decode(&noise);
        }
    }

    #[test]
    fn another_version_is_recognised() {
        let version = GameVersion {
            protocol: 99,
            rules_fingerprint: 1,
        };
        assert_eq!(
            decode(&encode_as(
                version,
                0,
                &Message::Hello {
                    joiner_key: 1,
                    name: "A".into(),
                    choice: FighterChoice::new(FighterName::Leo, Weapon::Fists),
                }
            )),
            Received::OtherVersion {
                version,
                is_hello: true
            }
        );
    }
}
