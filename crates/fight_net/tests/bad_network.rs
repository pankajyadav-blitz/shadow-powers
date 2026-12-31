#[allow(dead_code)]
mod common;

use common::{
    Machine, NetworkConditions, SimulatedNetwork, SimulatedSocket, address, random_choice,
    random_profile,
};
use fight_core::FightEvent;
use fight_core::random::SeededRandom;
use fight_net::{JoinFailure, NetEvent, NetGame, NetStage};
use std::time::Duration;

const FRAME: Duration = Duration::from_micros(16_667);

type SimulatedMachine = Machine<SimulatedSocket>;

struct Table {
    network: SimulatedNetwork,
    host: SimulatedMachine,
    joiner: SimulatedMachine,
}

impl Table {
    fn new(conditions: NetworkConditions, seed: u64) -> Self {
        let mut random = SeededRandom::new(seed);
        let network = SimulatedNetwork::new(conditions, random.next_u64());
        let host = NetGame::host(
            network.socket(address(1)),
            random_profile("Host", &mut random),
            2,
            random.next_u64(),
        );
        let joiner = NetGame::join(
            network.socket(address(2)),
            address(1),
            random_profile("Joiner", &mut random),
            random.next_u64(),
        );
        Self {
            network,
            host: Machine::new(host, seed),
            joiner: Machine::new(joiner, seed + 1),
        }
    }

    fn run_frame(&mut self) {
        self.network.pass_time(FRAME / 2);
        self.host.run_frame(self.network.now());
        self.network.pass_time(FRAME / 2);
        self.joiner.run_frame(self.network.now());
    }

    fn run_until(&mut self, limit: Duration, is_done: impl Fn(&Self) -> bool) {
        let end = self.network.now() + limit;
        while !is_done(self) {
            assert!(
                self.network.now() < end,
                "waited too long: host {:?} {:?}, joiner {:?} {:?}",
                self.host.net_game.stage(),
                self.host.events,
                self.joiner.net_game.stage(),
                self.joiner.events
            );
            self.run_frame();
        }
    }

    fn get_ready_and_start(&mut self) {
        self.run_until(Duration::from_secs(5), |table| {
            table.host.net_game.stage() == NetStage::Lobby
                && table.joiner.net_game.stage() == NetStage::Lobby
        });
        self.host.net_game.set_ready(true);
        self.joiner.net_game.set_ready(true);
        self.run_until(Duration::from_secs(5), |table| {
            table.host.net_game.stage() == NetStage::Playing
                && table.joiner.net_game.stage() == NetStage::Playing
        });
    }

    fn finish_match(&mut self) {
        self.run_until(Duration::from_secs(900), |table| {
            table.host.net_game.confirmed_winner().is_some()
                && table.joiner.net_game.confirmed_winner().is_some()
        });
        self.assert_same_result();
    }

    fn assert_same_result(&self) {
        assert_eq!(self.host.final_result(), self.joiner.final_result());
        for machine in [&self.host, &self.joiner] {
            assert!(
                !machine.has_seen(|event| matches!(event, NetEvent::Desynchronized { .. })),
                "{:?}",
                machine.events
            );
        }
        assert_eq!(
            self.fight_events(&self.host),
            self.fight_events(&self.joiner)
        );
    }

    fn fight_events(&self, machine: &SimulatedMachine) -> Vec<(u32, String)> {
        let mut events: Vec<_> = machine
            .seen_fight_events
            .iter()
            .map(|(tick, event)| (*tick, format!("{event:?}")))
            .collect();
        let (final_tick, _) = machine.net_game.latest_checksum().unwrap();
        events.retain(|(tick, _)| *tick < final_tick);
        events.sort();
        events
    }
}

fn play_many(name: &str, conditions: NetworkConditions, matches: u64) {
    let (mut ticks, mut rollbacks, mut deepest, mut waits, mut longest_wait) =
        (0u64, 0u64, 0, 0u64, 0);
    let (mut happened, mut corrected, mut cancelled) = (0, 0, 0);
    for seed in 0..matches {
        let mut table = Table::new(conditions, seed * 7919 + 1);
        table.get_ready_and_start();
        table.finish_match();
        for machine in [&table.host, &table.joiner] {
            let status = machine.net_game.status();
            rollbacks += u64::from(status.rollback_count);
            deepest = deepest.max(status.deepest_rollback_ticks);
            waits += u64::from(machine.waits);
            longest_wait = longest_wait.max(machine.longest_wait);
            happened += machine.happened;
            corrected += machine.corrected;
            cancelled += machine.cancelled;
        }
        ticks += u64::from(table.host.net_game.latest_checksum().unwrap().0);
    }
    println!(
        "{name}: {matches} matches, {ticks} ticks, {rollbacks} rollbacks (deepest {deepest} ticks), waited {:.2} % of ticks (longest {longest_wait}), events: {happened} happened, {corrected} corrected, {cancelled} cancelled",
        waits as f64 * 50.0 / ticks as f64
    );
    assert!(deepest <= 8);
}

