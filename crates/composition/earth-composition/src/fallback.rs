//! A second way to a server, for when the first does not get through.

use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId};

/// Opens the second way, or says why it cannot be.
pub type OpenNet = Box<dyn FnOnce() -> Result<Box<dyn NetPort>, String> + Send>;

/// A client's end that tries one transport and, if that ends before it ever
/// connected, another.
///
/// Some networks let only web traffic through, so a transport that is better
/// may not get through at all. Once either has connected there is no second
/// try: losing the connection is told like any other.
pub struct FallbackNet {
    net: Box<dyn NetPort>,
    second: Option<OpenNet>,
}

impl FallbackNet {
    /// Tries `first`, which gives up on its own by reporting that it is
    /// disconnected, and then what `second` opens.
    pub fn new(first: Box<dyn NetPort>, second: OpenNet) -> Self {
        Self {
            net: first,
            second: Some(second),
        }
    }
}

impl NetPort for FallbackNet {
    fn capabilities(&self) -> NetCapabilities {
        self.net.capabilities()
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        self.net.send(to, delivery, bytes)
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        self.net.broadcast(delivery, bytes)
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        let events = self.net.poll();
        for event in &events {
            match event {
                NetEvent::Connected(_) => {
                    self.second = None;
                    break;
                }
                NetEvent::Disconnected(peer, first_why) => {
                    let Some(open) = self.second.take() else {
                        break;
                    };
                    return match open() {
                        Ok(net) => {
                            self.net = net;
                            self.net.poll()
                        }
                        Err(why) => vec![NetEvent::Disconnected(
                            *peer,
                            format!("{first_why}; then {why}"),
                        )],
                    };
                }
                NetEvent::Message { .. } => {}
            }
        }
        events
    }

    fn peers(&self) -> Vec<PeerId> {
        self.net.peers()
    }

    fn disconnect(&mut self, peer: PeerId) {
        // Whoever closes a connection does not want another.
        self.second = None;
        self.net.disconnect(peer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_net_pair;
    use ow_null::NetHub;

    /// A transport that never gets through.
    struct Blocked(bool);

    impl NetPort for Blocked {
        fn capabilities(&self) -> NetCapabilities {
            NetCapabilities {
                adapter_name: "blocked".to_owned(),
                max_message_bytes: 1,
                whole_bytes: 1,
                remote: true,
            }
        }
        fn send(&mut self, to: PeerId, _: Delivery, _: Vec<u8>) -> Result<(), NetError> {
            Err(NetError::UnknownPeer(to))
        }
        fn broadcast(&mut self, _: Delivery, _: Vec<u8>) -> Result<(), NetError> {
            Ok(())
        }
        fn poll(&mut self) -> Vec<NetEvent> {
            if std::mem::replace(&mut self.0, true) {
                return Vec::new();
            }
            vec![NetEvent::Disconnected(
                NetHub::SERVER,
                "no answer".to_owned(),
            )]
        }
        fn peers(&self) -> Vec<PeerId> {
            Vec::new()
        }
        fn disconnect(&mut self, _: PeerId) {}
    }

    #[test]
    fn the_second_way_is_taken_when_the_first_never_connects() {
        let hub = NetHub::new(1);
        let other = hub.clone();
        let mut client = FallbackNet::new(
            Box::new(Blocked(false)),
            Box::new(move || Ok(Box::new(other.join()))),
        );
        // The player hears of the connection, not of the first attempt.
        assert_eq!(client.poll(), vec![NetEvent::Connected(NetHub::SERVER)]);
        assert_eq!(client.capabilities().adapter_name, "hub");
        assert_eq!(client.peers(), vec![NetHub::SERVER]);
    }

    #[test]
    fn a_first_way_that_works_is_kept_and_passes_the_checks() {
        let hub = NetHub::new(1);
        let mut server = hub.server();
        let mut client = FallbackNet::new(
            Box::new(hub.join()),
            Box::new(|| Err("the second way was tried".to_owned())),
        );
        // The checks end with a disconnection, which is told as it is.
        check_net_pair(&mut server, &mut client)
            .into_result()
            .unwrap();
    }

    #[test]
    fn when_neither_gets_through_both_reasons_are_told() {
        let mut client = FallbackNet::new(
            Box::new(Blocked(false)),
            Box::new(|| Err("no such host".to_owned())),
        );
        assert_eq!(
            client.poll(),
            vec![NetEvent::Disconnected(
                NetHub::SERVER,
                "no answer; then no such host".to_owned()
            )]
        );
        assert!(client.poll().is_empty());
    }
}
