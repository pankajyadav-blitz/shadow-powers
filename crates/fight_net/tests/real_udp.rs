#[allow(dead_code)]
mod common;

use common::{Machine, random_profile};
use fight_core::random::SeededRandom;
use fight_net::{
    BattleMode, FoundHost, HostFinder, JoinFailure, Neighbourhood, NetEvent, NetGame, NetStage,
    PlayerProfile, UdpPacketSocket, random_seed,
};
use std::net::{SocketAddr, UdpSocket};
use std::thread;
use std::time::Duration;

const FRAME: Duration = Duration::from_micros(16_667);
const FRAME_ON_A_REAL_CLOCK: Duration = Duration::from_millis(1);

fn local(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn join(host: SocketAddr, profile: PlayerProfile) -> NetGame<UdpPacketSocket> {
    let socket = UdpPacketSocket::open(0).unwrap();
    NetGame::join(socket, host.into(), profile, None, random_seed())
}

// Game time passes frame by frame, so that a busy machine cannot starve one player into a lost connection.
struct LanParty {
    now: Duration,
    machines: Vec<Machine<UdpPacketSocket>>,
    finder: HostFinder,
    host_port: u16,
    intruder: UdpSocket,
    random: SeededRandom,
}

impl LanParty {
    fn new(mode: BattleMode) -> Self {
        let mut random = SeededRandom::new(3);
        let finder_socket = UdpPacketSocket::open(0).unwrap();
        let finder_address = local(finder_socket.port().unwrap());
        let host_socket = UdpPacketSocket::open(0).unwrap();
        let host_port = host_socket.port().unwrap();
        let profile = random_profile("Pankaj's PC", &mut random);
        let knocking_at = |address| Neighbourhood::of_addresses(Vec::new(), vec![address]);
        let finder = HostFinder::with(finder_socket, knocking_at(local(host_port)));
        let host = NetGame::host_among(
            host_socket,
            knocking_at(finder_address),
            profile,
            1,
            mode,
            None,
        )
        .unwrap();
        assert_eq!(host.port(), Some(host_port));
        Self {
            now: Duration::ZERO,
            machines: vec![Machine::new(host, 1)],
            finder,
            host_port,
            intruder: UdpSocket::bind(local(0)).unwrap(),
            random,
        }
    }

    fn add_guest(&mut self, number: usize) {
        let profile = random_profile(&format!("Friend {number}"), &mut self.random);
        let guest = join(local(self.host_port), profile);
        self.machines.push(Machine::new(guest, number as u64));
    }

    fn run_frame(&mut self) {
        let noise: Vec<u8> = (0..self.random.between(0, 1400))
            .map(|_| self.random.next_u64() as u8)
            .collect();
        self.intruder
            .send_to(&noise, local(self.host_port))
            .unwrap();
        for machine in &mut self.machines {
            machine.run_frame(self.now);
        }
        self.now += FRAME;
        thread::sleep(FRAME_ON_A_REAL_CLOCK);
    }

    fn run_until(&mut self, limit: Duration, is_done: impl Fn(&Self) -> bool) {
        let end = self.now + limit;
        while !is_done(self) {
            assert!(
                self.now < end,
                "waited too long: {:?}",
                self.machines
                    .iter()
                    .map(|machine| (machine.net_game.stage(), &machine.events))
                    .collect::<Vec<_>>()
            );
            self.run_frame();
        }
    }

    fn have_all(&self, meet: impl Fn(&Machine<UdpPacketSocket>) -> bool) -> bool {
        self.machines.iter().all(meet)
    }

    fn find_host(&mut self, is_wanted: impl Fn(&FoundHost) -> bool) -> FoundHost {
        for _ in 0..600 {
            self.run_frame();
            let hosts = self.finder.poll(self.now);
            assert!(hosts.len() <= 1, "{hosts:?}");
            if let Some(host) = hosts.iter().find(|host| is_wanted(host)) {
                return host.clone();
            }
        }
        panic!("the host was not announced as expected");
    }

    fn play_match(&mut self) {
        for machine in &mut self.machines {
            machine.net_game.return_to_lobby();
            machine.net_game.set_ready(true);
        }
        self.run_until(Duration::from_secs(20), |party| {
            party.have_all(|machine| {
                machine.net_game.stage() == NetStage::Playing
                    && machine.net_game.confirmed_winner().is_none()
            })
        });
        self.run_until(Duration::from_secs(900), |party| {
            party.have_all(|machine| machine.net_game.confirmed_winner().is_some())
        });
        let host_ending = self.machines[0].final_result();
        println!("{host_ending:?}");
        assert!(self.have_all(|machine| machine.final_result() == host_ending));
        assert!(self.have_all(|machine| !machine.has_seen(|event| {
            matches!(
                event,
                NetEvent::Desynchronized { .. } | NetEvent::PlayerLeft { .. }
            )
        })));
    }
}

fn play_with_discovery_until_the_host_vanishes(mode: BattleMode, people: usize) {
    let seat_count = if mode == BattleMode::Duel { 2 } else { 4 };
    let mut party = LanParty::new(mode);
    let found = party.find_host(|_| true);
    assert_eq!(found.name, "Pankaj's PC");
    assert!(found.is_open && found.is_same_version && found.address.port() == party.host_port);
    assert_eq!((found.people, found.seats), (1, seat_count));

    for number in 1..people {
        party.add_guest(number);
    }
    party.run_until(Duration::from_secs(4), |party| {
        party.have_all(|machine| machine.net_game.stage() == NetStage::Lobby)
    });
    let filled = party.find_host(|host| usize::from(host.people) == people);
    assert_eq!(filled.is_open, people < usize::from(seat_count));

    party.play_match();
    party.play_match();
    party.machines.remove(0);
    party.run_until(Duration::from_millis(3300), |party| {
        party.have_all(|machine| machine.has_seen(|event| *event == NetEvent::HostLost))
    });
}

#[test]
fn a_duel_between_two_computers_with_discovery() {
    play_with_discovery_until_the_host_vanishes(BattleMode::Duel, 2);
}

#[test]
fn teams_of_three_computers_with_discovery() {
    play_with_discovery_until_the_host_vanishes(BattleMode::Teams, 3);
}

#[test]
fn teams_of_four_computers_with_discovery() {
    play_with_discovery_until_the_host_vanishes(BattleMode::Teams, 4);
}

fn packet_of_another_version(kind: u8) -> Vec<u8> {
    let mut bytes = b"SHDW".to_vec();
    bytes.extend(99u16.to_le_bytes());
    bytes.extend(5u32.to_le_bytes());
    bytes.push(kind);
    bytes.extend([0; 25]);
    let seal = bytes.iter().fold(0x811C_9DC5u32, |seal, byte| {
        (seal ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    });
    bytes.extend(seal.to_le_bytes());
    bytes
}

#[test]
fn different_versions_get_a_clear_answer() {
    let old_game = UdpSocket::bind(local(0)).unwrap();
    old_game
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut random = SeededRandom::new(3);
    let mut joiner = join(
        old_game.local_addr().unwrap(),
        random_profile("New", &mut random),
    );
    joiner.poll(Duration::ZERO);
    let mut buffer = [0; 1500];
    let (_, joiner_address) = old_game.recv_from(&mut buffer).unwrap();
    old_game
        .send_to(&packet_of_another_version(3), joiner_address)
        .unwrap();
    thread::sleep(Duration::from_millis(50));
    let events = joiner.poll(Duration::from_millis(50));
    assert!(
        matches!(events[..], [NetEvent::JoinFailed(JoinFailure::OtherVersion { theirs, .. })] if theirs.protocol == 99),
        "{events:?}"
    );

    let host_socket = UdpPacketSocket::open(0).unwrap();
    let host_port = host_socket.port().unwrap();
    let mut host = NetGame::host(
        host_socket,
        random_profile("New", &mut random),
        0,
        BattleMode::Teams,
        None,
        1,
    );
    old_game
        .send_to(&packet_of_another_version(1), local(host_port))
        .unwrap();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(host.poll(Duration::ZERO), []);
    let (length, _) = old_game.recv_from(&mut buffer).unwrap();
    assert_eq!(buffer[..4], *b"SHDW");
    assert!(length > 11);
    assert_eq!(host.stage(), NetStage::WaitingForPlayer);
}

#[test]
fn a_closed_port_on_the_other_side_is_not_fatal() {
    let mut random = SeededRandom::new(3);
    let closed_port = UdpSocket::bind(local(0)).unwrap().local_addr().unwrap();
    let mut joiner = join(closed_port, random_profile("Lonely", &mut random));
    let mut events = Vec::new();
    for frame in 0..400 {
        events.extend(joiner.poll(FRAME * frame));
    }
    assert_eq!(events, [NetEvent::JoinFailed(JoinFailure::HostNotFound)]);
}
