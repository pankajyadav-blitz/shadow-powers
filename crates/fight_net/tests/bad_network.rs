#[allow(dead_code)]
mod common;

use common::{
    Machine, NetworkConditions, SimulatedNetwork, SimulatedSocket, address, random_choice,
    random_profile,
};
use fight_core::random::SeededRandom;
use fight_core::{BotLevel, FightEvent, FighterChoice, MatchPhase, MatchSetup, team_of};
use fight_net::{BattleMode, JoinFailure, NetEvent, NetGame, NetStage, Occupant};
use std::time::Duration;

const FRAME: Duration = Duration::from_micros(16_667);
const MATCH_LIMIT: Duration = Duration::from_secs(1500);

const QUIET_WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 0,
    duplicate_percent: 0,
    delay_ms: (2, 10),
    stall_percent_per_second: 0,
    stall_ms: (0, 0),
    noise_percent: 0,
    straggler_percent: 0,
    straggler_ms: (0, 0),
};

const GOOD_WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 1,
    delay_ms: (1, 12),
    ..QUIET_WIFI
};

const BUSY_WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 8,
    duplicate_percent: 4,
    delay_ms: (2, 50),
    noise_percent: 1,
    ..QUIET_WIFI
};

const TERRIBLE_WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 20,
    duplicate_percent: 10,
    delay_ms: (0, 120),
    noise_percent: 2,
    ..QUIET_WIFI
};

const STALLING_WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 10,
    duplicate_percent: 5,
    delay_ms: (0, 80),
    stall_percent_per_second: 5,
    stall_ms: (100, 2000),
    noise_percent: 1,
    ..QUIET_WIFI
};

const HARDLY_WORKING_WIFI: NetworkConditions = NetworkConditions {
    loss_percent: 60,
    delay_ms: (0, 150),
    ..QUIET_WIFI
};

const WIFI_WITH_STRAGGLERS: NetworkConditions = NetworkConditions {
    loss_percent: 5,
    duplicate_percent: 30,
    delay_ms: (0, 60),
    straggler_percent: 10,
    straggler_ms: (500, 9000),
    ..QUIET_WIFI
};

type SimulatedMachine = Machine<SimulatedSocket>;

struct Party {
    network: SimulatedNetwork,
    machines: Vec<SimulatedMachine>,
    random: SeededRandom,
    addresses_given: u8,
}

impl Party {
    fn new(
        conditions: NetworkConditions,
        mode: BattleMode,
        computer_count: usize,
        seed: u64,
    ) -> Self {
        let mut random = SeededRandom::new(seed);
        let network = SimulatedNetwork::new(conditions, random.next_u64());
        let host = NetGame::host(
            network.socket(address(1)),
            random_profile("Host", &mut random),
            2,
            mode,
            None,
            random.next_u64(),
        );
        let mut party = Self {
            network,
            machines: vec![Machine::new(host, seed)],
            random,
            addresses_given: 1,
        };
        for _ in 1..computer_count {
            party.add_guest();
        }
        party
    }

    fn add_guest(&mut self) -> usize {
        self.addresses_given += 1;
        let guest = NetGame::join(
            self.network.socket(address(self.addresses_given)),
            address(1).into(),
            random_profile(&format!("Guest {}", self.addresses_given), &mut self.random),
            None,
            self.random.next_u64(),
        );
        self.machines
            .push(Machine::new(guest, self.random.next_u64()));
        self.machines.len() - 1
    }

    fn run_frame(&mut self) {
        let pause = FRAME / self.machines.len() as u32;
        for machine in &mut self.machines {
            self.network.pass_time(pause);
            machine.run_frame(self.network.now());
        }
    }

    fn run_for(&mut self, duration: Duration) {
        let end = self.network.now() + duration;
        while self.network.now() < end {
            self.run_frame();
        }
    }

    fn run_until(&mut self, limit: Duration, is_done: impl Fn(&Self) -> bool) {
        let end = self.network.now() + limit;
        while !is_done(self) {
            assert!(
                self.network.now() < end,
                "waited too long: {:?}",
                self.machines
                    .iter()
                    .map(|machine| (machine.net_game.stage(), &machine.events))
                    .collect::<Vec<_>>()
            );
            self.run_frame();
        }
    }

    fn are_all_at(&self, stage: NetStage) -> bool {
        self.machines
            .iter()
            .all(|machine| machine.net_game.stage() == stage)
    }

    fn have_all_seen(&self, wanted: impl Fn(&NetEvent) -> bool) -> bool {
        self.machines
            .iter()
            .all(|machine| machine.has_seen(&wanted))
    }

    fn gather(&mut self) {
        let people = self.machines.len();
        self.run_until(Duration::from_secs(8), |party| {
            party.are_all_at(NetStage::Lobby)
                && party
                    .machines
                    .iter()
                    .all(|machine| people_in(machine).len() == people)
        });
    }

    fn start(&mut self) {
        for machine in &mut self.machines {
            machine.net_game.set_ready(true);
        }
        self.run_until(Duration::from_secs(8), |party| {
            party.are_all_at(NetStage::Playing)
        });
    }

    fn gather_and_start(&mut self) {
        self.gather();
        self.start();
    }

