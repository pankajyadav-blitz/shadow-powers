use crate::event_ledger::{EventLedger, FightUpdate};
use crate::packet::INPUTS_PER_STREAM_MAXIMUM;
use fight_core::{Bot, Buttons, FightEvent, Match, MatchSetup, PlayerInput};
use std::collections::VecDeque;

pub const INPUT_DELAY_TICKS: u32 = 2;
pub const PREDICTION_TICKS_MAXIMUM: u32 = 8;
const CHECKSUM_INTERVAL_TICKS: u32 = 30;
const CHECKSUMS_KEPT: usize = 32;
const INPUTS_AHEAD_MAXIMUM: u32 = INPUTS_PER_STREAM_MAXIMUM as u32;

struct Snapshot {
    fight: Match,
    inputs_used: Vec<PlayerInput>,
}

pub struct RollbackSession {
    local_player: usize,
    computers: Vec<(usize, Bot)>,
    current: Match,
    snapshots: VecDeque<Snapshot>,
    known_inputs: Vec<Vec<PlayerInput>>,
    pressed_while_waiting: Buttons,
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
    pub fn new(setup: &MatchSetup, local_player: usize, computers: Vec<(usize, Bot)>) -> Self {
        let mut session = Self {
            local_player,
            computers,
            current: Match::new(setup),
            snapshots: VecDeque::new(),
            known_inputs: vec![Vec::new(); setup.choices.len()],
            pressed_while_waiting: Buttons::NONE,
            verified_tick: 0,
            finished_tick: None,
            checksums: VecDeque::new(),
            peer_checksums: VecDeque::new(),
            desynchronized_tick: None,
            ledger: EventLedger::default(),
            rollback_count: 0,
            deepest_rollback_ticks: 0,
        };
        for player in 0..session.known_inputs.len() {
            if session.is_played_here(player) {
                session.fill_input_delay(player);
            }
        }
        session
    }

    fn is_played_here(&self, player: usize) -> bool {
        player == self.local_player
            || self
                .computers
                .iter()
                .any(|(computer, _)| *computer == player)
    }

    fn fill_input_delay(&mut self, player: usize) {
        let filled_until = (self.current.tick() + INPUT_DELAY_TICKS) as usize;
        let guess = self.guessed_input(player);
        let inputs = &mut self.known_inputs[player];
        if inputs.len() < filled_until {
            inputs.resize(filled_until, guess);
        }
    }

