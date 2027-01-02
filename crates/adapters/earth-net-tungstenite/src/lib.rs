//! The network port over WebSocket, with tungstenite.
//!
//! One [`WsServer`] listens for any number of clients; a [`WsClient`]
//! connects to one server. Browsers speak WebSocket too, so a browser
//! client and a desktop client can share a server. Everything goes over
//! one ordered, reliable stream: a message sent as unreliable is not
//! lost, only possibly late, which the port allows.
//!
//! Sockets never block. Each call to `poll` takes in what has arrived,
//! sends on what is waiting, and returns at once.
//!
//! Either end can be given a delay, to stand in for a distant peer:
//! what it sends leaves late and what it receives is handed over late.
//! What is held back leaves on a later `poll`, so an end with a delay
//! must be polled for its messages to go.
//!
//! An address that begins with `wss://` is encrypted, with TLS, and the
//! client makes sure of whom it speaks to: by the hash of the server's
//! certificate where the address carries one, and otherwise by the
//! machine's own certificate authorities.

mod stream;

use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId, ServerAddress};
use std::collections::{BTreeMap, VecDeque};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};
use stream::{Stream, TlsServer};
use tungstenite::handshake::MidHandshake;
use tungstenite::handshake::client::ClientHandshake;
use tungstenite::handshake::server::{NoCallback, ServerHandshake};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{HandshakeError, Message, WebSocket};

/// The largest message carried, in bytes.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
/// The identifier a client knows its server by.
pub const SERVER: PeerId = PeerId(0);
/// How long a client waits to reach its server, in seconds.
const CONNECT_SECONDS: u64 = 5;
/// How long a caller may take over the handshake, in seconds.
const HANDSHAKE_SECONDS: u64 = 10;
/// The most callers in the middle of the handshake. More wait at the door.
const MAX_SHAKING: usize = 256;
/// The most that waits to go out to one client, in bytes. Whoever takes in nothing for so long
/// that it comes to more is let go.
const MAX_WAITING_OUT_BYTES: usize = 16 * 1024 * 1024;
/// How long nothing is heard of a client before the server asks whether it is still there. A
/// browser answers by itself, also where the page is behind another.
const ASKED_AFTER: Duration = Duration::from_secs(20);
/// How long nothing is heard of a client, not even an answer, before it is let go.
const GONE_AFTER: Duration = Duration::from_secs(60);
/// The scheme of an encrypted address.
pub const ENCRYPTED_SCHEME: &str = "wss";
/// The first byte of a message sent as unreliable.
const UNRELIABLE: u8 = 0;
/// The first byte of a message sent as reliable and ordered.
const RELIABLE: u8 = 1;

fn capabilities(name: &str) -> NetCapabilities {
    NetCapabilities {
        adapter_name: name.to_owned(),
        max_message_bytes: MAX_MESSAGE_BYTES,
        // In a stream nothing is lost in part.
        whole_bytes: MAX_MESSAGE_BYTES,
        remote: true,
    }
}

fn frame(delivery: Delivery, bytes: Vec<u8>) -> Result<Message, NetError> {
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(NetError::MessageTooLarge {
            bytes: bytes.len(),
            limit: MAX_MESSAGE_BYTES,
        });
    }
    let mut framed = Vec::with_capacity(bytes.len() + 1);
    framed.push(match delivery {
        Delivery::Unreliable => UNRELIABLE,
        Delivery::ReliableOrdered => RELIABLE,
    });
    framed.extend_from_slice(&bytes);
    Ok(Message::binary(framed))
}

/// Whether a framed message was to be sent as unreliable.
fn is_unreliable(message: &Message) -> bool {
    matches!(message, Message::Binary(data) if data.first() == Some(&UNRELIABLE))
}

fn unframe(from: PeerId, data: &[u8]) -> Option<NetEvent> {
    let (first, rest) = data.split_first()?;
    let delivery = match *first {
        UNRELIABLE => Delivery::Unreliable,
        RELIABLE => Delivery::ReliableOrdered,
        _ => return None,
    };
    Some(NetEvent::Message {
        from,
        delivery,
        bytes: rest.to_vec(),
    })
}

fn would_block(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(io) if io.kind() == ErrorKind::WouldBlock)
}

