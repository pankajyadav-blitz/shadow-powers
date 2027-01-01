//! Friends on one Wi-Fi whose computers drop every packet they have not asked for.
#[allow(dead_code)]
mod common;

use common::{NetworkConditions, SimulatedNetwork, SocketBehindFirewall, address, random_profile};
use fight_core::random::SeededRandom;
use fight_net::{
    BattleMode, FoundHost, HostFinder, JoinFailure, JoinKey, Neighbourhood, NetEvent, NetGame,
    NetStage, TeamSecret,
};
use std::time::Duration;

const FRAME: Duration = Duration::from_micros(16_667);
const WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 0,
    duplicate_percent: 0,
    delay_ms: (1, 10),
    stall_percent_per_second: 0,
    stall_ms: (0, 0),
    noise_percent: 0,
    straggler_percent: 0,
    straggler_ms: (0, 0),
};
const LOSSY_WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 20,
    delay_ms: (1, 60),
    ..WIFI
};

fn whole_wifi() -> Neighbourhood {
    Neighbourhood::of_addresses(Vec::new(), (1..255).map(address).collect())
}

struct Room {
    network: SimulatedNetwork,
    random: SeededRandom,
    games: Vec<NetGame<SocketBehindFirewall>>,
    events: Vec<Vec<NetEvent>>,
    finder: Option<HostFinder<SocketBehindFirewall>>,
}

impl Room {
    fn new(conditions: NetworkConditions, seed: u64) -> Self {
        Self {
            network: SimulatedNetwork::new(conditions, seed),
            random: SeededRandom::new(seed),
            games: Vec::new(),
            events: Vec::new(),
            finder: None,
        }
    }

    fn socket(&self, number: u8) -> SocketBehindFirewall {
        SocketBehindFirewall::new(self.network.socket(address(number)))
    }

    fn open_game(&mut self, number: u8, mode: BattleMode, join_key: Option<JoinKey>) {
        let profile = random_profile("Host", &mut self.random);
        let seed = self.random.next_u64();
        let mut game = NetGame::host(self.socket(number), profile, 0, mode, join_key, seed);
        game.search_for_friends(whole_wifi());
        self.enter(game);
    }

    fn enter(&mut self, game: NetGame<SocketBehindFirewall>) {
        self.games.push(game);
        self.events.push(Vec::new());
    }

    fn search(&mut self, number: u8) {
        self.finder = Some(HostFinder::with(self.socket(number), whole_wifi()));
    }

    fn run_frame(&mut self) -> Vec<FoundHost> {
        let now = self.network.now();
        for (game, events) in self.games.iter_mut().zip(&mut self.events) {
            events.extend(game.poll(now));
        }
        let hosts = self
            .finder
            .as_mut()
            .map(|finder| finder.poll(now).to_vec())
            .unwrap_or_default();
        self.network.pass_time(FRAME);
        hosts
    }

    fn run_for(&mut self, duration: Duration) {
        let end = self.network.now() + duration;
        while self.network.now() < end {
            self.run_frame();
        }
    }

    fn time_to_find(&mut self) -> (FoundHost, Duration) {
        let began = self.network.now();
        loop {
            if let Some(host) = self.run_frame().into_iter().find(|host| host.is_open) {
                return (host, self.network.now() - began);
            }
            assert!(self.network.now() - began < Duration::from_secs(15));
        }
    }

    fn join(&mut self, host: &FoundHost, join_key: Option<JoinKey>) -> Duration {
        let began = self.network.now();
        let profile = random_profile("Guest", &mut self.random);
        let seed = self.random.next_u64();
        let socket = self.finder.take().unwrap().into_socket();
        self.enter(NetGame::join(socket, host.route(), profile, join_key, seed));
        while self.games.last().unwrap().stage() == NetStage::Joining {
            self.run_frame();
        }
        self.network.now() - began
    }

    fn newest_stage(&self) -> NetStage {
        self.games.last().unwrap().stage()
    }
}

fn describe(name: &str, mut times: Vec<Duration>) {
    times.sort();
    let middle = times[times.len() / 2];
    let slow = times[times.len() * 99 / 100];
    println!(
        "{name}: half within {middle:.2?}, 99 % within {slow:.2?}, longest {:.2?}, {} % within 3 seconds",
        times[times.len() - 1],
        times
            .iter()
            .filter(|time| **time <= Duration::from_secs(3))
            .count()
            * 100
            / times.len()
    );
}

