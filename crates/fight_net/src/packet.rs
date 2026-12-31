use crate::version::GameVersion;
use fight_core::{Buttons, FighterChoice, FighterName, MatchSetup, PlayerInput, Weapon};

const MAGIC: [u8; 4] = *b"SHDW";
const SEAL_BYTES: usize = 4;
const NAME_BYTES_MAXIMUM: usize = 32;
pub const INPUTS_PER_PACKET_MAXIMUM: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Announcement {
        host_key: u64,
        host_name: String,
        game_port: u16,
        is_open: bool,
    },
    Hello {
        joiner_key: u64,
        name: String,
    },
    Welcome {
        joiner_key: u64,
        name: String,
    },
    Refused {
        joiner_key: u64,
    },
    Lobby(LobbyMessage),
    Start {
        match_number: u32,
        setup: MatchSetup,
        arena: u8,
    },
    Play(PlayMessage),
    Leave,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LobbyMessage {
    pub revision: u32,
    pub match_number: u32,
    pub choice: FighterChoice,
    pub is_ready: bool,
    pub arena: u8,
    pub ping: PingStamp,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayMessage {
    pub match_number: u32,
    pub first_tick: u32,
    pub inputs: Vec<PlayerInput>,
    pub received_until: u32,
    pub current_tick: u32,
    pub ticks_ahead: i16,
    pub checksum: Option<(u32, u64)>,
    pub ping: PingStamp,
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
        let mut length = name.len().min(NAME_BYTES_MAXIMUM);
        while !name.is_char_boundary(length) {
            length -= 1;
        }
        self.u8(length as u8);
        self.0.extend(&name.as_bytes()[..length]);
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
        Message::Announcement { .. } => 0,
        Message::Hello { .. } => HELLO_KIND,
        Message::Welcome { .. } => 2,
        Message::Refused { .. } => 3,
        Message::Lobby(_) => 4,
        Message::Start { .. } => 5,
        Message::Play(_) => 6,
        Message::Leave => 7,
    });
    writer.u64(connection);
    match message {
        Message::Announcement {
            host_key,
            host_name,
            game_port,
            is_open,
        } => {
            writer.u64(*host_key);
            writer.name(host_name);
            writer.u16(*game_port);
            writer.bool(*is_open);
        }
        Message::Hello { joiner_key, name } | Message::Welcome { joiner_key, name } => {
            writer.u64(*joiner_key);
            writer.name(name);
        }
        Message::Refused { joiner_key } => writer.u64(*joiner_key),
        Message::Lobby(lobby) => {
            writer.u32(lobby.revision);
            writer.u32(lobby.match_number);
            writer.choice(lobby.choice);
            writer.bool(lobby.is_ready);
            writer.u8(lobby.arena);
            writer.ping(lobby.ping);
        }
        Message::Start {
            match_number,
            setup,
            arena,
        } => {
            writer.u32(*match_number);
            writer.choice(setup.choices[0]);
            writer.choice(setup.choices[1]);
            writer.u64(setup.seed);
            writer.u8(*arena);
        }
        Message::Play(play) => {
            writer.u32(play.match_number);
            writer.u32(play.first_tick);
            writer.u8(play.inputs.len() as u8);
            for input in &play.inputs {
                writer.u16(input.held.bits());
                writer.u16(input.pressed_since_last_tick.bits());
            }
            writer.u32(play.received_until);
            writer.u32(play.current_tick);
            writer.u16(play.ticks_ahead as u16);
            writer.bool(play.checksum.is_some());
            let (tick, checksum) = play.checksum.unwrap_or_default();
            writer.u32(tick);
            writer.u64(checksum);
            writer.ping(play.ping);
        }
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
        0 => Message::Announcement {
            host_key: reader.u64()?,
            host_name: reader.name()?,
            game_port: reader.u16()?,
            is_open: reader.bool()?,
        },
        HELLO_KIND => Message::Hello {
            joiner_key: reader.u64()?,
            name: reader.name()?,
        },
        2 => Message::Welcome {
            joiner_key: reader.u64()?,
            name: reader.name()?,
        },
        3 => Message::Refused {
            joiner_key: reader.u64()?,
        },
        4 => Message::Lobby(LobbyMessage {
            revision: reader.u32()?,
            match_number: reader.u32()?,
            choice: reader.choice()?,
            is_ready: reader.bool()?,
            arena: reader.u8()?,
            ping: reader.ping()?,
        }),
        5 => Message::Start {
            match_number: reader.u32()?,
            setup: MatchSetup {
                choices: [reader.choice()?, reader.choice()?],
                seed: reader.u64()?,
            },
            arena: reader.u8()?,
        },
        6 => Message::Play(read_play(reader)?),
        7 => Message::Leave,
        _ => return None,
    })
}

fn read_play(reader: &mut Reader) -> Option<PlayMessage> {
    let match_number = reader.u32()?;
    let first_tick = reader.u32()?;
    let input_count = usize::from(reader.u8()?);
    if input_count > INPUTS_PER_PACKET_MAXIMUM {
        return None;
    }
    let inputs = (0..input_count)
        .map(|_| {
            Some(PlayerInput {
                held: Buttons::from_bits(reader.u16()?),
                pressed_since_last_tick: Buttons::from_bits(reader.u16()?),
            })
        })
        .collect::<Option<_>>()?;
    let received_until = reader.u32()?;
    let current_tick = reader.u32()?;
    let ticks_ahead = reader.u16()? as i16;
    let has_checksum = reader.bool()?;
    let checksum = (reader.u32()?, reader.u64()?);
    Some(PlayMessage {
        match_number,
        first_tick,
        inputs,
        received_until,
        current_tick,
        ticks_ahead,
        checksum: has_checksum.then_some(checksum),
        ping: reader.ping()?,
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
        vec![
            Message::Announcement {
                host_key: 5,
                host_name: "Pankaj".into(),
                game_port: 27800,
                is_open: true,
            },
            Message::Hello {
                joiner_key: 3,
                name: "दोस्त".into(),
            },
            Message::Welcome {
                joiner_key: 3,
                name: String::new(),
            },
            Message::Refused { joiner_key: 3 },
            Message::Lobby(LobbyMessage {
                revision: 1,
                match_number: 2,
                choice,
                is_ready: true,
                arena: 4,
                ping,
            }),
            Message::Start {
                match_number: 2,
                setup: MatchSetup {
                    choices: [choice; 2],
                    seed: u64::MAX,
                },
                arena: 1,
            },
            Message::Play(PlayMessage {
                match_number: 2,
                first_tick: 70,
                inputs: vec![
                    PlayerInput::holding(Buttons::LEFT),
                    PlayerInput::tapping(Buttons::KICK),
                ],
                received_until: 66,
                current_tick: 72,
                ticks_ahead: -3,
                checksum: Some((60, 12345)),
                ping,
            }),
            Message::Leave,
        ]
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
            noise[10] = random.between(0, 9) as u8;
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
                    name: "A".into()
                }
            )),
            Received::OtherVersion {
                version,
                is_hello: true
            }
        );
    }
}
