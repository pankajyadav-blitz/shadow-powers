//! Somebody on the same Wi-Fi who hears everything and can send packets under any address.
#[allow(dead_code)]
mod common;

use common::{
    Machine, NetworkConditions, Packet, SimulatedNetwork, SimulatedSocket, address, random_profile,
};
use fight_core::random::SeededRandom;
use fight_net::{BattleMode, NetEvent, NetGame, NetStage, TeamSecret};
use std::net::SocketAddr;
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
const KIND_PLACE: usize = 10;
const HELLO: u8 = 1;
const FINISH: u8 = 4;
const SEALED: u8 = 5;

struct Party {
    network: SimulatedNetwork,
    machines: Vec<Machine<SimulatedSocket>>,
    random: SeededRandom,
}

impl Party {
    fn new(mode: BattleMode, guests: u8, seed: u64) -> Self {
        let network = SimulatedNetwork::new(WIFI, seed);
        network.start_record();
        let mut random = SeededRandom::new(seed);
        let key = TeamSecret::from_word("blitz-team").join_key();
        let host = NetGame::host(
            network.socket(address(1)),
            random_profile("Host", &mut random),
            0,
            mode,
            Some(key.clone()),
            seed,
        );
        let mut machines = vec![Machine::new(host, seed)];
        for number in 2..2 + guests {
            let guest = NetGame::join(
                network.socket(address(number)),
                address(1).into(),
                random_profile("Secret", &mut random),
                Some(key.clone()),
                seed + u64::from(number),
            );
            machines.push(Machine::new(guest, seed));
        }
        Self {
            network,
            machines,
            random,
        }
    }

    fn run_frame(&mut self) {
        self.network.pass_time(FRAME);
        for machine in &mut self.machines {
            machine.run_frame(self.network.now());
        }
    }

    fn run_for(&mut self, duration: Duration) {
        let end = self.network.now() + duration;
        while self.network.now() < end {
            self.run_frame();
        }
    }

    fn start(&mut self) {
        self.run_for(Duration::from_secs(1));
        assert!(self.are_all_at(NetStage::Lobby));
        for machine in &mut self.machines {
            machine.net_game.set_ready(true);
        }
        self.run_for(Duration::from_secs(1));
        assert!(self.are_all_at(NetStage::Playing));
    }

    fn are_all_at(&self, stage: NetStage) -> bool {
        self.machines
            .iter()
            .all(|machine| machine.net_game.stage() == stage)
    }

    fn assert_undisturbed(&self) {
        for machine in &self.machines {
            let has_trouble = machine.has_seen(|event| {
                matches!(
                    event,
                    NetEvent::PlayerLeft { .. }
                        | NetEvent::HostLeft
                        | NetEvent::HostLost
                        | NetEvent::JoinFailed(_)
                        | NetEvent::Desynchronized { .. }
                )
            });
            assert!(!has_trouble, "{:?}", machine.events);
        }
    }
}

fn is_of_kind(packet: &Packet, kind: u8) -> bool {
    packet.bytes[KIND_PLACE] == kind
}

#[test]
fn names_and_moves_cannot_be_read() {
    let mut party = Party::new(BattleMode::Duel, 1, 1);
    party.start();
    party.run_for(Duration::from_secs(3));
    let record = party.network.take_record();
    assert!(
        record
            .iter()
            .filter(|packet| is_of_kind(packet, SEALED))
            .count()
            > 300
    );
    for packet in &record {
        assert!(!packet.bytes.windows(6).any(|part| part == b"Secret"));
    }
}

#[test]
fn replayed_changed_cut_and_shuffled_packets_do_not_disturb_a_fight() {
    for (mode, guests, seed) in [(BattleMode::Duel, 1, 2), (BattleMode::Teams, 3, 3)] {
        let mut party = Party::new(mode, guests, seed);
        party.start();
        let mut heard: Vec<Packet> = party.network.take_record();
        for _ in 0..60 * 20 {
            party.network.start_record();
            party.run_frame();
            heard.extend(party.network.take_record());
            for _ in 0..10 {
                let index = party.random.between(0, heard.len() as i32 - 1) as usize;
                let mut packet = heard[index].clone();
                let place = party.random.between(0, packet.bytes.len() as i32 - 1) as usize;
                match party.random.between(0, 4) {
                    0 => {}
                    1 => packet.bytes[place] ^= 1 << party.random.between(0, 7),
                    2 => packet.bytes.truncate(place),
                    3 => packet.bytes.extend([party.random.next_u64() as u8; 3]),
                    _ => std::mem::swap(&mut packet.from, &mut packet.to),
                }
                party.network.inject(packet);
            }
        }
        party.assert_undisturbed();
        assert!(party.are_all_at(NetStage::Playing));
        let ticks: Vec<u32> = party
            .machines
            .iter()
            .map(|machine| machine.net_game.current_match().unwrap().tick())
            .collect();
        assert!(ticks.iter().all(|tick| *tick > 60 * 19), "{ticks:?}");
        assert!(
            party
                .machines
                .iter()
                .all(|machine| machine.net_game.latest_checksum().is_some())
        );
    }
}