    pub fn let_computer_play(&mut self, player: usize, bot: Bot) {
        self.fill_input_delay(player);
        self.computers.push((player, bot));
        self.apply_received_inputs();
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

    pub fn received_until(&self, player: usize) -> u32 {
        self.known_inputs[player].len() as u32
    }

    pub fn all_received_until(&self) -> Vec<u32> {
        (0..self.known_inputs.len())
            .map(|player| self.received_until(player))
            .collect()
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

    pub fn inputs_since(&self, player: usize, first_tick: u32) -> &[PlayerInput] {
        let inputs = &self.known_inputs[player];
        let first = (first_tick as usize).min(inputs.len());
        let last = inputs.len().min(first + INPUTS_PER_STREAM_MAXIMUM);
        &inputs[first..last]
    }

    pub fn receive_inputs(&mut self, player: usize, first_tick: u32, inputs: &[PlayerInput]) {
        if self.is_played_here(player) {
            return;
        }
        let known_inputs = &mut self.known_inputs[player];
        for (tick, input) in (u64::from(first_tick)..).zip(inputs) {
            if tick == known_inputs.len() as u64
                && tick < u64::from(self.current.tick() + INPUTS_AHEAD_MAXIMUM)
            {
                known_inputs.push(*input);
            }
        }
    }

    pub fn apply_received_inputs(&mut self) {
        self.correct_wrong_guesses();
        self.verify_confirmed_ticks();
    }

    pub fn receive_checksum(&mut self, tick: u32, checksum: u64) {
        if !self.peer_checksums.contains(&(tick, checksum)) {
            keep_latest(&mut self.peer_checksums, (tick, checksum));
            self.compare_checksums();
        }
    }

    pub fn advance(&mut self, input: PlayerInput) -> bool {
        let tick = self.current.tick();
        if self.finished_tick.is_some() {
            let nobody_moves = vec![PlayerInput::NONE; self.known_inputs.len()];
            let mut events = Vec::new();
            self.current.advance(&nobody_moves, &mut events);
            self.ledger.report(tick, &events);
            return true;
        }
        if tick >= self.all_known_until() + PREDICTION_TICKS_MAXIMUM {
            let held_before = self.guessed_input(self.local_player).held;
            self.pressed_while_waiting |=
                input.pressed_since_last_tick | input.held.without(held_before);
            return false;
        }
        let pressed_since_last_tick =
            input.pressed_since_last_tick | std::mem::take(&mut self.pressed_while_waiting);
        self.known_inputs[self.local_player].push(PlayerInput {
            held: input.held,
            pressed_since_last_tick,
        });
        for (player, bot) in &mut self.computers {
            let inputs = &mut self.known_inputs[*player];
            // A guest whose seat was taken over may have been ahead of this computer.
            if inputs.len() as u32 <= tick + INPUT_DELAY_TICKS {
                inputs.push(bot.next_input(&self.current));
            }
        }
        let events = self.simulate_tick();
        self.ledger.report(tick, &events);
        self.verify_confirmed_ticks();
        true
    }

    fn all_known_until(&self) -> u32 {
        self.known_inputs.iter().map(Vec::len).min().unwrap_or(0) as u32
    }

    fn guessed_input(&self, player: usize) -> PlayerInput {
        let latest = self.known_inputs[player].last().copied();
        PlayerInput::holding(latest.unwrap_or_default().held)
    }

    fn simulate_tick(&mut self) -> Vec<FightEvent> {
        let tick = self.current.tick() as usize;
        let inputs_used: Vec<PlayerInput> = (0..self.known_inputs.len())
            .map(|player| {
                self.known_inputs[player]
                    .get(tick)
                    .copied()
                    .unwrap_or_else(|| self.guessed_input(player))
            })
            .collect();
        let fight = self.current.clone();
        let mut events = Vec::new();
        self.current.advance(&inputs_used, &mut events);
        self.snapshots.push_back(Snapshot { fight, inputs_used });
        events
    }

    fn is_wrongly_guessed(&self, snapshot: &Snapshot) -> bool {
        let tick = snapshot.fight.tick() as usize;
        self.known_inputs
            .iter()
            .zip(&snapshot.inputs_used)
            .any(|(known, used)| known.get(tick).is_some_and(|input| input != used))
    }

    fn correct_wrong_guesses(&mut self) {
        if self.finished_tick.is_some() {
            return;
        }
        let Some(wrong_index) = self
            .snapshots
            .iter()
            .position(|snapshot| self.is_wrongly_guessed(snapshot))
        else {
            return;
        };
        let target_tick = self.current.tick();
        if let Some(last_right) = self.snapshots.drain(wrong_index..).next() {
            self.current = last_right.fight;
        }
        let wrong_tick = self.current.tick();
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
        let confirmed_tick = self.all_known_until().min(self.current.tick());
        while self.verified_tick < confirmed_tick && self.finished_tick.is_none() {
            self.verified_tick += 1;
            while self
                .snapshots
                .front()
                .is_some_and(|snapshot| snapshot.fight.tick() < self.verified_tick)
            {
                self.snapshots.pop_front();
            }
            let fight = self
                .snapshots
                .front()
                .map_or(&self.current, |snapshot| &snapshot.fight);
            let is_finished = fight.winner().is_some();
            if is_finished || self.verified_tick.is_multiple_of(CHECKSUM_INTERVAL_TICKS) {
                keep_latest(&mut self.checksums, (self.verified_tick, fight.checksum()));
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
    use fight_core::{BotLevel, FighterChoice, FighterName, FighterState, Weapon};

    fn setup(player_count: usize, first_fighter: usize, seed: u64) -> MatchSetup {
        let choices = (0..player_count)
            .map(|player| {
                let index = first_fighter + player * 5;
                FighterChoice::new(
                    FighterName::ALL[index % FighterName::ALL.len()],
                    Weapon::ALL[index % Weapon::ALL.len()],
                )
            })
            .collect();
        MatchSetup { choices, seed }
    }

    fn sessions_of(setup: &MatchSetup) -> Vec<RollbackSession> {
        (0..setup.choices.len())
            .map(|player| RollbackSession::new(setup, player, Vec::new()))
            .collect()
    }

    fn hand_over_inputs(sessions: &mut [RollbackSession], from: usize, to: usize, count: usize) {
        let first_tick = sessions[to].received_until(from);
        let inputs = sessions[from].inputs_since(from, first_tick).to_vec();
        let shown = inputs.len().min(count);
        sessions[to].receive_inputs(from, first_tick, &inputs[..shown]);
        if let Some((tick, checksum)) = sessions[from].latest_checksum() {
            sessions[to].receive_checksum(tick, checksum);
        }
        sessions[to].apply_received_inputs();
    }

    fn random_input(random: &mut SeededRandom, held: &mut Buttons) -> PlayerInput {
        if random.happens(15) {
            *held = Buttons::from_bits(random.next_u64() as u16 & random.next_u64() as u16);
        }
        let tapped = if random.happens(8) {
            Buttons::from_bits(1 << random.between(0, 14))
        } else {
            Buttons::NONE
        };
        PlayerInput {
            held: *held,
            pressed_since_last_tick: tapped,
        }
    }

    fn assert_equal_to_an_undisturbed_fight(setup: &MatchSetup, sessions: &[RollbackSession]) {
        let compared_ticks = sessions
            .iter()
            .map(|session| session.verified_tick)
            .min()
            .unwrap();
        assert!(compared_ticks > 2000);
        let mut undisturbed = Match::new(setup);
        for tick in 0..compared_ticks as usize {
            let inputs: Vec<PlayerInput> = sessions[0]
                .known_inputs
                .iter()
                .map(|known| known[tick])
                .collect();
            undisturbed.advance(&inputs, &mut Vec::new());
            for session in sessions {
                assert!(
                    session
                        .checksums
                        .iter()
                        .filter(|(checked_tick, _)| *checked_tick == undisturbed.tick())
                        .all(|(_, checksum)| *checksum == undisturbed.checksum())
                );
            }
        }
        assert!(
            sessions
                .iter()
                .all(|session| session.desynchronized_tick.is_none())
        );
    }

    #[test]
    fn rolled_back_duels_equal_an_undisturbed_fight() {
        play_with_random_deliveries(2, 60);
    }

    #[test]
    fn rolled_back_three_player_fights_equal_an_undisturbed_fight() {
        play_with_random_deliveries(3, 15);
    }

    #[test]
    fn rolled_back_team_fights_equal_an_undisturbed_fight() {
        play_with_random_deliveries(4, 12);
    }

    fn play_with_random_deliveries(player_count: usize, fights: u64) {
        let mut random = SeededRandom::new(555);
        let mut rollbacks = 0;
        for attempt in 0..fights {
            let setup = setup(player_count, attempt as usize, attempt);
            let mut sessions = sessions_of(&setup);
            let mut held = vec![Buttons::NONE; player_count];
            for _ in 0..30_000 {
                for (session, held) in sessions.iter_mut().zip(&mut held) {
                    session.advance(random_input(&mut random, held));
                }
                for from in 0..player_count {
                    for to in (0..player_count).filter(|to| *to != from) {
                        if random.happens(40) {
                            let count = random.between(0, 10) as usize;
                            hand_over_inputs(&mut sessions, from, to, count);
                        }
                    }
                }
                if sessions
                    .iter()
                    .all(|session| session.finished_tick.is_some())
                {
                    break;
                }
            }
            assert_equal_to_an_undisturbed_fight(&setup, &sessions);
            rollbacks += sessions
                .iter()
                .map(RollbackSession::rollback_count)
                .sum::<u32>();
        }
        println!("{player_count} players: {rollbacks} rollbacks");
        assert!(rollbacks > 20_000);
    }

    #[test]
    fn a_computer_takes_over_a_seat_in_the_middle_of_the_fight() {
        let mut random = SeededRandom::new(9);
        for attempt in 0..40u64 {
            let setup = setup(4, attempt as usize, attempt);
            let mut sessions = sessions_of(&setup);
            sessions.truncate(3);
            let mut is_taken_over = false;
            let lost_at = random.between(1, 1500) as u32;
            let ticks_received_ahead = random.between(-7, 40);
            let mut held = Buttons::NONE;
            for _ in 0..30_000 {
                let tick = sessions[0].current().tick();
                if tick < lost_at {
                    let heard = (tick as i32 + ticks_received_ahead).max(0) as u32;
                    while sessions[0].received_until(3) < heard {
                        let first_tick = sessions[0].received_until(3);
                        let input = random_input(&mut random, &mut held);
                        sessions[0].receive_inputs(3, first_tick, &[input]);
                    }
                    sessions[0].apply_received_inputs();
                } else if !std::mem::replace(&mut is_taken_over, true) {
                    let known_before = sessions[0].known_inputs[3].clone();
                    sessions[0].let_computer_play(3, Bot::new(3, BotLevel::Hard, attempt));
                    assert!(sessions[0].known_inputs[3].starts_with(&known_before));
                }
                for session in &mut sessions {
                    session.advance(PlayerInput::NONE);
                }
                for (from, to) in [(0, 1), (0, 2), (1, 0), (2, 0), (1, 2), (2, 1)] {
                    hand_over_inputs(&mut sessions, from, to, 64);
                }
                for guest in [1, 2] {
                    let first_tick = sessions[guest].received_until(3);
                    let inputs = sessions[0].inputs_since(3, first_tick).to_vec();
                    sessions[guest].receive_inputs(3, first_tick, &inputs);
                    sessions[guest].apply_received_inputs();
                }
                if sessions
                    .iter()
                    .all(|session| session.finished_tick.is_some())
                {
                    break;
                }
            }
            assert!(sessions[0].finished_tick.is_some());
            assert_equal_to_an_undisturbed_fight(&setup, &sessions);
        }
    }

    #[test]
    fn different_fights_are_reported_as_desynchronized() {
        let setups = [setup(3, 0, 1), setup(3, 1, 1), setup(3, 0, 1)];
        let mut sessions: Vec<RollbackSession> = setups
            .iter()
            .enumerate()
            .map(|(player, setup)| RollbackSession::new(setup, player, Vec::new()))
            .collect();
        for _ in 0..100 {
            for session in &mut sessions {
                session.advance(PlayerInput::NONE);
            }
            for (from, to) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
                hand_over_inputs(&mut sessions, from, to, 64);
            }
        }
        for session in &sessions {
            assert_eq!(session.desynchronized_tick(), Some(CHECKSUM_INTERVAL_TICKS));
        }
    }

    #[test]
    fn a_tap_while_waiting_for_the_peer_is_not_lost() {
        let mut session = RollbackSession::new(&setup(2, 0, 1), 0, Vec::new());
        let receive_quiet_inputs = |session: &mut RollbackSession, count: usize| {
            session.receive_inputs(
                1,
                session.received_until(1),
                &vec![PlayerInput::NONE; count],
            );
            session.apply_received_inputs();
        };
        receive_quiet_inputs(&mut session, 60);
        while session.current().tick() < 60 {
            session.advance(PlayerInput::NONE);
        }
        receive_quiet_inputs(&mut session, 30);
        while session.advance(PlayerInput::NONE) {}
        assert!(!session.advance(PlayerInput::tapping(Buttons::ATTACK)));
        assert!(!session.advance(PlayerInput::NONE));
        receive_quiet_inputs(&mut session, 20);
        for _ in 0..5 {
            session.advance(PlayerInput::NONE);
        }
        assert_eq!(session.current().fighters()[0].state, FighterState::Strike);
    }

    #[test]
    fn absurd_packets_do_no_harm() {
        let mut session = RollbackSession::new(&setup(4, 0, 1), 0, Vec::new());
        session.receive_inputs(1, u32::MAX, &[PlayerInput::NONE; 64]);
        session.receive_inputs(1, 5, &[PlayerInput::NONE; 64]);
        assert_eq!(session.received_until(1), 0);
        session.receive_inputs(0, 2, &[PlayerInput::NONE; 64]);
        assert_eq!(session.received_until(0), INPUT_DELAY_TICKS);
        assert!(session.inputs_since(0, u32::MAX).is_empty());
        for round in 0..100 {
            session.receive_inputs(3, round * 64, &[PlayerInput::NONE; 64]);
        }
        session.apply_received_inputs();
        assert!(session.received_until(3) <= INPUTS_AHEAD_MAXIMUM);
    }
}
