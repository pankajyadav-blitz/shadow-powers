use argon2::Argon2;
use blake2::Blake2sMac256;
use blake2::digest::Mac;
use chacha20poly1305::aead::{Aead, Generate, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use std::fmt::Write;

/// Shorter words could be guessed by trying them all.
pub const TEAM_WORD_LENGTH_MINIMUM: usize = 6;
const SALT: &[u8] = b"shadow powers team word";
const JOIN_KEY_LABEL: &[u8] = b"shadow powers key for joining";
const NONCE_BYTES: usize = 12;

/// Only who knows the team word of a room has the key to join it.
#[derive(Clone, PartialEq)]
pub struct JoinKey(pub(crate) [u8; 32]);

/// Friends who know the same word meet on a board nobody else finds or can read.
#[derive(Clone)]
pub struct TeamSecret {
    pub(crate) topic: String,
    cipher: ChaCha20Poly1305,
    join_key: JoinKey,
}

impl TeamSecret {
    /// Takes a noticeable part of a second of work, which is what makes guessing slow.
    pub fn from_word(team_word: &str) -> Self {
        let word = team_word.trim().to_ascii_uppercase();
        let mut secret = [0u8; 48];
        Argon2::default()
            .hash_password_into(word.as_bytes(), SALT, &mut secret)
            .expect("the lengths are allowed");
        let (topic, key) = secret.split_at(16);
        let mut labelled_hash = Blake2sMac256::new_from_slice(key).expect("32 bytes");
        labelled_hash.update(JOIN_KEY_LABEL);
        Self {
            topic: format!("rise-of-fighters-{}", hexadecimal(topic)),
            cipher: ChaCha20Poly1305::new_from_slice(key).expect("32 bytes"),
            join_key: JoinKey(labelled_hash.finalize().into_bytes().into()),
        }
    }

    pub fn join_key(&self) -> JoinKey {
        self.join_key.clone()
    }

    pub(crate) fn seal(&self, notice: &[u8]) -> String {
        let nonce = Nonce::generate();
        let sealed = self.cipher.encrypt(&nonce, notice).expect("short notices");
        hexadecimal(&nonce) + &hexadecimal(&sealed)
    }

    pub(crate) fn open(&self, text: &str) -> Option<Vec<u8>> {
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
        assert!(ours.join_key() == theirs.join_key() && ours.join_key() != strangers.join_key());
        assert_eq!(theirs.open(&sealed).as_deref(), Some(b"hello".as_slice()));
        assert_eq!(strangers.open(&sealed), None);
        assert_ne!(sealed, ours.seal(b"hello"), "every notice looks different");
        for broken in ["", "0", "zz", "\u{e4}\u{f6}", &sealed[2..], &sealed[..30]] {
            assert_eq!(ours.open(broken), None, "{broken}");
        }
    }
}