/// True when an error says the connection itself has ended: the other
/// side closed it or went away.
fn ended(error: &tungstenite::Error) -> bool {
    match error {
        tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed => true,
        tungstenite::Error::Io(io) => matches!(
            io.kind(),
            ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::BrokenPipe
                // An encrypted connection cut off with no goodbye.
                | ErrorKind::UnexpectedEof
        ),
        _ => false,
    }
}

/// Why a message was not sent.
enum Unsent {
    /// The connection has ended. The next poll reports it.
    Ended(String),
    /// Something else went wrong.
    Failed(String),
}

impl Unsent {
    fn into_text(self) -> String {
        match self {
            Self::Ended(why) | Self::Failed(why) => why,
        }
    }
}

/// One connection that has finished its handshake.
struct Link {
    socket: WebSocket<Stream>,
    /// Whether the socket took no more when it was last written to, so that
    /// something still waits here to go out.
    is_full: bool,
    /// When something last arrived, and when the other end was last asked whether it is there.
    heard: Instant,
    asked: Instant,
    /// Why it is over, once too much waits to go out.
    is_over: Option<String>,
}

/// What reading a link found.
enum Read {
    /// Nothing more for now.
    Idle,
    /// The connection has ended; the text says how.
    Ended(String),
}

impl Link {
    fn new(socket: WebSocket<Stream>) -> Self {
        let now = Instant::now();
        Self {
            socket,
            is_full: false,
            heard: now,
            asked: now,
            is_over: None,
        }
    }

    /// Asks the other end whether it is there when nothing has been heard of it for a while,
    /// after `patience.0`. Says that it is gone when it has not answered either, after
    /// `patience.1`. A program that has stopped, or a line that has gone dead, says no goodbye.
    fn is_still_there(&mut self, now: Instant, patience: (Duration, Duration)) -> Read {
        let quiet = now.saturating_duration_since(self.heard);
        if quiet >= patience.1 {
            return Read::Ended(format!("nothing heard for {} s", quiet.as_secs()));
        }
        let since_asked = now.saturating_duration_since(self.asked);
        if quiet >= patience.0 && since_asked >= patience.0 {
            self.asked = now;
            // Where it does not go out, the silence goes on.
            let _ = self.send(Message::Ping(Vec::new().into()));
        }
        Read::Idle
    }

    /// Queues a message and sends as much as the socket will take. An
    /// unreliable one is thrown away while others wait: by the time the line
    /// carries again it would be old, and hold up what is new.
    fn send(&mut self, message: Message) -> Result<(), Unsent> {
        if self.is_full && is_unreliable(&message) {
            return Ok(());
        }
        match self.socket.send(message) {
            Ok(()) => {
                self.is_full = false;
                Ok(())
            }
            // Queued; the rest goes on a later flush.
            Err(error) if would_block(&error) => {
                self.is_full = true;
                Ok(())
            }
            Err(error) if ended(&error) => Err(Unsent::Ended(error.to_string())),
            Err(error @ tungstenite::Error::WriteBufferFull(_)) => {
                self.is_over = Some("too much waited to be taken in".to_owned());
                Err(Unsent::Ended(error.to_string()))
            }
            Err(error) => Err(Unsent::Failed(error.to_string())),
        }
    }

    /// Takes in everything that has arrived, as events from `from`.
    fn read(&mut self, from: PeerId, events: &mut Vec<NetEvent>) -> Read {
        if let Some(why) = self.is_over.take() {
            return Read::Ended(why);
        }
        loop {
            let read = self.socket.read();
            if read.is_ok() {
                self.heard = Instant::now();
            }
            match read {
                Ok(Message::Binary(data)) => {
                    if let Some(event) = unframe(from, &data) {
                        events.push(event);
                    }
                }
                Ok(Message::Close(_)) => return Read::Ended("closed by peer".to_owned()),
                // Pings are answered by the library; text is not ours.
                Ok(_) => {}
                Err(error) if would_block(&error) => {
                    // Whatever was waiting to be written goes now.
                    return match self.socket.flush() {
                        Ok(()) => {
                            self.is_full = false;
                            Read::Idle
                        }
                        Err(error) if would_block(&error) => Read::Idle,
                        Err(error) => Read::Ended(error.to_string()),
                    };
                }
                Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                    return Read::Ended("closed by peer".to_owned());
                }
                Err(error) => return Read::Ended(format!("connection lost: {error}")),
            }
        }
    }

    fn close(&mut self) {
        let _ = self.socket.close(None);
        let _ = self.socket.flush();
    }
}

