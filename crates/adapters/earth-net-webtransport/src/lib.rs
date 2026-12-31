//! The network port over WebTransport, with wtransport.
//!
//! WebTransport is what a browser page has in place of a UDP socket: QUIC,
//! always encrypted, with streams that do not wait for each other and
//! datagrams that may be lost. [`WtServer`] serves browsers and desktop
//! clients; [`WtClient`] is the desktop's end.
//!
//! How messages travel, which the browser's adapter follows too:
//!
//! - The client opens one two-way stream and sends [`PROTOCOL_VERSION`] as
//!   its first byte. Reliable messages go along it, each after its length as
//!   four bytes, least first.
//! - An unreliable message goes as a datagram when it fits in one, and
//!   otherwise on a one-way stream of its own, given up if it is not through
//!   within [`STALE_SECONDS`]. Neither waits for anything lost before it.
//!
//! The work is done on threads of the adapter's own. Nothing here waits on
//! the caller's thread but making a client and dropping either end.

mod certificate;
mod link;

pub use certificate::{MADE_FOR_DAYS, MadeCertificate, certificate_hash, make_certificate};

use certificate::{client_tls, server_tls};
use link::{Link, open_as_client, open_as_server};
use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId, ServerAddress};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use wtransport::config::{IpBindConfig, QuicTransportConfig};
use wtransport::endpoint::IncomingSession;
use wtransport::endpoint::endpoint_side::{Client, Server};
use wtransport::quinn::congestion::BbrConfig;
use wtransport::{ClientConfig, Connection, Endpoint, ServerConfig, VarInt};

/// The scheme of an address that is reached over WebTransport.
pub const SCHEME: &str = "https";
/// The first byte a client sends.
pub const PROTOCOL_VERSION: u8 = 1;
/// The largest message carried, in bytes.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
/// The identifier a client knows its server by.
pub const SERVER: PeerId = PeerId(0);
/// How long a large unreliable message may take before it is given up, in
/// seconds: what comes after it has replaced it by then.
pub const STALE_SECONDS: f64 = 1.0;
/// How long either end waits for the other to finish connecting.
const CONNECT_TIME: Duration = Duration::from_secs(8);
/// How long a silent connection is kept.
const IDLE_TIME: Duration = Duration::from_secs(12);
/// How often a connection with nothing to say shows that it is there.
const KEEP_ALIVE: Duration = Duration::from_secs(3);
/// How long an end that is dropped spends on telling the others.
const GOODBYE_TIME: Duration = Duration::from_millis(400);
/// The most connections a server is in the middle of making.
const MAX_CONNECTING: usize = 256;
/// With this many under way, a caller must first show that answers reach it.
const PROVE_ADDRESS_FROM: usize = 32;
/// The most peers a server holds, members of its session or not.
const MAX_PEERS: usize = 1024;
/// The most bytes in flight or waiting from one peer.
const RECEIVE_WINDOW_BYTES: u32 = 4 * 1024 * 1024;
/// The most one-way streams a peer has open to this end at once.
const MAX_STREAMS_IN: u32 = 64;

/// The largest unreliable message that goes as a datagram over any path, in bytes:
/// what a path is sure to carry, less what QUIC and WebTransport put round it.
const WHOLE_BYTES: usize = 1_150;
/// How many bytes of datagrams wait here at the most while the line carries none.
/// Then the oldest are thrown away, as they are of no more use.
const DATAGRAMS_WAITING_BYTES: usize = 32 * 1024;

fn capabilities(name: &str) -> NetCapabilities {
    NetCapabilities {
        adapter_name: name.to_owned(),
        max_message_bytes: MAX_MESSAGE_BYTES,
        whole_bytes: WHOLE_BYTES,
        remote: true,
    }
}

fn runtime() -> Result<Runtime, String> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("webtransport")
        .enable_all()
        .build()
        .map_err(|error| format!("WebTransport cannot start its threads: {error}"))
}

