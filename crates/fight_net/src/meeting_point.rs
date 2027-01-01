use crate::discovery::{FoundHost, GAME_PORT};
use crate::far_friend::is_reachable_from_afar;
use crate::net_game::NetGame;
use crate::notice_board::NoticeBoard;
use crate::packet::{Announcement, Message, Received, decode, encode};
use crate::socket::PacketSocket;
use argon2::Argon2;
use chacha20poly1305::aead::{Aead, Generate, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use std::fmt::Write;
use std::net::{Ipv6Addr, SocketAddr};
use std::time::Duration;

/// Shorter words could be guessed by trying them all.
pub const TEAM_WORD_LENGTH_MINIMUM: usize = 6;
const SALT: &[u8] = b"shadow powers team word";
const NONCE_BYTES: usize = 12;
const ADDRESS_BYTES: usize = 16;
const SEARCHING: u8 = b'S';
const HOSTING: u8 = b'H';
const LEAVING: u8 = b'L';
const SEARCH_INTERVAL: Duration = Duration::from_secs(60);
const JOIN_INTERVAL: Duration = Duration::from_secs(12);
const ANSWER_INTERVAL: Duration = Duration::from_secs(2);
const HOST_FORGOTTEN_AFTER: Duration = Duration::from_secs(130);
const HOSTS_LISTED_MAXIMUM: usize = 16;

/// Friends who know the same word meet on a board nobody else finds or can read.
struct TeamSecret {
    topic: String,
    cipher: ChaCha20Poly1305,
}

impl TeamSecret {
    fn from_word(team_word: &str) -> Self {
        let word = team_word.trim().to_ascii_uppercase();
        let mut secret = [0u8; 48];
        Argon2::default()
            .hash_password_into(word.as_bytes(), SALT, &mut secret)
            .expect("the lengths are allowed");
        let (topic, key) = secret.split_at(16);
        Self {
            topic: format!("shadow-powers-{}", hexadecimal(topic)),
            cipher: ChaCha20Poly1305::new_from_slice(key).expect("32 bytes"),
        }
    }

    fn seal(&self, notice: &[u8]) -> String {
        let nonce = Nonce::generate();
        let sealed = self.cipher.encrypt(&nonce, notice).expect("short notices");
        hexadecimal(&nonce) + &hexadecimal(&sealed)
    }

    fn open(&self, text: &str) -> Option<Vec<u8>> {
        let bytes = from_hexadecimal(text)?;
        let (nonce, sealed) = bytes.split_at_checked(NONCE_BYTES)?;
        let nonce = Nonce::try_from(nonce).ok()?;
        self.cipher.decrypt(&nonce, sealed).ok()
    }
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn from_hexadecimal(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text
        .chars()
        .map(|digit| digit.to_digit(16).map(|digit| digit as u8))
        .collect();
    let digits = digits.filter(|digits| digits.len() % 2 == 0)?;
    Some(
        digits
            .chunks(2)
            .map(|pair| pair[0] << 4 | pair[1])
            .collect(),
    )
}

/// Lets friends with the same team word find each other from any Wi-Fi.
pub struct MeetingPoint<B: NoticeBoard> {
    secret: TeamSecret,
    board: B,
    own_address: Ipv6Addr,
    hosts: Vec<FoundHost>,
    last_posted: Option<Duration>,
    is_answer_owed: bool,
    posted_announcement: Option<Announcement>,
}

impl<B: NoticeBoard> MeetingPoint<B> {
    pub fn on_board(
        team_word: &str,
        own_address: Ipv6Addr,
        open_board: impl FnOnce(&str) -> B,
    ) -> Self {
        let secret = TeamSecret::from_word(team_word);
        let board = open_board(&secret.topic);
        Self {
            secret,
            board,
            own_address,
            hosts: Vec::new(),
            last_posted: None,
            is_answer_owed: false,
            posted_announcement: None,
        }
    }

    pub fn is_reachable(&self) -> bool {
        self.board.is_reachable()
    }

    fn post(&mut self, kind: u8, rest: &[u8]) {
        let notice = [&[kind], self.own_address.octets().as_slice(), rest].concat();
        self.board.post(self.secret.seal(&notice));
    }

    fn read(&mut self) -> Option<(u8, Ipv6Addr, Vec<u8>)> {
        loop {
            let text = self.board.read()?;
            let notice = self.secret.open(&text);
            let Some((kind, address, rest)) = notice.as_deref().and_then(split_notice) else {
                continue;
            };
            if address != self.own_address && is_reachable_from_afar(address) {
                return Some((kind, address, rest.to_vec()));
            }
        }
    }

    fn is_posting_due(&self, now: Duration, interval: Duration) -> bool {
        self.last_posted
            .is_none_or(|at| now.saturating_sub(at) >= interval)
    }

    /// Invites every friend who is looking for a game.
    pub fn host(&mut self, now: Duration, game: &mut NetGame<impl PacketSocket>) {
        while let Some((kind, address, _)) = self.read() {
            if kind == SEARCHING {
                game.invite_from_afar(SocketAddr::from((address, GAME_PORT)));
                self.is_answer_owed = true;
            }
        }
        let announcement = game.announcement();
        let has_news = self.posted_announcement.as_ref() != Some(&announcement);
        if (has_news || self.is_answer_owed) && self.is_posting_due(now, ANSWER_INTERVAL) {
            self.last_posted = Some(now);
            self.is_answer_owed = false;
            self.posted_announcement = Some(announcement.clone());
            self.post(HOSTING, &encode(0, &Message::Announcement(announcement)));
        }
    }

    pub fn search(&mut self, now: Duration) -> &[FoundHost] {
        self.ask_for_games(now, SEARCH_INTERVAL);
        while let Some((kind, address, rest)) = self.read() {
            let address = SocketAddr::from((address, GAME_PORT));
            self.hosts
                .retain(|host| kind == SEARCHING || host.address != address);
            if kind == HOSTING
                && self.hosts.len() < HOSTS_LISTED_MAXIMUM
                && let Some(found) = read_host(now, address, &rest)
            {
                self.hosts.push(found);
            }
        }
        self.hosts
            .retain(|host| now.saturating_sub(host.last_heard) < HOST_FORGOTTEN_AFTER);
        &self.hosts
    }

    /// The host only lets in whom it has heard of, and one notice can get lost.
    pub fn keep_asking_to_join(&mut self, now: Duration) {
        self.ask_for_games(now, JOIN_INTERVAL);
        while self.read().is_some() {}
    }

    fn ask_for_games(&mut self, now: Duration, interval: Duration) {
        if self.is_posting_due(now, interval) {
            self.last_posted = Some(now);
            self.post(SEARCHING, &[]);
        }
    }
}

impl<B: NoticeBoard> Drop for MeetingPoint<B> {
    fn drop(&mut self) {
        if self.posted_announcement.is_some() {
            self.post(LEAVING, &[]);
        }
    }
}

fn split_notice(notice: &[u8]) -> Option<(u8, Ipv6Addr, &[u8])> {
    let (kind, rest) = notice.split_first()?;
    let (address, rest) = rest.split_first_chunk::<ADDRESS_BYTES>()?;
    Some((*kind, Ipv6Addr::from(*address), rest))
}

fn read_host(now: Duration, address: SocketAddr, packet: &[u8]) -> Option<FoundHost> {
    match decode(packet) {
        Received::Packet {
            message: Message::Announcement(announcement),
            ..
        } => Some(FoundHost::announced(announcement, address, now)),
        Received::OtherVersion { .. } => Some(FoundHost::of_other_version(address, now)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_word_opens_a_notice() {
        let (ours, theirs) = (
            TeamSecret::from_word("blitz7"),
            TeamSecret::from_word(" BLITZ7 "),
        );
        let strangers = TeamSecret::from_word("blitz8");
        let sealed = ours.seal(b"hello");
        assert_eq!(ours.topic, theirs.topic);
        assert_ne!(ours.topic, strangers.topic);
        assert_eq!(theirs.open(&sealed).as_deref(), Some(b"hello".as_slice()));
        assert_eq!(strangers.open(&sealed), None);
        assert_ne!(sealed, ours.seal(b"hello"), "every notice looks different");
        for broken in ["", "0", "zz", "\u{e4}\u{f6}", &sealed[2..], &sealed[..30]] {
            assert_eq!(ours.open(broken), None, "{broken}");
        }
    }
}
