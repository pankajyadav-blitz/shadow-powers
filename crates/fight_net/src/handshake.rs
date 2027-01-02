use crate::packet::{
    Cookie, FINISH_SEALED_BYTES_MAXIMUM, Hello, Introduction, Opening, Reply, SealedReply,
    decode_introduction, encode_introduction,
};
use crate::rate_limit::RateLimit;
use crate::secret_channel::SecretChannel;
use crate::team_word::JoinKey;
use crate::version::GameVersion;
use blake2::Blake2sMac;
use blake2::digest::consts::U16;
use blake2::digest::{KeyInit, Mac};
use chacha20poly1305::Key;
use chacha20poly1305::aead::Generate;
use snow::{Builder, HandshakeState};
use std::collections::VecDeque;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

/// The guest proves the team word last, so neither listeners nor strangers who ask get anything to guess it from.
const PATTERN: &str = "Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s";
/// A room without a team word lets everybody in, so its key is no secret.
const OPEN_ROOM_KEY: [u8; 32] = [0; 32];
const COOKIE_SLOT: Duration = Duration::from_secs(30);
const WAITING_GUESTS_MAXIMUM: usize = 32;
const WAITING_GUESTS_PER_ADDRESS: usize = 8;
const GUEST_FORGOTTEN_AFTER: Duration = Duration::from_secs(10);
const WRONG_WORDS_MAXIMUM: u32 = 3;
const QUESTIONS_PER_ADDRESS: f32 = 60.0;
const QUESTIONS_IN_TOTAL: f32 = 1000.0;
const HELLOS_PER_ADDRESS: f32 = 100.0;
const HELLOS_IN_TOTAL: f32 = 1000.0;
const HANDSHAKES_PER_ADDRESS: f32 = 10.0;
const HANDSHAKES_IN_TOTAL: f32 = 40.0;

fn begin_handshake(
    is_guest: bool,
    host_key: u64,
    join_key: Option<&JoinKey>,
) -> Option<HandshakeState> {
    let version = GameVersion::current();
    let mut prologue = b"Rise of Fighters".to_vec();
    prologue.extend(version.protocol.to_le_bytes());
    prologue.extend(version.rules_fingerprint.to_le_bytes());
    prologue.extend(host_key.to_le_bytes());
    prologue.push(u8::from(join_key.is_some()));
    let builder = Builder::new(PATTERN.parse().ok()?);
    let keys_for_this_time = builder.generate_keypair().ok()?;
    let builder = builder
        .local_private_key(&keys_for_this_time.private)
        .ok()?
        .prologue(&prologue)
        .ok()?
        .psk(3, join_key.map_or(&OPEN_ROOM_KEY, |key| &key.0))
        .ok()?;
    if is_guest {
        builder.build_initiator().ok()
    } else {
        builder.build_responder().ok()
    }
}

pub struct GuestHandshake {
    state: HandshakeState,
    pub opening: Opening,
}

impl GuestHandshake {
    pub fn begin(host_key: u64, join_key: Option<&JoinKey>) -> Option<Self> {
        let mut state = begin_handshake(true, host_key, join_key)?;
        let mut opening = [0; size_of::<Opening>()];
        state.write_message(&[], &mut opening).ok()?;
        Some(Self { state, opening })
    }

    pub fn is_answered_by(&mut self, sealed: &SealedReply) -> bool {
        self.state.read_message(sealed, &mut []).is_ok()
    }

    pub fn finish(
        mut self,
        connection: u64,
        introduction: &Introduction,
    ) -> Option<(Vec<u8>, SecretChannel)> {
        let mut sealed = [0; FINISH_SEALED_BYTES_MAXIMUM];
        let length = self
            .state
            .write_message(&encode_introduction(introduction), &mut sealed)
            .ok()?;
        let keys = self.state.into_stateless_transport_mode().ok()?;
        Some((
            sealed[..length].to_vec(),
            SecretChannel::new(connection, keys),
        ))
    }
}

struct WaitingGuest {
    address: SocketAddr,
    attempt: u64,
    opening: Opening,
    connection: u64,
    sealed_reply: SealedReply,
    state: HandshakeState,
    since: Duration,
    wrong_words: u32,
}

pub struct ProvenGuest {
    pub introduction: Introduction,
    pub channel: SecretChannel,
    pub attempt: u64,
}

