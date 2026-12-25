//! A stand-in for a distant peer.

use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId};
use std::collections::VecDeque;

/// Any network end, holding back what it sends and what it receives by the
/// same time each way.
///
/// It is told the time by a function, so that it keeps real time in an
/// application and a check's own time in a check. What is held back leaves
/// on a later `poll`, so an end with a delay must be polled for its messages
/// to go.
pub struct DelayedNet {
    net: Box<dyn NetPort>,
    delay_seconds: f64,
    now_seconds: Box<dyn FnMut() -> f64 + Send>,
    outgoing: VecDeque<(f64, PeerId, Delivery, Vec<u8>)>,
    incoming: VecDeque<(f64, NetEvent)>,
}

impl DelayedNet {
    /// Holds what `net` carries back by `delay_seconds` each way.
    /// `now_seconds` gives the time in seconds from any fixed moment.
    pub fn new(
        net: Box<dyn NetPort>,
        delay_seconds: f64,
        now_seconds: Box<dyn FnMut() -> f64 + Send>,
    ) -> Self {
        Self {
            net,
            delay_seconds: if delay_seconds.is_finite() {
                delay_seconds.max(0.0)
            } else {
                0.0
            },
            now_seconds,
            outgoing: VecDeque::new(),
            incoming: VecDeque::new(),
        }
    }
}

impl NetPort for DelayedNet {
    fn capabilities(&self) -> NetCapabilities {
        self.net.capabilities()
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        let limit = self.net.capabilities().max_message_bytes;
        if bytes.len() > limit {
            return Err(NetError::MessageTooLarge {
                bytes: bytes.len(),
                limit,
            });
        }
        if !self.net.peers().contains(&to) {
            return Err(NetError::UnknownPeer(to));
        }
        let due = (self.now_seconds)() + self.delay_seconds;
        self.outgoing.push_back((due, to, delivery, bytes));
        Ok(())
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        for peer in self.net.peers() {
            self.send(peer, delivery, bytes.clone())?;
        }
        Ok(())
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        let now = (self.now_seconds)();
        while self.outgoing.front().is_some_and(|held| held.0 <= now) {
            if let Some((_, to, delivery, bytes)) = self.outgoing.pop_front() {
                // A peer that has gone since is reported by the poll below.
                let _ = self.net.send(to, delivery, bytes);
            }
        }
        let due = now + self.delay_seconds;
        self.incoming
            .extend(self.net.poll().into_iter().map(|event| (due, event)));
        let mut events = Vec::new();
        while self.incoming.front().is_some_and(|held| held.0 <= now) {
            events.extend(self.incoming.pop_front().map(|held| held.1));
        }
        events
    }

    fn peers(&self) -> Vec<PeerId> {
        self.net.peers()
    }

    fn disconnect(&mut self, peer: PeerId) {
        // What was held back for this peer goes first, at once.
        for held in std::mem::take(&mut self.outgoing) {
            if held.1 == peer {
                let _ = self.net.send(held.1, held.2, held.3);
            } else {
                self.outgoing.push_back(held);
            }
        }
        self.net.disconnect(peer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_net_pair;
    use ow_null::NetHub;
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_message_takes_the_delay_there_and_nothing_overtakes_it() {
        let hub = NetHub::new(1);
        let mut server = hub.server();
        let now = Arc::new(Mutex::new(0.0));
        let clock = Arc::clone(&now);
        let mut client = DelayedNet::new(
            Box::new(hub.join()),
            0.1,
            Box::new(move || *clock.lock().unwrap()),
        );
        server.poll();
        assert!(client.poll().is_empty(), "the news is held back too");
        *now.lock().unwrap() = 0.15;
        assert_eq!(client.poll(), vec![NetEvent::Connected(NetHub::SERVER)]);
        client
            .send(NetHub::SERVER, Delivery::ReliableOrdered, vec![1])
            .unwrap();
        client.poll();
        assert!(server.poll().is_empty());
        *now.lock().unwrap() = 0.3;
        client.poll();
        assert_eq!(server.poll().len(), 1);
    }

    #[test]
    fn with_time_passing_a_delayed_end_passes_the_checks() {
        let hub = NetHub::new(1);
        let mut client = hub.join();
        let mut now = 0.0;
        let mut server = DelayedNet::new(
            Box::new(hub.server()),
            0.05,
            Box::new(move || {
                now += 0.01;
                now
            }),
        );
        check_net_pair(&mut server, &mut client)
            .into_result()
            .unwrap();
    }
}
