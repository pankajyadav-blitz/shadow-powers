use crate::neighbourhood::GAME_PORTS;
use crate::packet::PACKET_BYTES_MAXIMUM;
use socket2::SockRef;
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

/// Longer packets are foreign, and one more byte is enough to notice them.
const BUFFER_BYTES: usize = PACKET_BYTES_MAXIMUM + 1;
const ERRORS_SKIPPED_PER_RECEIVE: usize = 256;
/// Linux counts knocks at addresses without a computer for seconds, and a full buffer would swallow the important packets.
const SEND_BUFFER_BYTES: usize = 1 << 20;

pub trait PacketSocket {
    fn send(&mut self, to: SocketAddr, bytes: &[u8]);
    fn receive(&mut self) -> Option<(SocketAddr, Vec<u8>)>;
}

pub struct UdpPacketSocket {
    socket: UdpSocket,
    /// Talks to friends on another Wi-Fi.
    far_socket: Option<UdpSocket>,
}

impl UdpPacketSocket {
    pub fn open(port: u16) -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_nonblocking(true)?;
        socket.set_broadcast(true)?;
        // The system may allow less, and the game works with that too.
        let _ = SockRef::from(&socket).set_send_buffer_size(SEND_BUFFER_BYTES);
        Ok(Self {
            socket,
            far_socket: None,
        })
    }

    /// Everybody uses the same few ports, so that firewalls see a packet and its answer as one conversation.
    pub fn open_for_game(far_address: Option<Ipv6Addr>) -> io::Result<Self> {
        // Another copy may use a port, and Windows keeps some for itself. Neither may stop the game.
        let mut socket = GAME_PORTS
            .into_iter()
            .find_map(|port| Self::open(port).ok())
            .map_or_else(|| Self::open(0), Ok)?;
        if let Some(far_address) = far_address {
            // Friends on the same Wi-Fi can still play without it.
            let _ = socket.reach_afar(far_address);
        }
        Ok(socket)
    }

    fn reach_afar(&mut self, own_address: Ipv6Addr) -> io::Result<()> {
        let far_socket = UdpSocket::bind((own_address, self.port()?))?;
        far_socket.set_nonblocking(true)?;
        self.far_socket = Some(far_socket);
        Ok(())
    }

    pub fn port(&self) -> io::Result<u16> {
        Ok(self.socket.local_addr()?.port())
    }
}

impl PacketSocket for UdpPacketSocket {
    fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        // A failed send is the same as a lost packet, and everything important is repeated.
        let socket = match &self.far_socket {
            Some(far_socket) if to.is_ipv6() => far_socket,
            _ => &self.socket,
        };
        let _ = socket.send_to(bytes, to);
    }

    fn receive(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        receive_from(&self.socket).or_else(|| self.far_socket.as_ref().and_then(receive_from))
    }
}

fn receive_from(socket: &UdpSocket) -> Option<(SocketAddr, Vec<u8>)> {
    let mut buffer = [0; BUFFER_BYTES];
    let (length, from) = skip_errors(|| socket.recv_from(&mut buffer))?;
    Some((from, buffer[..length].to_vec()))
}

fn skip_errors<T>(mut receive: impl FnMut() -> io::Result<T>) -> Option<T> {
    for _ in 0..ERRORS_SKIPPED_PER_RECEIVE {
        match receive() {
            Ok(packet) => return Some(packet),
            Err(error) if error.kind() == ErrorKind::WouldBlock => return None,
            // Windows reports a closed port on the other side, or an oversized packet, as a receive error.
            Err(_) => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORT_IS_CLOSED_ON_WINDOWS: i32 = 10_054;
    const PACKET_IS_TOO_LONG_ON_WINDOWS: i32 = 10_040;

    #[test]
    fn errors_of_earlier_packets_do_not_hide_the_next_one() {
        let mut errors = [PORT_IS_CLOSED_ON_WINDOWS, PACKET_IS_TOO_LONG_ON_WINDOWS]
            .into_iter()
            .cycle()
            .take(200);
        let received = skip_errors(|| match errors.next() {
            Some(code) => Err(io::Error::from_raw_os_error(code)),
            None => Ok("packet"),
        });
        assert_eq!(received, Some("packet"));
        assert_eq!(
            skip_errors(|| Err::<(), _>(ErrorKind::WouldBlock.into())),
            None
        );
    }
}
