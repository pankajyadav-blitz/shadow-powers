use crate::event_ledger::{EventLedger, FightUpdate};
use crate::packet::INPUTS_PER_PACKET_MAXIMUM;
use fight_core::{Buttons, FightEvent, Match, MatchSetup, PlayerInput};
use std::collections::VecDeque;

pub const INPUT_DELAY_TICKS: u32 = 2;
pub const PREDICTION_TICKS_MAXIMUM: u32 = 8;
const CHECKSUM_INTERVAL_TICKS: u32 = 30;
const CHECKSUMS_KEPT: usize = 32;
const REMOTE_INPUTS_AHEAD_MAXIMUM: u32 = INPUTS_PER_PACKET_MAXIMUM as u32;

pub struct RollbackSession {
    local_player: usize,
    current: Match,
    snapshots: VecDeque<Match>,
    local_inputs: Vec<PlayerInput>,
    remote_inputs: Vec<PlayerInput>,
    guessed_remote_inputs: Vec<PlayerInput>,
    pressed_while_waiting: Buttons,
    peer_received_until: u32,
    verified_tick: u32,
    finished_tick: Option<u32>,
    checksums: VecDeque<(u32, u64)>,
    peer_checksums: VecDeque<(u32, u64)>,
    desynchronized_tick: Option<u32>,
    ledger: EventLedger,
    rollback_count: u32,
    deepest_rollback_ticks: u32,
}

impl RollbackSession {
    pub fn new(setup: &MatchSetup, local_player: usize) -> Self {
        Self {
            local_player,
            current: Match::new(setup),
            snapshots: VecDeque::new(),
            local_inputs: vec![PlayerInput::NONE; INPUT_DELAY_TICKS as usize],
            remote_inputs: Vec::new(),
            guessed_remote_inputs: Vec::new(),
            pressed_while_waiting: Buttons::NONE,
            peer_received_until: 0,
            verified_tick: 0,
            finished_tick: None,
            checksums: VecDeque::new(),
            peer_checksums: VecDeque::new(),
            desynchronized_tick: None,
            ledger: EventLedger::default(),
            rollback_count: 0,
            deepest_rollback_ticks: 0,
        }
    }

    pub fn current(&self) -> &Match {
        &self.current
    }

    pub fn confirmed_winner(&self) -> Option<usize> {
        self.finished_tick.and_then(|_| self.current.winner())
    }

    pub fn desynchronized_tick(&self) -> Option<u32> {
        self.desynchronized_tick
    }

    pub fn latest_checksum(&self) -> Option<(u32, u64)> {
        self.checksums.back().copied()
    }

    pub fn received_until(&self) -> u32 {
        self.remote_inputs.len() as u32
    }

    pub fn rollback_count(&self) -> u32 {
        self.rollback_count
    }

    pub fn deepest_rollback_ticks(&self) -> u32 {
        self.deepest_rollback_ticks
    }

    pub fn take_updates(&mut self) -> Vec<FightUpdate> {
        self.ledger.take_updates()
    }

    pub fn unreceived_inputs(&self) -> (u32, &[PlayerInput]) {
        let first = (self.peer_received_until as usize).min(self.local_inputs.len());
        let last = self
            .local_inputs
            .len()
            .min(first + INPUTS_PER_PACKET_MAXIMUM);
        (first as u32, &self.local_inputs[first..last])
    }

    pub fn note_peer_received(&mut self, received_until: u32) {
        if received_until <= self.local_inputs.len() as u32 {
            self.peer_received_until = self.peer_received_until.max(received_until);
        }
    }

    pub fn receive_inputs(&mut self, first_tick: u32, inputs: &[PlayerInput]) {
        for (tick, input) in (u64::from(first_tick)..).zip(inputs) {
            if tick == self.remote_inputs.len() as u64
                && tick < u64::from(self.current.tick() + REMOTE_INPUTS_AHEAD_MAXIMUM)
            {
                self.remote_inputs.push(*input);
            }
        }
        self.correct_wrong_guesses();
        self.verify_confirmed_ticks();
    }

    pub fn receive_checksum(&mut self, tick: u32, checksum: u64) {
        if self
            .peer_checksums
            .iter()
            .all(|(known_tick, _)| *known_tick != tick)
        {
            keep_latest(&mut self.peer_checksums, (tick, checksum));
            self.compare_checksums();
        }
    }

