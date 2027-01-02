//! The socket, the clock, and what stands in for a poor link.

use std::collections::VecDeque;
use std::io::{self, ErrorKind};
use std::net::{SocketAddr, UdpSocket};
use std::time::Instant;

/// The most datagrams taken in on one poll, so that a flood cannot hold a
/// tick up for ever.
const MOST_AT_ONCE: usize = 20_000;
/// The longest delay that can be asked for, in seconds.
const MOST_DELAY_S: f64 = 10.0;

/// What a link is made to be like, to stand in for a distant peer or a poor
/// line. It applies to what is sent and to what is received.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    /// How long everything is held back each way, in seconds.
    pub delay_seconds: f64,
    /// The share of datagrams lost each way, 0 to 1.
    pub loss: f64,
}

impl Weather {
    /// The link as it is.
    pub const CLEAR: Self = Self {
        delay_seconds: 0.0,
        loss: 0.0,
    };
}

type Held = VecDeque<(f64, SocketAddr, Vec<u8>)>;

/// A socket and the time since it was opened.
pub(crate) struct Road {
    socket: UdpSocket,
    opened: Instant,
    delay_s: f64,
    loss: f64,
    /// Decides which datagrams are lost: the same ones every time.
    dice: u64,
    outgoing: Held,
    incoming: Held,
}

impl Road {
    pub(crate) fn new(socket: UdpSocket, weather: Weather) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            opened: Instant::now(),
            delay_s: weather.delay_seconds.clamp(0.0, MOST_DELAY_S),
            loss: weather.loss.clamp(0.0, 1.0),
            dice: 0x9E37_79B9_7F4A_7C15,
            outgoing: VecDeque::new(),
            incoming: VecDeque::new(),
        })
    }

    /// The time since the socket was opened, in seconds.
    pub(crate) fn now_s(&self) -> f64 {
        self.opened.elapsed().as_secs_f64()
    }

    pub(crate) fn local_address(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    fn is_lost(&mut self) -> bool {
        if self.loss <= 0.0 {
            return false;
        }
        // Xorshift: no more than a die is needed.
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        ((self.dice >> 11) as f64 / (1_u64 << 53) as f64) < self.loss
    }

    /// Sends a datagram at once, whatever the weather. One the system will
    /// not take is lost like any other.
    pub(crate) fn send_now(&self, to: SocketAddr, datagram: &[u8]) {
        let _ = self.socket.send_to(datagram, to);
    }

    /// Sends a datagram.
    pub(crate) fn send(&mut self, to: SocketAddr, datagram: Vec<u8>) {
        if self.is_lost() {
            return;
        }
        if self.delay_s <= 0.0 {
            self.send_now(to, &datagram);
        } else {
            self.outgoing
                .push_back((self.now_s() + self.delay_s, to, datagram));
        }
    }

    /// Sends what has been held back for long enough.
    pub(crate) fn flush(&mut self) {
        let now_s = self.now_s();
        for (to, datagram) in due(&mut self.outgoing, now_s) {
            self.send_now(to, &datagram);
        }
    }

    /// Everything that has arrived.
    pub(crate) fn receive(&mut self) -> Vec<(SocketAddr, Vec<u8>)> {
        self.flush();
        // One byte more than any datagram of ours has, so that a longer one
        // shows.
        let mut space = [0_u8; crate::link::DATAGRAM_BYTES + 1];
        let mut arrived = Vec::new();
        for _ in 0..MOST_AT_ONCE {
            match self.socket.recv_from(&mut space) {
                Ok((length, from)) => {
                    let whole = space
                        .get(..length)
                        .filter(|_| length <= crate::link::DATAGRAM_BYTES)
                        .map(<[u8]>::to_vec);
                    if let Some(datagram) = whole
                        && !self.is_lost()
                    {
                        arrived.push((from, datagram));
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                // Some systems report here that an earlier datagram found
                // nobody. It says nothing about the next.
                Err(_) => {}
            }
        }
        if self.delay_s <= 0.0 {
            return arrived;
        }
        let now_s = self.now_s();
        self.incoming.extend(
            arrived
                .into_iter()
                .map(|(from, datagram)| (now_s + self.delay_s, from, datagram)),
        );
        due(&mut self.incoming, now_s)
    }
}

fn due(held: &mut Held, now_s: f64) -> Vec<(SocketAddr, Vec<u8>)> {
    let mut out = Vec::new();
    while held.front().is_some_and(|(due_s, _, _)| *due_s <= now_s) {
        if let Some((_, address, datagram)) = held.pop_front() {
            out.push((address, datagram));
        }
    }
    out
}