/// The limits that keep one peer from costing much.
fn transport() -> QuicTransportConfig {
    let mut transport = QuicTransportConfig::default();
    transport
        .receive_window(RECEIVE_WINDOW_BYTES.into())
        .datagram_send_buffer_size(DATAGRAMS_WAITING_BYTES)
        // The usual one takes every loss for a full line, and sends less and less over a line that
        // loses packets for reasons of its own. This one goes by what arrives, and how fast.
        .congestion_controller_factory(Arc::new(BbrConfig::default()))
        .max_concurrent_uni_streams(MAX_STREAMS_IN.into())
        // One for the session itself, one for its messages, and room for a
        // browser to be untidy.
        .max_concurrent_bidi_streams(8u32.into())
        .keep_alive_interval(Some(KEEP_ALIVE))
        .max_idle_timeout(IDLE_TIME.try_into().ok());
    transport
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

/// The server's end: listens on an address and serves every client that
/// connects.
pub struct WtServer {
    runtime: Option<Runtime>,
    endpoint: Arc<Endpoint<Server>>,
    address: SocketAddr,
    arriving: mpsc::Receiver<(Connection, Link)>,
    links: BTreeMap<PeerId, Link>,
    peer_count: Arc<AtomicUsize>,
    next_peer: u64,
    /// The peers this end has disconnected since the last poll, which
    /// reports them.
    closed: Vec<PeerId>,
}

impl WtServer {
    /// Listens on `address`, such as `0.0.0.0:7777`; port 0 asks for any
    /// free port. The certificate, with those that vouch for it after it, and
    /// its private key are given as PEM text.
    pub fn listen(address: &str, certificate_pem: &str, key_pem: &str) -> Result<Self, String> {
        let bound: SocketAddr = address
            .parse()
            .map_err(|error| format!("cannot listen on {address}: {error}"))?;
        let config = ServerConfig::builder()
            .with_bind_address(bound)
            .with_custom_tls_and_transport(server_tls(certificate_pem, key_pem)?, transport())
            .build();
        let runtime = runtime()?;
        let endpoint = {
            // The endpoint starts its work on the threads it is made in.
            let _inside = runtime.enter();
            Endpoint::server(config)
                .map_err(|error| format!("cannot listen on {address}: {error}"))?
        };
        let address = endpoint
            .local_addr()
            .map_err(|error| format!("cannot listen on {address}: {error}"))?;
        let endpoint = Arc::new(endpoint);
        let (arrived, arriving) = mpsc::channel(MAX_CONNECTING);
        let peer_count = Arc::new(AtomicUsize::new(0));
        runtime.spawn(let_in(
            Arc::clone(&endpoint),
            arrived,
            Arc::clone(&peer_count),
        ));
        Ok(Self {
            runtime: Some(runtime),
            endpoint,
            address,
            arriving,
            links: BTreeMap::new(),
            peer_count,
            next_peer: 1,
            closed: Vec::new(),
        })
    }

    /// The address listened on, with the port that was given.
    pub fn address(&self) -> String {
        self.address.to_string()
    }
}

/// Takes callers in for as long as the server listens.
async fn let_in(
    endpoint: Arc<Endpoint<Server>>,
    arrived: mpsc::Sender<(Connection, Link)>,
    peer_count: Arc<AtomicUsize>,
) {
    let connecting = Arc::new(AtomicUsize::new(0));
    loop {
        let caller = endpoint.accept().await;
        let under_way = connecting.load(Ordering::Relaxed);
        if under_way >= MAX_CONNECTING || peer_count.load(Ordering::Relaxed) >= MAX_PEERS {
            caller.refuse();
            continue;
        }
        if under_way >= PROVE_ADDRESS_FROM && !caller.remote_address_validated() {
            caller.retry();
            continue;
        }
        connecting.fetch_add(1, Ordering::Relaxed);
        let (connecting, arrived) = (Arc::clone(&connecting), arrived.clone());
        tokio::spawn(async move {
            // Whoever is too slow, or speaks something else, is let go.
            if let Ok(Some(met)) = tokio::time::timeout(CONNECT_TIME, meet(caller)).await {
                let _ = arrived.send(met).await;
            }
            connecting.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

async fn meet(caller: IncomingSession) -> Option<(Connection, Link)> {
    let connection = caller.await.ok()?.accept().await.ok()?;
    let link = open_as_server(&connection).await?;
    Some((connection, link))
}

impl NetPort for WtServer {
    fn capabilities(&self) -> NetCapabilities {
        capabilities("WebTransport server")
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        check_size(&bytes)?;
        self.links
            .get(&to)
            .ok_or(NetError::UnknownPeer(to))?
            .send(delivery, bytes)
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        check_size(&bytes)?;
        for link in self.links.values() {
            // One client's trouble is not the others'; it shows as a
            // disconnection on the next poll.
            let _ = link.send(delivery, bytes.clone());
        }
        Ok(())
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        let mut events: Vec<NetEvent> = std::mem::take(&mut self.closed)
            .into_iter()
            .map(|peer| NetEvent::Disconnected(peer, "closed locally".to_owned()))
            .collect();
        while let Ok((_, link)) = self.arriving.try_recv() {
            let peer = PeerId(self.next_peer);
            self.next_peer += 1;
            self.links.insert(peer, link);
            events.push(NetEvent::Connected(peer));
        }
        self.links
            .retain(|peer, link| link.take_events(*peer, &mut events));
        self.peer_count.store(self.links.len(), Ordering::Relaxed);
        events
    }

    fn peers(&self) -> Vec<PeerId> {
        self.links.keys().copied().collect()
    }

    fn disconnect(&mut self, peer: PeerId) {
        if let Some(link) = self.links.remove(&peer) {
            link.close();
            self.closed.push(peer);
        }
    }
}

impl Drop for WtServer {
    fn drop(&mut self) {
        self.links.clear();
        say_goodbye(self.runtime.take(), &self.endpoint);
    }
}

/// Tells the other ends that this one is going, which they would otherwise
/// find out only by its silence.
fn say_goodbye<Side>(runtime: Option<Runtime>, endpoint: &Endpoint<Side>) {
    let Some(runtime) = runtime else {
        return;
    };
    runtime.block_on(async {
        let _ = tokio::time::timeout(GOODBYE_TIME, async {
            endpoint.close(VarInt::from_u32(0), b"the other end stopped");
            endpoint.wait_idle().await;
        })
        .await;
    });
    runtime.shutdown_background();
}

/// What a client knows of its connection.
enum State {
    /// The server has not answered yet.
    Connecting(tokio::sync::oneshot::Receiver<Result<Link, String>>),
    Connected(Link),
    Ended,
}

/// A client's end: one connection to a server.
pub struct WtClient {
    runtime: Option<Runtime>,
    endpoint: Arc<Endpoint<Client>>,
    state: State,
    /// Told on the next poll.
    news: Vec<NetEvent>,
}

impl WtClient {
    /// Starts connecting to a server. How it went is told by `poll`.
    ///
    /// Where the address carries the hash of a certificate, that certificate
    /// is taken and no other; it must be of the kind [`make_certificate`]
    /// makes, as browsers ask too. Otherwise one of the machine's own
    /// authorities must vouch for the server's name.
    pub fn connect(address: &ServerAddress) -> Result<Self, String> {
        let tls = client_tls(address.certificate)?;
        let runtime = runtime()?;
        let endpoint = {
            let _inside = runtime.enter();
            let bind = |ip| {
                let config = ClientConfig::builder()
                    .with_bind_config(ip)
                    .with_custom_tls_and_transport(tls.clone(), transport())
                    .build();
                Endpoint::client(config)
            };
            // Not every machine has IPv6.
            bind(IpBindConfig::InAddrAnyDual)
                .or_else(|_| bind(IpBindConfig::InAddrAnyV4))
                .map_err(|error| format!("cannot open a socket: {error}"))?
        };
        let endpoint = Arc::new(endpoint);
        let url = format!("https://{}/", address.machine());
        let (done, answer) = tokio::sync::oneshot::channel();
        let calling = Arc::clone(&endpoint);
        runtime.spawn(async move {
            let made = tokio::time::timeout(CONNECT_TIME, async {
                let connection = calling
                    .connect(url.as_str())
                    .await
                    .map_err(|error| format!("cannot reach the server at {url}: {error}"))?;
                open_as_client(&connection)
                    .await
                    .ok_or_else(|| format!("{url} did not answer as a server"))
            })
            .await
            .unwrap_or_else(|_| Err("the server did not answer in time".to_owned()));
            let _ = done.send(made);
        });
        Ok(Self {
            runtime: Some(runtime),
            endpoint,
            state: State::Connecting(answer),
            news: Vec::new(),
        })
    }

    /// Whether the server has not answered yet.
    pub fn is_connecting(&self) -> bool {
        matches!(self.state, State::Connecting(_))
    }
}

impl NetPort for WtClient {
    fn capabilities(&self) -> NetCapabilities {
        capabilities("WebTransport client")
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        check_size(&bytes)?;
        match &self.state {
            State::Connected(link) if to == SERVER => link.send(delivery, bytes),
            _ => Err(NetError::UnknownPeer(to)),
        }
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        check_size(&bytes)?;
        match &self.state {
            State::Connected(link) => link.send(delivery, bytes),
            // Not connected, or not yet: there is nobody to tell.
            _ => Ok(()),
        }
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        use tokio::sync::oneshot::error::TryRecvError;
        let mut events = std::mem::take(&mut self.news);
        if let State::Connecting(answer) = &mut self.state {
            let ended = match answer.try_recv() {
                Ok(Ok(link)) => {
                    self.state = State::Connected(link);
                    events.push(NetEvent::Connected(SERVER));
                    None
                }
                Ok(Err(why)) => Some(why),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Closed) => Some("the connection was given up".to_owned()),
            };
            if let Some(why) = ended {
                self.state = State::Ended;
                events.push(NetEvent::Disconnected(SERVER, why));
            }
        }
        if let State::Connected(link) = &mut self.state
            && !link.take_events(SERVER, &mut events)
        {
            self.state = State::Ended;
        }
        events
    }

    fn peers(&self) -> Vec<PeerId> {
        match self.state {
            State::Connected(_) => vec![SERVER],
            _ => Vec::new(),
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        if peer != SERVER {
            return;
        }
        match std::mem::replace(&mut self.state, State::Ended) {
            State::Connected(link) => link.close(),
            State::Connecting(_) => {}
            State::Ended => return,
        }
        self.news
            .push(NetEvent::Disconnected(SERVER, "closed locally".to_owned()));
    }
}

impl Drop for WtClient {
    fn drop(&mut self) {
        self.state = State::Ended;
        say_goodbye(self.runtime.take(), &self.endpoint);
    }
}

#[cfg(test)]
mod tests;