    fn finish_match(&mut self) {
        self.run_until(MATCH_LIMIT, |party| {
            party
                .machines
                .iter()
                .all(|machine| machine.net_game.confirmed_winner().is_some())
        });
        self.assert_same_ending();
    }

    fn assert_same_ending(&self) {
        let host = &self.machines[0];
        for machine in &self.machines {
            assert_eq!(host.final_result(), machine.final_result());
            assert!(
                !machine.has_seen(|event| matches!(event, NetEvent::Desynchronized { .. })),
                "{:?}",
                machine.events
            );
            assert_eq!(
                confirmed_fight_events(host),
                confirmed_fight_events(machine)
            );
        }
    }

    fn return_all_to_lobby(&mut self) {
        for machine in &mut self.machines {
            machine.net_game.return_to_lobby();
        }
    }

    fn tick_of(&self, index: usize) -> u32 {
        self.machines[index]
            .net_game
            .current_match()
            .unwrap()
            .tick()
    }

    fn run_until_tick(&mut self, tick: u32) {
        self.run_until(MATCH_LIMIT, |party| party.tick_of(0) >= tick);
    }

    fn lose_by_cable(&mut self, index: usize) -> SimulatedMachine {
        let lost = self.machines.remove(index);
        self.network.cut_off(address(index as u8 + 1));
        lost
    }
}

fn confirmed_fight_events(machine: &SimulatedMachine) -> Vec<(u32, String)> {
    let (final_tick, _) = machine.net_game.latest_checksum().unwrap();
    let mut events: Vec<_> = machine
        .seen_fight_events
        .iter()
        .filter(|(tick, _)| *tick < final_tick)
        .map(|(tick, event)| (*tick, format!("{event:?}")))
        .collect();
    events.sort();
    events
}

fn people_in(machine: &SimulatedMachine) -> Vec<(usize, String)> {
    machine
        .net_game
        .seats()
        .into_iter()
        .enumerate()
        .filter_map(|(seat, occupant)| match occupant {
            Occupant::Person { name, .. } => Some((seat, name)),
            _ => None,
        })
        .collect()
}

fn choice_in_seat(machine: &SimulatedMachine, seat: usize) -> Option<FighterChoice> {
    match machine.net_game.seats().get(seat)? {
        Occupant::Person { choice, .. } | Occupant::Computer { choice, .. } => Some(*choice),
        Occupant::Empty => None,
    }
}

type SeenStart = (MatchSetup, u8, Vec<String>);

fn starts_seen(machine: &SimulatedMachine) -> Vec<SeenStart> {
    machine
        .events
        .iter()
        .filter_map(|event| match event {
            NetEvent::MatchStarted {
                setup,
                arena,
                names,
                ..
            } => Some((setup.clone(), *arena, names.clone())),
            _ => None,
        })
        .collect()
}

fn is_player_left(event: &NetEvent) -> bool {
    matches!(event, NetEvent::PlayerLeft { .. })
}

fn play_many(
    name: &str,
    conditions: NetworkConditions,
    mode: BattleMode,
    computer_count: usize,
    matches: u64,
) {
    let (mut ticks, mut rollbacks, mut deepest, mut waits, mut longest_wait) =
        (0u64, 0u64, 0, 0u64, 0);
    for seed in 0..matches {
        let mut party = Party::new(conditions, mode, computer_count, seed * 7919 + 1);
        party.gather_and_start();
        party.finish_match();
        for machine in &party.machines {
            let status = machine.net_game.status();
            rollbacks += u64::from(status.rollback_count);
            deepest = deepest.max(status.deepest_rollback_ticks);
            waits += u64::from(machine.waits);
            longest_wait = longest_wait.max(machine.longest_wait);
        }
        ticks += u64::from(party.machines[0].net_game.latest_checksum().unwrap().0);
    }
    println!(
        "{name}, {mode:?}, {computer_count} computers: {matches} matches, {ticks} ticks, {rollbacks} rollbacks (deepest {deepest} ticks), waited {:.2} % of ticks (longest {longest_wait})",
        waits as f64 * 100.0 / (ticks * computer_count as u64) as f64
    );
    assert!(deepest <= 8);
}

#[test]
fn duels_on_good_wifi() {
    play_many("good wifi", GOOD_WIFI, BattleMode::Duel, 2, 100);
}

#[test]
fn duels_on_busy_wifi() {
    play_many("busy wifi", BUSY_WIFI, BattleMode::Duel, 2, 100);
}

#[test]
fn duels_on_terrible_wifi() {
    play_many("terrible wifi", TERRIBLE_WIFI, BattleMode::Duel, 2, 100);
}

#[test]
fn duels_on_stalling_wifi() {
    play_many("stalling wifi", STALLING_WIFI, BattleMode::Duel, 2, 100);
}

#[test]
fn two_computers_in_teams_with_two_computer_fighters() {
    play_many("busy wifi", BUSY_WIFI, BattleMode::Teams, 2, 25);
}

#[test]
fn three_computers_in_teams_with_a_computer_fighter() {
    play_many("busy wifi", BUSY_WIFI, BattleMode::Teams, 3, 25);
}

