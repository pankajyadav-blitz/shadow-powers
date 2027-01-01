use crate::packet::{
    InputStream, Message, PingStamp, PlayMessage, SealedPacket, decode_message, encode_message,
};
use crate::rollback::RollbackSession;
use crate::secret_channel::SecretChannel;
use crate::socket::PacketSocket;
use std::net::SocketAddr;
use std::time::Duration;

const PING_MS_MAXIMUM: u32 = 3000;

pub struct Link {
    pub address: SocketAddr,
    channel: SecretChannel,
    pub joiner_key: u64,
    pub person: u32,
    pub last_heard: Duration,
    pub newest_request: u32,
    pub handled_wish: u32,
    pub latest_match: u32,
    pub progress: Option<MatchProgress>,
    latest_ping_stamp: Option<(u32, Duration)>,
    ping_ms: Option<f32>,
}

pub struct MatchProgress {
    pub players_heard: Vec<usize>,
    pub has_heard_play: bool,
    pub is_reply_owed: bool,
    inputs_received_there: Vec<u32>,
    newest_tick_there: u32,
    ticks_ahead_of_it: f32,
    its_ticks_ahead_of_slowest: f32,
}

impl Link {
    pub fn new(
        address: SocketAddr,
        channel: SecretChannel,
        joiner_key: u64,
        person: u32,
        now: Duration,
    ) -> Self {
        Self {
            address,
            channel,
            joiner_key,
            person,
            last_heard: now,
            newest_request: 0,
            handled_wish: 0,
            latest_match: 0,
            progress: None,
            latest_ping_stamp: None,
            ping_ms: None,
        }
    }

    pub fn is_from(&self, address: SocketAddr, connection: u64) -> bool {
        self.address == address && self.channel.connection() == connection
    }

    /// The same guest has shaken hands once more, because it did not hear our welcome.
    pub fn start_again(&mut self, address: SocketAddr, channel: SecretChannel, now: Duration) {
        self.address = address;
        self.channel = channel;
        self.last_heard = now;
        self.newest_request = 0;
    }

    pub fn send(&mut self, socket: &mut impl PacketSocket, message: &Message) {
        if let Some(packet) = self.channel.seal(&encode_message(message)) {
            socket.send(self.address, &packet);
        }
    }

    pub fn open(&mut self, now: Duration, packet: &SealedPacket) -> Option<Message> {
        let message = self.channel.open(packet)?;
        self.last_heard = now;
        decode_message(&message)
    }

    pub fn silence(&self, now: Duration) -> Duration {
        now.saturating_sub(self.last_heard)
    }

    pub fn ping_ms(&self) -> Option<u32> {
        self.ping_ms.map(|ping_ms| ping_ms.round() as u32)
    }

    pub fn ping_stamp(&self, now: Duration) -> PingStamp {
        PingStamp {
            sent_at_ms: now.as_millis() as u32,
            echoed_ms: self.latest_ping_stamp.map(|(stamp_ms, received_at)| {
                stamp_ms.wrapping_add(now.saturating_sub(received_at).as_millis() as u32)
            }),
        }
    }

    pub fn note_ping(&mut self, now: Duration, ping: PingStamp) {
        if self
            .latest_ping_stamp
            .is_none_or(|(stamp_ms, _)| ping.sent_at_ms >= stamp_ms)
        {
            self.latest_ping_stamp = Some((ping.sent_at_ms, now));
        }
        if let Some(echoed_ms) = ping.echoed_ms {
            let measured_ms = (now.as_millis() as u32)
                .saturating_sub(echoed_ms)
                .min(PING_MS_MAXIMUM) as f32;
            self.ping_ms = Some(self.ping_ms.map_or(measured_ms, |ping_ms| {
                ping_ms + (measured_ms - ping_ms) * 0.1
            }));
        }
    }
}

impl MatchProgress {
    pub fn new(players_heard: Vec<usize>, player_count: usize) -> Self {
        Self {
            players_heard,
            has_heard_play: false,
            is_reply_owed: false,
            inputs_received_there: vec![0; player_count],
            newest_tick_there: 0,
            ticks_ahead_of_it: 0.0,
            its_ticks_ahead_of_slowest: 0.0,
        }
    }

    pub fn ticks_ahead(&self) -> f32 {
        self.ticks_ahead_of_it + self.its_ticks_ahead_of_slowest
    }

    pub fn seen_ticks_ahead(&self, session: &RollbackSession) -> i16 {
        (i64::from(session.current().tick()) - i64::from(self.newest_tick_there))
            .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
    }

    pub fn unreceived_streams(&self, session: &RollbackSession) -> Vec<InputStream> {
        self.inputs_received_there
            .iter()
            .enumerate()
            .filter(|(player, _)| !self.players_heard.contains(player))
            .map(|(player, first_tick)| InputStream {
                player: player as u8,
                first_tick: *first_tick,
                inputs: session.inputs_since(player, *first_tick).to_vec(),
            })
            .filter(|stream| !stream.inputs.is_empty())
            .collect()
    }

    pub fn read_play(&mut self, play: &PlayMessage, session: &mut RollbackSession) {
        self.has_heard_play = true;
        self.is_reply_owed |= !play.streams.is_empty() || !play.is_finished;
        for (player, (known, received)) in self
            .inputs_received_there
            .iter_mut()
            .zip(&play.received_until)
            .enumerate()
        {
            if *received <= session.received_until(player) {
                *known = (*known).max(*received);
            }
        }
        for stream in &play.streams {
            let player = usize::from(stream.player);
            if self.players_heard.contains(&player) {
                session.receive_inputs(player, stream.first_tick, &stream.inputs);
            }
        }
        if let Some((tick, checksum)) = play.checksum {
            session.receive_checksum(tick, checksum);
        }
        if play.current_tick > self.newest_tick_there {
            self.newest_tick_there = play.current_tick;
            self.its_ticks_ahead_of_slowest = f32::from(play.centiticks_ahead_of_slowest) / 100.0;
            // Both sides see the same delay, so half the difference is how far one really is ahead.
            let offset =
                (f32::from(self.seen_ticks_ahead(session)) - f32::from(play.ticks_ahead)) / 2.0;
            self.ticks_ahead_of_it += (offset - self.ticks_ahead_of_it) * 0.08;
        }
    }
}
