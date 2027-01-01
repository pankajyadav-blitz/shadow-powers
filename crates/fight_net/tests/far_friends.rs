//! Friends on different Wi-Fis: every router drops packets from addresses nobody inside has written to.
#[allow(dead_code)]
mod common;

use common::{Machine, NetworkConditions, SimulatedNetwork, SocketBehindFirewall, random_profile};
use fight_core::random::SeededRandom;
use fight_net::{
    BattleMode, FoundHost, HostFinder, MeetingPoint, Neighbourhood, NetEvent, NetGame, NetStage,
    NoticeBoard, TeamSecret,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::net::SocketAddr;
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

fn home(number: u16) -> SocketAddr {
    SocketAddr::from(([0x2402, number, 0, 0, 0, 0, 0, 1], 27_800))
}

struct Party {
    network: SimulatedNetwork,
    machines: Vec<Machine<SocketBehindFirewall>>,
}

impl Party {
    fn new(mode: BattleMode, guests: u16, seed: u64) -> Self {
        let network = SimulatedNetwork::new(INTERNET, seed);
        let mut random = SeededRandom::new(seed);
        let behind_router = |number| SocketBehindFirewall::new(network.socket(home(number)));
        let host = NetGame::host(
            behind_router(0),
            random_profile("Host", &mut random),
            0,
            mode,
            None,
            seed,
        );
        let mut machines = vec![Machine::new(host, seed)];
        for number in 1..=guests {
            let profile = random_profile("Friend", &mut random);
            let guest = NetGame::join(
                behind_router(number),
                home(0).into(),
                profile,
                None,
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
            party.machines[0].net_game.invite(&[home(number)]);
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
            |machine: &Machine<SocketBehindFirewall>| machine.net_game.confirmed_winner().is_some();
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
        Self::meet_from(word, vec![home(seat)], notices)
    }

    fn meet_from(
        word: &str,
        own_addresses: Vec<SocketAddr>,
        notices: &Notices,
    ) -> MeetingPoint<TownSquare> {
        MeetingPoint::on_board(&TeamSecret::from_word(word), own_addresses, |topic| {
            TownSquare {
                topic: topic.into(),
                read_count: notices.borrow().get(topic).map_or(0, Vec::len),
                notices: notices.clone(),
            }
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
        assert!(guest.search(seconds(5)).next().is_none());
        host.host(seconds(6), &mut party.machines[0].net_game);
        let found: Vec<FoundHost> = guest.search(seconds(7)).cloned().collect();
        assert_eq!(found.len(), 1);
        assert!(found[0].is_open && found[0].is_same_version && found[0].is_on_another_wifi());
        assert_eq!(
            (found[0].address, found[0].name.as_str()),
            (home(0), "Host")
        );
        assert!(stranger.search(seconds(7)).next().is_none());
        assert!(party.run_until(seconds(5), |party| party.is_everybody(NetStage::Lobby)));
        host.host(seconds(20), &mut party.machines[0].net_game);
        assert!(
            !guest.search(seconds(21)).next().unwrap().is_open,
            "the last place is taken"
        );
        drop(host);
        assert!(
            guest.search(seconds(22)).next().is_none(),
            "the host has left"
        );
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
        guest.search(now).for_each(drop);
    }
    let posted: usize = notices.borrow().values().map(Vec::len).sum();
    assert!(posted <= 24, "{posted} notices in ten minutes");
    let now = Duration::from_secs(600);
    assert_eq!(guest.search(now).count(), 1);
    assert!(
        guest
            .search(now + Duration::from_secs(611))
            .next()
            .is_none()
    );
}

#[test]
fn the_word_is_enough_in_a_large_building_without_ipv6() {
    let notices = Notices::default();
    let network = SimulatedNetwork::new(INTERNET, 3);
    let mut random = SeededRandom::new(3);
    let socket_at = |address| SocketBehindFirewall::new(network.socket(address));
    let key = TeamSecret::from_word("blitz-team").join_key();
    let (upstairs, downstairs) = (
        SocketAddr::from(([10, 20, 3, 4], 27_800)),
        SocketAddr::from(([10, 20, 90, 7], 27_800)),
    );
    let mut host = NetGame::host(
        socket_at(upstairs),
        random_profile("Host", &mut random),
        0,
        BattleMode::Duel,
        Some(key.clone()),
        3,
    );
    let nobody_near = Neighbourhood::of_addresses(Vec::new(), Vec::new());
    let mut finder = HostFinder::with(socket_at(downstairs), nobody_near);
    let mut host_meeting = TownSquare::meet_from("blitz-team", vec![upstairs], &notices);
    let mut guest_meeting = TownSquare::meet_from("blitz-team", vec![downstairs], &notices);
    let found = loop {
        let now = network.now();
        assert!(now < Duration::from_secs(4));
        host_meeting.host(now, &mut host);
        host.poll(now);
        for noticed in guest_meeting.search(now) {
            finder.also_ask(noticed);
        }
        if let [found] = finder.poll(now) {
            break found.clone();
        }
        network.pass_time(FRAME);
    };
    println!("found after {:.2?}", network.now());
    assert!(found.address == upstairs && !found.is_on_another_wifi());
    let profile = random_profile("Friend", &mut random);
    let mut guest = NetGame::join(finder.into_socket(), found.route(), profile, Some(key), 4);
    for _ in 0..120 {
        host.poll(network.now());
        guest.poll(network.now());
        network.pass_time(FRAME);
    }
    assert_eq!(guest.stage(), NetStage::Lobby);
}
