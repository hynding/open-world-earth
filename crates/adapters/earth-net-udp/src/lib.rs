//! The network port over UDP, with nothing but the standard library.
//!
//! One [`UdpServer`] serves any number of clients from one socket; a
//! [`UdpClient`] talks to one server. Over a stream such as WebSocket a
//! lost packet holds up everything sent after it until it has been sent
//! again. Here each message goes its own way: one sent as unreliable that is
//! lost holds up nothing, and reliable ones wait only for each other.
//! Browsers cannot send datagrams, so they come in over WebSocket.
//!
//! A server keeps nothing about a caller until the caller has shown that
//! answers reach it, so that a false return address can neither fill the
//! server's memory nor turn it on someone else. Nothing is encrypted.
//!
//! Sockets never block. What is sent leaves at once where the link allows;
//! what must be sent again leaves on a later `poll`, so an end must be
//! polled for its messages to arrive. Either end can be given a delay and a
//! share of datagrams to lose, to stand in for a poor link.

mod link;
mod road;

pub use link::MAX_MESSAGE_BYTES;
use link::{Arrived, CARRIES, Link, WHOLE_BYTES};
use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId};
use road::Road;
pub use road::Weather;
use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};

/// The identifier a client knows its server by.
pub const SERVER: PeerId = PeerId(0);
/// What an address begins with when it is to be reached this way.
pub const SCHEME: &str = "udp://";
/// Every hello and answer to one begins with its kind and these bytes, the
/// last of which is the version of the format.
const MARK: [u8; 4] = *b"OWU\x01";
/// A client asks to come in; its own number follows.
const HELLO: u8 = 1;
/// The server's answer: the client's number and a cookie to send back.
const COOKIE: u8 = 2;
/// The client sends the cookie back.
const PROOF: u8 = 3;
/// One end goes; the token follows, and how many pieces of reliable messages
/// it had sent, which the other end waits for.
const BYE: u8 = 5;
/// A hello is filled up to this many bytes, so that a server never answers
/// with more than it was sent.
const HELLO_BYTES: usize = 64;
/// How long a cookie can be sent back for, in seconds; the one before it is
/// taken as well.
const COOKIE_LASTS_S: f64 = 10.0;
/// How long a client waits before it asks again, in seconds.
const ASKS_EVERY_S: f64 = 0.25;
/// How long a client waits to reach its server, in seconds.
const CONNECT_SECONDS: f64 = 5.0;
/// An end not heard for this long has gone, in seconds.
const SILENT_FOR_S: f64 = 10.0;
/// How long a closed connection goes on delivering what was sent on it, in
/// seconds.
const LINGERS_S: f64 = 5.0;
/// How many times a goodbye is said: it is not answered.
const BYES: usize = 3;
/// The most clients at once: a bound on memory, not a limit of the game's.
const MOST_LINKS: usize = 1_024;

fn capabilities(name: &str) -> NetCapabilities {
    NetCapabilities {
        adapter_name: name.to_owned(),
        max_message_bytes: MAX_MESSAGE_BYTES,
        whole_bytes: WHOLE_BYTES,
        remote: true,
    }
}

fn check_size(bytes: &[u8]) -> Result<(), NetError> {
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(NetError::MessageTooLarge {
            bytes: bytes.len(),
            limit: MAX_MESSAGE_BYTES,
        });
    }
    Ok(())
}

/// A hello, a cookie or a proof: a kind, the mark and up to two numbers.
fn greeting(kind: u8, numbers: &[u64]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend_from_slice(&MARK);
    for number in numbers {
        out.extend_from_slice(&number.to_le_bytes());
    }
    if kind == HELLO {
        out.resize(HELLO_BYTES, 0);
    }
    out
}

/// The number at `place` in a greeting, if it is one.
fn number_in(datagram: &[u8], place: usize) -> Option<u64> {
    if datagram.get(1..1 + MARK.len())? != MARK {
        return None;
    }
    let from = 1 + MARK.len() + place * 8;
    let bytes = datagram.get(from..from + 8)?;
    Some(u64::from_le_bytes(bytes.try_into().ok()?))
}

fn goodbye(link: &Link) -> Vec<u8> {
    let mut out = vec![BYE];
    out.extend_from_slice(&link.token().to_le_bytes());
    out.extend_from_slice(&link.pieces_sent().to_le_bytes());
    out
}