pub enum FinishOutcome {
    Ignored,
    WrongTeamWord { attempt: u64 },
    Proven(Box<ProvenGuest>),
}

/// Keeps strangers waiting outside of the room until they have proven their address and the team word.
pub struct FrontDoor {
    host_key: u64,
    join_key: Option<JoinKey>,
    cookie_key: Key,
    waiting_guests: VecDeque<WaitingGuest>,
    questions: RateLimit,
    hellos: RateLimit,
    handshakes: RateLimit,
}

impl FrontDoor {
    pub fn new(host_key: u64, join_key: Option<JoinKey>) -> Self {
        Self {
            host_key,
            join_key,
            cookie_key: Key::generate(),
            waiting_guests: VecDeque::new(),
            questions: RateLimit::new(QUESTIONS_PER_ADDRESS, QUESTIONS_IN_TOTAL),
            hellos: RateLimit::new(HELLOS_PER_ADDRESS, HELLOS_IN_TOTAL),
            handshakes: RateLimit::new(HANDSHAKES_PER_ADDRESS, HANDSHAKES_IN_TOTAL),
        }
    }

    pub fn needs_word(&self) -> bool {
        self.join_key.is_some()
    }

    fn cookie_hash(&self, address: SocketAddr, slot: u64) -> Blake2sMac<U16> {
        let mut hash = <Blake2sMac<U16> as KeyInit>::new_from_slice(&self.cookie_key)
            .expect("32 bytes are allowed");
        match address.ip() {
            IpAddr::V4(ip) => hash.update(&ip.octets()),
            IpAddr::V6(ip) => hash.update(&ip.octets()),
        }
        hash.update(&address.port().to_le_bytes());
        hash.update(&slot.to_le_bytes());
        hash
    }

    /// Whoever sends this cookie back really receives packets at that address. Nothing has to be remembered for it.
    pub fn cookie_for(&self, now: Duration, address: SocketAddr) -> Cookie {
        self.cookie_hash(address, slot_at(now))
            .finalize()
            .into_bytes()
            .into()
    }

    pub fn is_cookie_right(&self, now: Duration, address: SocketAddr, cookie: &Cookie) -> bool {
        let slot = slot_at(now);
        [Some(slot), slot.checked_sub(1)]
            .into_iter()
            .flatten()
            .any(|slot| self.cookie_hash(address, slot).verify_slice(cookie).is_ok())
    }

    pub fn may_answer_question(&mut self, now: Duration, from: SocketAddr) -> bool {
        self.questions.allows(now, from.ip())
    }

    pub fn may_answer_hello(&mut self, now: Duration, from: SocketAddr) -> bool {
        self.hellos.allows(now, from.ip())
    }

    /// Only for a hello with the right cookie.
    pub fn reply_to(
        &mut self,
        now: Duration,
        from: SocketAddr,
        hello: &Hello,
        connection: u64,
    ) -> Option<Reply> {
        self.waiting_guests
            .retain(|guest| now.saturating_sub(guest.since) < GUEST_FORGOTTEN_AFTER);
        let known = self
            .waiting_guests
            .iter()
            .position(|guest| guest.address == from && guest.opening == hello.opening);
        let index = match known {
            Some(index) => index,
            None => {
                if !self.handshakes.allows(now, from.ip()) {
                    return None;
                }
                let guest = self.begin_with(now, from, hello, connection)?;
                self.make_place_for(from.ip());
                self.waiting_guests.push_back(guest);
                self.waiting_guests.len() - 1
            }
        };
        let guest = &self.waiting_guests[index];
        Some(Reply {
            attempt: guest.attempt,
            connection: guest.connection,
            sealed: guest.sealed_reply,
        })
    }

    fn begin_with(
        &self,
        now: Duration,
        from: SocketAddr,
        hello: &Hello,
        connection: u64,
    ) -> Option<WaitingGuest> {
        let mut state = begin_handshake(false, self.host_key, self.join_key.as_ref())?;
        state.read_message(&hello.opening, &mut []).ok()?;
        let mut sealed_reply = [0; size_of::<SealedReply>()];
        state.write_message(&[], &mut sealed_reply).ok()?;
        Some(WaitingGuest {
            address: from,
            attempt: hello.attempt,
            opening: hello.opening,
            connection,
            sealed_reply,
            state,
            since: now,
            wrong_words: 0,
        })
    }

