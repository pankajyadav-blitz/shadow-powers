use crate::packet::{SealedPacket, sealed_header};
use snow::StatelessTransportState;

const TAG_BYTES: usize = 16;
const COUNTERS_REMEMBERED: u64 = 2048;
const WORD_BITS: u64 = 64;
const WORDS: usize = (COUNTERS_REMEMBERED / WORD_BITS) as usize;
/// At 200 packets a second this takes 44 thousand years; afterwards a new handshake is needed.
const COUNTER_LIMIT: u64 = 1 << 48;

/// Seals and opens packets between two computers that have shaken hands.
pub struct SecretChannel {
    connection: u64,
    keys: StatelessTransportState,
    next_counter: u64,
    opened: ReplayWindow,
}

impl SecretChannel {
    pub fn new(connection: u64, keys: StatelessTransportState) -> Self {
        Self {
            connection,
            keys,
            next_counter: 0,
            opened: ReplayWindow::new(),
        }
    }

    pub fn connection(&self) -> u64 {
        self.connection
    }

    pub fn seal(&mut self, message: &[u8]) -> Option<Vec<u8>> {
        let counter = self.next_counter;
        if counter >= COUNTER_LIMIT {
            return None;
        }
        self.next_counter += 1;
        let mut packet = sealed_header(self.connection, counter);
        let header_length = packet.len();
        packet.resize(header_length + message.len() + TAG_BYTES, 0);
        let (header, sealed) = packet.split_at_mut(header_length);
        self.keys
            .write_message_with_additional_data(counter, header, message, sealed)
            .ok()?;
        Some(packet)
    }

    pub fn open(&mut self, packet: &SealedPacket) -> Option<Vec<u8>> {
        if packet.connection != self.connection
            || packet.counter >= COUNTER_LIMIT
            || !self.opened.is_new(packet.counter)
        {
            return None;
        }
        let mut message = vec![0; packet.sealed.len().checked_sub(TAG_BYTES)?];
        self.keys
            .read_message_with_additional_data(
                packet.counter,
                packet.header,
                packet.sealed,
                &mut message,
            )
            .ok()?;
        self.opened.remember(packet.counter);
        Some(message)
    }
}

struct ReplayWindow {
    /// One more than the newest counter.
    end: u64,
    seen: [u64; WORDS],
}

impl ReplayWindow {
    fn new() -> Self {
        Self {
            end: 0,
            seen: [0; WORDS],
        }
    }

    fn place_of(counter: u64) -> (usize, u64) {
        let bit = counter % COUNTERS_REMEMBERED;
        ((bit / WORD_BITS) as usize, 1 << (bit % WORD_BITS))
    }

    fn is_new(&self, counter: u64) -> bool {
        let (word, mask) = Self::place_of(counter);
        counter >= self.end
            || (self.end - counter <= COUNTERS_REMEMBERED && self.seen[word] & mask == 0)
    }

    fn remember(&mut self, counter: u64) {
        let skipped_from = self
            .end
            .max((counter + 1).saturating_sub(COUNTERS_REMEMBERED));
        for skipped in skipped_from..=counter {
            let (word, mask) = Self::place_of(skipped);
            self.seen[word] &= !mask;
        }
        self.end = self.end.max(counter + 1);
        let (word, mask) = Self::place_of(counter);
        self.seen[word] |= mask;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fight_core::random::SeededRandom;
    use std::collections::HashSet;

    #[test]
    fn every_counter_is_accepted_once_and_old_ones_never() {
        let mut random = SeededRandom::new(5);
        for spread in [3, 300, 5000] {
            let mut window = ReplayWindow::new();
            let mut accepted = HashSet::new();
            let mut newest = 0u64;
            for step in 0..60_000u64 {
                let counter = (step / 2 + random.between(0, spread) as u64).saturating_sub(1500);
                let is_too_old = counter + COUNTERS_REMEMBERED < newest + 1;
                let expected = !accepted.contains(&counter) && !is_too_old;
                assert_eq!(window.is_new(counter), expected, "{counter} after {newest}");
                if expected {
                    window.remember(counter);
                    accepted.insert(counter);
                    newest = newest.max(counter);
                }
            }
        }
    }

    #[test]
    fn a_far_jump_forgets_everything_before() {
        let mut window = ReplayWindow::new();
        for counter in 0..COUNTERS_REMEMBERED {
            window.remember(counter);
        }
        window.remember(1 << 40);
        assert!(!window.is_new(1 << 40) && !window.is_new(5));
        assert!(window.is_new((1 << 40) - 1) && window.is_new((1 << 40) + 1));
    }
}