#[test]
fn four_computers_in_teams_on_good_wifi() {
    play_many("good wifi", GOOD_WIFI, BattleMode::Teams, 4, 25);
}

#[test]
fn four_computers_in_teams_on_busy_wifi() {
    play_many("busy wifi", BUSY_WIFI, BattleMode::Teams, 4, 25);
}

#[test]
fn four_computers_in_teams_on_terrible_wifi() {
    play_many("terrible wifi", TERRIBLE_WIFI, BattleMode::Teams, 4, 25);
}

#[test]
fn four_computers_in_teams_on_stalling_wifi() {
    play_many("stalling wifi", STALLING_WIFI, BattleMode::Teams, 4, 25);
}

fn play_with_clock_speeds(clock_speeds: &[u32], seed: u64) {
    let mut party = Party::new(
        NetworkConditions {
            loss_percent: 2,
            ..QUIET_WIFI
        },
        BattleMode::Teams,
        clock_speeds.len(),
        seed,
    );
    for (machine, percent) in party.machines.iter_mut().zip(clock_speeds) {
        machine.set_clock_speed(*percent);
    }
    party.gather_and_start();
    let mut widest_gap = 0;
    while party
        .machines
        .iter()
        .any(|machine| machine.net_game.confirmed_winner().is_none())
    {
        party.run_frame();
        let ticks = (0..party.machines.len()).map(|index| party.tick_of(index));
        if party.machines[0].net_game.confirmed_winner().is_none() {
            widest_gap = widest_gap.max(ticks.clone().max().unwrap() - ticks.min().unwrap());
        }
        assert!(party.network.now() < MATCH_LIMIT);
    }
    party.assert_same_ending();
    let ticks = f64::from(party.machines[0].net_game.latest_checksum().unwrap().0);
    let shares_waited: Vec<f64> = party
        .machines
        .iter()
        .map(|machine| f64::from(machine.waits) / ticks)
        .collect();
    println!("clocks {clock_speeds:?}: widest gap {widest_gap} ticks, waited {shares_waited:.4?}");
    assert!(shares_waited.iter().all(|share| *share < 0.01));
    assert!(widest_gap <= 9, "{widest_gap}");
}

#[test]
fn one_guest_with_a_much_slower_clock_slows_everybody_down_smoothly() {
    play_with_clock_speeds(&[100, 96, 100, 100], 1);
    play_with_clock_speeds(&[100, 100, 96], 2);
}

#[test]
fn a_slow_host_and_a_fast_guest_stay_together() {
    play_with_clock_speeds(&[97, 100, 100], 3);
    play_with_clock_speeds(&[100, 102, 98, 100], 4);
}

#[test]
fn a_short_outage_of_everybody_pauses_and_resumes_the_fight() {
    let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 4, 3);
    party.gather_and_start();
    party.run_until_tick(300);
    party.network.stall_for(Duration::from_millis(2300));
    party.run_until(Duration::from_secs(1), |party| {
        party.have_all_seen(|event| *event == NetEvent::ConnectionStalled)
    });
    let paused_at = party.tick_of(0);
    party.run_until(Duration::from_secs(3), |party| {
        party.have_all_seen(|event| *event == NetEvent::ConnectionResumed)
    });
    assert!(party.tick_of(0) < paused_at + 20);
    party.finish_match();
    assert!(
        party
            .machines
            .iter()
            .all(|machine| !machine.has_seen(is_player_left))
    );
}

#[test]
fn everybody_waits_for_a_guest_that_is_silent_for_a_short_time() {
    let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 3, 5);
    party.gather_and_start();
    party.run_until_tick(400);
    party
        .network
        .silence_for(address(3), Duration::from_millis(2500));
    party.run_for(Duration::from_millis(1000));
    let paused_at = party.tick_of(1);
    assert!(party.have_all_seen(|event| *event == NetEvent::ConnectionStalled));
    assert!(party.machines[1].net_game.status().is_stalled);
    party.run_for(Duration::from_millis(1400));
    assert_eq!(party.tick_of(1), paused_at);
    party.run_until(Duration::from_secs(1), |party| {
        party.have_all_seen(|event| *event == NetEvent::ConnectionResumed)
    });
    party.finish_match();
    for machine in &party.machines {
        assert!(!machine.has_seen(is_player_left));
        assert_eq!(people_in(machine).len(), 3);
    }
}

fn play_on_without_guest(party: &mut Party, seat: usize) {
    let mode = party.machines[0].net_game.mode();
    party.run_until(Duration::from_millis(3600), |party| {
        party.have_all_seen(
            |event| matches!(event, NetEvent::PlayerLeft { seat: left, .. } if *left == seat),
        )
    });
    party.finish_match();
    for machine in &party.machines {
        assert!(!machine.net_game.status().is_stalled);
        let occupant = &machine.net_game.seats()[seat];
        match mode {
            BattleMode::Duel => assert_eq!(*occupant, Occupant::Empty),
            BattleMode::Teams => assert!(matches!(occupant, Occupant::Computer { .. })),
        }
    }
}

