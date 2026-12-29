//! Reaching the servers on a list without holding the window up.

use earth_composition::{DelayedNet, FallbackNet, NetPort, Reach, Reached, address_of};
use earth_net_tungstenite::{ENCRYPTED_SCHEME, WsClient};
use earth_net_udp::{SCHEME, UdpClient, Weather};
use earth_net_webtransport::WtClient;
use ow_port_net::ServerAddress;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

/// Connects to a server: over UDP or WebTransport where the address asks for
/// it, and over WebSocket otherwise. An invitation in `link` is left out. `weather` is what the link is to be like
/// on top of what it is; only over UDP can it lose anything.
pub(crate) fn connect(link: &str, weather: Weather) -> Result<Box<dyn NetPort>, String> {
    let address = &address_of(link);
    if address.starts_with(SCHEME) {
        return Ok(Box::new(UdpClient::connect(address, weather)?));
    }
    let server = ServerAddress::parse(address)?;
    if server.scheme != earth_net_webtransport::SCHEME {
        return Ok(Box::new(WsClient::connect(address, weather.delay_seconds)?));
    }
    let mut first: Box<dyn NetPort> = Box::new(WtClient::connect(&server)?);
    if weather.delay_seconds > 0.0 {
        let since = Instant::now();
        let clock = Box::new(move || since.elapsed().as_secs_f64());
        first = Box::new(DelayedNet::new(first, weather.delay_seconds, clock));
    }
    // Some networks let no UDP through. The other way is encrypted too, and
    // held to the same certificate.
    let second = server.over(ENCRYPTED_SCHEME).to_string();
    Ok(Box::new(FallbackNet::new(
        first,
        Box::new(move || {
            let _ = writeln!(
                std::io::stderr(),
                "no answer over WebTransport; trying {second}"
            );
            Ok(Box::new(WsClient::connect(&second, weather.delay_seconds)?))
        }),
    )))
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
    use earth_net_tungstenite::WsServer;
    use earth_net_webtransport::{certificate_hash, make_certificate};
    use ow_port_net::NetEvent;
    use std::time::Duration;

    #[test]
    fn a_server_no_webtransport_reaches_is_joined_by_encrypted_websocket() {
        let made = make_certificate(&["localhost"]).unwrap();
        let mut server =
            WsServer::listen_encrypted("127.0.0.1:0", 0.0, &made.certificate_pem, &made.key_pem)
                .unwrap();
        let hash = certificate_hash(&made.certificate_pem).unwrap();
        let address = format!("https://{}/#sha256={hash}", server.address());
        let mut client = connect(&address, Weather::CLEAR).unwrap();
        let since = Instant::now();
        while client.peers().is_empty() {
            assert!(since.elapsed() < Duration::from_secs(30), "never connected");
            for event in client.poll() {
                assert!(matches!(event, NetEvent::Connected(_)), "{event:?}");
            }
            server.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(connect("https://a:1#sha256=12", Weather::CLEAR).is_err());
    }

    #[test]
    fn whoever_came_over_udp_goes_on_that_way() {
        assert_eq!(onward("ws://a:1", true), "udp://a:1");
        assert_eq!(onward("ws://a:1", false), "ws://a:1");
        assert_eq!(onward("udp://a:1", true), "udp://a:1");
    }
}
