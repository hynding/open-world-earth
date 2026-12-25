//! One connection that has finished its handshake.

use crate::{MAX_MESSAGE_BYTES, PROTOCOL_VERSION, STALE_SECONDS};
use ow_port_net::{Delivery, NetError, NetEvent, PeerId};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::{Semaphore, mpsc};
use wtransport::error::{ConnectionError, StreamReadExactError};
use wtransport::{Connection, RecvStream, SendStream, VarInt};

/// The most messages from one peer that wait to be polled for. More wait at
/// the peer, or are lost if they may be.
const MAX_WAITING_IN: usize = 2048;
/// The most reliable bytes that wait to go to one peer. One that takes in
/// less than it is sent for this long will not catch up.
const MAX_WAITING_OUT_BYTES: usize = 16 * 1024 * 1024;
/// The most large unreliable messages under way to one peer.
const MAX_LARGE_OUT: usize = 16;
/// How long a peer that is put out is given to take in the last words.
const LAST_WORDS_TIME: Duration = Duration::from_secs(2);

/// What a peer's own tasks have found, on its way to `poll`.
enum Found {
    Message(Delivery, Vec<u8>),
    Ended(String),
}

/// What both the caller's side and the tasks of a connection know.
pub(crate) struct Shared {
    /// The reliable bytes that wait to go.
    waiting_out_bytes: AtomicUsize,
    /// Room for large unreliable messages.
    large_out: Arc<Semaphore>,
}

/// The caller's side of one connection.
pub(crate) struct Link {
    connection: Connection,
    runtime: Handle,
    reliable: mpsc::UnboundedSender<Vec<u8>>,
    found: mpsc::Receiver<Found>,
    shared: Arc<Shared>,
}

/// Opens the stream for messages, as the client.
pub(crate) async fn open_as_client(connection: &Connection) -> Option<Link> {
    let (mut send, receive) = connection.open_bi().await.ok()?.await.ok()?;
    send.write_all(&[PROTOCOL_VERSION]).await.ok()?;
    Some(Link::start(connection, send, receive))
}

/// Takes the stream a client opened, if it speaks what this end does.
pub(crate) async fn open_as_server(connection: &Connection) -> Option<Link> {
    let (send, mut receive) = connection.accept_bi().await.ok()?;
    let mut version = [0];
    receive.read_exact(&mut version).await.ok()?;
    if version[0] != PROTOCOL_VERSION {
        connection.close(VarInt::from_u32(1), b"another version");
        return None;
    }
    Some(Link::start(connection, send, receive))
}

impl Link {
    fn start(connection: &Connection, send: SendStream, receive: RecvStream) -> Self {
        let (reliable, outgoing) = mpsc::unbounded_channel();
        let (finder, found) = mpsc::channel(MAX_WAITING_IN);
        let shared = Arc::new(Shared {
            waiting_out_bytes: AtomicUsize::new(0),
            large_out: Arc::new(Semaphore::new(MAX_LARGE_OUT)),
        });
        tokio::spawn(write(
            connection.clone(),
            send,
            outgoing,
            Arc::clone(&shared),
        ));
        tokio::spawn(read(connection.clone(), receive, finder));
        Self {
            connection: connection.clone(),
            runtime: Handle::current(),
            reliable,
            found,
            shared,
        }
    }

    /// Sends a message that is no larger than is carried.
    pub(crate) fn send(&self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        match delivery {
            Delivery::ReliableOrdered => {
                let waiting = self
                    .shared
                    .waiting_out_bytes
                    .fetch_add(bytes.len(), Ordering::Relaxed);
                if waiting + bytes.len() > MAX_WAITING_OUT_BYTES {
                    self.connection
                        .close(VarInt::from_u32(2), b"too far behind");
                    return Err(NetError::Transport("the peer is too far behind".to_owned()));
                }
                // A connection that has ended says so on the next poll.
                let _ = self.reliable.send(bytes);
            }
            Delivery::Unreliable => {
                let fits = self
                    .connection
                    .max_datagram_size()
                    .is_some_and(|most| bytes.len() <= most);
                if fits {
                    // It may be lost, and here it is if it cannot go.
                    let _ = self.connection.send_datagram(&bytes);
                } else if let Ok(room) = Arc::clone(&self.shared.large_out).try_acquire_owned() {
                    let connection = self.connection.clone();
                    self.runtime.spawn(async move {
                        send_large(connection, bytes).await;
                        drop(room);
                    });
                }
            }
        }
        Ok(())
    }

    /// Adds what has happened since the last call. False once the connection
    /// has ended.
    pub(crate) fn take_events(&mut self, peer: PeerId, events: &mut Vec<NetEvent>) -> bool {
        // No more than can wait at once, so that a peer that never stops
        // does not keep the caller here.
        for _ in 0..MAX_WAITING_IN {
            match self.found.try_recv() {
                Ok(Found::Message(delivery, bytes)) => events.push(NetEvent::Message {
                    from: peer,
                    delivery,
                    bytes,
                }),
                Ok(Found::Ended(why)) => {
                    events.push(NetEvent::Disconnected(peer, why));
                    return false;
                }
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => {
                    events.push(NetEvent::Disconnected(peer, "connection lost".to_owned()));
                    return false;
                }
            }
        }
        true
    }