#[test]
fn a_computer_replaces_a_guest_lost_in_the_middle_of_the_match() {
    for (seed, computer_count) in [(1, 2), (2, 3), (3, 4), (4, 4)] {
        let mut party = Party::new(BUSY_WIFI, BattleMode::Teams, computer_count, seed);
        party.gather_and_start();
        party.run_until_tick(500 + seed as u32 * 37);
        let mut lost = party.lose_by_cable(computer_count - 1);
        play_on_without_guest(&mut party, lost.net_game.local_player());
        for wait in [Duration::ZERO, Duration::from_secs(3)] {
            lost.run_frame(party.network.now() + wait);
        }
        assert!(lost.has_seen(|event| *event == NetEvent::HostLost));
        assert_eq!(lost.net_game.stage(), NetStage::Closed);
    }
}

#[test]
fn a_duel_goes_on_against_a_computer_when_the_guest_is_lost() {
    let mut party = Party::new(BUSY_WIFI, BattleMode::Duel, 2, 11);
    party.gather_and_start();
    party.run_until_tick(700);
    party.lose_by_cable(1);
    play_on_without_guest(&mut party, 1);
    party.return_all_to_lobby();
    assert_eq!(
        party.machines[0].net_game.stage(),
        NetStage::WaitingForPlayer
    );
}

#[test]
fn a_guest_can_leave_at_any_moment_of_the_match() {
    type Moment = (&'static str, fn(&Party) -> bool);
    let moments: [Moment; 4] = [
        ("first tick", |_| true),
        ("slow motion", |party| {
            let fight = party.machines[0].net_game.current_match().unwrap();
            fight.is_in_slow_motion()
        }),
        ("round end", |party| {
            let fight = party.machines[0].net_game.current_match().unwrap();
            matches!(fight.phase(), MatchPhase::RoundOver(_))
        }),
        ("last blow", |party| {
            let fight = party.machines[2].net_game.current_match().unwrap();
            fight.winner().is_some()
        }),
    ];
    for (seed, (name, is_reached)) in moments.into_iter().enumerate() {
        for is_leaving_politely in [true, false] {
            println!("leaving at the {name}, politely: {is_leaving_politely}");
            let mut party = Party::new(BUSY_WIFI, BattleMode::Teams, 3, seed as u64);
            party.gather_and_start();
            party.run_until(MATCH_LIMIT, is_reached);
            let seat = party.machines[2].net_game.local_player();
            let mut lost = if is_leaving_politely {
                party.machines.remove(2)
            } else {
                party.lose_by_cable(2)
            };
            if is_leaving_politely {
                lost.net_game.leave(party.network.now());
                assert_eq!(lost.net_game.stage(), NetStage::Closed);
            }
            play_on_without_guest(&mut party, seat);
        }
    }
}

#[test]
fn two_guests_lost_at_different_moments_are_both_replaced() {
    let mut party = Party::new(BUSY_WIFI, BattleMode::Teams, 4, 8);
    party.gather_and_start();
    party.run_until_tick(400);
    let first_lost = party.lose_by_cable(3);
    party.run_for(Duration::from_millis(1000));
    let second_lost = party.lose_by_cable(2);
    play_on_without_guest(&mut party, second_lost.net_game.local_player());
    play_on_without_guest(&mut party, first_lost.net_game.local_player());
}

#[test]
fn the_game_closes_for_everybody_without_the_host() {
    for is_in_match in [false, true] {
        for is_leaving_politely in [false, true] {
            let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 4, 8);
            party.gather();
            if is_in_match {
                party.start();
                party.run_until_tick(200);
            }
            let now = party.network.now();
            let expected = if is_leaving_politely {
                party.machines[0].net_game.leave(now);
                party.machines.remove(0);
                NetEvent::HostLeft
            } else {
                party.lose_by_cable(0);
                NetEvent::HostLost
            };
            let patience_ms = if is_in_match { 3000 } else { 10_000 };
            party.run_until(Duration::from_millis(patience_ms + 300), |party| {
                party.have_all_seen(|event| *event == expected)
            });
            let notice_time = party.network.now() - now;
            assert_eq!(
                notice_time < Duration::from_millis(100),
                is_leaving_politely
            );
            assert!(is_leaving_politely || notice_time > Duration::from_millis(patience_ms - 100));
            assert!(party.are_all_at(NetStage::Closed));
        }
    }
}

#[test]
fn a_guest_lost_in_the_lobby_frees_its_seat() {
    let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 3, 8);
    party.gather();
    let freed_seat = party.lose_by_cable(1).net_game.local_player();
    let cut_at = party.network.now();
    party.run_until(Duration::from_millis(10_300), |party| {
        party.have_all_seen(is_player_left)
    });
    assert!(party.network.now() - cut_at > Duration::from_millis(9900));
    let newcomer = party.add_guest();
    party.gather();
    assert_eq!(party.machines[newcomer].net_game.local_player(), freed_seat);
    party.start();
    party.finish_match();
}

#[test]
fn a_computer_that_stands_still_in_the_lobby_keeps_its_seat() {
    let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 4, 8);
    party.gather();
    let slow_machine = party.machines.remove(2);
    let seat = slow_machine.net_game.local_player();
    party.run_for(Duration::from_secs(6));
    party.machines.push(slow_machine);
    party.run_for(Duration::from_secs(1));
    assert!(!party.have_all_seen(is_player_left));
    assert!(party.are_all_at(NetStage::Lobby));
    assert_eq!(party.machines[3].net_game.local_player(), seat);
    party.start();
    party.finish_match();
}