/// Holds what is sent and received back for a while, to stand in for a
/// distant peer.
struct Lag {
    delay: Duration,
    outgoing: VecDeque<(Instant, PeerId, Message)>,
    incoming: VecDeque<(Instant, NetEvent)>,
}

impl Lag {
    fn new(delay_seconds: f64) -> Self {
        Self {
            delay: Duration::from_secs_f64(delay_seconds.clamp(0.0, 10.0)),
            outgoing: VecDeque::new(),
            incoming: VecDeque::new(),
        }
    }

    fn hold(&mut self, events: Vec<NetEvent>) {
        let due = Instant::now() + self.delay;
        self.incoming
            .extend(events.into_iter().map(|event| (due, event)));
    }

    fn due_events(&mut self) -> Vec<NetEvent> {
        let now = Instant::now();
        let mut events = Vec::new();
        while self.incoming.front().is_some_and(|(due, _)| *due <= now) {
            if let Some((_, event)) = self.incoming.pop_front() {
                events.push(event);
            }
        }
        events
    }

    fn due_messages(&mut self) -> Vec<(PeerId, Message)> {
        let now = Instant::now();
        let mut messages = Vec::new();
        while self.outgoing.front().is_some_and(|(due, _, _)| *due <= now) {
            if let Some((_, to, message)) = self.outgoing.pop_front() {
                messages.push((to, message));
            }
        }
        messages
    }
}

type Shaking = MidHandshake<ServerHandshake<Stream, NoCallback>>;

/// The server's end: listens on an address and serves every client
/// that connects.
pub struct WsServer {
    listener: TcpListener,
    address: SocketAddr,
    /// What encrypts connections, if they are encrypted.
    tls: Option<Arc<TlsServer>>,
    /// The handshakes under way, each with when it is given up.
    shaking: Vec<(Instant, Shaking)>,
    links: BTreeMap<PeerId, Link>,
    next_peer: u64,
    lag: Lag,
    /// The peers this end has disconnected since the last poll, which
    /// reports them.
    closed: Vec<PeerId>,
    /// How long nothing is heard of a client before it is asked, and before it is let go.
    patience: (Duration, Duration),
}

impl WsServer {
    /// Listens on `address`, such as `0.0.0.0:7777`; port 0 asks for any
    /// free port. `delay_seconds` holds everything back that long each
    /// way, and is 0 in ordinary use.
    pub fn listen(address: &str, delay_seconds: f64) -> Result<Self, String> {
        Self::listen_with(address, delay_seconds, None)
    }

    /// Listens for encrypted connections only. The certificate, with those
    /// that vouch for it after it, and its private key are given as PEM text.
    pub fn listen_encrypted(
        address: &str,
        delay_seconds: f64,
        certificate_pem: &str,
        key_pem: &str,
    ) -> Result<Self, String> {
        let tls = stream::server_tls(certificate_pem, key_pem)?;
        Self::listen_with(address, delay_seconds, Some(tls))
    }

