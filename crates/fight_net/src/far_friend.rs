use std::net::{IpAddr, Ipv6Addr, UdpSocket};

/// Only used to ask the system which own address leads to the internet; nothing is sent there.
const SOMEWHERE_ON_THE_INTERNET: (Ipv6Addr, u16) = (
    Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888),
    53,
);

/// The address under which a computer on another Wi-Fi can reach this one, if the provider gives one.
pub fn own_far_address() -> Option<Ipv6Addr> {
    let socket = UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(SOMEWHERE_ON_THE_INTERNET).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V6(address) if is_reachable_from_afar(address) => Some(address),
        _ => None,
    }
}

pub(crate) fn is_reachable_from_afar(address: Ipv6Addr) -> bool {
    address.segments()[0] & 0xe000 == 0x2000
}
