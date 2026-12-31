//! A network connection to a session's server over the browser's WebSocket.

use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId};
use std::sync::{Arc, Mutex, PoisonError};

/// The largest message carried, in bytes.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
/// How many bytes may wait to go out before an unreliable message is thrown away
/// rather than put behind them: over a line that is held up, what it says would be
/// old by the time it went.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const MAX_WAITING_BYTES: u32 = 8 * 1024;
/// The identifier a client knows its server by.
pub const SERVER: PeerId = PeerId(0);
/// The first byte of a message sent as unreliable, as the server's
/// WebSocket adapter frames it.
const UNRELIABLE: u8 = 0;
/// The first byte of a message sent as reliable and ordered.
const RELIABLE: u8 = 1;

/// What the browser's callbacks have reported since the last poll.
#[derive(Default)]
pub(crate) struct Shared {
    /// Whether the connection is open now.
    pub(crate) open: bool,
    /// Whether the connection has ended for good.
    pub(crate) ended: bool,
    /// What happened, oldest first.
    pub(crate) events: Vec<Happened>,
}

/// One thing a browser callback reported.
// Only a browser opens a connection or delivers on one.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) enum Happened {
    /// The connection opened.
    Opened,
    /// A binary message arrived, still with its first byte.
    Arrived(Vec<u8>),
    /// A message arrived that had no first byte to say how it was delivered.
    Message(Delivery, Vec<u8>),
    /// The connection closed or failed, with the reason.
    Closed(String),
}

impl Shared {
    /// Records one thing the browser reported.
    pub(crate) fn report(&mut self, happened: Happened) {
        match happened {
            Happened::Opened => self.open = true,
            Happened::Closed(_) => {
                if self.ended {
                    // An error is followed by a close: one ending is enough.
                    return;
                }
                self.open = false;
                self.ended = true;
            }
            Happened::Arrived(_) | Happened::Message(..) => {}
        }
        self.events.push(happened);
    }

    /// What has happened since the last call, as the network port tells it.
    pub(crate) fn take_events(shared: &Arc<Mutex<Self>>) -> Vec<NetEvent> {
        let happened = std::mem::take(&mut lock(shared).events);
        happened
            .into_iter()
            .filter_map(|one| match one {
                Happened::Opened => Some(NetEvent::Connected(SERVER)),
                Happened::Arrived(data) => unframe(&data),
                Happened::Message(delivery, bytes) => Some(NetEvent::Message {
                    from: SERVER,
                    delivery,
                    bytes,
                }),
                Happened::Closed(why) => Some(NetEvent::Disconnected(SERVER, why)),
            })
            .collect()
    }
}

/// A client's connection to a session's server, carried by the browser's
/// WebSocket. Both kinds of delivery arrive reliably and in order, as on
/// the desktop's WebSocket adapter, and the two speak to the same server.
///
/// Outside a browser the connection reports at once that it could not be
/// made, so the workspace builds and tests everywhere.
pub struct WebSocketNet {
    address: String,
    shared: Arc<Mutex<Shared>>,
    /// The browser's socket, by its number in this page's list.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    socket: Option<u32>,
}

impl WebSocketNet {
    /// Starts connecting to `address`, such as `ws://example.org:4780`.
    /// An address with no scheme is given `ws://`. The first poll after
    /// the browser has connected reports the server.
    pub fn connect(address: &str) -> Self {
        let address = if address.contains("://") {
            address.to_owned()
        } else {
            format!("ws://{address}")
        };
        let shared = Arc::new(Mutex::new(Shared::default()));
        #[cfg(target_arch = "wasm32")]
        let socket = crate::browser::open_socket(&shared, &address);
        #[cfg(not(target_arch = "wasm32"))]
        let socket = {
            lock(&shared).report(Happened::Closed(format!(
                "{address}: a WebSocket needs a browser"
            )));
            None
        };
        Self {
            address,
            shared,
            socket,
        }
    }

    /// The address being spoken to, with its scheme.
    pub fn address(&self) -> &str {
        &self.address
    }
}