    /// Ends the connection once what was sent reliably has arrived.
    pub(crate) fn close(self) {
        // The writing task sees that nothing more will come, sends what
        // there is and closes.
        drop(self.reliable);
    }
}

/// Sends reliable messages in order until there will be no more, and then
/// closes the connection.
async fn write(
    connection: Connection,
    mut send: SendStream,
    mut outgoing: mpsc::UnboundedReceiver<Vec<u8>>,
    shared: Arc<Shared>,
) {
    while let Some(bytes) = outgoing.recv().await {
        let length = (bytes.len() as u32).to_le_bytes();
        if send.write_all(&length).await.is_err() || send.write_all(&bytes).await.is_err() {
            // The reading task tells why.
            return;
        }
        shared
            .waiting_out_bytes
            .fetch_sub(bytes.len(), Ordering::Relaxed);
    }
    // Closing drops whatever is still on its way, so what was said last is
    // waited for: it is often why the peer is put out.
    let _ = tokio::time::timeout(LAST_WORDS_TIME, async {
        // Arrived is not yet read, so it is left to the other end to close
        // when it has come to the end of the stream.
        let _ = send.finish().await;
        connection.closed().await;
    })
    .await;
    connection.close(VarInt::from_u32(0), b"closed by peer");
}

/// Sends one large unreliable message on a stream of its own.
async fn send_large(connection: Connection, bytes: Vec<u8>) {
    let going = async {
        let mut stream = connection.open_uni().await.ok()?.await.ok()?;
        stream.write_all(&bytes).await.ok()?;
        stream.finish().await.ok()
    };
    // Dropping the stream unfinished gives the message up.
    let _ = tokio::time::timeout(Duration::from_secs_f64(STALE_SECONDS), going).await;
}

/// Takes in everything the peer sends until the connection ends, and tells
/// how it ended.
async fn read(connection: Connection, receive: RecvStream, finder: mpsc::Sender<Found>) {
    let why = tokio::select! {
        why = read_reliable(receive, &finder) => why,
        why = read_datagrams(&connection, &finder) => why,
        why = read_large(&connection, &finder) => why,
        // Whoever polled for this peer has let it go.
        () = finder.closed() => return,
    };
    connection.close(VarInt::from_u32(0), b"closed by peer");
    let _ = finder.send(Found::Ended(why)).await;
}

fn words(error: &ConnectionError) -> String {
    match error {
        ConnectionError::ApplicationClosed(_) | ConnectionError::ConnectionClosed(_) => {
            "closed by peer".to_owned()
        }
        other => format!("connection lost: {other}"),
    }
}

async fn read_reliable(mut receive: RecvStream, finder: &mpsc::Sender<Found>) -> String {
    loop {
        let mut length = [0; 4];
        match receive.read_exact(&mut length).await {
            Ok(()) => {}
            Err(StreamReadExactError::FinishedEarly(_)) => return "closed by peer".to_owned(),
            Err(StreamReadExactError::Read(error)) => {
                return format!("connection lost: {error}");
            }
        }
        let length = u32::from_le_bytes(length) as usize;
        if length > MAX_MESSAGE_BYTES {
            return format!("the peer began a message of {length} bytes");
        }
        // Room is made as the message comes, not on the peer's word.
        let mut bytes = Vec::new();
        let mut piece = [0; 16 * 1024];
        while bytes.len() < length {
            let want = piece.len().min(length - bytes.len());
            match receive.read(&mut piece[..want]).await {
                Ok(Some(got)) => bytes.extend_from_slice(&piece[..got]),
                Ok(None) => return "closed by peer".to_owned(),
                Err(error) => return format!("connection lost: {error}"),
            }
        }
        // With no room this waits, and so in the end does the peer.
        let message = Found::Message(Delivery::ReliableOrdered, bytes);
        if finder.send(message).await.is_err() {
            return "closed locally".to_owned();
        }
    }
}

async fn read_datagrams(connection: &Connection, finder: &mpsc::Sender<Found>) -> String {
    loop {
        match connection.receive_datagram().await {
            Ok(datagram) => {
                let message = Found::Message(Delivery::Unreliable, datagram.payload().to_vec());
                let _ = finder.try_send(message);
            }
            Err(error) => return words(&error),
        }
    }
}

async fn read_large(connection: &Connection, finder: &mpsc::Sender<Found>) -> String {
    loop {
        // How many are open at once is bounded by the connection's settings.
        match connection.accept_uni().await {
            Ok(stream) => {
                let finder = finder.clone();
                tokio::spawn(async move {
                    // Twice as long as the sender keeps at it.
                    let patience = Duration::from_secs_f64(2.0 * STALE_SECONDS);
                    if let Ok(Some(bytes)) =
                        tokio::time::timeout(patience, read_whole(stream)).await
                    {
                        let _ = finder.try_send(Found::Message(Delivery::Unreliable, bytes));
                    }
                });
            }
            Err(error) => return words(&error),
        }
    }
}

/// One message that has a stream to itself, or `None` if it was given up or
/// is too large.
async fn read_whole(mut stream: RecvStream) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut piece = [0; 16 * 1024];
    loop {
        match stream.read(&mut piece).await {
            Ok(Some(got)) if bytes.len() + got <= MAX_MESSAGE_BYTES => {
                bytes.extend_from_slice(&piece[..got]);
            }
            Ok(None) => return Some(bytes),
            Ok(Some(_)) | Err(_) => return None,
        }
    }
}
