use crate::joining::HostRoute;
use crate::neighbourhood::Neighbourhood;
use crate::net_game::is_due;
use crate::packet::{Announcement, Greeting, Received, decode, encode};
use crate::socket::{PacketSocket, UdpPacketSocket};
use std::io;
use std::net::{Ipv6Addr, SocketAddr};
use std::time::Duration;

const ASK_AGAIN_INTERVAL: Duration = Duration::from_millis(500);
const HOST_FORGOTTEN_AFTER: Duration = Duration::from_secs(4);
const PACKETS_READ_PER_POLL: usize = 256;
const HOSTS_LISTED_MAXIMUM: usize = 32;
const PLACES_ASKED_MAXIMUM: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct FoundHost {
    pub name: String,
    pub address: SocketAddr,
    pub is_open: bool,
    pub is_same_version: bool,
    pub needs_word: bool,
    pub people: u8,
    pub seats: u8,
    pub(crate) route: HostRoute,
    pub(crate) last_heard: Duration,
}

impl FoundHost {
    pub(crate) fn announced(
        announcement: Announcement,
        address: SocketAddr,
        now: Duration,
    ) -> Self {
        Self {
            name: announcement.host_name,
            address,
            is_open: announcement.is_open,
            is_same_version: true,
            needs_word: announcement.needs_word,
            people: announcement.people,
            seats: announcement.seats,
            route: HostRoute {
                host_key: announcement.host_key,
                needs_word: announcement.needs_word,
                cookie: Some(announcement.cookie),
                ..HostRoute::from(address)
            },
            last_heard: now,
        }
    }

    pub(crate) fn of_other_version(address: SocketAddr, now: Duration) -> Self {
        Self {
            name: address.ip().to_string(),
            address,
            is_open: false,
            is_same_version: false,
            needs_word: false,
            people: 0,
            seats: 0,
            route: HostRoute::from(address),
            last_heard: now,
        }
    }

    pub fn route(&self) -> HostRoute {
        self.route.clone()
    }

    pub fn is_on_another_wifi(&self) -> bool {
        self.address.is_ipv6()
    }

    pub fn is_same_game(&self, other: &Self) -> bool {
        self.address == other.address
            || (self.route.host_key != 0 && self.route.host_key == other.route.host_key)
    }
}

/// Looks for open games from the port the guest will join from, so that both firewalls let the game through.
pub struct HostFinder<S: PacketSocket = UdpPacketSocket> {
    socket: S,
    neighbourhood: Neighbourhood,
    hosts: Vec<FoundHost>,
    places_from_notices: Vec<SocketAddr>,
    last_asked_again: Option<Duration>,
}

impl HostFinder {
    pub fn open(far_address: Option<Ipv6Addr>) -> io::Result<Self> {
        let socket = UdpPacketSocket::open_for_game(far_address)?;
        let neighbourhood = Neighbourhood::of_this_computer(socket.port()?);
        Ok(Self::with(socket, neighbourhood))
    }

    pub fn port(&self) -> io::Result<u16> {
        self.socket.port()
    }
}

impl<S: PacketSocket> HostFinder<S> {
    pub fn with(socket: S, neighbourhood: Neighbourhood) -> Self {
        Self {
            socket,
            neighbourhood,
            hosts: Vec::new(),
            places_from_notices: Vec::new(),
            last_asked_again: None,
        }
    }

    pub fn into_socket(self) -> S {
        self.socket
    }

    /// Friends with the same team word say in their notices where they are.
    pub fn also_ask(&mut self, host: &FoundHost) {
        for address in &host.route.addresses {
            if !self.places_from_notices.contains(address) {
                self.places_from_notices.push(*address);
            }
        }
        let surplus = self
            .places_from_notices
            .len()
            .saturating_sub(PLACES_ASKED_MAXIMUM);
        self.places_from_notices.drain(..surplus);
    }

    pub fn poll(&mut self, now: Duration) -> &[FoundHost] {
        for _ in 0..PACKETS_READ_PER_POLL {
            let Some((from, bytes)) = self.socket.receive() else {
                break;
            };
            match decode(&bytes) {
                Received::Greeting(Greeting::Announcement(announcement)) => {
                    self.remember(FoundHost::announced(announcement, from, now));
                }
                Received::OtherVersion {
                    is_hello: false, ..
                } => self.remember(FoundHost::of_other_version(from, now)),
                _ => {}
            }
        }
        self.hosts
            .retain(|host| now.saturating_sub(host.last_heard) < HOST_FORGOTTEN_AFTER);
        self.knock(now);
        &self.hosts
    }

    fn knock(&mut self, now: Duration) {
        let mut targets = self.neighbourhood.due(now);
        if is_due(self.last_asked_again, now, ASK_AGAIN_INTERVAL) {
            self.last_asked_again = Some(now);
            targets.extend(self.hosts.iter().map(|host| host.address));
            targets.extend(&self.places_from_notices);
        }
        let knock = encode(&Greeting::Knock);
        for target in targets {
            self.socket.send(target, &knock);
        }
    }

    fn remember(&mut self, found: FoundHost) {
        // A host with several network cards is heard from several addresses; the first one is kept.
        match self.hosts.iter().position(|host| host.is_same_game(&found)) {
            Some(index) if self.hosts[index].address == found.address => self.hosts[index] = found,
            None if self.hosts.len() < HOSTS_LISTED_MAXIMUM => self.hosts.push(found),
            _ => {}
        }
    }
}