#[test]
fn a_farewell_of_an_earlier_game_ends_no_other_one() {
    let mut earlier = Party::new(BattleMode::Duel, 1, 5);
    earlier.start();
    earlier.network.start_record();
    let now = earlier.network.now();
    earlier.machines[1].net_game.leave(now);
    earlier.machines[0].net_game.leave(now);
    let farewells = earlier.network.take_record();
    assert!(farewells.len() >= 6);

    let mut party = Party::new(BattleMode::Duel, 1, 5);
    party.start();
    let current: Vec<Packet> = party.network.take_record();
    let current_header = |from: SocketAddr| {
        let newest = current.iter().rfind(|packet| packet.from == from).unwrap();
        newest.bytes[..27].to_vec()
    };
    for farewell in farewells {
        party.network.inject(farewell.clone());
        for counter_step in 1..60 {
            let mut forged = farewell.clone();
            forged.bytes[..27].copy_from_slice(&current_header(farewell.from));
            forged.bytes[19] = forged.bytes[19].wrapping_add(counter_step);
            party.network.inject(forged);
        }
        for kind in 0..9 {
            let mut plain = farewell.clone();
            plain.bytes.truncate(KIND_PLACE);
            plain.bytes.push(kind);
            party.network.inject(plain);
        }
    }
    party.run_for(Duration::from_secs(5));
    party.assert_undisturbed();
    assert!(party.are_all_at(NetStage::Playing));
}

#[test]
fn hellos_from_many_addresses_take_no_seats_and_get_no_long_answers() {
    let mut party = Party::new(BattleMode::Teams, 1, 6);
    party.run_for(Duration::from_secs(1));
    let heard = party.network.take_record();
    let hello = heard
        .iter()
        .find(|packet| is_of_kind(packet, HELLO) && packet.bytes[11] == 1);
    let finish = heard.iter().find(|packet| is_of_kind(packet, FINISH));
    let (hello, finish) = (hello.unwrap(), finish.unwrap());
    party.network.start_record();
    let (mut questions, mut asked_bytes) = (0u32, 0);
    for _ in 0..60 * 5 {
        for _ in 0..200 {
            questions += 1;
            let from = SocketAddr::from((questions.to_be_bytes(), 27_800));
            for known in [hello, finish] {
                asked_bytes += known.bytes.len();
                party.network.inject(Packet {
                    from,
                    ..known.clone()
                });
            }
        }
        party.run_frame();
    }
    let record = party.network.take_record();
    let answers: Vec<&Packet> = record
        .iter()
        .filter(|packet| packet.from == address(1) && packet.to != address(2))
        .collect();
    let answered_bytes: usize = answers.iter().map(|packet| packet.bytes.len()).sum();
    println!(
        "{questions} strangers: {} answers, {asked_bytes} bytes asked, {answered_bytes} answered",
        answers.len()
    );
    assert!(answers.iter().all(|packet| packet.bytes.len() <= 128));
    assert!(answers.len() <= 6100 && answered_bytes < asked_bytes);
    let people = party.machines[0]
        .net_game
        .seats()
        .iter()
        .filter(|seat| matches!(seat, fight_net::Occupant::Person { .. }))
        .count();
    assert_eq!(people, 2);
    party.assert_undisturbed();
    assert!(party.are_all_at(NetStage::Lobby));
}

#[test]
fn a_guest_gets_in_while_somebody_replays_its_own_handshake() {
    for seed in 0..50 {
        let mut party = Party::new(BattleMode::Duel, 1, seed);
        for _ in 0..120 {
            party.run_frame();
            let heard = party.network.take_record();
            for packet in &heard {
                party.network.inject(packet.clone());
                let mut changed = packet.clone();
                let place = party.random.between(0, packet.bytes.len() as i32 - 1) as usize;
                changed.bytes[place] ^= 4;
                party.network.inject(changed);
            }
            party.network.start_record();
        }
        party.assert_undisturbed();
        assert!(party.are_all_at(NetStage::Lobby), "seed {seed}");
    }
}
