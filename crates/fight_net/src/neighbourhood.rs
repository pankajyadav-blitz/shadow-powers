use crate::far_friend::is_reachable_from_afar;
use crate::packet::MEETING_ADDRESSES_MAXIMUM;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::ops::RangeInclusive;
use std::time::Duration;

/// Unassigned at IANA. WSL keeps 44620-48715 for itself on Windows, and systems hand out ports above 32768 by themselves.
pub const GAME_PORT: u16 = 27_800;
/// Several copies on one computer take the next ones.
pub const GAME_PORTS: RangeInclusive<u16> = GAME_PORT..=27_803;

const SHOUT_INTERVAL: Duration = Duration::from_secs(1);
const QUICK_ROUND: Duration = Duration::from_millis(1500);
const QUICK_ROUNDS_FOR: Duration = Duration::from_secs(10);
/// Firewalls wait at least 30 seconds for an answer, so this keeps every door open for friends who start later.
const SLOW_ROUND: Duration = Duration::from_secs(10);
const KNOCKS_AT_ONCE_MAXIMUM: f32 = 24.0;
const SMALL_NETWORK_PREFIX: u32 = 24;
const WIDE_NETWORK_PREFIX: u32 = 22;

/// Goes round a list of addresses evenly instead of in one burst.
struct Round {
    addresses: Vec<SocketAddr>,
    next: usize,
    due_knocks: f32,
}

impl Round {
    fn of(addresses: Vec<SocketAddr>) -> Self {
        Self {
            addresses,
            next: 0,
            due_knocks: 0.0,
        }
    }

    fn go_on(&mut self, passed: Duration, round: Duration, targets: &mut Vec<SocketAddr>) {
        let pace = self.addresses.len() as f32 / round.as_secs_f32();
        let due_knocks = self.due_knocks + passed.as_secs_f32() * pace;
        self.due_knocks = due_knocks.min(KNOCKS_AT_ONCE_MAXIMUM);
        while self.due_knocks >= 1.0 {
            self.due_knocks -= 1.0;
            targets.push(self.addresses[self.next]);
            self.next = (self.next + 1) % self.addresses.len();
        }
    }
}

/// Everybody on the same Wi-Fi who could be a friend. Knocking at them also opens the own firewall for their answers.
pub struct Neighbourhood {
    shouted_at: Vec<SocketAddr>,
    near: Round,
    wide: Round,
    began: Option<Duration>,
    last_step: Duration,
    last_shout: Option<Duration>,
}

impl Neighbourhood {
    pub fn of_this_computer(own_port: u16) -> Self {
        let cards: Vec<Card> = network_cards();
        let own: Vec<Ipv4Addr> = cards.iter().map(|card| card.address).collect();
        let mut shouted_at = vec![Ipv4Addr::BROADCAST];
        let (mut near, mut wide) = (Vec::new(), Vec::new());
        for card in &cards {
            shouted_at.push(card.broadcast);
            for address in card.neighbours() {
                if own.contains(&address) || near.contains(&address) || wide.contains(&address) {
                    continue;
                }
                if network_of(address, SMALL_NETWORK_PREFIX)
                    == network_of(card.address, SMALL_NETWORK_PREFIX)
                {
                    near.push(address);
                } else {
                    wide.push(address);
                }
            }
        }
        let at_every_port = |address: Ipv4Addr| GAME_PORTS.map(move |port| (address, port).into());
        let own_copies = at_every_port(Ipv4Addr::LOCALHOST)
            .filter(|address: &SocketAddr| address.port() != own_port);
        let at_game_port = |addresses: Vec<Ipv4Addr>| {
            addresses
                .into_iter()
                .map(|address| (address, GAME_PORT).into())
                .collect()
        };
        Self {
            wide: Round::of(at_game_port(wide)),
            ..Self::of_addresses(
                shouted_at
                    .into_iter()
                    .flat_map(at_every_port)
                    .chain(own_copies)
                    .collect(),
                at_game_port(near),
            )
        }
    }

    pub fn of_addresses(shouted_at: Vec<SocketAddr>, near: Vec<SocketAddr>) -> Self {
        Self {
            shouted_at,
            near: Round::of(near),
            wide: Round::of(Vec::new()),
            began: None,
            last_step: Duration::ZERO,
            last_shout: None,
        }
    }

    /// Whom to knock at in this moment.
    pub(crate) fn due(&mut self, now: Duration) -> Vec<SocketAddr> {
        let mut targets = Vec::new();
        let began = *self.began.get_or_insert_with(|| {
            self.last_step = now;
            now
        });
        let passed = now.saturating_sub(self.last_step);
        self.last_step = now;
        let round = if now.saturating_sub(began) < QUICK_ROUNDS_FOR {
            QUICK_ROUND
        } else {
            SLOW_ROUND
        };
        self.near.go_on(passed, round, &mut targets);
        self.wide.go_on(passed, SLOW_ROUND, &mut targets);
        if self
            .last_shout
            .is_none_or(|at| now.saturating_sub(at) >= SHOUT_INTERVAL)
        {
            self.last_shout = Some(now);
            targets.extend(&self.shouted_at);
        }
        targets
    }

