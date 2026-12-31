#[allow(dead_code)]
mod common;

use common::{Machine, random_profile};
use fight_core::random::SeededRandom;
use fight_net::{HostFinder, JoinFailure, NetEvent, NetGame, NetStage, UdpPacketSocket};
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

type MatchResult = (Option<(u32, u64)>, Option<usize>);

const FRAME: Duration = Duration::from_micros(16_667);
const CLOCK_SPEED: u32 = 5;

struct FastClock(Instant);

impl FastClock {
    fn now(&self) -> Duration {
        self.0.elapsed() * CLOCK_SPEED
    }

    fn sleep_until_next_frame(&self) {
        thread::sleep(FRAME / 2 / CLOCK_SPEED);
    }
}

fn local(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn run_until(
    clock: &FastClock,
    machine: &mut Machine<UdpPacketSocket>,
    limit: Duration,
    is_done: impl Fn(&Machine<UdpPacketSocket>) -> bool,
) {
    let end = clock.now() + limit;
    while !is_done(machine) {
        assert!(
            clock.now() < end,
            "waited too long at {:?}: {:?}",
            machine.net_game.stage(),
            machine.events
        );
        machine.run_frame(clock.now());
        clock.sleep_until_next_frame();
    }
}

fn play_two_matches(clock: &FastClock, machine: &mut Machine<UdpPacketSocket>) -> Vec<MatchResult> {
    (0..2)
        .map(|_| {
            run_until(clock, machine, Duration::from_secs(20), |machine| {
                machine.net_game.stage() == NetStage::Lobby
            });
            machine.net_game.set_ready(true);
            run_until(clock, machine, Duration::from_secs(20), |machine| {
                machine.net_game.stage() == NetStage::Playing
            });
            run_until(clock, machine, Duration::from_secs(900), |machine| {
                machine.net_game.confirmed_winner().is_some()
            });
            let final_result = machine.final_result();
            machine.net_game.return_to_lobby();
            final_result
        })
        .collect()
}

#[test]
fn discovery_two_matches_and_a_vanishing_host() {
    let discovery_port = 47_911;
    let clock = &FastClock(Instant::now());
    let is_over = &AtomicBool::new(false);
    let mut random = SeededRandom::new(3);
    let host_profile = random_profile("Pankaj's PC", &mut random);
    let joiner_profile = random_profile("Friend", &mut random);
    let host_socket = UdpPacketSocket::open(0).unwrap();
    let host_port = host_socket.port().unwrap();

    thread::scope(|scope| {
        scope.spawn(move || {
            let mut random = SeededRandom::new(10);
            let intruder = UdpSocket::bind(local(0)).unwrap();
            while !is_over.load(Ordering::Relaxed) && clock.now() < Duration::from_secs(400) {
                let noise: Vec<u8> = (0..random.between(0, 1400))
                    .map(|_| random.next_u64() as u8)
                    .collect();
                intruder.send_to(&noise, local(host_port)).unwrap();
                thread::sleep(Duration::from_millis(2));
            }
        });
        let host = scope.spawn(move || {
            let mut machine = Machine::new(
                NetGame::host_and_announce(host_socket, host_profile, 1, discovery_port).unwrap(),
                1,
            );
            let results = play_two_matches(clock, &mut machine);
            run_until(clock, &mut machine, Duration::from_secs(1), |machine| {
                machine.net_game.peer().is_some()
            });
            results
        });
        let joiner = scope.spawn(move || {
            let mut finder = HostFinder::open_on(discovery_port).unwrap();
            let found = loop {
                let hosts = finder.poll(clock.now());
                if let Some(host) = hosts.first() {
                    assert_eq!(hosts.len(), 1, "{hosts:?}");
                    break host.clone();
                }
                clock.sleep_until_next_frame();
                assert!(
                    clock.now() < Duration::from_secs(10),
                    "no host was announced"
                );
            };
            assert_eq!(found.name, "Pankaj's PC");
            for _ in 0..60 {
                clock.sleep_until_next_frame();
                assert_eq!(finder.poll(clock.now()).len(), 1);
            }
            assert!(found.is_open && found.is_same_version && found.address.port() == host_port);
            let mut machine = Machine::new(
                NetGame::join_on_wifi(local(host_port), joiner_profile).unwrap(),
                2,
            );
            let results = play_two_matches(clock, &mut machine);
            run_until(clock, &mut machine, Duration::from_secs(6), |machine| {
                machine.has_seen(|event| *event == NetEvent::PlayerLost)
            });
            is_over.store(true, Ordering::Relaxed);
            assert!(!machine.has_seen(|event| matches!(event, NetEvent::Desynchronized { .. })));
            results
        });
        let host_results = host.join().unwrap();
        assert_eq!(host_results, joiner.join().unwrap());
        println!("{host_results:?}");
    });
}

fn packet_of_another_version(kind: u8) -> Vec<u8> {
    let mut bytes = b"SHDW".to_vec();
    bytes.extend(99u16.to_le_bytes());
    bytes.extend(5u32.to_le_bytes());
    bytes.push(kind);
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
    let mut joiner = NetGame::join_on_wifi(
        old_game.local_addr().unwrap(),
        random_profile("New", &mut random),
    )
    .unwrap();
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
    let mut host = NetGame::host(host_socket, random_profile("New", &mut random), 0, 1);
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
    let mut joiner =
        NetGame::join_on_wifi(closed_port, random_profile("Lonely", &mut random)).unwrap();
    let mut events = Vec::new();
    for frame in 0..300 {
        events.extend(joiner.poll(FRAME * frame));
    }
    assert_eq!(events, [NetEvent::JoinFailed(JoinFailure::HostNotFound)]);
}