#[test]
fn good_wifi() {
    play_many(
        "good wifi",
        NetworkConditions {
            loss_percent: 1,
            delay_ms: (1, 12),
            ..Default::default()
        },
        150,
    );
}

#[test]
fn busy_wifi() {
    play_many(
        "busy wifi",
        NetworkConditions {
            loss_percent: 8,
            duplicate_percent: 4,
            delay_ms: (2, 60),
            noise_percent: 1,
            ..Default::default()
        },
        150,
    );
}

#[test]
fn terrible_wifi() {
    play_many(
        "terrible wifi",
        NetworkConditions {
            loss_percent: 20,
            duplicate_percent: 10,
            delay_ms: (0, 150),
            noise_percent: 2,
            ..Default::default()
        },
        150,
    );
}

#[test]
fn stalling_wifi() {
    play_many(
        "stalling wifi",
        NetworkConditions {
            loss_percent: 10,
            duplicate_percent: 5,
            delay_ms: (0, 80),
            stall_percent_per_second: 5,
            stall_ms: (100, 2000),
            noise_percent: 1,
        },
        150,
    );
}

#[test]
fn different_clock_speeds_stay_together() {
    for seed in 0..20 {
        let mut table = Table::new(
            NetworkConditions {
                loss_percent: 2,
                delay_ms: (2, 20),
                ..Default::default()
            },
            seed,
        );
        table.host.set_clock_speed(102);
        table.get_ready_and_start();
        table.finish_match();
        let share_waited = f64::from(table.host.waits)
            / f64::from(table.host.net_game.latest_checksum().unwrap().0);
        assert!(
            share_waited < 0.01,
            "the faster machine waited {share_waited}"
        );
        assert!(table.host.net_game.status().ticks_ahead.abs() < 4.0);
    }
}

#[test]
fn a_short_stall_pauses_and_resumes_the_fight() {
    let mut table = Table::new(
        NetworkConditions {
            delay_ms: (2, 10),
            ..Default::default()
        },
        3,
    );
    table.get_ready_and_start();
    table.run_until(Duration::from_secs(9), |table| {
        table.host.net_game.current_match().unwrap().tick() > 300
    });
    table.network.stall_for(Duration::from_millis(2300));
    table.run_until(Duration::from_secs(1), |table| {
        table
            .host
            .has_seen(|event| *event == NetEvent::ConnectionStalled)
            && table.joiner.net_game.status().is_waiting_for_peer
    });
    let paused_at = table.host.net_game.current_match().unwrap().tick();
    table.run_until(Duration::from_secs(3), |table| {
        table
            .host
            .has_seen(|event| *event == NetEvent::ConnectionResumed)
            && table
                .joiner
                .has_seen(|event| *event == NetEvent::ConnectionResumed)
    });
    assert!(table.host.net_game.current_match().unwrap().tick() < paused_at + 20);
    table.finish_match();
}