    fn make_place_for(&mut self, address: IpAddr) {
        let from_there = |guest: &WaitingGuest| guest.address.ip() == address;
        let count_from_there = self
            .waiting_guests
            .iter()
            .filter(|guest| from_there(guest))
            .count();
        if count_from_there >= WAITING_GUESTS_PER_ADDRESS
            && let Some(oldest) = self.waiting_guests.iter().position(from_there)
        {
            self.waiting_guests.remove(oldest);
        } else if self.waiting_guests.len() >= WAITING_GUESTS_MAXIMUM {
            self.waiting_guests.pop_front();
        }
    }

    pub fn finish(&mut self, from: SocketAddr, connection: u64, sealed: &[u8]) -> FinishOutcome {
        let Some(index) = self
            .waiting_guests
            .iter()
            .position(|guest| guest.address == from && guest.connection == connection)
        else {
            return FinishOutcome::Ignored;
        };
        let guest = &mut self.waiting_guests[index];
        let mut introduction = [0; FINISH_SEALED_BYTES_MAXIMUM];
        let Ok(length) = guest.state.read_message(sealed, &mut introduction) else {
            let attempt = guest.attempt;
            guest.wrong_words += 1;
            if guest.wrong_words >= WRONG_WORDS_MAXIMUM {
                self.waiting_guests.remove(index);
            }
            return if self.needs_word() {
                FinishOutcome::WrongTeamWord { attempt }
            } else {
                FinishOutcome::Ignored
            };
        };
        let proven = self.waiting_guests.remove(index).and_then(|guest| {
            Some(ProvenGuest {
                introduction: decode_introduction(&introduction[..length])?,
                attempt: guest.attempt,
                channel: SecretChannel::new(
                    connection,
                    guest.state.into_stateless_transport_mode().ok()?,
                ),
            })
        });
        proven.map_or(FinishOutcome::Ignored, |proven| {
            FinishOutcome::Proven(Box::new(proven))
        })
    }
}