/// How many pieces the other end had sent when it said goodbye, if this is
/// a goodbye on the connection `token`.
fn goodbye_after(datagram: &[u8], token: u64) -> Option<u32> {
    let rest = datagram.strip_prefix(&[BYE])?;
    let count = rest.strip_prefix(&token.to_le_bytes())?;
    Some(u32::from_le_bytes(count.try_into().ok()?))
}

/// Sends a message on a link: at once if it may be lost, and as far as the
/// link allows if not.
fn say(link: &mut Link, road: &mut Road, to: SocketAddr, delivery: Delivery, bytes: &[u8]) {
    let now_s = road.now_s();
    let datagrams = match delivery {
        Delivery::Unreliable => link.once(bytes, now_s),
        Delivery::ReliableOrdered => {
            link.queue(bytes);
            link.outgoing(now_s)
        }
    };
    for datagram in datagrams {
        road.send(to, datagram);
    }
}

fn events_of(from: PeerId, arrived: Vec<Arrived>, events: &mut Vec<NetEvent>) {
    events.extend(arrived.into_iter().map(|message| NetEvent::Message {
        from,
        delivery: if message.reliable {
            Delivery::ReliableOrdered
        } else {
            Delivery::Unreliable
        },
        bytes: message.bytes,
    }));
}

/// A client as the server knows it.
struct Guest {
    link: Link,
    address: SocketAddr,
    parting: Option<Parting>,
}

/// The other end has said goodbye, and something it sent is still to come.
#[derive(Debug, Clone, Copy)]
struct Parting {
    /// How many pieces of reliable messages it had sent.
    after: u32,
    until_s: f64,
}

impl Parting {
    fn new(after: u32, now_s: f64) -> Self {
        Self {
            after,
            until_s: now_s + LINGERS_S,
        }
    }

    fn is_over(&self, link: &Link, now_s: f64) -> bool {
        link.has_all(self.after) || now_s > self.until_s
    }
}

/// A connection this end has closed, while what was sent on it still goes
/// out.
struct Closing {
    link: Link,
    address: SocketAddr,
    until_s: f64,
}

impl Closing {
    fn new(link: Link, address: SocketAddr, now_s: f64) -> Self {
        Self {
            link,
            address,
            until_s: now_s + LINGERS_S,
        }
    }

    /// Sends what is still to go. Returns whether there is more to do.
    fn go_on(&mut self, road: &mut Road) -> bool {
        let now_s = road.now_s();
        for datagram in self.link.outgoing(now_s) {
            road.send(self.address, datagram);
        }
        // Said at once, so that the other end knows to stop when it has
        // everything, and again each time.
        road.send(self.address, goodbye(&self.link));
        if !self.link.is_settled() && now_s < self.until_s {
            return true;
        }
        for _ in 0..BYES {
            road.send(self.address, goodbye(&self.link));
        }
        false
    }
}

/// The server's end: one socket that every client talks to.
pub struct UdpServer {
    road: Road,
    guests: BTreeMap<PeerId, Guest>,
    by_address: BTreeMap<SocketAddr, PeerId>,
    closing: Vec<Closing>,
    next_peer: u64,
    /// Makes the cookies: keyed by the system's own randomness.
    keys: RandomState,
    /// Told on the next poll.
    news: Vec<NetEvent>,
}

impl UdpServer {
    /// Listens on `address`, such as `0.0.0.0:7777`; port 0 asks for any
    /// free port. `weather` is what the link is to be like on top of what it
    /// is, and is [`Weather::CLEAR`] in ordinary use.
    pub fn listen(address: &str, weather: Weather) -> Result<Self, String> {
        let socket = UdpSocket::bind(address)
            .map_err(|error| format!("cannot listen on {address}: {error}"))?;
        Ok(Self {
            road: Road::new(socket, weather)
                .map_err(|error| format!("cannot listen on {address}: {error}"))?,
            guests: BTreeMap::new(),
            by_address: BTreeMap::new(),
            closing: Vec::new(),
            next_peer: 1,
            keys: RandomState::new(),
            news: Vec::new(),
        })
    }

    /// The address listened on, with the port that was given.
    pub fn address(&self) -> Result<String, String> {
        self.road
            .local_address()
            .map(|address| address.to_string())
            .map_err(|error| error.to_string())
    }