    pub fn advance(&mut self, input: PlayerInput) -> bool {
        if self.finished_tick.is_some() {
            let tick = self.current.tick();
            let mut events = Vec::new();
            self.current.advance([PlayerInput::NONE; 2], &mut events);
            self.ledger.report(tick, &events);
            return true;
        }
        if self.current.tick() >= self.received_until() + PREDICTION_TICKS_MAXIMUM {
            let held_before = self.local_inputs.last().copied().unwrap_or_default().held;
            self.pressed_while_waiting |=
                input.pressed_since_last_tick | input.held.without(held_before);
            return false;
        }
        let pressed_since_last_tick =
            input.pressed_since_last_tick | std::mem::take(&mut self.pressed_while_waiting);
        self.local_inputs.push(PlayerInput {
            held: input.held,
            pressed_since_last_tick,
        });
        let tick = self.current.tick();
        let events = self.simulate_tick();
        self.ledger.report(tick, &events);
        self.verify_confirmed_ticks();
        true
    }

    fn simulate_tick(&mut self) -> Vec<FightEvent> {
        let tick = self.current.tick() as usize;
        let remote_input = self.remote_inputs.get(tick).copied().unwrap_or_else(|| {
            PlayerInput::holding(self.remote_inputs.last().copied().unwrap_or_default().held)
        });
        self.guessed_remote_inputs.truncate(tick);
        self.guessed_remote_inputs.push(remote_input);
        let mut inputs = [remote_input; 2];
        inputs[self.local_player] = self.local_inputs[tick];
        self.snapshots.push_back(self.current.clone());
        let mut events = Vec::new();
        self.current.advance(inputs, &mut events);
        events
    }

    fn correct_wrong_guesses(&mut self) {
        let target_tick = self.current.tick();
        let first_unverified = self.verified_tick as usize;
        let wrong_guess = self
            .guessed_remote_inputs
            .iter()
            .zip(&self.remote_inputs)
            .skip(first_unverified)
            .position(|(guessed, actual)| guessed != actual);
        let Some(wrong_tick) = wrong_guess.map(|position| (first_unverified + position) as u32)
        else {
            return;
        };
        if self.finished_tick.is_some() {
            return;
        }
        while let Some(snapshot) = self.snapshots.pop_back() {
            let is_wanted = snapshot.tick() == wrong_tick;
            self.current = snapshot;
            if is_wanted {
                break;
            }
        }
        self.rollback_count += 1;
        self.deepest_rollback_ticks = self.deepest_rollback_ticks.max(target_tick - wrong_tick);
        let mut replayed = Vec::new();
        while self.current.tick() < target_tick {
            let tick = self.current.tick();
            replayed.extend(self.simulate_tick().into_iter().map(|event| (tick, event)));
        }
        self.ledger.replace_since(wrong_tick, replayed);
    }

    fn verify_confirmed_ticks(&mut self) {
        let confirmed_tick = self.received_until().min(self.current.tick());
        while self.verified_tick < confirmed_tick && self.finished_tick.is_none() {
            self.verified_tick += 1;
            while self
                .snapshots
                .front()
                .is_some_and(|snapshot| snapshot.tick() < self.verified_tick)
            {
                self.snapshots.pop_front();
            }
            let state = self.snapshots.front().unwrap_or(&self.current);
            let is_finished = state.winner().is_some();
            if is_finished || self.verified_tick.is_multiple_of(CHECKSUM_INTERVAL_TICKS) {
                keep_latest(&mut self.checksums, (self.verified_tick, state.checksum()));
                self.compare_checksums();
            }
            if is_finished {
                self.finished_tick = Some(self.verified_tick);
            }
        }
        self.ledger.forget_before(self.verified_tick);
    }

    fn compare_checksums(&mut self) {
        let mismatch = self.checksums.iter().find(|(tick, checksum)| {
            self.peer_checksums
                .iter()
                .any(|(peer_tick, peer_checksum)| peer_tick == tick && peer_checksum != checksum)
        });
        if self.desynchronized_tick.is_none() {
            self.desynchronized_tick = mismatch.map(|(tick, _)| *tick);
        }
    }
}

