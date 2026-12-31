use fight_core::FightEvent;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FightUpdate {
    Happened {
        tick: u32,
        event: FightEvent,
    },
    Corrected {
        tick: u32,
        before: FightEvent,
        now: FightEvent,
    },
    Cancelled {
        tick: u32,
        event: FightEvent,
    },
}

type TickEvent = (u32, FightEvent);

#[derive(Default)]
pub struct EventLedger {
    reported: VecDeque<TickEvent>,
    updates: Vec<FightUpdate>,
}

impl EventLedger {
    pub fn report(&mut self, tick: u32, events: &[FightEvent]) {
        for event in events {
            self.reported.push_back((tick, *event));
            self.updates.push(FightUpdate::Happened {
                tick,
                event: *event,
            });
        }
    }

    pub fn replace_since(&mut self, first_tick: u32, replayed: Vec<TickEvent>) {
        let kept = self
            .reported
            .iter()
            .take_while(|(tick, _)| *tick < first_tick)
            .count();
        let mut outdated: Vec<TickEvent> = self.reported.drain(kept..).collect();
        self.reported.extend(&replayed);
        let mut unmatched = Vec::new();
        for event in replayed {
            if let Some(index) = outdated.iter().position(|earlier| *earlier == event) {
                outdated.remove(index);
            } else {
                unmatched.push(event);
            }
        }
        for (tick, event) in unmatched {
            let closest = (0..outdated.len())
                .filter(|index| is_same_happening(&outdated[*index].1, &event))
                .min_by_key(|index| outdated[*index].0.abs_diff(tick));
            self.updates.push(match closest {
                Some(index) => FightUpdate::Corrected {
                    tick,
                    before: outdated.remove(index).1,
                    now: event,
                },
                None => FightUpdate::Happened { tick, event },
            });
        }
        self.updates.extend(
            outdated
                .into_iter()
                .map(|(tick, event)| FightUpdate::Cancelled { tick, event }),
        );
    }

    pub fn forget_before(&mut self, confirmed_tick: u32) {
        while self
            .reported
            .front()
            .is_some_and(|(tick, _)| *tick < confirmed_tick)
        {
            self.reported.pop_front();
        }
    }

    pub fn take_updates(&mut self) -> Vec<FightUpdate> {
        std::mem::take(&mut self.updates)
    }
}

fn is_same_happening(first: &FightEvent, second: &FightEvent) -> bool {
    use FightEvent::*;
    if std::mem::discriminant(first) != std::mem::discriminant(second) {
        return false;
    }
    match (first, second) {
        (
            Hit {
                attacker: a,
                source: from_a,
                is_blocked: a_is_blocked,
                ..
            },
            Hit {
                attacker: b,
                source: from_b,
                is_blocked: b_is_blocked,
                ..
            },
        ) => (a, from_a, a_is_blocked) == (b, from_b, b_is_blocked),
        (
            PowerImpact {
                player: a,
                power: power_a,
                ..
            },
            PowerImpact {
                player: b,
                power: power_b,
                ..
            },
        ) => (a, power_a) == (b, power_b),
        (ShadowStepped { player: a, .. }, ShadowStepped { player: b, .. }) => a == b,
        _ => first == second,
    }
}