#[test]
fn rematches_reuse_the_connection_and_new_choices() {
    let conditions = NetworkConditions {
        loss_percent: 15,
        ..BUSY_WIFI
    };
    for (seed, mode, computer_count) in [
        (1, BattleMode::Duel, 2),
        (2, BattleMode::Duel, 2),
        (3, BattleMode::Teams, 2),
        (4, BattleMode::Teams, 3),
        (5, BattleMode::Teams, 4),
    ] {
        let mut party = Party::new(conditions, mode, computer_count, seed);
        party.gather();
        for _ in 0..3 {
            party.start();
            party.finish_match();
            for index in 0..computer_count {
                let pause_ms = party.random.between(0, 800) as u64;
                party.run_for(Duration::from_millis(pause_ms));
                let choice = random_choice(&mut party.random);
                let machine = &mut party.machines[index];
                machine.net_game.return_to_lobby();
                machine.net_game.set_choice(choice);
                machine.net_game.set_ready(index + 1 < computer_count);
            }
            let arena = party.random.between(0, 5) as u8;
            party.machines[0].net_game.set_arena(arena);
            party.run_until(Duration::from_secs(4), |party| {
                let chosen = |machine: &SimulatedMachine| {
                    (0..computer_count)
                        .map(|seat| choice_in_seat(machine, seat))
                        .collect::<Vec<_>>()
                };
                party.machines.iter().all(|machine| {
                    machine.net_game.arena() == arena
                        && chosen(machine) == chosen(&party.machines[0])
                })
            });
            assert!(party.are_all_at(NetStage::Lobby));
        }
        let host_starts = starts_seen(&party.machines[0]);
        assert_eq!(host_starts.len(), 3);
        for machine in &party.machines {
            assert_eq!(starts_seen(machine), host_starts);
        }
    }
}

#[test]
fn late_packets_of_an_old_match_do_not_disturb_the_next_one() {
    let mut party = Party::new(WIFI_WITH_STRAGGLERS, BattleMode::Teams, 3, 31);
    party.gather();
    for _ in 0..3 {
        party.start();
        party.finish_match();
        party.return_all_to_lobby();
    }
    for seed in 0..6 {
        let mut duel = Party::new(WIFI_WITH_STRAGGLERS, BattleMode::Duel, 2, seed);
        duel.gather();
        for _ in 0..2 {
            duel.start();
            duel.finish_match();
            duel.return_all_to_lobby();
        }
    }
}

#[test]
fn a_late_hello_of_a_departed_guest_does_not_take_a_seat() {
    let mut party = Party::new(
        NetworkConditions {
            delay_ms: (0, 700),
            duplicate_percent: 50,
            ..QUIET_WIFI
        },
        BattleMode::Duel,
        2,
        4,
    );
    party.gather();
    let now = party.network.now();
    party.machines[1].net_game.leave(now);
    party.machines.remove(1);
    party.run_until(Duration::from_secs(1), |party| {
        party.machines[0].has_seen(is_player_left)
    });
    for _ in 0..120 {
        party.run_frame();
        assert_eq!(people_in(&party.machines[0]).len(), 1);
    }
}

#[test]
fn whoever_finishes_first_helps_the_others_finish_from_the_lobby() {
    for seed in 0..60 {
        let mode = [BattleMode::Duel, BattleMode::Teams][seed as usize % 2];
        let computer_count = if mode == BattleMode::Duel { 2 } else { 3 };
        let mut party = Party::new(HARDLY_WORKING_WIFI, mode, computer_count, seed);
        party.gather_and_start();
        while party
            .machines
            .iter()
            .any(|machine| machine.net_game.confirmed_winner().is_none())
        {
            party.run_frame();
            party.return_all_to_lobby();
            assert!(party.network.now() < MATCH_LIMIT);
        }
        party.assert_same_ending();
    }
}

#[test]
fn a_guest_that_missed_the_last_inputs_gets_them_from_a_host_in_the_lobby() {
    let new_party = || {
        let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 3, 17);
        party.gather_and_start();
        party
    };
    let mut rehearsal = new_party();
    rehearsal.finish_match();
    let (final_tick, _) = rehearsal.machines[0].net_game.latest_checksum().unwrap();

    let mut party = new_party();
    party.run_until_tick(final_tick - 5);
    party
        .network
        .silence_for(address(3), Duration::from_millis(500));
    party.run_for(Duration::from_millis(490));
    assert!(party.machines[0].net_game.confirmed_winner().is_none());
    party
        .network
        .silence_for(address(2), Duration::from_millis(300));
    party.run_until(Duration::from_millis(290), |party| {
        party.machines[0].net_game.confirmed_winner().is_some()
    });
    party.machines[0].net_game.return_to_lobby();
    party.run_until(Duration::from_secs(1), |party| {
        party.machines[1].net_game.confirmed_winner().is_some()
    });
    party.finish_match();
}

