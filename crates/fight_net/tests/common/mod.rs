use fight_core::random::SeededRandom;
use fight_core::{Bot, BotLevel, FightEvent, FighterChoice, FighterName, Weapon};
use fight_net::{
    AdvanceOutcome, FightUpdate, NetEvent, NetGame, NetStage, PacketSocket, PlayerProfile,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default)]
pub struct NetworkConditions {
    pub loss_percent: i32,
    pub duplicate_percent: i32,
    pub delay_ms: (i32, i32),
    pub stall_percent_per_second: i32,
    pub stall_ms: (i32, i32),
    pub noise_percent: i32,
    pub straggler_percent: i32,
    pub straggler_ms: (i32, i32),
}

struct Network {
    now: Duration,
    conditions: NetworkConditions,
    random: SeededRandom,
    stalled_until: Duration,
    sent: u64,
    in_flight: BTreeMap<(Duration, u64), (SocketAddr, SocketAddr, Vec<u8>)>,
    silent_until: BTreeMap<SocketAddr, Duration>,
    record: Option<Vec<Packet>>,
}

#[derive(Clone)]
pub struct Packet {
    pub from: SocketAddr,
    pub to: SocketAddr,
    pub bytes: Vec<u8>,
}

#[derive(Clone)]
pub struct SimulatedNetwork(Rc<RefCell<Network>>);

pub struct SimulatedSocket {
    address: SocketAddr,
    network: SimulatedNetwork,
}

impl SimulatedNetwork {
    pub fn new(conditions: NetworkConditions, seed: u64) -> Self {
        Self(Rc::new(RefCell::new(Network {
            now: Duration::ZERO,
            conditions,
            random: SeededRandom::new(seed),
            stalled_until: Duration::ZERO,
            sent: 0,
            in_flight: BTreeMap::new(),
            silent_until: BTreeMap::new(),
            record: None,
        })))
    }

    pub fn socket(&self, address: SocketAddr) -> SimulatedSocket {
        SimulatedSocket {
            address,
            network: self.clone(),
        }
    }

    /// Everything that is sent from now on, as somebody who listens to the Wi-Fi hears it.
    pub fn start_record(&self) {
        self.0.borrow_mut().record = Some(Vec::new());
    }

    pub fn take_record(&self) -> Vec<Packet> {
        self.0.borrow_mut().record.take().unwrap_or_default()
    }

    pub fn inject(&self, packet: Packet) {
        let network = &mut *self.0.borrow_mut();
        network.sent += 1;
        network.in_flight.insert(
            (network.now, network.sent),
            (packet.from, packet.to, packet.bytes),
        );
    }

    pub fn now(&self) -> Duration {
        self.0.borrow().now
    }

    pub fn pass_time(&self, elapsed: Duration) {
        let mut network = self.0.borrow_mut();
        network.now += elapsed;
        let chance =
            f64::from(network.conditions.stall_percent_per_second) * elapsed.as_secs_f64() * 100.0;
        let has_recovered = network.now > network.stalled_until + Duration::from_millis(500);
        if f64::from(network.random.between(0, 9999)) < chance && has_recovered {
            let (shortest, longest) = network.conditions.stall_ms;
            network.stalled_until = network.now
                + Duration::from_millis(network.random.between(shortest, longest) as u64);
        }
    }

    pub fn stall_for(&self, stall: Duration) {
        let mut network = self.0.borrow_mut();
        network.stalled_until = network.now + stall;
    }

    pub fn silence_for(&self, address: SocketAddr, silence: Duration) {
        let mut network = self.0.borrow_mut();
        let until = network.now + silence;
        network.silent_until.insert(address, until);
    }

    pub fn cut_off(&self, address: SocketAddr) {
        self.silence_for(address, Duration::from_secs(100_000));
    }
}

impl PacketSocket for SimulatedSocket {
    fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        let network = &mut *self.network.0.borrow_mut();
        let conditions = network.conditions;
        if let Some(record) = &mut network.record {
            record.push(Packet {
                from: self.address,
                to,
                bytes: bytes.to_vec(),
            });
        }
        let is_silent = |address| {
            network
                .silent_until
                .get(address)
                .is_some_and(|until| network.now < *until)
        };
        if is_silent(&self.address) || is_silent(&to) || network.now < network.stalled_until {
            return;
        }
        let copies = 1 + i32::from(network.random.happens(conditions.duplicate_percent));
        for _ in 0..copies {
            if network.random.happens(conditions.loss_percent) {
                continue;
            }
            let mut bytes = bytes.to_vec();
            if network.random.happens(conditions.noise_percent) {
                let index = network.random.between(0, bytes.len() as i32 - 1) as usize;
                bytes[index] ^= 1 << network.random.between(0, 7);
            }
            let is_straggler = network.random.happens(conditions.straggler_percent);
            let (shortest, longest) = if is_straggler {
                conditions.straggler_ms
            } else {
                conditions.delay_ms
            };
            let arrival = network.now
                + Duration::from_millis(network.random.between(shortest, longest) as u64);
            network.sent += 1;
            network
                .in_flight
                .insert((arrival, network.sent), (self.address, to, bytes));
        }
    }

    fn receive(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        let network = &mut *self.network.0.borrow_mut();
        let key = network
            .in_flight
            .iter()
            .take_while(|((arrival, _), _)| *arrival <= network.now)
            .find(|(_, (_, to, _))| *to == self.address)
            .map(|(key, _)| *key)?;
        network
            .in_flight
            .remove(&key)
            .map(|(from, _, bytes)| (from, bytes))
    }
}