    fn listen_with(
        address: &str,
        delay_seconds: f64,
        tls: Option<Arc<TlsServer>>,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind(address)
            .map_err(|error| format!("cannot listen on {address}: {error}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| format!("cannot listen on {address}: {error}"))?;
        let address = listener
            .local_addr()
            .map_err(|error| format!("cannot listen on {address}: {error}"))?;
        Ok(Self {
            listener,
            address,
            tls,
            shaking: Vec::new(),
            closed: Vec::new(),
            links: BTreeMap::new(),
            next_peer: 1,
            lag: Lag::new(delay_seconds),
            patience: (ASKED_AFTER, GONE_AFTER),
        })
    }

    /// The address listened on, with the port that was given.
    pub fn address(&self) -> String {
        self.address.to_string()
    }

    fn welcome(&mut self, socket: WebSocket<Stream>, events: &mut Vec<NetEvent>) {
        let peer = PeerId(self.next_peer);
        self.next_peer += 1;
        self.links.insert(peer, Link::new(socket));
        events.push(NetEvent::Connected(peer));
    }

    fn shake(
        &mut self,
        result: Result<WebSocket<Stream>, HandshakeError<ServerHandshake<Stream, NoCallback>>>,
        give_up_at: Instant,
        events: &mut Vec<NetEvent>,
    ) {
        match result {
            Ok(socket) => self.welcome(socket, events),
            Err(HandshakeError::Interrupted(mid)) => self.shaking.push((give_up_at, mid)),
            // Not a WebSocket client, or gone already.
            Err(HandshakeError::Failure(_)) => {}
        }
    }

    fn pump(&mut self, events: &mut Vec<NetEvent>) {
        // Whoever this end cut off: whoever keeps a list of who is here
        // hears of it as they hear of any other going.
        for peer in std::mem::take(&mut self.closed) {
            events.push(NetEvent::Disconnected(peer, "closed locally".to_owned()));
        }
        // New connections.
        while self.shaking.len() < MAX_SHAKING
            && let Ok((stream, _)) = self.listener.accept()
        {
            if stream.set_nonblocking(true).is_err() {
                continue;
            }
            let _ = stream.set_nodelay(true);
            let Some(stream) = Stream::as_server(stream, self.tls.as_ref()) else {
                continue;
            };
            let give_up_at = Instant::now() + Duration::from_secs(HANDSHAKE_SECONDS);
            let bounds = WebSocketConfig::default().max_write_buffer_size(MAX_WAITING_OUT_BYTES);
            let result = tungstenite::accept_with_config(stream, Some(bounds));
            self.shake(result, give_up_at, events);
        }
        let now = Instant::now();
        for (give_up_at, mid) in std::mem::take(&mut self.shaking) {
            // Whoever calls and then says nothing takes up a place.
            if now < give_up_at {
                let result = mid.handshake();
                self.shake(result, give_up_at, events);
            }
        }
        // What was held back to stand in for distance.
        for (to, message) in self.lag.due_messages() {
            if let Some(link) = self.links.get_mut(&to) {
                let _ = link.send(message);
            }
        }
        // What has arrived.
        let mut ended = Vec::new();
        for (peer, link) in &mut self.links {
            let mut read = link.read(*peer, events);
            if matches!(read, Read::Idle) {
                read = link.is_still_there(now, self.patience);
            }
            if let Read::Ended(why) = read {
                ended.push((*peer, why));
            }
        }
        for (peer, why) in ended {
            self.links.remove(&peer);
            events.push(NetEvent::Disconnected(peer, why));
        }
    }
}

impl NetPort for WsServer {
    fn capabilities(&self) -> NetCapabilities {
        capabilities("tungstenite server")
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        let message = frame(delivery, bytes)?;
        if !self.links.contains_key(&to) {
            return Err(NetError::UnknownPeer(to));
        }
        if self.lag.delay.is_zero() {
            if let Some(link) = self.links.get_mut(&to) {
                match link.send(message) {
                    Ok(()) => {}
                    // A message that may be lost, to a peer that has
                    // just gone, is lost: their going shows on the next
                    // poll, and is no fault of the sender's.
                    Err(Unsent::Ended(_)) if delivery == Delivery::Unreliable => {}
                    Err(unsent) => return Err(NetError::Transport(unsent.into_text())),
                }
            }
        } else {
            self.lag
                .outgoing
                .push_back((Instant::now() + self.lag.delay, to, message));
        }
        Ok(())
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        for peer in self.peers() {
            // One client's trouble is not the others'; it shows as a
            // disconnection on the next poll.
            let _ = self.send(peer, delivery, bytes.clone());
        }
        Ok(())
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        let mut events = Vec::new();
        self.pump(&mut events);
        if self.lag.delay.is_zero() {
            return events;
        }
        self.lag.hold(events);
        self.lag.due_events()
    }

    fn peers(&self) -> Vec<PeerId> {
        self.links.keys().copied().collect()
    }

    fn disconnect(&mut self, peer: PeerId) {
        if let Some(mut link) = self.links.remove(&peer) {
            // What was held back for this peer goes first, at once.
            let waiting: Vec<Message> = self
                .lag
                .outgoing
                .iter()
                .filter(|(_, to, _)| *to == peer)
                .map(|(_, _, message)| message.clone())
                .collect();
            self.lag.outgoing.retain(|(_, to, _)| *to != peer);
            for message in waiting {
                let _ = link.send(message);
            }
            link.close();
            self.closed.push(peer);
        }
    }
}

/// A client's end: one connection to a server.
pub struct WsClient {
    /// The handshake, until the server has answered it.
    shaking: Option<MidHandshake<ClientHandshake<Stream>>>,
    link: Option<Link>,
    /// Told to the client on its next poll.
    news: Vec<NetEvent>,
    lag: Lag,
}

impl WsClient {
    /// Connects to a server at an address such as `ws://example.org:7777`,
    /// `127.0.0.1:7777` or, encrypted, `wss://example.org:7777`. The server's
    /// answer is waited for in `poll`, which tells of the connection once it
    /// is made. `delay_seconds` holds everything back that long each way, and
    /// is 0 in ordinary use.
    pub fn connect(address: &str, delay_seconds: f64) -> Result<Self, String> {
        let server = ServerAddress::parse(address)?;
        let tls = match server.scheme.as_str() {
            ENCRYPTED_SCHEME => Some(stream::client_tls(server.certificate)?),
            "ws" if server.certificate.is_some() => {
                return Err(format!(
                    "{address}: a certificate can only be checked over {ENCRYPTED_SCHEME}://"
                ));
            }
            "ws" => None,
            other => return Err(format!("{address}: {other}:// is not a WebSocket address")),
        };
        let target = server
            .machine()
            .to_socket_addrs()
            .map_err(|error| format!("{address}: {error}"))?
            .next()
            .ok_or_else(|| format!("{address}: no such host"))?;
        let stream = TcpStream::connect_timeout(&target, Duration::from_secs(CONNECT_SECONDS))
            .map_err(|error| format!("cannot reach the server at {address}: {error}"))?;
        let _ = stream.set_nodelay(true);
        stream
            .set_nonblocking(true)
            .map_err(|error| format!("{address}: {error}"))?;
        let mut client = Self {
            shaking: None,
            link: None,
            news: Vec::new(),
            lag: Lag::new(delay_seconds),
        };
        let stream = Stream::as_client(stream, tls, &server.host)?;
        // Whatever encrypts is below this already, so the scheme is plain.
        match tungstenite::client(format!("ws://{}/", server.machine()), stream) {
            Ok((socket, _)) => client.connected(socket),
            Err(HandshakeError::Interrupted(mid)) => client.shaking = Some(mid),
            Err(HandshakeError::Failure(error)) => {
                return Err(format!("{address} did not answer as a server: {error}"));
            }
        }
        Ok(client)
    }

    fn connected(&mut self, socket: WebSocket<Stream>) {
        self.link = Some(Link::new(socket));
        self.news.push(NetEvent::Connected(SERVER));
    }

    /// Whether the server has not answered yet.
    pub fn is_connecting(&self) -> bool {
        self.shaking.is_some()
    }
}

impl NetPort for WsClient {
    fn capabilities(&self) -> NetCapabilities {
        capabilities("tungstenite client")
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        let message = frame(delivery, bytes)?;
        let Some(link) = self.link.as_mut().filter(|_| to == SERVER) else {
            return Err(NetError::UnknownPeer(to));
        };
        if self.lag.delay.is_zero() {
            link.send(message)
                .map_err(|unsent| NetError::Transport(unsent.into_text()))
        } else {
            self.lag
                .outgoing
                .push_back((Instant::now() + self.lag.delay, to, message));
            Ok(())
        }
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        if self.link.is_none() {
            // Not connected, or not yet: there is nobody to tell.
            return Ok(());
        }
        self.send(SERVER, delivery, bytes)
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        if let Some(mid) = self.shaking.take() {
            match mid.handshake() {
                Ok((socket, _)) => self.connected(socket),
                Err(HandshakeError::Interrupted(mid)) => self.shaking = Some(mid),
                Err(HandshakeError::Failure(error)) => self.news.push(NetEvent::Disconnected(
                    SERVER,
                    format!("the server did not answer as one: {error}"),
                )),
            }
        }
        let mut events = std::mem::take(&mut self.news);
        for (_, message) in self.lag.due_messages() {
            if let Some(link) = &mut self.link {
                let _ = link.send(message);
            }
        }
        if let Some(link) = &mut self.link
            && let Read::Ended(why) = link.read(SERVER, &mut events)
        {
            self.link = None;
            events.push(NetEvent::Disconnected(SERVER, why));
        }
        if self.lag.delay.is_zero() {
            return events;
        }
        self.lag.hold(events);
        self.lag.due_events()
    }

    fn peers(&self) -> Vec<PeerId> {
        if self.link.is_some() {
            vec![SERVER]
        } else {
            Vec::new()
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        if peer != SERVER {
            return;
        }
        if let Some(mut link) = self.link.take() {
            for (_, _, message) in std::mem::take(&mut self.lag.outgoing) {
                let _ = link.send(message);
            }
            link.close();
            self.news
                .push(NetEvent::Disconnected(SERVER, "closed locally".to_owned()));
        }
    }
}

#[cfg(test)]
mod encrypted_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_net_pair;

    fn pair(delay_seconds: f64) -> (WsServer, WsClient) {
        let server = WsServer::listen("127.0.0.1:0", delay_seconds).unwrap();
        let client = WsClient::connect(&server.address(), delay_seconds).unwrap();
        (server, client)
    }

    /// A server and a client that have found each other.
    fn joined() -> (WsServer, WsClient, PeerId) {
        let (mut server, mut client) = pair(0.0);
        let began = Instant::now();
        while (server.peers().is_empty() || client.is_connecting())
            && began.elapsed() < Duration::from_secs(5)
        {
            let _ = server.poll();
            let _ = client.poll();
        }
        let peer = server.peers()[0];
        (server, client, peer)
    }

    fn goes(event: &NetEvent) -> Option<&str> {
        match event {
            NetEvent::Disconnected(_, why) => Some(why),
            _ => None,
        }
    }

    #[test]
    fn who_says_nothing_but_answers_stays_and_who_does_not_answer_goes() {
        let (mut server, mut client, peer) = joined();
        server.patience = (Duration::from_millis(50), Duration::from_millis(600));
        // It has nothing to say, and only reads, as a page behind another does.
        let began = Instant::now();
        while began.elapsed() < Duration::from_millis(1_500) {
            assert!(!server.poll().iter().any(|event| goes(event).is_some()));
            let _ = client.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(server.peers(), [peer]);
        // Its program stops, and the connection stays open.
        let began = Instant::now();
        let mut why = None;
        while why.is_none() && began.elapsed() < Duration::from_secs(10) {
            let events = server.poll();
            why = events.iter().find_map(goes).map(str::to_owned);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(why.is_some_and(|why| why.starts_with("nothing heard")));
        assert!(server.peers().is_empty());
    }

    #[test]
    fn who_takes_nothing_in_is_let_go_before_it_costs_much() {
        let (mut server, _client, peer) = joined();
        let mut sent = 0;
        // What the system keeps for a connection comes on top of what waits here.
        while server
            .send(peer, Delivery::ReliableOrdered, vec![7; 256 * 1024])
            .is_ok()
        {
            sent += 1;
            assert!(sent < 400, "{sent} messages wait");
        }
        assert!(server.poll().iter().any(|event| goes(event).is_some()));
        assert!(server.peers().is_empty());
    }

    #[test]
    fn while_the_line_is_held_up_only_what_must_arrive_waits() {
        let mut server = WsServer::listen("127.0.0.1:0", 0.0).unwrap();
        let mut client = WsClient::connect(&server.address(), 0.0).unwrap();
        let began = Instant::now();
        while (server.peers().is_empty() || client.is_connecting())
            && began.elapsed() < Duration::from_secs(5)
        {
            let _ = server.poll();
            let _ = client.poll();
        }
        let peer = server.peers()[0];
        // The client reads nothing. Far more is sent than the system keeps.
        let sent = 4_000;
        for number in 0..sent {
            let mut update = vec![7; 16 * 1024];
            update[0] = (number % 251) as u8;
            server.send(peer, Delivery::Unreliable, update).unwrap();
        }
        for number in 0..3 {
            let told = vec![number; 100];
            server.send(peer, Delivery::ReliableOrdered, told).unwrap();
        }
        let (mut updates, mut told) = (0, Vec::new());
        let began = Instant::now();
        while told.len() < 3 && began.elapsed() < Duration::from_secs(10) {
            let _ = server.poll();
            for event in client.poll() {
                match event {
                    NetEvent::Message {
                        delivery: Delivery::ReliableOrdered,
                        bytes,
                        ..
                    } => told.push(bytes[0]),
                    NetEvent::Message { .. } => updates += 1,
                    _ => {}
                }
            }
        }
        assert_eq!(told, [0, 1, 2]);
        assert!((1..sent).contains(&updates), "{updates} of {sent} waited");
    }

    #[test]
    fn a_server_and_a_client_pass_the_network_conformance_checks() {
        let (mut server, mut client) = pair(0.0);
        check_net_pair(&mut server, &mut client)
            .into_result()
            .unwrap();
    }

    #[test]
    fn a_delay_holds_a_message_back_at_least_that_long() {
        let (mut server, mut client) = pair(0.05);
        let began = Instant::now();
        let mut peer = None;
        while peer.is_none() && began.elapsed() < Duration::from_secs(5) {
            peer = server.poll().into_iter().find_map(|event| match event {
                NetEvent::Connected(peer) => Some(peer),
                _ => None,
            });
            let _ = client.poll();
        }
        let peer = peer.unwrap();
        let sent = Instant::now();
        server
            .send(peer, Delivery::ReliableOrdered, vec![7])
            .unwrap();
        let mut took = None;
        while took.is_none() && sent.elapsed() < Duration::from_secs(5) {
            let _ = server.poll();
            if client
                .poll()
                .iter()
                .any(|event| matches!(event, NetEvent::Message { bytes, .. } if bytes == &[7]))
            {
                took = Some(sent.elapsed());
            }
        }
        // The server held it 50 ms and the client another 50.
        assert!(took.unwrap() >= Duration::from_millis(95), "{took:?}");
    }

    #[test]
    fn eight_clients_are_told_apart_and_one_leaving_is_noticed() {
        let mut server = WsServer::listen("127.0.0.1:0", 0.0).unwrap();
        let mut clients: Vec<WsClient> = (0..8)
            .map(|_| WsClient::connect(&server.address(), 0.0).unwrap())
            .collect();
        let began = Instant::now();
        while (server.peers().len() < 8 || clients.iter().any(WsClient::is_connecting))
            && began.elapsed() < Duration::from_secs(5)
        {
            let _ = server.poll();
            for client in &mut clients {
                let _ = client.poll();
            }
        }
        assert_eq!(server.peers().len(), 8);
        for (index, client) in clients.iter_mut().enumerate() {
            client
                .send(SERVER, Delivery::Unreliable, vec![index as u8])
                .unwrap();
        }
        let mut heard = BTreeMap::new();
        let began = Instant::now();
        while heard.len() < 8 && began.elapsed() < Duration::from_secs(5) {
            for event in server.poll() {
                if let NetEvent::Message { from, bytes, .. } = event {
                    heard.insert(from, bytes);
                }
            }
        }
        assert_eq!(heard.len(), 8);
        clients[3].disconnect(SERVER);
        let began = Instant::now();
        let mut gone = None;
        while gone.is_none() && began.elapsed() < Duration::from_secs(5) {
            gone = server.poll().into_iter().find_map(|event| match event {
                NetEvent::Disconnected(peer, _) => Some(peer),
                _ => None,
            });
        }
        assert!(gone.is_some());
        assert_eq!(server.peers().len(), 7);
        // Too large a message is refused, not sent.
        assert!(matches!(
            clients[0].send(SERVER, Delivery::Unreliable, vec![0; MAX_MESSAGE_BYTES + 1]),
            Err(NetError::MessageTooLarge { .. })
        ));
    }

    #[test]
    fn what_may_be_lost_is_lost_without_fault_when_a_client_goes() {
        let mut server = WsServer::listen("127.0.0.1:0", 0.0).unwrap();
        let mut client = WsClient::connect(&server.address(), 0.0).unwrap();
        let began = Instant::now();
        while (server.peers().is_empty() || client.is_connecting())
            && began.elapsed() < Duration::from_secs(5)
        {
            let _ = server.poll();
            let _ = client.poll();
        }
        let peer = server.peers()[0];
        // The client's program ends with no goodbye, as one that is
        // stopped does.
        drop(client);
        // The server goes on sending what a player is shown until it
        // hears of it. None of that is a fault to report.
        let began = Instant::now();
        let mut gone = false;
        while !gone && began.elapsed() < Duration::from_secs(5) {
            match server.send(peer, Delivery::Unreliable, vec![7; 2048]) {
                Ok(()) => {}
                // Once the poll has told of their going they are unknown.
                Err(NetError::UnknownPeer(_)) => assert!(gone),
                Err(other) => panic!("an update to a client that left was a fault: {other}"),
            }
            gone = server
                .poll()
                .iter()
                .any(|event| matches!(event, NetEvent::Disconnected(..)));
        }
        assert!(gone, "the server never heard that the client had gone");
        assert!(server.peers().is_empty());
    }
}
