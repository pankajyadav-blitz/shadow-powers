use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};

const PACKET_BYTES_MAXIMUM: usize = 1500;
const ERRORS_SKIPPED_PER_RECEIVE: usize = 64;

pub trait PacketSocket {
    fn send(&mut self, to: SocketAddr, bytes: &[u8]);
    fn receive(&mut self) -> Option<(SocketAddr, Vec<u8>)>;
}

pub struct UdpPacketSocket {
    socket: UdpSocket,
}

impl UdpPacketSocket {
    pub fn open(port: u16) -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket })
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
        let _ = self.socket.send_to(bytes, to);
    }

    fn receive(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        let mut buffer = [0; PACKET_BYTES_MAXIMUM];
        for _ in 0..ERRORS_SKIPPED_PER_RECEIVE {
            match self.socket.recv_from(&mut buffer) {
                Ok((length, from)) => return Some((from, buffer[..length].to_vec())),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return None,
                // Windows reports a closed port on the other side, or an oversized packet, as a receive error.
                Err(_) => {}
            }
        }
        None
    }
}