pub(crate) fn lock(shared: &Arc<Mutex<Shared>>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A message with its delivery byte in front, ready to send.
fn frame(delivery: Delivery, bytes: &[u8]) -> Result<Vec<u8>, NetError> {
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
    framed.extend_from_slice(bytes);
    Ok(framed)
}

/// The message inside a frame, or `None` when the frame is not one of ours.
fn unframe(data: &[u8]) -> Option<NetEvent> {
    let (first, rest) = data.split_first()?;
    let delivery = match *first {
        UNRELIABLE => Delivery::Unreliable,
        RELIABLE => Delivery::ReliableOrdered,
        _ => return None,
    };
    Some(NetEvent::Message {
        from: SERVER,
        delivery,
        bytes: rest.to_vec(),
    })
}

impl NetPort for WebSocketNet {
    fn capabilities(&self) -> NetCapabilities {
        NetCapabilities {
            adapter_name: format!("browser WebSocket to {}", self.address),
            max_message_bytes: MAX_MESSAGE_BYTES,
            // In a stream nothing is lost in part.
            whole_bytes: MAX_MESSAGE_BYTES,
            remote: true,
        }
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        let framed = frame(delivery, &bytes)?;
        if to != SERVER || !lock(&self.shared).open {
            return Err(NetError::UnknownPeer(to));
        }
        #[cfg(target_arch = "wasm32")]
        {
            let socket = self.socket.ok_or(NetError::UnknownPeer(to))?;
            let most_waiting = match delivery {
                Delivery::Unreliable => Some(MAX_WAITING_BYTES),
                Delivery::ReliableOrdered => None,
            };
            crate::browser::send_on_socket(socket, &framed, most_waiting)
                .map_err(NetError::Transport)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = framed;
            Err(NetError::Transport(
                "a WebSocket needs a browser".to_owned(),
            ))
        }
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        if !lock(&self.shared).open {
            frame(delivery, &bytes)?;
            return Ok(());
        }
        self.send(SERVER, delivery, bytes)
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        Shared::take_events(&self.shared)
    }

    fn peers(&self) -> Vec<PeerId> {
        if lock(&self.shared).open {
            vec![SERVER]
        } else {
            Vec::new()
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        if peer != SERVER {
            return;
        }
        let mut shared = lock(&self.shared);
        if shared.ended {
            return;
        }
        shared.report(Happened::Closed(
            "this end closed the connection".to_owned(),
        ));
        drop(shared);
        #[cfg(target_arch = "wasm32")]
        if let Some(socket) = self.socket {
            crate::browser::close_socket(socket);
        }
    }
}

impl Drop for WebSocketNet {
    fn drop(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(socket) = self.socket {
            crate::browser::close_socket(socket);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_a_browser_the_connection_ends_at_once() {
        let mut net = WebSocketNet::connect("127.0.0.1:4780");
        assert_eq!(net.address(), "ws://127.0.0.1:4780");
        assert!(net.peers().is_empty());
        let events = net.poll();
        assert!(matches!(
            events.as_slice(),
            [NetEvent::Disconnected(SERVER, _)]
        ));
        assert!(net.poll().is_empty());
        assert_eq!(
            net.send(SERVER, Delivery::Unreliable, vec![1]),
            Err(NetError::UnknownPeer(SERVER))
        );
    }

    #[test]
    fn what_the_browser_reports_becomes_events_in_order() {
        let mut net = WebSocketNet::connect("wss://example.org/play");
        assert_eq!(net.address(), "wss://example.org/play");
        {
            let mut shared = lock(&net.shared);
            *shared = Shared::default();
            shared.report(Happened::Opened);
            shared.report(Happened::Arrived(vec![RELIABLE, 7, 8]));
            shared.report(Happened::Arrived(vec![UNRELIABLE]));
            shared.report(Happened::Arrived(vec![9, 9]));
            shared.report(Happened::Arrived(Vec::new()));
        }
        assert_eq!(net.peers(), vec![SERVER]);
        assert_eq!(
            net.poll(),
            vec![
                NetEvent::Connected(SERVER),
                NetEvent::Message {
                    from: SERVER,
                    delivery: Delivery::ReliableOrdered,
                    bytes: vec![7, 8],
                },
                NetEvent::Message {
                    from: SERVER,
                    delivery: Delivery::Unreliable,
                    bytes: Vec::new(),
                },
            ]
        );
        {
            let mut shared = lock(&net.shared);
            shared.report(Happened::Closed("the server went away".to_owned()));
            shared.report(Happened::Closed("closed".to_owned()));
        }
        assert_eq!(
            net.poll(),
            vec![NetEvent::Disconnected(
                SERVER,
                "the server went away".to_owned()
            )]
        );
        assert!(net.peers().is_empty());
        net.disconnect(SERVER);
        assert!(net.poll().is_empty());
    }

    #[test]
    fn messages_over_the_limit_are_refused() {
        let mut net = WebSocketNet::connect("127.0.0.1:1");
        let too_big = vec![0; MAX_MESSAGE_BYTES + 1];
        assert!(matches!(
            net.send(SERVER, Delivery::Unreliable, too_big.clone()),
            Err(NetError::MessageTooLarge { .. })
        ));
        assert!(matches!(
            net.broadcast(Delivery::Unreliable, too_big),
            Err(NetError::MessageTooLarge { .. })
        ));
        assert_eq!(net.broadcast(Delivery::Unreliable, vec![1]), Ok(()));
    }
}