#[test]
fn leaving_is_noticed_at_once_and_the_host_can_take_another_player() {
    let mut party = Party::new(GOOD_WIFI, BattleMode::Duel, 2, 4);
    party.gather();
    let now = party.network.now();
    party.machines[1].net_game.leave(now);
    party.machines.remove(1);
    party.run_until(Duration::from_millis(100), |party| {
        party.machines[0].has_seen(is_player_left)
    });
    assert_eq!(
        party.machines[0].net_game.stage(),
        NetStage::WaitingForPlayer
    );
    party.add_guest();
    party.gather_and_start();
    party.finish_match();
}

#[test]
fn one_machine_too_many_is_refused_without_disturbing_the_match() {
    for (mode, computer_count) in [(BattleMode::Duel, 2), (BattleMode::Teams, 4)] {
        let mut party = Party::new(QUIET_WIFI, mode, computer_count, 6);
        party.gather_and_start();
        let refused = party.add_guest();
        party.run_for(Duration::from_secs(1));
        let refused = party.machines.remove(refused);
        assert_eq!(
            refused.events,
            [NetEvent::JoinFailed(JoinFailure::HostIsFull)]
        );
        assert_eq!(refused.net_game.stage(), NetStage::Closed);
        party.finish_match();
    }
}

#[test]
fn who_joins_during_a_match_waits_in_the_lobby_for_the_next_one() {
    let mut party = Party::new(BUSY_WIFI, BattleMode::Teams, 2, 6);
    party.gather_and_start();
    party.run_until_tick(300);
    let newcomer = party.add_guest();
    party.run_until(Duration::from_secs(3), |party| {
        party.machines[newcomer].net_game.stage() == NetStage::Lobby
    });
    let mut newcomer = party.machines.remove(newcomer);
    newcomer.net_game.set_ready(true);
    while party
        .machines
        .iter()
        .any(|machine| machine.net_game.confirmed_winner().is_none())
    {
        party.run_frame();
        newcomer.run_frame(party.network.now());
    }
    party.assert_same_ending();
    assert_eq!(newcomer.net_game.stage(), NetStage::Lobby);
    party.machines.push(newcomer);
    party.return_all_to_lobby();
    party.gather_and_start();
    party.finish_match();
}

#[test]
fn guests_joining_at_the_same_instant_get_different_seats() {
    for seed in 0..200 {
        let conditions = [QUIET_WIFI, TERRIBLE_WIFI, HARDLY_WORKING_WIFI][seed as usize % 3];
        let mut party = Party::new(conditions, BattleMode::Teams, 4, seed);
        party.gather();
        let mut seats: Vec<usize> = party
            .machines
            .iter()
            .map(|machine| machine.net_game.local_player())
            .collect();
        seats.sort();
        assert_eq!(seats, [0, 1, 2, 3]);
        for machine in &party.machines {
            assert_eq!(people_in(machine), people_in(&party.machines[0]));
        }
    }
    let mut duel = Party::new(QUIET_WIFI, BattleMode::Duel, 3, 1);
    duel.run_for(Duration::from_secs(1));
    let stages: Vec<NetStage> = duel
        .machines
        .iter()
        .map(|machine| machine.net_game.stage())
        .collect();
    assert_eq!(stages[0], NetStage::Lobby);
    assert!(stages[1..].contains(&NetStage::Lobby) && stages[1..].contains(&NetStage::Closed));
}

#[test]
fn joining_and_leaving_is_told_to_everybody_with_seat_and_name() {
    let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 2, 2);
    party.gather();
    let third = party.add_guest();
    party.gather();
    let joined = NetEvent::PlayerJoined {
        seat: 2,
        name: "Guest 3".into(),
    };
    assert!(party.machines[0].events.contains(&joined));
    assert!(party.machines[1].events.contains(&joined));
    for (seat, name) in [(0, "Host"), (1, "Guest 2")] {
        assert!(
            party.machines[third]
                .events
                .contains(&NetEvent::PlayerJoined {
                    seat,
                    name: name.into()
                })
        );
    }
    let now = party.network.now();
    party.machines[1].net_game.leave(now);
    party.machines.remove(1);
    party.run_for(Duration::from_millis(100));
    assert!(party.have_all_seen(|event| {
        *event
            == NetEvent::PlayerLeft {
                seat: 1,
                name: "Guest 2".into(),
            }
    }));
}

#[test]
fn seats_can_be_changed_by_everybody_and_decide_the_teams() {
    for seed in 0..10 {
        let mut party = Party::new(TERRIBLE_WIFI, BattleMode::Teams, 3, seed);
        party.gather();
        let guest_name = |party: &Party, seat: usize| {
            people_in(&party.machines[0])
                .into_iter()
                .find(|(taken, _)| *taken == seat)
                .map(|(_, name)| name)
        };
        let mover = (1..3)
            .find(|index| party.machines[*index].net_game.local_player() == 2)
            .unwrap();
        let mover_name = guest_name(&party, 2);
        party.machines[0].net_game.set_ready(true);
        party.machines[mover].net_game.move_to_seat(0);
        party.run_for(Duration::from_secs(1));
        assert_eq!(party.machines[mover].net_game.local_player(), 2);
        party.machines[mover].net_game.move_to_seat(3);
        party.run_until(Duration::from_secs(3), |party| {
            guest_name(party, 3) == mover_name && party.machines[mover].net_game.local_player() == 3
        });
        party.machines[0].net_game.move_to_seat(2);
        assert_eq!(party.machines[0].net_game.local_player(), 2);
        party.start();
        for machine in &party.machines {
            assert_eq!(starts_seen(machine), starts_seen(&party.machines[0]));
        }
        let (_, _, names) = &starts_seen(&party.machines[0])[0];
        assert_eq!((names[0].as_str(), names[2].as_str()), ("", "Host"));
        assert_eq!(names.get(3), mover_name.as_ref());
        assert_eq!(party.machines[mover].net_game.local_player(), 3);
    }
}

