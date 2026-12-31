//! A network connection to a session's server over the browser's
//! WebTransport.

use crate::web_socket_net::{Happened, MAX_MESSAGE_BYTES, SERVER, Shared, lock};
use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId, ServerAddress};
use std::sync::{Arc, Mutex};

/// A client's connection to a session's server, carried by the browser's
/// WebTransport: encrypted, and with nothing waiting for what was lost
/// before it. It speaks to the desktop's `earth-net-webtransport` server.
///
/// Where the browser has no WebTransport, or this is no browser, the
/// connection reports at once that it could not be made.
pub struct WebTransportNet {
    address: ServerAddress,
    shared: Arc<Mutex<Shared>>,
    /// The browser's session, by its number in this page's list.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    session: Option<u32>,
}

impl WebTransportNet {
    /// Starts connecting. The first poll after the browser has connected
    /// reports the server. A certificate hash in the address is given to the
    /// browser, which then takes that certificate and no other.
    pub fn connect(address: &ServerAddress) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        #[cfg(target_arch = "wasm32")]
        let session = crate::browser::open_session(&shared, address);
        #[cfg(not(target_arch = "wasm32"))]
        let session = {
            lock(&shared).report(Happened::Closed(format!(
                "{address}: this needs a browser with WebTransport"
            )));
            None
        };
        Self {
            address: address.clone(),
            shared,
            session,
        }
    }
}

impl NetPort for WebTransportNet {
    fn capabilities(&self) -> NetCapabilities {
        NetCapabilities {
            adapter_name: format!("browser WebTransport to {}", self.address.machine()),
            max_message_bytes: MAX_MESSAGE_BYTES,
            // What fits in a datagram over any path.
            whole_bytes: 1_150,
            remote: true,
        }
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        if bytes.len() > MAX_MESSAGE_BYTES {
            return Err(NetError::MessageTooLarge {
                bytes: bytes.len(),
                limit: MAX_MESSAGE_BYTES,
            });
        }
        if to != SERVER || !lock(&self.shared).open {
            return Err(NetError::UnknownPeer(to));
        }
        #[cfg(target_arch = "wasm32")]
        {
            let session = self.session.ok_or(NetError::UnknownPeer(to))?;
            crate::browser::send_on_session(session, &bytes, delivery == Delivery::ReliableOrdered);
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = delivery;
            Err(NetError::Transport("this needs a browser".to_owned()))
        }
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        match self.send(SERVER, delivery, bytes) {
            // Not connected, or not yet: there is nobody to tell.
            Err(NetError::UnknownPeer(_)) => Ok(()),
            sent => sent,
        }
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
        lock(&self.shared).report(Happened::Closed(
            "this end closed the connection".to_owned(),
        ));
        #[cfg(target_arch = "wasm32")]
        if let Some(session) = self.session.take() {
            crate::browser::close_session(session);
        }
    }
}

impl Drop for WebTransportNet {
    fn drop(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(session) = self.session.take() {
            crate::browser::close_session(session);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_a_browser_the_connection_ends_at_once() {
        let address = ServerAddress::parse("https://127.0.0.1:4780").unwrap();
        let mut net = WebTransportNet::connect(&address);
        assert!(net.peers().is_empty());
        assert!(matches!(
            net.poll().as_slice(),
            [NetEvent::Disconnected(SERVER, _)]
        ));
        assert_eq!(net.broadcast(Delivery::Unreliable, vec![1]), Ok(()));
        net.disconnect(SERVER);
        assert!(net.poll().is_empty(), "one ending is enough");
        assert!(matches!(
            net.broadcast(Delivery::Unreliable, vec![0; MAX_MESSAGE_BYTES + 1]),
            Err(NetError::MessageTooLarge { .. })
        ));
    }

    #[test]
    fn messages_keep_how_they_were_delivered() {
        let address = ServerAddress::parse("https://127.0.0.1:4780").unwrap();
        let mut net = WebTransportNet::connect(&address);
        {
            let mut shared = lock(&net.shared);
            *shared = Shared::default();
            shared.report(Happened::Opened);
            for delivery in [Delivery::ReliableOrdered, Delivery::Unreliable] {
                shared.report(Happened::Message(delivery, vec![7]));
            }
        }
        let message = |delivery| NetEvent::Message {
            from: SERVER,
            delivery,
            bytes: vec![7],
        };
        assert_eq!(
            net.poll(),
            vec![
                NetEvent::Connected(SERVER),
                message(Delivery::ReliableOrdered),
                message(Delivery::Unreliable),
            ]
        );
    }
}