    /// What a caller at an address must send back to be let in.
    fn cookie(&self, from: SocketAddr, number: u64, ago: u64) -> u64 {
        let period = (self.road.now_s() / COOKIE_LASTS_S) as u64;
        self.keys
            .hash_one((from, number, period.wrapping_sub(ago), "cookie"))
    }

    /// Answers someone who is not a client yet.
    fn greet(&mut self, from: SocketAddr, datagram: &[u8]) {
        let Some(number) = number_in(datagram, 0) else {
            return;
        };
        match datagram.first() {
            Some(&HELLO) if datagram.len() >= HELLO_BYTES => {
                let cookie = self.cookie(from, number, 0);
                self.road.send(from, greeting(COOKIE, &[number, cookie]));
            }
            Some(&PROOF) => {
                let Some(cookie) = number_in(datagram, 1) else {
                    return;
                };
                let known = (0..2).any(|ago| self.cookie(from, number, ago) == cookie);
                if !known || self.guests.len() >= MOST_LINKS {
                    return;
                }
                let peer = PeerId(self.next_peer);
                self.next_peer += 1;
                let mut link = Link::new(number ^ cookie, self.road.now_s());
                // The first datagram tells the client that it is in.
                self.road.send(from, link.hail(self.road.now_s()));
                self.guests.insert(
                    peer,
                    Guest {
                        link,
                        address: from,
                        parting: None,
                    },
                );
                self.by_address.insert(from, peer);
                self.news.push(NetEvent::Connected(peer));
            }
            _ => {}
        }
    }

    fn remove(&mut self, peer: PeerId) -> Option<Guest> {
        let guest = self.guests.remove(&peer)?;
        self.by_address.remove(&guest.address);
        Some(guest)
    }

    fn lose(&mut self, peer: PeerId, why: &str) {
        if let Some(guest) = self.remove(peer) {
            self.road.send(guest.address, goodbye(&guest.link));
            self.news.push(NetEvent::Disconnected(peer, why.to_owned()));
        }
    }

    fn take(&mut self, from: SocketAddr, datagram: &[u8]) {
        let now_s = self.road.now_s();
        if let Some(closing) = self
            .closing
            .iter_mut()
            .find(|closing| closing.address == from)
            && datagram.first() == Some(&CARRIES)
        {
            let _ = closing.link.incoming(datagram, now_s, &mut Vec::new());
            return;
        }
        let Some(peer) = self.by_address.get(&from).copied() else {
            self.greet(from, datagram);
            return;
        };
        let Some(guest) = self.guests.get_mut(&peer) else {
            return;
        };
        match datagram.first() {
            Some(&CARRIES) => {
                let mut arrived = Vec::new();
                match guest.link.incoming(datagram, now_s, &mut arrived) {
                    Ok(answer) => {
                        events_of(peer, arrived, &mut self.news);
                        if let Some(answer) = answer {
                            self.road.send(from, answer);
                        }
                    }
                    Err(_) => self.lose(peer, "it does not keep to the format"),
                }
            }
            Some(&BYE) => {
                if guest.parting.is_none()
                    && let Some(after) = goodbye_after(datagram, guest.link.token())
                {
                    guest.parting = Some(Parting::new(after, now_s));
                }
            }
            // Its first answer was lost, and it asks again.
            Some(&PROOF)
                if number_in(datagram, 0)
                    .zip(number_in(datagram, 1))
                    .is_some_and(|(number, cookie)| number ^ cookie == guest.link.token()) =>
            {
                let hail = guest.link.hail(now_s);
                self.road.send(from, hail);
            }
            // Someone who began again from the same place: the old
            // connection is over once it is known not to be a forgery.
            Some(&HELLO) => self.greet(from, datagram),
            Some(&PROOF) => {
                let again = number_in(datagram, 0)
                    .zip(number_in(datagram, 1))
                    .is_some_and(|(number, cookie)| {
                        (0..2).any(|ago| self.cookie(from, number, ago) == cookie)
                    });
                if again {
                    self.remove(peer);
                    self.news.push(NetEvent::Disconnected(
                        peer,
                        "it connected again".to_owned(),
                    ));
                    self.greet(from, datagram);
                }
            }
            _ => {}
        }
    }
}

