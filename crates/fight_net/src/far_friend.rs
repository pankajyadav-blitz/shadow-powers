use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

/// Only used to ask the system which own address leads to the internet; nothing is sent there.
const SOMEWHERE_ON_THE_INTERNET: Ipv6Addr =
    Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888);
const SOMEWHERE_WITH_IPV4: Ipv4Addr = Ipv4Addr::new(8, 8, 8, 8);

/// The address under which a computer on another Wi-Fi can reach this one, if the provider gives one.
pub fn own_far_address() -> Option<Ipv6Addr> {
    match own_address_towards(SOMEWHERE_ON_THE_INTERNET.into())? {
        IpAddr::V6(address) if is_reachable_from_afar(address) => Some(address),
        _ => None,
    }
}

/// The address of the network card that leads to the internet.
pub(crate) fn main_address() -> Option<IpAddr> {
    own_address_towards(SOMEWHERE_WITH_IPV4.into())
}

fn own_address_towards(target: IpAddr) -> Option<IpAddr> {
    let any_card: IpAddr = if target.is_ipv6() {
        Ipv6Addr::UNSPECIFIED.into()
    } else {
        Ipv4Addr::UNSPECIFIED.into()
    };
    let socket = UdpSocket::bind((any_card, 0)).ok()?;
    socket.connect(SocketAddr::new(target, 53)).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

pub(crate) fn is_reachable_from_afar(address: Ipv6Addr) -> bool {
    address.segments()[0] & 0xe000 == 0x2000
}
