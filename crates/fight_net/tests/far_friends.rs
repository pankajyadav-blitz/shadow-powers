//! Friends on different Wi-Fis: every router drops packets from addresses nobody inside has written to.
#[allow(dead_code)]
mod common;

use common::{Machine, NetworkConditions, SimulatedNetwork, SimulatedSocket, random_profile};
use fight_core::random::SeededRandom;
use fight_net::{
    BattleMode, FoundHost, MeetingPoint, NetEvent, NetGame, NetStage, NoticeBoard, PacketSocket,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::rc::Rc;
use std::time::Duration;

const FRAME: Duration = Duration::from_micros(16_667);
const INTERNET: NetworkConditions = NetworkConditions {
    loss_percent: 2,
    duplicate_percent: 1,
    delay_ms: (12, 35),
    stall_percent_per_second: 0,
    stall_ms: (0, 0),
    noise_percent: 0,
    straggler_percent: 0,
    straggler_ms: (0, 0),
};

struct SocketBehindRouter {
    socket: SimulatedSocket,
    written_to: HashSet<SocketAddr>,
    is_ipv6_fit: bool,
}

impl PacketSocket for SocketBehindRouter {
    fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        self.is_ipv6_fit &= bytes.len() <= 1232;
        assert!(
            self.is_ipv6_fit,
            "{} bytes would be split on the way",
            bytes.len()
        );
        self.written_to.insert(to);
        self.socket.send(to, bytes);
    }

    fn receive(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        loop {
            let (from, bytes) = self.socket.receive()?;
            if self.written_to.contains(&from) {
                return Some((from, bytes));
            }
        }
    }
}

fn home(number: u16) -> SocketAddr {
    SocketAddr::from(([0x2402, number, 0, 0, 0, 0, 0, 1], 27_800))
}

struct Party {
    network: SimulatedNetwork,
    machines: Vec<Machine<SocketBehindRouter>>,
}

impl Party {
    fn new(mode: BattleMode, guests: u16, seed: u64) -> Self {
        let network = SimulatedNetwork::new(INTERNET, seed);
        let mut random = SeededRandom::new(seed);
        let behind_router = |number| SocketBehindRouter {
            socket: network.socket(home(number)),
            written_to: HashSet::new(),
            is_ipv6_fit: true,
        };
        let host = NetGame::host(
            behind_router(0),
            random_profile("Host", &mut random),
            0,
            mode,
            seed,
        );
        let mut machines = vec![Machine::new(host, seed)];
        for number in 1..=guests {
            let profile = random_profile("Friend", &mut random);
            let guest = NetGame::join(
                behind_router(number),
                home(0),
                profile,
                seed + u64::from(number),
            );
            machines.push(Machine::new(guest, seed + u64::from(number)));
        }
        Self { network, machines }
    }

    fn run_until(&mut self, limit: Duration, is_done: impl Fn(&Self) -> bool) -> bool {
        let end = self.network.now() + limit;
        while !is_done(self) {
            if self.network.now() >= end {
                return false;
            }
            let now = self.network.now();
            for machine in &mut self.machines {
                machine.run_frame(now);
            }
            self.network.pass_time(FRAME);
        }
        true
    }

    fn is_everybody(&self, stage: NetStage) -> bool {
        self.machines
            .iter()
            .all(|machine| machine.net_game.stage() == stage)
    }
}

#[test]
fn nobody_gets_in_without_an_invitation() {
    let mut party = Party::new(BattleMode::Duel, 1, 1);
    assert!(!party.run_until(Duration::from_secs(60), |party| {
        party.is_everybody(NetStage::Lobby)
    }));
    assert_eq!(
        party.machines[1].net_game.stage(),
        NetStage::Joining,
        "the friend keeps trying"
    );
}