#[test]
fn rematches_reuse_the_connection_and_new_choices() {
    let conditions = NetworkConditions {
        loss_percent: 15,
        duplicate_percent: 5,
        delay_ms: (0, 100),
        ..Default::default()
    };
    let mut random = SeededRandom::new(12);
    for seed in 0..15 {
        let mut table = Table::new(conditions, seed);
        for _ in 0..3 {
            table.get_ready_and_start();
            table.finish_match();
            table.host.net_game.return_to_lobby();
            let joiner_pause = random.between(0, 90);
            for _ in 0..joiner_pause {
                table.run_frame();
            }
            table.joiner.net_game.return_to_lobby();
            let choice = random_choice(&mut random);
            table.joiner.net_game.set_choice(choice);
            table.host.net_game.set_arena(random.between(0, 5) as u8);
            table.run_until(Duration::from_secs(3), |table| {
                table.host.net_game.peer().unwrap().choice == Some(choice)
                    && table.host.net_game.arena() == table.joiner.net_game.arena()
            });
        }
        let starts = |machine: &SimulatedMachine| {
            machine
                .events
                .iter()
                .filter(|event| matches!(event, NetEvent::MatchStarted { .. }))
                .map(|event| {
                    if let NetEvent::MatchStarted { setup, arena, .. } = event {
                        (*setup, *arena)
                    } else {
                        unreachable!()
                    }
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(starts(&table.host).len(), 3);
        assert_eq!(starts(&table.host), starts(&table.joiner));
    }
}

#[test]
fn the_first_to_finish_helps_the_other_finish_from_the_lobby() {
    for seed in 0..300 {
        let mut table = Table::new(
            NetworkConditions {
                loss_percent: 60,
                delay_ms: (0, 150),
                ..Default::default()
            },
            seed,
        );
        table.get_ready_and_start();
        while table.joiner.net_game.confirmed_winner().is_none()
            || table.host.net_game.confirmed_winner().is_none()
        {
            table.run_frame();
            table.host.net_game.return_to_lobby();
            assert!(table.network.now() < Duration::from_secs(900));
        }
        table.assert_same_result();
    }
}

#[test]
fn a_vanished_player_is_noticed_within_three_seconds() {
    for is_in_match in [false, true] {
        let mut table = Table::new(
            NetworkConditions {
                delay_ms: (2, 10),
                ..Default::default()
            },
            8,
        );
        table.run_until(Duration::from_secs(3), |table| {
            table.joiner.net_game.stage() == NetStage::Lobby
        });
        if is_in_match {
            table.get_ready_and_start();
        }
        table.network.cut_off(address(2));
        let cut_at = table.network.now();
        table.run_until(Duration::from_millis(3300), |table| {
            table.host.has_seen(|event| *event == NetEvent::PlayerLost)
        });
        assert!(table.network.now() - cut_at > Duration::from_millis(2900));
        assert_eq!(table.host.net_game.stage(), NetStage::WaitingForPlayer);
        table.run_until(Duration::from_secs(1), |table| {
            table.joiner.net_game.stage() == NetStage::Closed
        });
    }
}

#[test]
fn leaving_is_noticed_at_once_and_the_host_can_take_another_player() {
    let mut table = Table::new(
        NetworkConditions {
            loss_percent: 5,
            delay_ms: (2, 10),
            ..Default::default()
        },
        4,
    );
    table.get_ready_and_start();
    let now = table.network.now();
    table.joiner.net_game.leave(now);
    table.run_until(Duration::from_millis(100), |table| {
        table.host.has_seen(|event| *event == NetEvent::PlayerLeft)
    });
    let mut random = SeededRandom::new(1);
    let newcomer = NetGame::join(
        table.network.socket(address(3)),
        address(1),
        random_profile("Newcomer", &mut random),
        99,
    );
    table.joiner = Machine::new(newcomer, 5);
    table.get_ready_and_start();
    table.finish_match();
}

#[test]
fn a_third_machine_is_refused_politely_without_disturbing_the_match() {
    let mut table = Table::new(
        NetworkConditions {
            delay_ms: (2, 20),
            ..Default::default()
        },
        6,
    );
    table.get_ready_and_start();
    let mut random = SeededRandom::new(1);
    let mut third = Machine::new(
        NetGame::join(
            table.network.socket(address(3)),
            address(1),
            random_profile("Third", &mut random),
            99,
        ),
        5,
    );
    for _ in 0..60 {
        table.run_frame();
        third.run_frame(table.network.now());
    }
    assert_eq!(
        third.events,
        [NetEvent::JoinFailed(JoinFailure::HostIsFull)]
    );
    assert_eq!(third.net_game.stage(), NetStage::Closed);
    table.finish_match();
}

#[test]
fn joining_nobody_fails_clearly() {
    let network = SimulatedNetwork::new(NetworkConditions::default(), 1);
    let mut random = SeededRandom::new(1);
    let mut joiner = Machine::new(
        NetGame::join(
            network.socket(address(2)),
            address(1),
            random_profile("Lonely", &mut random),
            1,
        ),
        1,
    );
    while network.now() < Duration::from_secs(5) {
        network.pass_time(FRAME);
        joiner.run_frame(network.now());
    }
    assert_eq!(
        joiner.events,
        [NetEvent::JoinFailed(JoinFailure::HostNotFound)]
    );
}

#[test]
fn both_screens_agree_on_the_knockouts() {
    let mut table = Table::new(
        NetworkConditions {
            loss_percent: 10,
            delay_ms: (0, 90),
            ..Default::default()
        },
        21,
    );
    table.get_ready_and_start();
    table.finish_match();
    let rounds_ended = |machine: &SimulatedMachine| {
        machine
            .seen_fight_events
            .iter()
            .filter(|(_, event)| matches!(event, FightEvent::RoundEnded(_)))
            .count()
    };
    assert!(rounds_ended(&table.host) >= 2);
    assert_eq!(rounds_ended(&table.host), rounds_ended(&table.joiner));
}

#[test]
fn the_handshake_survives_heavy_loss() {
    for seed in 0..300 {
        let mut table = Table::new(
            NetworkConditions {
                loss_percent: 60,
                delay_ms: (0, 150),
                ..Default::default()
            },
            seed,
        );
        table.get_ready_and_start();
        assert!(
            !table.host.has_seen(|event| *event == NetEvent::PlayerLost),
            "seed {seed}: {:?}",
            table.host.events
        );
    }
}