fn keep_latest(checksums: &mut VecDeque<(u32, u64)>, newest: (u32, u64)) {
    if checksums.len() == CHECKSUMS_KEPT {
        checksums.pop_front();
    }
    checksums.push_back(newest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use fight_core::random::SeededRandom;
    use fight_core::{Fighter, FighterChoice, FighterName, FighterState, Weapon};

    fn setup(first: usize, second: usize, seed: u64) -> MatchSetup {
        let choices = [first, second].map(|index| {
            FighterChoice::new(
                FighterName::ALL[index % FighterName::ALL.len()],
                Weapon::ALL[index % Weapon::ALL.len()],
            )
        });
        MatchSetup { choices, seed }
    }

    fn deliver_some(random: &mut SeededRandom, from: &RollbackSession, to: &mut RollbackSession) {
        if random.happens(40) {
            let (first_tick, inputs) = from.unreceived_inputs();
            let shown = random.between(0, inputs.len() as i32) as usize;
            to.receive_inputs(first_tick, &inputs[..shown]);
            if let Some((tick, checksum)) = from.latest_checksum() {
                to.receive_checksum(tick, checksum);
            }
        }
    }

    fn random_input(random: &mut SeededRandom, held: &mut Buttons) -> PlayerInput {
        if random.happens(15) {
            *held = Buttons::from_bits(random.next_u64() as u16 & random.next_u64() as u16);
        }
        let tapped = if random.happens(8) {
            Buttons::from_bits(1 << random.between(0, 7))
        } else {
            Buttons::NONE
        };
        PlayerInput {
            held: *held,
            pressed_since_last_tick: tapped,
        }
    }

    #[test]
    fn rolled_back_fights_equal_an_undisturbed_fight() {
        let mut random = SeededRandom::new(555);
        let mut rollbacks = 0;
        for attempt in 0..400u64 {
            let setup = setup(attempt as usize, attempt as usize / 8 + 3, attempt);
            let mut sessions = [0, 1].map(|player| RollbackSession::new(&setup, player));
            let mut held = [Buttons::NONE; 2];
            for _ in 0..20_000 {
                for (session, held) in sessions.iter_mut().zip(&mut held) {
                    session.advance(random_input(&mut random, held));
                }
                let [first, second] = &mut sessions;
                deliver_some(&mut random, first, second);
                deliver_some(&mut random, second, first);
                if random.happens(40) {
                    first.note_peer_received(second.received_until());
                    second.note_peer_received(first.received_until());
                }
                if sessions
                    .iter()
                    .all(|session| session.finished_tick.is_some())
                {
                    break;
                }
            }
            let [first, second] = &sessions;
            let compared_ticks = first.verified_tick.min(second.verified_tick);
            assert!(compared_ticks > 2000);
            let mut undisturbed = Match::new(&setup);
            for tick in 0..compared_ticks as usize {
                undisturbed.advance(
                    [first.local_inputs[tick], second.local_inputs[tick]],
                    &mut Vec::new(),
                );
                for session in &sessions {
                    if let Some((_, checksum)) = session
                        .checksums
                        .iter()
                        .find(|(checked_tick, _)| *checked_tick == undisturbed.tick())
                    {
                        assert_eq!(*checksum, undisturbed.checksum());
                    }
                }
            }
            assert_eq!(first.desynchronized_tick, None);
            rollbacks += first.rollback_count + second.rollback_count;
        }
        println!("{rollbacks} rollbacks");
        assert!(rollbacks > 100_000);
    }

    #[test]
    fn different_fights_are_reported_as_desynchronized() {
        let mut sessions = [
            RollbackSession::new(&setup(0, 1, 1), 0),
            RollbackSession::new(&setup(0, 2, 1), 1),
        ];
        for _ in 0..100 {
            let [first, second] = &mut sessions;
            first.advance(PlayerInput::NONE);
            second.advance(PlayerInput::NONE);
            let (first_tick, inputs) = first.unreceived_inputs();
            second.receive_inputs(first_tick, inputs);
            let (first_tick, inputs) = second.unreceived_inputs();
            first.receive_inputs(first_tick, inputs);
            if let Some((tick, checksum)) = first.latest_checksum() {
                second.receive_checksum(tick, checksum);
            }
            second.note_peer_received(first.received_until());
            first.note_peer_received(second.received_until());
        }
        assert_eq!(
            sessions[1].desynchronized_tick(),
            Some(CHECKSUM_INTERVAL_TICKS)
        );
    }

    #[test]
    fn a_tap_while_waiting_for_the_peer_is_not_lost() {
        let mut session = RollbackSession::new(&setup(0, 0, 1), 0);
        session.receive_inputs(0, &[PlayerInput::NONE; 60]);
        while session.current().tick() < 60 {
            session.advance(PlayerInput::NONE);
        }
        session.receive_inputs(60, &[PlayerInput::NONE; 30]);
        while session.advance(PlayerInput::NONE) {}
        assert!(!session.advance(PlayerInput::tapping(Buttons::ATTACK)));
        assert!(!session.advance(PlayerInput::NONE));
        session.receive_inputs(90, &[PlayerInput::NONE; 20]);
        for _ in 0..5 {
            session.advance(PlayerInput::NONE);
        }
        let fighter: &Fighter = &session.current().fighters()[0];
        assert_eq!(fighter.state, FighterState::Strike);
    }

    #[test]
    fn absurd_packets_do_no_harm() {
        let mut session = RollbackSession::new(&setup(0, 0, 1), 0);
        session.receive_inputs(u32::MAX, &[PlayerInput::NONE; 64]);
        session.receive_inputs(5, &[PlayerInput::NONE; 64]);
        assert_eq!(session.received_until(), 0);
        session.note_peer_received(u32::MAX);
        assert_eq!(session.unreceived_inputs().0, 0);
        for round in 0..100 {
            session.receive_inputs(round * 64, &[PlayerInput::NONE; 64]);
        }
        assert!(session.received_until() <= REMOTE_INPUTS_AHEAD_MAXIMUM);
    }
}