impl NetPort for UdpServer {
    fn capabilities(&self) -> NetCapabilities {
        capabilities("udp server")
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        check_size(&bytes)?;
        let guest = self.guests.get_mut(&to).ok_or(NetError::UnknownPeer(to))?;
        say(
            &mut guest.link,
            &mut self.road,
            guest.address,
            delivery,
            &bytes,
        );
        Ok(())
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        check_size(&bytes)?;
        for guest in self.guests.values_mut() {
            say(
                &mut guest.link,
                &mut self.road,
                guest.address,
                delivery,
                &bytes,
            );
        }
        Ok(())
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        for (from, datagram) in self.road.receive() {
            self.take(from, &datagram);
        }
        let now_s = self.road.now_s();
        let silent: Vec<PeerId> = self
            .guests
            .iter()
            .filter(|(_, guest)| now_s - guest.link.heard_s() > SILENT_FOR_S)
            .map(|(peer, _)| *peer)
            .collect();
        for peer in silent {
            self.lose(peer, "connection lost: nothing more was heard");
        }
        let mut over = Vec::new();
        for (peer, guest) in &mut self.guests {
            for datagram in guest.link.outgoing(now_s) {
                self.road.send(guest.address, datagram);
            }
            if guest
                .parting
                .is_some_and(|parting| parting.is_over(&guest.link, now_s))
            {
                over.push(*peer);
            }
        }
        for peer in over {
            self.remove(peer);
            self.news
                .push(NetEvent::Disconnected(peer, "closed by peer".to_owned()));
        }
        let road = &mut self.road;
        self.closing.retain_mut(|closing| closing.go_on(road));
        self.road.flush();
        std::mem::take(&mut self.news)
    }

    fn peers(&self) -> Vec<PeerId> {
        self.guests.keys().copied().collect()
    }

    fn disconnect(&mut self, peer: PeerId) {
        if let Some(guest) = self.remove(peer) {
            let mut closing = Closing::new(guest.link, guest.address, self.road.now_s());
            if closing.go_on(&mut self.road) {
                self.closing.push(closing);
            }
            self.news
                .push(NetEvent::Disconnected(peer, "closed locally".to_owned()));
        }
    }
}

/// How far a client has come.
enum Stage {
    /// It has asked to come in, and has a cookie once there is an answer.
    Asking {
        number: u64,
        cookie: Option<u64>,
        since_s: f64,
        asked_s: f64,
    },
    In(Box<Link>, Option<Parting>),
    Closing(Box<Closing>),
    Out,
}

/// A client's end: one connection to a server.
pub struct UdpClient {
    road: Road,
    server: SocketAddr,
    stage: Stage,
    /// Told to the client on its next poll.
    news: Vec<NetEvent>,
}