#[test]
fn two_people_swap_seats_while_the_other_one_is_not_ready() {
    for seed in 0..20 {
        let mut party = Party::new(TERRIBLE_WIFI, BattleMode::Teams, 4, seed);
        party.gather();
        let seat_of = |party: &Party, index: usize| party.machines[index].net_game.local_player();
        for (mover, other) in [(1, 2), (3, 0), (0, 1)] {
            let (mover_seat, other_seat) = (seat_of(&party, mover), seat_of(&party, other));
            party.machines[mover].net_game.move_to_seat(other_seat);
            party.run_until(Duration::from_secs(3), |party| {
                (seat_of(party, mover), seat_of(party, other)) == (other_seat, mover_seat)
                    && party
                        .machines
                        .iter()
                        .all(|machine| people_in(machine) == people_in(&party.machines[0]))
            });
        }
        for ready in [0, 2] {
            party.machines[ready].net_game.set_ready(true);
            party.run_for(Duration::from_secs(1));
            let people_before = people_in(&party.machines[0]);
            let ready_seat = seat_of(&party, ready);
            party.machines[3].net_game.move_to_seat(ready_seat);
            party.run_for(Duration::from_secs(1));
            assert_eq!(people_in(&party.machines[0]), people_before);
        }
        let people_before = people_in(&party.machines[0]);
        party.start();
        let host_seat = seat_of(&party, 0);
        party.machines[3].net_game.move_to_seat(host_seat);
        party.run_for(Duration::from_secs(1));
        assert_eq!(people_in(&party.machines[0]), people_before);
        for machine in &party.machines {
            assert_eq!(starts_seen(machine), starts_seen(&party.machines[0]));
        }
    }
}

#[test]
fn nobody_swaps_seats_in_a_duel() {
    let mut party = Party::new(QUIET_WIFI, BattleMode::Duel, 2, 1);
    party.gather();
    party.machines[1].net_game.move_to_seat(0);
    party.machines[0].net_game.move_to_seat(1);
    party.run_for(Duration::from_secs(1));
    assert_eq!(party.machines[0].net_game.local_player(), 0);
    assert_eq!(party.machines[1].net_game.local_player(), 1);
}

#[test]
fn only_the_host_decides_about_mode_arena_and_computer_fighters() {
    let mut party = Party::new(BUSY_WIFI, BattleMode::Teams, 2, 7);
    party.gather();
    let choice = random_choice(&mut party.random);
    let guest = &mut party.machines[1].net_game;
    guest.set_mode(BattleMode::Duel);
    guest.set_arena(5);
    guest.set_computer(2, BotLevel::Master, choice);
    party.run_for(Duration::from_secs(1));
    for machine in &party.machines {
        assert_eq!(machine.net_game.mode(), BattleMode::Teams);
        assert_eq!(machine.net_game.arena(), 2);
        assert_ne!(choice_in_seat(machine, 2), Some(choice));
    }
    party.machines[1].net_game.set_ready(true);
    let host = &mut party.machines[0].net_game;
    host.set_computer(2, BotLevel::Master, choice);
    host.set_arena(5);
    party.run_for(Duration::from_secs(1));
    for machine in &party.machines {
        assert_eq!(machine.net_game.arena(), 5);
        let seats = machine.net_game.seats();
        assert!(matches!(seats[1], Occupant::Person { is_ready: true, .. }));
        assert_eq!(
            seats[2],
            Occupant::Computer {
                level: BotLevel::Master,
                choice
            }
        );
    }
    party.machines[1].net_game.move_to_seat(3);
    party.run_for(Duration::from_secs(1));
    party.machines[0].net_game.set_mode(BattleMode::Duel);
    party.run_for(Duration::from_secs(1));
    for machine in &party.machines {
        assert_eq!(machine.net_game.seats().len(), 2);
        assert_eq!(people_in(machine).len(), 2);
    }
    assert_eq!(party.machines[1].net_game.local_player(), 1);
    party.start();
    party.finish_match();
}

