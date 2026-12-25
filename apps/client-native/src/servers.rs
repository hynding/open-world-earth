//! Reaching the servers on a list without holding the window up.

use earth_composition::{NetPort, Reach, Reached};
use earth_net_tungstenite::WsClient;
use earth_net_udp::{SCHEME, UdpClient, Weather};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Connects to a server: over UDP where the address asks for it, and over
/// WebSocket otherwise. `weather` is what the link is to be like on top of
/// what it is; a stream loses nothing, so only its delay counts there.
pub(crate) fn connect(address: &str, weather: Weather) -> Result<Box<dyn NetPort>, String> {
    if address.starts_with(SCHEME) {
        Ok(Box::new(UdpClient::connect(address, weather)?))
    } else {
        Ok(Box::new(WsClient::connect(address, weather.delay_seconds)?))
    }
}

/// The address to go on to when a server hands the player to its
/// neighbour. Servers know each other by their WebSocket addresses and
/// listen for datagrams at the same number, so whoever came over UDP goes on
/// that way.
pub(crate) fn onward(address: &str, over_udp: bool) -> String {
    match address.strip_prefix("ws://") {
        Some(rest) if over_udp => format!("{SCHEME}{rest}"),
        _ => address.to_owned(),
    }
}

/// What came of trying to connect.
type Connected = Result<Box<dyn NetPort>, String>;

/// Makes each connection on a thread of its own: finding and calling a
/// server that is not there can take seconds.
pub(crate) fn reach(weather: Weather) -> Reach {
    let mut under_way: BTreeMap<String, Receiver<Connected>> = BTreeMap::new();
    Box::new(move |address| {
        let answer = under_way.entry(address.to_owned()).or_insert_with(|| {
            let (done, answer) = channel();
            let address = address.to_owned();
            std::thread::spawn(move || {
                let _ = done.send(connect(&address, weather));
            });
            answer
        });
        let reached = match answer.try_recv() {
            Err(TryRecvError::Empty) => return Reached::Waiting,
            Ok(Ok(net)) => Reached::Here(net),
            Ok(Err(why)) => Reached::Down(why),
            Err(TryRecvError::Disconnected) => Reached::Down("no answer".to_owned()),
        };
        under_way.remove(address);
        reached
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_came_over_udp_goes_on_that_way() {
        assert_eq!(onward("ws://a:1", true), "udp://a:1");
        assert_eq!(onward("ws://a:1", false), "ws://a:1");
        assert_eq!(onward("udp://a:1", true), "udp://a:1");
    }
}