impl UdpClient {
    /// Begins to connect to a server at an address such as
    /// `udp://example.org:7777` or `127.0.0.1:7777`. The server's answer is
    /// waited for in `poll`, which tells of the connection once it is made,
    /// or that there was no answer. `weather` is what the link is to be like
    /// on top of what it is.
    pub fn connect(address: &str, weather: Weather) -> Result<Self, String> {
        let host = address.trim_start_matches(SCHEME).trim_end_matches('/');
        let server = host
            .to_socket_addrs()
            .map_err(|error| format!("{address}: {error}"))?
            .next()
            .ok_or_else(|| format!("{address}: no such host"))?;
        let own = if server.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        };
        let mut road = UdpSocket::bind(own)
            .and_then(|socket| Road::new(socket, weather))
            .map_err(|error| format!("{address}: {error}"))?;
        // A number nobody else can guess.
        let number = RandomState::new().hash_one("hello");
        let now_s = road.now_s();
        road.send(server, greeting(HELLO, &[number]));
        Ok(Self {
            road,
            server,
            stage: Stage::Asking {
                number,
                cookie: None,
                since_s: now_s,
                asked_s: now_s,
            },
            news: Vec::new(),
        })
    }

    /// Whether the server has not answered yet.
    pub fn is_connecting(&self) -> bool {
        matches!(self.stage, Stage::Asking { .. })
    }

    fn end(&mut self, why: &str) {
        self.stage = Stage::Out;
        self.news
            .push(NetEvent::Disconnected(SERVER, why.to_owned()));
    }

    fn take(&mut self, datagram: &[u8]) {
        let now_s = self.road.now_s();
        match &mut self.stage {
            Stage::Asking { number, cookie, .. } => {
                if datagram.first() == Some(&COOKIE) {
                    if number_in(datagram, 0) == Some(*number)
                        && let Some(given) = number_in(datagram, 1)
                    {
                        *cookie = Some(given);
                        self.road
                            .send(self.server, greeting(PROOF, &[*number, given]));
                    }
                    return;
                }
                let Some(token) = cookie.map(|cookie| *number ^ cookie) else {
                    return;
                };
                if datagram.first() == Some(&CARRIES)
                    && datagram.get(1..9) == Some(token.to_le_bytes().as_slice())
                {
                    self.stage = Stage::In(Box::new(Link::new(token, now_s)), None);
                    self.news.push(NetEvent::Connected(SERVER));
                    self.take(datagram);
                }
            }
            Stage::In(link, parting) => {
                if let Some(after) = goodbye_after(datagram, link.token()) {
                    parting.get_or_insert(Parting::new(after, now_s));
                    return;
                }
                let mut arrived = Vec::new();
                match link.incoming(datagram, now_s, &mut arrived) {
                    Ok(answer) => {
                        events_of(SERVER, arrived, &mut self.news);
                        if let Some(answer) = answer {
                            self.road.send(self.server, answer);
                        }
                    }
                    Err(_) => self.end("the server does not keep to the format"),
                }
            }
            Stage::Closing(closing) => {
                let _ = closing.link.incoming(datagram, now_s, &mut Vec::new());
            }
            Stage::Out => {}
        }
    }

    fn go_on(&mut self) {
        let now_s = self.road.now_s();
        match &mut self.stage {
            Stage::Asking {
                number,
                cookie,
                since_s,
                asked_s,
            } => {
                if now_s - *since_s > CONNECT_SECONDS {
                    self.end("the server did not answer");
                } else if now_s - *asked_s > ASKS_EVERY_S {
                    *asked_s = now_s;
                    let asks = match cookie {
                        Some(cookie) => greeting(PROOF, &[*number, *cookie]),
                        None => greeting(HELLO, &[*number]),
                    };
                    self.road.send(self.server, asks);
                }
            }
            Stage::In(link, parting) => {
                if now_s - link.heard_s() > SILENT_FOR_S {
                    self.end("connection lost: nothing more was heard");
                    return;
                }
                for datagram in link.outgoing(now_s) {
                    self.road.send(self.server, datagram);
                }
                if parting.is_some_and(|parting| parting.is_over(link, now_s)) {
                    self.end("closed by peer");
                }
            }
            Stage::Closing(closing) => {
                if !closing.go_on(&mut self.road) {
                    self.stage = Stage::Out;
                }
            }
            Stage::Out => {}
        }
    }
}

impl NetPort for UdpClient {
    fn capabilities(&self) -> NetCapabilities {
        capabilities("udp client")
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        check_size(&bytes)?;
        let Stage::In(link, _) = &mut self.stage else {
            return Err(NetError::UnknownPeer(to));
        };
        if to != SERVER {
            return Err(NetError::UnknownPeer(to));
        }
        say(link, &mut self.road, self.server, delivery, &bytes);
        Ok(())
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        if !matches!(self.stage, Stage::In(..)) {
            // Not connected, or not yet: there is nobody to tell.
            return Ok(());
        }
        self.send(SERVER, delivery, bytes)
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        for (from, datagram) in self.road.receive() {
            if from == self.server {
                self.take(&datagram);
            }
        }
        self.go_on();
        self.road.flush();
        std::mem::take(&mut self.news)
    }

    fn peers(&self) -> Vec<PeerId> {
        if matches!(self.stage, Stage::In(..)) {
            vec![SERVER]
        } else {
            Vec::new()
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        if peer != SERVER {
            return;
        }
        match std::mem::replace(&mut self.stage, Stage::Out) {
            Stage::In(link, _) => {
                let mut closing = Closing::new(*link, self.server, self.road.now_s());
                if closing.go_on(&mut self.road) {
                    self.stage = Stage::Closing(Box::new(closing));
                }
                self.news
                    .push(NetEvent::Disconnected(SERVER, "closed locally".to_owned()));
            }
            other => self.stage = other,
        }
    }
}

impl Drop for UdpClient {
    /// A player who closes the game has gone at once, not when the server
    /// has waited long enough.
    fn drop(&mut self) {
        if let Stage::In(link, _) = &self.stage {
            let bye = goodbye(link);
            for _ in 0..BYES {
                self.road.send_now(self.server, &bye);
            }
        }
    }
}

#[cfg(test)]
mod tests;