fn slot_at(now: Duration) -> u64 {
    now.as_secs() / COOKIE_SLOT.as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::{Received, SealedPacket, decode};
    use fight_core::{FighterChoice, FighterName, Weapon};
    use std::time::Instant;

    const HOST_KEY: u64 = 77;

    fn introduction() -> Introduction {
        Introduction {
            joiner_key: 4,
            name: "Friend".into(),
            choice: FighterChoice::new(FighterName::Leo, Weapon::Fists),
        }
    }

    fn guest_at(number: u32) -> SocketAddr {
        SocketAddr::from((number.to_be_bytes(), 27_800))
    }

    fn ask(
        door: &mut FrontDoor,
        now: Duration,
        from: SocketAddr,
        join_key: Option<&JoinKey>,
    ) -> Option<(GuestHandshake, Reply)> {
        let guest = GuestHandshake::begin(HOST_KEY, join_key)?;
        let hello = Hello {
            attempt: 1,
            cookie: door.cookie_for(now, from),
            opening: guest.opening,
        };
        let reply = door.reply_to(now, from, &hello, u64::from(from.port()))?;
        Some((guest, reply))
    }

    fn shake_hands(room_key: Option<JoinKey>, guest_key: Option<JoinKey>) -> FinishOutcome {
        let mut door = FrontDoor::new(HOST_KEY, room_key);
        let from = guest_at(1);
        let Some((mut guest, reply)) = ask(&mut door, Duration::ZERO, from, guest_key.as_ref())
        else {
            return FinishOutcome::Ignored;
        };
        if !guest.is_answered_by(&reply.sealed) {
            return FinishOutcome::Ignored;
        }
        let (finish, _) = guest.finish(reply.connection, &introduction()).unwrap();
        door.finish(from, reply.connection, &finish)
    }

    #[test]
    fn a_cookie_is_good_for_one_address_and_a_short_time() {
        let door = FrontDoor::new(HOST_KEY, None);
        let now = Duration::from_secs(95);
        let cookie = door.cookie_for(now, guest_at(1));
        let later = |seconds| now + Duration::from_secs(seconds);
        assert!(door.is_cookie_right(later(30), guest_at(1), &cookie));
        assert!(!door.is_cookie_right(later(60), guest_at(1), &cookie));
        assert!(!door.is_cookie_right(now, guest_at(2), &cookie));
        assert!(!door.is_cookie_right(now, guest_at(1), &[0; 16]));
        assert!(!FrontDoor::new(HOST_KEY, None).is_cookie_right(now, guest_at(1), &cookie));
    }

    #[test]
    fn the_team_word_decides_who_gets_in() {
        let (right, wrong) = (JoinKey([1; 32]), JoinKey([2; 32]));
        let is_let_in = |room: Option<&JoinKey>, guest: Option<&JoinKey>| {
            matches!(
                shake_hands(room.cloned(), guest.cloned()),
                FinishOutcome::Proven(_)
            )
        };
        assert!(is_let_in(None, None));
        assert!(is_let_in(Some(&right), Some(&right)));
        assert!(!is_let_in(Some(&right), Some(&wrong)));
        assert!(!is_let_in(Some(&right), None));
        assert!(!is_let_in(None, Some(&right)));
    }

    #[test]
    fn a_wrong_finish_does_not_spoil_the_right_one() {
        let key = JoinKey([1; 32]);
        let mut door = FrontDoor::new(HOST_KEY, Some(key.clone()));
        let from = guest_at(1);
        let (mut guest, reply) = ask(&mut door, Duration::ZERO, from, Some(&key)).unwrap();
        let mut broken_reply = reply.sealed;
        broken_reply[50] ^= 1;
        assert!(!guest.is_answered_by(&broken_reply));
        assert!(guest.is_answered_by(&reply.sealed));
        let (finish, mut guest_channel) = guest.finish(reply.connection, &introduction()).unwrap();
        for place in [3, finish.len() - 1] {
            let mut broken = finish.clone();
            broken[place] ^= 1;
            assert!(matches!(
                door.finish(from, reply.connection, &broken),
                FinishOutcome::WrongTeamWord { attempt: 1 }
            ));
        }
        let FinishOutcome::Proven(mut proven) = door.finish(from, reply.connection, &finish) else {
            panic!("the right guest is let in");
        };
        assert_eq!(proven.introduction, introduction());
        let packet = guest_channel.seal(b"hello").unwrap();
        let sealed = SealedPacket {
            connection: reply.connection,
            counter: 0,
            header: &packet[..27],
            sealed: &packet[27..],
        };
        assert_eq!(proven.channel.open(&sealed).unwrap(), b"hello");
        assert_eq!(proven.channel.open(&sealed), None, "only once");
    }

    #[test]
    fn many_guests_with_real_addresses_need_little_memory_and_work() {
        let mut door = FrontDoor::new(HOST_KEY, None);
        let replies = (0..20_000u32)
            .filter(|number| {
                let now = Duration::from_micros(u64::from(*number) * 250);
                ask(&mut door, now, guest_at(*number), None).is_some()
            })
            .count();
        assert!(replies <= 241, "{replies} handshakes in 5 seconds");
        assert!(door.waiting_guests.len() <= WAITING_GUESTS_MAXIMUM);
    }

    #[test]
    fn sealing_and_shaking_hands_is_quick() {
        GameVersion::current();
        let mut door = FrontDoor::new(HOST_KEY, None);
        let began = Instant::now();
        let (mut guest, reply) = ask(&mut door, Duration::ZERO, guest_at(1), None).unwrap();
        assert!(guest.is_answered_by(&reply.sealed));
        let (finish, mut guest_channel) = guest.finish(reply.connection, &introduction()).unwrap();
        let FinishOutcome::Proven(mut proven) = door.finish(guest_at(1), reply.connection, &finish)
        else {
            panic!("no guest");
        };
        let handshake = began.elapsed();
        for length in [120, 1100] {
            let message = vec![7; length];
            let mut quickest = Duration::MAX;
            for _ in 0..20 {
                let began = Instant::now();
                for _ in 0..1000 {
                    let packet = guest_channel.seal(&message).unwrap();
                    let Received::Sealed(packet) = decode(&packet) else {
                        panic!("sealed packets are recognised");
                    };
                    assert!(proven.channel.open(&packet).is_some());
                }
                quickest = quickest.min(began.elapsed() / 1000);
            }
            println!("{length} bytes: sealed and opened in {quickest:?}");
            assert!(quickest < Duration::from_micros(100));
        }
        println!("both sides of a handshake: {handshake:?}");
    }
}