#[test]
fn two_computers_behind_firewalls_find_each_other_and_join() {
    for (name, conditions) in [("no loss", WIFI), ("20 % loss", LOSSY_WIFI)] {
        for is_host_first in [true, false] {
            let (mut finding, mut joining) = (Vec::new(), Vec::new());
            for seed in 0..200 {
                let mut room = Room::new(conditions, seed);
                let (host, guest) = (room.random.between(1, 127), room.random.between(128, 254));
                let head_start = Duration::from_millis(room.random.between(0, 60_000) as u64);
                if is_host_first {
                    room.open_game(host as u8, BattleMode::Duel, None);
                    room.run_for(head_start);
                    room.search(guest as u8);
                } else {
                    room.search(guest as u8);
                    room.run_for(head_start);
                    room.open_game(host as u8, BattleMode::Duel, None);
                }
                let (found, time) = room.time_to_find();
                finding.push(time);
                joining.push(room.join(&found, None));
                assert_eq!(room.newest_stage(), NetStage::Lobby, "{:?}", room.events);
            }
            assert!(
                conditions.loss_percent > 0 || finding.iter().max() < Some(&Duration::from_secs(3))
            );
            describe(
                &format!("finding, host first {is_host_first}, {name}"),
                finding,
            );
            describe(
                &format!("joining, host first {is_host_first}, {name}"),
                joining,
            );
        }
    }
}

#[test]
fn four_computers_behind_firewalls_fill_a_room() {
    for (seed, conditions) in [(1, WIFI), (2, LOSSY_WIFI), (3, LOSSY_WIFI)] {
        let mut room = Room::new(conditions, seed);
        let key = TeamSecret::from_word("blitz-team").join_key();
        room.open_game(20, BattleMode::Teams, Some(key.clone()));
        for guest in [5, 120, 250] {
            room.search(guest);
            let (found, _) = room.time_to_find();
            assert!(found.needs_word);
            room.join(&found, Some(key.clone()));
            assert_eq!(room.newest_stage(), NetStage::Lobby);
            assert!(room.games.last().unwrap().is_protected_by_word());
        }
        room.run_for(Duration::from_secs(2));
        for game in &mut room.games {
            game.set_ready(true);
        }
        room.run_for(Duration::from_secs(2));
        assert!(
            room.games
                .iter()
                .all(|game| game.stage() == NetStage::Playing)
        );
    }
}

#[test]
fn only_the_right_team_word_opens_the_room() {
    let ours = TeamSecret::from_word("blitz-team").join_key();
    let theirs = TeamSecret::from_word("other-team").join_key();
    let attempts = [
        (Some(ours.clone()), Some(ours.clone()), None),
        (
            Some(ours.clone()),
            Some(theirs),
            Some(JoinFailure::WrongTeamWord),
        ),
        (Some(ours.clone()), None, Some(JoinFailure::TeamWordNeeded)),
        (None, Some(ours), None),
        (None, None, None),
    ];
    for (room_key, guest_key, expected) in attempts {
        for is_address_typed in [false, true] {
            let mut room = Room::new(WIFI, 4);
            room.open_game(20, BattleMode::Duel, room_key.clone());
            room.search(30);
            let (found, _) = room.time_to_find();
            let host = if is_address_typed {
                let socket = room.finder.take().unwrap().into_socket();
                let profile = random_profile("Guest", &mut room.random);
                room.enter(NetGame::join(
                    socket,
                    address(20).into(),
                    profile,
                    guest_key.clone(),
                    5,
                ));
                None
            } else {
                Some(found)
            };
            if let Some(host) = host {
                room.join(&host, guest_key.clone());
            }
            room.run_for(Duration::from_secs(1));
            match expected {
                Some(failure) => {
                    assert_eq!(room.events[1], [NetEvent::JoinFailed(failure)]);
                    assert_eq!(room.events[0], [], "the host is not disturbed");
                }
                None => {
                    assert_eq!(room.newest_stage(), NetStage::Lobby);
                    let is_protected = room_key.is_some();
                    assert!(
                        room.games
                            .iter()
                            .all(|game| game.is_protected_by_word() == is_protected)
                    );
                }
            }
        }
    }
}

#[test]
fn nobody_is_searched_for_once_the_room_is_full() {
    let mut room = Room::new(WIFI, 6);
    room.open_game(20, BattleMode::Duel, None);
    room.search(30);
    let (found, _) = room.time_to_find();
    room.join(&found, None);
    room.run_for(Duration::from_secs(1));
    room.network.start_record();
    room.run_for(Duration::from_secs(15));
    let (host, guest) = (address(20), address(30));
    for packet in room.network.take_record() {
        assert!([(host, guest), (guest, host)].contains(&(packet.from, packet.to)));
    }
}

#[test]
fn searching_needs_little_of_the_wifi() {
    let mut room = Room::new(WIFI, 7);
    room.open_game(20, BattleMode::Duel, None);
    for (name, seconds) in [("first ten seconds", 10), ("next minute", 60)] {
        room.network.start_record();
        room.run_for(Duration::from_secs(seconds));
        let record = room.network.take_record();
        let bytes: usize = record.iter().map(|packet| packet.bytes.len()).sum();
        println!(
            "{name}: {} packets and {} bytes a second",
            record.len() as u64 / seconds,
            bytes as u64 / seconds
        );
        assert!(record.len() as u64 / seconds < 180);
    }
}