#[test]
fn invited_friends_join_and_play_whole_matches() {
    for (mode, guests, seed) in [
        (BattleMode::Duel, 1, 2),
        (BattleMode::Teams, 1, 3),
        (BattleMode::Teams, 3, 4),
        (BattleMode::Teams, 2, 5),
    ] {
        let mut party = Party::new(mode, guests, seed);
        party.run_until(Duration::from_secs(20), |_| false);
        for number in 1..=guests {
            party.machines[0].net_game.invite_from_afar(home(number));
        }
        assert!(party.run_until(Duration::from_secs(5), |party| {
            party.is_everybody(NetStage::Lobby)
        }));
        for machine in &mut party.machines {
            machine.net_game.set_ready(true);
        }
        assert!(party.run_until(Duration::from_secs(5), |party| {
            party.is_everybody(NetStage::Playing)
        }));
        let has_finished =
            |machine: &Machine<SocketBehindRouter>| machine.net_game.confirmed_winner().is_some();
        assert!(party.run_until(Duration::from_secs(700), |party| {
            party.machines.iter().all(has_finished)
        }));
        let winner = party.machines[0].net_game.confirmed_winner();
        for machine in &party.machines {
            assert_eq!(machine.net_game.confirmed_winner(), winner);
            let troubles = |event: &NetEvent| {
                matches!(
                    event,
                    NetEvent::Desynchronized { .. }
                        | NetEvent::ConnectionStalled
                        | NetEvent::PlayerLeft { .. }
                        | NetEvent::HostLost
                )
            };
            assert!(!machine.events.iter().any(troubles), "{:?}", machine.events);
            println!("{mode:?} {guests} guests: {:?}", machine.net_game.status());
        }
    }
}

type Notices = Rc<RefCell<BTreeMap<String, Vec<String>>>>;

struct TownSquare {
    topic: String,
    notices: Notices,
    read_count: usize,
}

impl TownSquare {
    fn meet(word: &str, seat: u16, notices: &Notices) -> MeetingPoint<TownSquare> {
        let IpAddr::V6(own_address) = home(seat).ip() else {
            unreachable!()
        };
        Self::meet_from(word, own_address, notices)
    }

    fn meet_from(word: &str, own_address: Ipv6Addr, notices: &Notices) -> MeetingPoint<TownSquare> {
        MeetingPoint::on_board(word, own_address, |topic| TownSquare {
            topic: topic.into(),
            read_count: notices.borrow().get(topic).map_or(0, Vec::len),
            notices: notices.clone(),
        })
    }
}

impl NoticeBoard for TownSquare {
    fn post(&mut self, notice: String) {
        self.notices
            .borrow_mut()
            .entry(self.topic.clone())
            .or_default()
            .push(notice);
    }

    fn read(&mut self) -> Option<String> {
        let notice = self
            .notices
            .borrow()
            .get(&self.topic)?
            .get(self.read_count)?
            .clone();
        self.read_count += 1;
        Some(notice)
    }

    fn is_reachable(&self) -> bool {
        true
    }
}

#[test]
fn friends_with_the_same_word_find_each_other() {
    let notices = Notices::default();
    for does_host_come_first in [true, false] {
        let mut party = Party::new(BattleMode::Duel, 1, 9);
        let mut host = TownSquare::meet("Blitz-Team", 0, &notices);
        let seconds = Duration::from_secs;
        if does_host_come_first {
            host.host(seconds(1), &mut party.machines[0].net_game);
        }
        let mut guest = TownSquare::meet("blitz-team", 1, &notices);
        let mut stranger = TownSquare::meet("other-team", 2, &notices);
        assert!(guest.search(seconds(5)).is_empty());
        host.host(seconds(6), &mut party.machines[0].net_game);
        let found: Vec<FoundHost> = guest.search(seconds(7)).to_vec();
        assert_eq!(found.len(), 1);
        assert!(found[0].is_open && found[0].is_same_version && found[0].is_on_another_wifi());
        assert_eq!(
            (found[0].address, found[0].name.as_str()),
            (home(0), "Host")
        );
        assert!(stranger.search(seconds(7)).is_empty());
        assert!(party.run_until(seconds(5), |party| party.is_everybody(NetStage::Lobby)));
        host.host(seconds(20), &mut party.machines[0].net_game);
        assert!(
            !guest.search(seconds(21))[0].is_open,
            "the last place is taken"
        );
        drop(host);
        assert!(guest.search(seconds(22)).is_empty(), "the host has left");
    }
}

#[test]
fn a_silent_host_is_forgotten_and_few_notices_are_posted() {
    let notices = Notices::default();
    let mut party = Party::new(BattleMode::Teams, 1, 10);
    let mut guest = TownSquare::meet("blitz-team", 1, &notices);
    let mut host = TownSquare::meet("blitz-team", 0, &notices);
    for tick in 0..60 * 600 {
        let now = FRAME * tick;
        host.host(now, &mut party.machines[0].net_game);
        guest.search(now);
    }
    let posted: usize = notices.borrow().values().map(Vec::len).sum();
    assert!(posted <= 24, "{posted} notices in ten minutes");
    let now = Duration::from_secs(600);
    assert_eq!(guest.search(now).len(), 1);
    assert!(guest.search(now + Duration::from_secs(131)).is_empty());
}
