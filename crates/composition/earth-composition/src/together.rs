//! Several ways in to one server.

use ow_port_net::{Delivery, NetCapabilities, NetError, NetEvent, NetPort, PeerId};

/// One server's end made of several: whoever comes in by any of them is in
/// the same session. The first is the one every client can use.
pub struct Together {
    ways: Vec<Box<dyn NetPort>>,
}

impl Together {
    /// Puts several server ends together.
    pub fn new(ways: Vec<Box<dyn NetPort>>) -> Self {
        Self { ways }
    }

    /// The number a peer of one way goes by outside.
    fn outside(&self, way: usize, peer: PeerId) -> PeerId {
        PeerId(peer.0 * self.ways.len() as u64 + way as u64)
    }

    /// Which way a peer came in, and the number they go by there.
    fn inside(&mut self, peer: PeerId) -> Option<(&mut Box<dyn NetPort>, PeerId)> {
        let count = self.ways.len() as u64;
        let way = usize::try_from(peer.0.checked_rem(count)?).ok()?;
        Some((self.ways.get_mut(way)?, PeerId(peer.0 / count)))
    }
}

impl NetPort for Together {
    /// The least that every way can do.
    fn capabilities(&self) -> NetCapabilities {
        let each = || self.ways.iter().map(|way| way.capabilities());
        NetCapabilities {
            adapter_name: each()
                .map(|can| can.adapter_name)
                .collect::<Vec<_>>()
                .join(" and "),
            max_message_bytes: each().map(|can| can.max_message_bytes).min().unwrap_or(0),
            whole_bytes: each().map(|can| can.whole_bytes).min().unwrap_or(0),
            remote: each().any(|can| can.remote),
        }
    }

    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        let (way, peer) = self.inside(to).ok_or(NetError::UnknownPeer(to))?;
        way.send(peer, delivery, bytes)
            .map_err(|error| match error {
                NetError::UnknownPeer(_) => NetError::UnknownPeer(to),
                other => other,
            })
    }

    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        let mut result = Ok(());
        for way in &mut self.ways {
            // One way's trouble does not keep it from the others.
            result = result.and(way.broadcast(delivery, bytes.clone()));
        }
        result
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        let polled: Vec<Vec<NetEvent>> = self.ways.iter_mut().map(|way| way.poll()).collect();
        let mut events = Vec::new();
        for (way, of_way) in polled.into_iter().enumerate() {
            events.extend(of_way.into_iter().map(|event| match event {
                NetEvent::Connected(peer) => NetEvent::Connected(self.outside(way, peer)),
                NetEvent::Disconnected(peer, why) => {
                    NetEvent::Disconnected(self.outside(way, peer), why)
                }
                NetEvent::Message {
                    from,
                    delivery,
                    bytes,
                } => NetEvent::Message {
                    from: self.outside(way, from),
                    delivery,
                    bytes,
                },
            }));
        }
        events
    }

    fn peers(&self) -> Vec<PeerId> {
        let mut peers: Vec<PeerId> = self
            .ways
            .iter()
            .enumerate()
            .flat_map(|(way, net)| {
                net.peers()
                    .into_iter()
                    .map(move |peer| self.outside(way, peer))
            })
            .collect();
        peers.sort_unstable();
        peers
    }

    fn disconnect(&mut self, peer: PeerId) {
        if let Some((way, peer)) = self.inside(peer) {
            way.disconnect(peer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_null::LoopbackNet;

    #[test]
    fn peers_of_two_ways_are_told_apart_and_each_is_answered_its_own_way() {
        let (first, mut ann) = LoopbackNet::pair();
        let (second, mut ben) = LoopbackNet::pair();
        let mut server = Together::new(vec![Box::new(first), Box::new(second)]);
        let came: Vec<PeerId> = server
            .poll()
            .into_iter()
            .filter_map(|event| match event {
                NetEvent::Connected(peer) => Some(peer),
                _ => None,
            })
            .collect();
        assert_eq!(came.len(), 2);
        assert_ne!(came[0], came[1]);
        assert_eq!(server.peers().len(), 2);
        let heard = |net: &mut dyn NetPort| -> Vec<Vec<u8>> {
            net.poll()
                .into_iter()
                .filter_map(|event| match event {
                    NetEvent::Message { bytes, .. } => Some(bytes),
                    _ => None,
                })
                .collect()
        };
        server
            .send(came[1], Delivery::ReliableOrdered, vec![2])
            .unwrap();
        server
            .broadcast(Delivery::ReliableOrdered, vec![3])
            .unwrap();
        assert_eq!(heard(&mut ann), [vec![3]]);
        assert_eq!(heard(&mut ben), [vec![2], vec![3]]);
        assert!(
            server
                .send(PeerId(999), Delivery::Unreliable, vec![])
                .is_err()
        );
        server.disconnect(came[0]);
        assert_eq!(server.peers(), [came[1]]);
    }
}