const FIREWALL_FORGETS_AFTER: Duration = Duration::from_secs(30);

/// Drops every packet from addresses nobody inside has written to, like desktop firewalls and routers do.
pub struct SocketBehindFirewall {
    socket: SimulatedSocket,
    conversations: BTreeMap<SocketAddr, Duration>,
}

impl SocketBehindFirewall {
    pub fn new(socket: SimulatedSocket) -> Self {
        Self {
            socket,
            conversations: BTreeMap::new(),
        }
    }
}

impl PacketSocket for SocketBehindFirewall {
    fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        assert!(
            bytes.len() <= 1200,
            "{} bytes could be split on the way",
            bytes.len()
        );
        self.conversations.insert(to, self.socket.network.now());
        self.socket.send(to, bytes);
    }

    fn receive(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        loop {
            let (from, bytes) = self.socket.receive()?;
            let now = self.socket.network.now();
            if let Some(last_packet) = self.conversations.get_mut(&from)
                && now.saturating_sub(*last_packet) < FIREWALL_FORGETS_AFTER
            {
                *last_packet = now;
                return Some((from, bytes));
            }
        }
    }
}

pub fn address(host: u8) -> SocketAddr {
    SocketAddr::from(([192, 168, 1, host], 27_800))
}

pub fn random_profile(name: &str, random: &mut SeededRandom) -> PlayerProfile {
    PlayerProfile {
        name: name.into(),
        choice: random_choice(random),
    }
}

pub fn random_choice(random: &mut SeededRandom) -> FighterChoice {
    FighterChoice {
        health_percent: random.between(60, 150),
        ..FighterChoice::new(
            FighterName::ALL[random.between(0, 11) as usize],
            Weapon::ALL[random.between(0, 13) as usize],
        )
    }
}

pub struct Machine<S: PacketSocket> {
    pub net_game: NetGame<S>,
    pub events: Vec<NetEvent>,
    pub seen_fight_events: Vec<(u32, FightEvent)>,
    pub happened: usize,
    pub corrected: usize,
    pub cancelled: usize,
    pub waits: u32,
    pub longest_wait: u32,
    current_wait: u32,
    bot: Bot,
    next_tick_at: Duration,
    clock_speed_percent: u32,
}

impl<S: PacketSocket> Machine<S> {
    pub fn new(net_game: NetGame<S>, seed: u64) -> Self {
        let bot = Bot::new(net_game.local_player(), BotLevel::Hard, seed);
        Self {
            net_game,
            events: Vec::new(),
            seen_fight_events: Vec::new(),
            happened: 0,
            corrected: 0,
            cancelled: 0,
            waits: 0,
            longest_wait: 0,
            current_wait: 0,
            bot,
            next_tick_at: Duration::ZERO,
            clock_speed_percent: 100,
        }
    }

    pub fn set_clock_speed(&mut self, percent: u32) {
        self.clock_speed_percent = percent;
    }

    pub fn run_frame(&mut self, now: Duration) {
        let new_events = self.net_game.poll(now);
        for event in &new_events {
            if let NetEvent::MatchStarted {
                setup,
                local_player,
                ..
            } = event
            {
                self.bot = Bot::new(
                    *local_player,
                    BotLevel::Hard,
                    setup.seed + *local_player as u64,
                );
                self.seen_fight_events.clear();
                self.next_tick_at = now;
            }
        }
        self.events.extend(new_events);
        while self.net_game.stage() == NetStage::Playing && now >= self.next_tick_at {
            self.next_tick_at += self.net_game.tick_length() * 100 / self.clock_speed_percent;
            let input = self
                .net_game
                .current_match()
                .map(|fight| self.bot.next_input(fight))
                .unwrap_or_default();
            if self.net_game.advance(now, input) == AdvanceOutcome::WaitingForPeer {
                self.waits += 1;
                self.current_wait += 1;
                self.longest_wait = self.longest_wait.max(self.current_wait);
            } else {
                self.current_wait = 0;
            }
        }
        for update in self.net_game.take_fight_updates() {
            self.apply(update);
        }
    }

    fn apply(&mut self, update: FightUpdate) {
        let mut remove = |event: &FightEvent| {
            let index = self
                .seen_fight_events
                .iter()
                .rposition(|(_, seen)| seen == event)
                .expect("only reported events are corrected or cancelled");
            self.seen_fight_events.remove(index);
        };
        match update {
            FightUpdate::Happened { tick, event } => {
                self.happened += 1;
                self.seen_fight_events.push((tick, event));
            }
            FightUpdate::Corrected { tick, before, now } => {
                self.corrected += 1;
                remove(&before);
                self.seen_fight_events.push((tick, now));
            }
            FightUpdate::Cancelled { event, .. } => {
                self.cancelled += 1;
                remove(&event);
            }
        }
    }

    pub fn has_seen(&self, wanted: impl Fn(&NetEvent) -> bool) -> bool {
        self.events.iter().any(wanted)
    }

    pub fn final_result(&self) -> (Option<(u32, u64)>, Option<usize>) {
        (
            self.net_game.latest_checksum(),
            self.net_game.confirmed_winner(),
        )
    }
}
