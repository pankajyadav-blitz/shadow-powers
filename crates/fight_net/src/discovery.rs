use crate::lobby::Lobby;
use crate::packet::{Announcement, Message, Received, decode, encode};
use crate::socket::{PacketSocket, UdpPacketSocket};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

// WSL keeps 44620-48715 for itself on Windows, and systems hand out ports above 32768 by themselves.
pub const GAME_PORT: u16 = 27_800;
pub const DISCOVERY_PORT: u16 = 27_801;

const ANNOUNCE_INTERVAL: Duration = Duration::from_millis(500);
const HOST_FORGOTTEN_AFTER: Duration = Duration::from_millis(2500);
const PACKETS_READ_PER_POLL: usize = 256;
const HOSTS_LISTED_MAXIMUM: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct FoundHost {
    pub name: String,
    pub address: SocketAddr,
    pub is_open: bool,
    pub is_same_version: bool,
    pub people: u8,
    pub seats: u8,
    host_key: u64,
    last_heard: Duration,
}

pub struct HostFinder {
    socket: UdpPacketSocket,
    hosts: Vec<FoundHost>,
}

impl HostFinder {
    pub fn open() -> io::Result<Self> {
        Self::open_on(DISCOVERY_PORT)
    }

    pub fn open_on(port: u16) -> io::Result<Self> {
        Ok(Self {
            socket: UdpPacketSocket::open(port)?,
            hosts: Vec::new(),
        })
    }

    pub fn poll(&mut self, now: Duration) -> &[FoundHost] {
        for _ in 0..PACKETS_READ_PER_POLL {
            let Some((from, bytes)) = self.socket.receive() else {
                break;
            };
            match decode(&bytes) {
                Received::Packet {
                    message: Message::Announcement(announcement),
                    ..
                } => {
                    self.remember(FoundHost {
                        name: announcement.host_name,
                        address: SocketAddr::new(from.ip(), announcement.game_port),
                        is_open: announcement.is_open,
                        is_same_version: true,
                        people: announcement.people,
                        seats: announcement.seats,
                        host_key: announcement.host_key,
                        last_heard: now,
                    });
                }
                Received::OtherVersion {
                    is_hello: false, ..
                } => {
                    self.remember(FoundHost {
                        name: from.ip().to_string(),
                        address: SocketAddr::new(from.ip(), GAME_PORT),
                        is_open: false,
                        is_same_version: false,
                        people: 0,
                        seats: 0,
                        host_key: 0,
                        last_heard: now,
                    });
                }
                _ => {}
            }
        }
        self.hosts
            .retain(|host| now.saturating_sub(host.last_heard) < HOST_FORGOTTEN_AFTER);
        &self.hosts
    }

    fn remember(&mut self, found: FoundHost) {
        // A host with several network cards is heard from several addresses; the first one is kept.
        let is_known = |host: &FoundHost| {
            host.address == found.address
                || (found.is_same_version && host.host_key == found.host_key)
        };
        match self.hosts.iter().position(is_known) {
            Some(index) if self.hosts[index].address == found.address => self.hosts[index] = found,
            None if self.hosts.len() < HOSTS_LISTED_MAXIMUM => self.hosts.push(found),
            _ => {}
        }
    }
}

pub(crate) struct HostAnnouncer {
    socket: UdpPacketSocket,
    targets: Vec<SocketAddr>,
    announcement: Announcement,
    last_announced: Option<Duration>,
}

impl HostAnnouncer {
    pub fn new(
        host_key: u64,
        host_name: String,
        game_port: u16,
        discovery_port: u16,
    ) -> io::Result<Self> {
        let socket = UdpPacketSocket::open(0)?;
        socket.allow_broadcast()?;
        let targets = broadcast_addresses()
            .into_iter()
            .map(|address| SocketAddr::new(address, discovery_port))
            .collect();
        Ok(Self {
            socket,
            targets,
            announcement: Announcement {
                host_key,
                host_name,
                game_port,
                is_open: true,
                people: 1,
                seats: 0,
            },
            last_announced: None,
        })
    }

    pub fn game_port(&self) -> u16 {
        self.announcement.game_port
    }

    pub fn announce(&mut self, now: Duration, lobby: &Lobby) {
        let announcement = Announcement {
            is_open: lobby.has_free_seat(),
            people: lobby.people().count() as u8,
            seats: lobby.mode.seat_count() as u8,
            ..self.announcement.clone()
        };
        if announcement == self.announcement
            && self
                .last_announced
                .is_some_and(|at| now.saturating_sub(at) < ANNOUNCE_INTERVAL)
        {
            return;
        }
        self.last_announced = Some(now);
        self.announcement = announcement.clone();
        let bytes = encode(0, &Message::Announcement(announcement));
        for target in &self.targets {
            self.socket.send(*target, &bytes);
        }
    }
}

pub fn local_addresses() -> Vec<Ipv4Addr> {
    let interfaces = if_addrs::get_if_addrs().unwrap_or_default();
    let mut addresses: Vec<Ipv4Addr> = interfaces
        .iter()
        .filter(|interface| !interface.is_loopback())
        .filter_map(|interface| {
            if let IpAddr::V4(address) = interface.ip() {
                Some(address)
            } else {
                None
            }
        })
        .collect();
    addresses.sort_by_key(|address| !matches!(address.octets(), [192, 168, ..]));
    addresses
}

// Windows sends 255.255.255.255 out of one network card only, so every card's own broadcast address is used as well.
fn broadcast_addresses() -> Vec<IpAddr> {
    let mut addresses = vec![
        IpAddr::V4(Ipv4Addr::BROADCAST),
        IpAddr::V4(Ipv4Addr::LOCALHOST),
    ];
    for interface in if_addrs::get_if_addrs().unwrap_or_default() {
        if let (false, if_addrs::IfAddr::V4(v4)) = (interface.is_loopback(), &interface.addr) {
            addresses.push(IpAddr::V4(v4.broadcast.unwrap_or(v4.ip | !v4.netmask)));
        }
    }
    addresses
}
