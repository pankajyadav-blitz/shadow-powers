use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

const PACKET_BYTES_MAXIMUM: usize = 1500;
const ERRORS_SKIPPED_PER_RECEIVE: usize = 64;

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
        Ok(Self {
            socket,
            far_socket: None,
        })
    }

    pub fn reach_afar(&mut self, own_address: Ipv6Addr, port: u16) -> io::Result<()> {
        let far_socket = UdpSocket::bind((own_address, port))?;
        far_socket.set_nonblocking(true)?;
        self.far_socket = Some(far_socket);
        Ok(())
    }

    pub fn allow_broadcast(&self) -> io::Result<()> {
        self.socket.set_broadcast(true)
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
    let mut buffer = [0; PACKET_BYTES_MAXIMUM];
    for _ in 0..ERRORS_SKIPPED_PER_RECEIVE {
        match socket.recv_from(&mut buffer) {
            Ok((length, from)) => return Some((from, buffer[..length].to_vec())),
            Err(error) if error.kind() == ErrorKind::WouldBlock => return None,
            // Windows reports a closed port on the other side, or an oversized packet, as a receive error.
            Err(_) => {}
        }
    }
    None
}