    pub(crate) fn rest(&mut self) {
        self.began = None;
    }
}

struct Card {
    address: Ipv4Addr,
    broadcast: Ipv4Addr,
    prefix: u32,
}

impl Card {
    /// Public networks are not searched address by address: most computers there belong to strangers.
    fn neighbours(&self) -> impl Iterator<Item = Ipv4Addr> + use<> {
        let prefix = if self.prefix < WIDE_NETWORK_PREFIX {
            SMALL_NETWORK_PREFIX
        } else {
            self.prefix
        };
        let whole_network = network_of(self.address, self.prefix);
        let first = network_of(self.address, prefix);
        let count = if self.address.is_private() && self.prefix < 31 {
            1u32 << (32 - prefix)
        } else {
            0
        };
        let broadcast = self.broadcast;
        (0..count)
            .map(move |number| Ipv4Addr::from_bits(first | number))
            .filter(move |address| address.to_bits() != whole_network && *address != broadcast)
    }
}

fn network_of(address: Ipv4Addr, prefix: u32) -> u32 {
    address.to_bits() & u32::MAX.checked_shl(32 - prefix).unwrap_or(0)
}

fn network_cards() -> Vec<Card> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|card| !card.is_loopback() && card.is_oper_up())
        .filter_map(|card| match card.addr {
            if_addrs::IfAddr::V4(v4) => Some(Card {
                address: v4.ip,
                // Windows sends 255.255.255.255 out of one network card only, so every card's own one is used as well.
                broadcast: v4.broadcast.unwrap_or(v4.ip | !v4.netmask),
                prefix: v4.netmask.to_bits().leading_ones(),
            }),
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect()
}

pub fn local_addresses() -> Vec<Ipv4Addr> {
    let mut addresses: Vec<Ipv4Addr> = network_cards().iter().map(|card| card.address).collect();
    addresses.sort_by_key(|address| !matches!(address.octets(), [192, 168, ..]));
    addresses
}

/// Where friends may find this computer: inside the same building, and from afar if the provider allows it.
pub fn meeting_addresses(far_address: Option<Ipv6Addr>, port: u16) -> Vec<SocketAddr> {
    let far = far_address.map(IpAddr::V6);
    let near = local_addresses().into_iter().map(IpAddr::V4);
    far.into_iter()
        .chain(near)
        .map(|address| SocketAddr::new(address, port))
        .filter(is_meeting_address)
        .take(MEETING_ADDRESSES_MAXIMUM)
        .collect()
}

pub(crate) fn is_meeting_address(address: &SocketAddr) -> bool {
    address.port() >= 1024
        && match address.ip() {
            IpAddr::V4(ip) => ip.is_private(),
            IpAddr::V6(ip) => is_reachable_from_afar(ip),
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(address: [u8; 4], prefix: u32) -> Card {
        let address = Ipv4Addr::from(address);
        Card {
            address,
            broadcast: Ipv4Addr::from_bits(
                address.to_bits() | u32::MAX.checked_shr(prefix).unwrap_or(0),
            ),
            prefix,
        }
    }

    #[test]
    fn only_small_private_networks_are_covered_completely() {
        let count = |address, prefix| card(address, prefix).neighbours().count();
        assert_eq!(count([192, 168, 1, 7], 24), 254);
        assert_eq!(count([192, 168, 1, 7], 28), 14);
        assert_eq!(count([192, 168, 1, 7], 22), 1022);
        assert_eq!(count([10, 1, 2, 3], 16), 256);
        assert_eq!(count([10, 1, 0, 3], 8), 256);
        assert_eq!(count([10, 1, 2, 3], 32), 0);
        assert_eq!(count([8, 8, 8, 8], 24), 0);
        assert_eq!(count([169, 254, 3, 3], 16), 0);
    }

    #[test]
    fn the_first_rounds_are_quick_but_without_bursts() {
        let near: Vec<SocketAddr> = (1..255)
            .map(|host| ([10, 0, 0, host], GAME_PORT).into())
            .collect();
        let mut neighbourhood = Neighbourhood::of_addresses(Vec::new(), near.clone());
        let frame = Duration::from_micros(16_667);
        let mut knocked = Vec::new();
        for number in 0..92 {
            let due = neighbourhood.due(frame * number);
            assert!(due.len() <= 3, "{}", due.len());
            knocked.extend(due);
        }
        assert!(near.iter().all(|address| knocked.contains(address)));
        let later: usize = (92..3692)
            .map(|number| neighbourhood.due(frame * number).len())
            .sum();
        assert!(later < 254 * 11, "{later} knocks in the next minute");
        assert!(neighbourhood.due(Duration::from_secs(600)).len() <= 24);
    }
}
