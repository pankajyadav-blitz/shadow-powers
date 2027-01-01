use std::collections::VecDeque;
use std::net::{IpAddr, Ipv6Addr};
use std::time::Duration;

const CALLERS_REMEMBERED: usize = 64;

struct Allowance {
    per_second: f32,
    left: f32,
    refilled_at: Duration,
}

impl Allowance {
    fn new(per_second: f32, now: Duration) -> Self {
        Self {
            per_second,
            left: per_second,
            refilled_at: now,
        }
    }

    fn take_one(&mut self, now: Duration) -> bool {
        let passed = now.saturating_sub(self.refilled_at).as_secs_f32();
        self.refilled_at = now;
        self.left = (self.left + passed * self.per_second).min(self.per_second);
        let is_allowed = self.left >= 1.0;
        if is_allowed {
            self.left -= 1.0;
        }
        is_allowed
    }
}

/// Limits how often strangers are answered, each one and all together.
pub struct RateLimit {
    per_caller_and_second: f32,
    callers: VecDeque<(IpAddr, Allowance)>,
    everybody: Allowance,
}

impl RateLimit {
    pub fn new(per_caller_and_second: f32, in_total_per_second: f32) -> Self {
        Self {
            per_caller_and_second,
            callers: VecDeque::new(),
            everybody: Allowance::new(in_total_per_second, Duration::ZERO),
        }
    }

    pub fn allows(&mut self, now: Duration, caller: IpAddr) -> bool {
        let caller = household_of(caller);
        let index = match self.callers.iter().position(|(known, _)| *known == caller) {
            Some(index) => index,
            None => {
                if self.callers.len() == CALLERS_REMEMBERED {
                    self.callers.pop_front();
                }
                let allowance = Allowance::new(self.per_caller_and_second, now);
                self.callers.push_back((caller, allowance));
                self.callers.len() - 1
            }
        };
        self.callers[index].1.take_one(now) && self.everybody.take_one(now)
    }
}

/// One computer can use every address of its IPv6 network.
fn household_of(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V4(_) => address,
        IpAddr::V6(address) => {
            IpAddr::V6(Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << 64)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_loud_caller_does_not_silence_the_others() {
        let mut limit = RateLimit::new(10.0, 1000.0);
        let (loud, quiet) = (IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2]));
        let allowed = (0..5000)
            .filter(|question| limit.allows(Duration::from_millis(*question), loud))
            .count();
        assert!(
            (50..=61).contains(&allowed),
            "{allowed} answers in 5 seconds"
        );
        assert!(limit.allows(Duration::from_secs(5), quiet));
    }

    #[test]
    fn many_callers_together_stay_below_the_total_and_need_little_memory() {
        let mut limit = RateLimit::new(10.0, 100.0);
        let allowed = (0..200_000u32)
            .filter(|number| {
                let caller = IpAddr::from(number.to_be_bytes());
                limit.allows(Duration::from_micros(u64::from(*number) * 10), caller)
            })
            .count();
        assert!(allowed <= 301, "{allowed} answers in 2 seconds");
        assert_eq!(limit.callers.len(), CALLERS_REMEMBERED);
    }

    #[test]
    fn one_ipv6_network_counts_as_one_caller() {
        let mut limit = RateLimit::new(5.0, 1000.0);
        let allowed = (0..100u16)
            .filter(|number| {
                let caller = Ipv6Addr::new(0x2001, 1, 2, 3, *number, 0, 0, 1);
                limit.allows(Duration::ZERO, IpAddr::V6(caller))
            })
            .count();
        assert_eq!(allowed, 5);
    }
}