#[test]
fn a_new_choice_takes_back_the_ready_and_races_never_split_the_party() {
    for seed in 0..600 {
        let conditions = [BUSY_WIFI, TERRIBLE_WIFI, WIFI_WITH_STRAGGLERS][seed as usize % 3];
        let computer_count = 2 + seed as usize % 3;
        let mut party = Party::new(conditions, BattleMode::Teams, computer_count, seed);
        party.gather();
        for _ in 0..80 {
            if party
                .machines
                .iter()
                .any(|machine| machine.net_game.stage() == NetStage::Playing)
            {
                break;
            }
            let index = party.random.between(0, computer_count as i32 - 1) as usize;
            let choice = random_choice(&mut party.random);
            let action = party.random.between(0, 9);
            let net_game = &mut party.machines[index].net_game;
            match action {
                0 => {
                    net_game.set_choice(choice);
                    let seat = net_game.local_player();
                    assert!(matches!(
                        net_game.seats()[seat],
                        Occupant::Person { is_ready: false, choice: shown, .. } if shown == choice
                    ));
                }
                1 => net_game.move_to_seat(choice.health_percent as usize % 4),
                2 => net_game.set_ready(false),
                _ => net_game.set_ready(true),
            }
            party.run_frame();
        }
        party.start();
        party.run_for(Duration::from_secs(2));
        let host_starts = starts_seen(&party.machines[0]);
        assert_eq!(host_starts.len(), 1);
        for machine in &party.machines {
            assert_eq!(starts_seen(machine), host_starts);
            assert!(!machine.has_seen(|event| matches!(event, NetEvent::Desynchronized { .. })));
        }
    }
}

#[test]
fn a_match_needs_two_people_who_are_all_ready() {
    let mut party = Party::new(QUIET_WIFI, BattleMode::Teams, 1, 1);
    party.machines[0].net_game.set_ready(true);
    party.run_for(Duration::from_secs(1));
    assert!(party.are_all_at(NetStage::WaitingForPlayer));
    party.add_guest();
    party.add_guest();
    party.gather();
    party.machines[1].net_game.set_ready(true);
    party.run_for(Duration::from_secs(1));
    assert!(party.are_all_at(NetStage::Lobby));
    party.machines[2].net_game.set_ready(true);
    party.run_until(Duration::from_secs(1), |party| {
        party.are_all_at(NetStage::Playing)
    });
}

#[test]
fn a_rematch_waits_for_everybody_to_come_back() {
    let mut party = Party::new(BUSY_WIFI, BattleMode::Teams, 3, 14);
    party.gather_and_start();
    party.finish_match();
    for index in [0, 1] {
        party.machines[index].net_game.return_to_lobby();
        party.machines[index].net_game.set_ready(true);
    }
    party.run_for(Duration::from_secs(4));
    assert_eq!(party.machines[0].net_game.stage(), NetStage::Lobby);
    assert_eq!(party.machines[2].net_game.stage(), NetStage::Playing);
    party.machines[2].net_game.return_to_lobby();
    party.start();
    party.finish_match();
}

#[test]
fn a_ready_sent_while_the_match_began_does_not_count_for_the_rematch() {
    let mut party = Party::new(
        NetworkConditions {
            delay_ms: (50, 50),
            ..QUIET_WIFI
        },
        BattleMode::Duel,
        2,
        14,
    );
    party.gather();
    party.machines[0].net_game.set_ready(true);
    party.machines[1].net_game.set_ready(true);
    party.run_frame();
    party.machines[1].net_game.set_ready(false);
    party.run_frame();
    party.machines[1].net_game.set_ready(true);
    party.run_until(Duration::from_secs(1), |party| {
        party.are_all_at(NetStage::Playing)
    });
    party.finish_match();
    party.machines[0].net_game.return_to_lobby();
    party.machines[0].net_game.set_ready(true);
    party.run_for(Duration::from_secs(1));
    assert_eq!(party.machines[0].net_game.stage(), NetStage::Lobby);
}

#[test]
fn joining_nobody_fails_clearly() {
    let network = SimulatedNetwork::new(QUIET_WIFI, 1);
    let mut random = SeededRandom::new(1);
    let mut joiner = Machine::new(
        NetGame::join(
            network.socket(address(2)),
            address(1).into(),
            random_profile("Lonely", &mut random),
            None,
            1,
        ),
        1,
    );
    while network.now() < Duration::from_secs(7) {
        network.pass_time(FRAME);
        joiner.run_frame(network.now());
    }
    assert_eq!(
        joiner.events,
        [NetEvent::JoinFailed(JoinFailure::HostNotFound)]
    );
}

#[test]
fn all_screens_agree_on_the_winning_team() {
    let mut party = Party::new(BUSY_WIFI, BattleMode::Teams, 4, 21);
    party.gather_and_start();
    party.finish_match();
    for machine in &party.machines {
        let winner = machine.net_game.confirmed_winner().unwrap();
        assert!(machine.has_seen(|event| *event == NetEvent::MatchFinished { winner }));
        let fighters = machine.net_game.current_match().unwrap().fighters();
        assert!(
            fighters
                .iter()
                .any(|fighter| team_of(fighter.player) == winner && !fighter.is_defeated())
        );
        let rounds_ended = machine
            .seen_fight_events
            .iter()
            .filter(|(_, event)| matches!(event, FightEvent::RoundEnded(_)))
            .count();
        assert!(rounds_ended >= 2);
    }
}

#[test]
fn the_handshake_survives_heavy_loss() {
    for seed in 0..300 {
        let mut party = Party::new(HARDLY_WORKING_WIFI, BattleMode::Teams, 4, seed);
        party.gather_and_start();
        for machine in &party.machines {
            assert!(!machine.has_seen(is_player_left), "seed {seed}");
        }
    }
}
