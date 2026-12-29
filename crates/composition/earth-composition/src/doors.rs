//! The ways into a shared session: where it is listened for, and whether
//! what is said there is encrypted.

use crate::{DelayedNet, Together, way_in};
use earth_net_tungstenite::{ENCRYPTED_SCHEME, WsServer};
use earth_net_udp::{UdpServer, Weather};
use earth_net_webtransport::{MADE_FOR_DAYS, WtServer, certificate_hash, make_certificate};
use ow_port_net::{NetPort, ServerAddress};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::Instant;

/// How a session's connections are encrypted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Encryption {
    /// They are not.
    Plain,
    /// With a certificate made for this run.
    Made,
    /// With the certificate and the private key in these files.
    Files {
        /// The certificate, and those that vouch for it after it, as PEM.
        certificate: String,
        /// Its private key, as PEM.
        key: String,
    },
}

/// The ways into a session that is listened for.
pub struct Doors {
    /// Everyone who comes in by any of them.
    pub net: Box<dyn NetPort>,
    /// Where it is listened for and how it is encrypted, in words.
    pub words: String,
    /// The link that leads here from this network, with a gap where an invitation
    /// goes, as [`way_in`] gives it.
    pub way_in: String,
}

/// An address nobody has, set aside for examples: a socket is pointed at it to learn
/// which of this computer's addresses others see. Nothing is sent.
const NOBODY: &str = "192.0.2.1:9";

/// The address others on this network reach a listener at `address` by: its own,
/// or where it listens at every one, the one this computer uses to reach others.
fn seen_from_outside(address: &str) -> String {
    let Ok(listens) = address.parse::<SocketAddr>() else {
        return address.to_owned();
    };
    if !listens.ip().is_unspecified() {
        return address.to_owned();
    }
    let own: Option<IpAddr> = UdpSocket::bind("0.0.0.0:0").ok().and_then(|socket| {
        socket.connect(NOBODY).ok()?;
        Some(socket.local_addr().ok()?.ip())
    });
    let own = own.unwrap_or(IpAddr::from([127, 0, 0, 1]));
    SocketAddr::new(own, listens.port()).to_string()
}

/// Opens every way into a session on one address, each held back
/// `delay_seconds` each way, and gives with them the words that tell players
/// how to come in.
///
/// A session that encrypts has no way in that does not: WebTransport for
/// whoever can, and encrypted WebSocket for the rest.
pub fn open_doors(
    listen: &str,
    delay_seconds: f64,
    encryption: &Encryption,
) -> Result<Doors, String> {
    let (certificate_pem, key_pem) = match encryption {
        Encryption::Plain => return open_plain(listen, delay_seconds),
        Encryption::Made => {
            let made = make_certificate(&["localhost"])?;
            (made.certificate_pem, made.key_pem)
        }
        Encryption::Files { certificate, key } => {
            let read = |file: &str| {
                std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))
            };
            (read(certificate)?, read(key)?)
        }
    };
    let stream = WsServer::listen_encrypted(listen, delay_seconds, &certificate_pem, &key_pem)?;
    let address = stream.address();
    let mut fast: Box<dyn NetPort> =
        Box::new(WtServer::listen(&address, &certificate_pem, &key_pem)?);
    if delay_seconds > 0.0 {
        let since = Instant::now();
        let clock = Box::new(move || since.elapsed().as_secs_f64());
        fast = Box::new(DelayedNet::new(fast, delay_seconds, clock));
    }
    let outside = seen_from_outside(&address);
    let mut way_in = way_in(&format!("https://{outside}"));
    let words = match encryption {
        Encryption::Made => {
            let hash = certificate_hash(&certificate_pem)?;
            way_in = crate::way_in(&format!("https://{outside}/#sha256={hash}"));
            format!(
                "https://{address}/#sha256={hash}, everything encrypted with a certificate made for this \
             run, which is good for {MADE_FOR_DAYS} days. Players need that whole address, with \
             this computer's own name or number in it"
            )
        }
        _ => format!(
            "https://{address}, everything encrypted. Players put a name the certificate is for \
             in place of the number"
        ),
    };
    Ok(Doors {
        net: Box::new(Together::new(vec![Box::new(stream), fast])),
        words,
        way_in,
    })
}

fn open_plain(listen: &str, delay_seconds: f64) -> Result<Doors, String> {
    let stream = WsServer::listen(listen, delay_seconds)?;
    let address = stream.address();
    // Datagrams come in at the same number, which is a door of its own.
    let datagrams = UdpServer::listen(
        &address,
        Weather {
            delay_seconds,
            ..Weather::CLEAR
        },
    )?;
    let words =
        format!("ws://{address}, not encrypted, and for desktop players on udp://{address}");
    Ok(Doors {
        net: Box::new(Together::new(vec![Box::new(stream), Box::new(datagrams)])),
        words,
        way_in: way_in(&format!("ws://{}", seen_from_outside(&address))),
    })
}

/// The address another server is reached at from this one. Servers talk to
/// each other over WebSocket, encrypted where the address says so.
pub fn between_servers(address: &str) -> String {
    match ServerAddress::parse(address) {
        Ok(server) if server.scheme == earth_net_webtransport::SCHEME => {
            server.over(ENCRYPTED_SCHEME).to_string()
        }
        _ => address.to_owned(),
    }
}

/// Whether whoever goes to an address is encrypted there.
pub fn is_encrypted(address: &str) -> bool {
    ServerAddress::parse(address).is_ok_and(|server| {
        [ENCRYPTED_SCHEME, earth_net_webtransport::SCHEME].contains(&server.scheme.as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use earth_net_tungstenite::WsClient;
    use earth_net_webtransport::WtClient;
    use std::time::Duration;

    /// Whether a client gets in within ten seconds.
    fn gets_in(server: &mut dyn NetPort, client: &mut dyn NetPort) -> bool {
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(10) {
            server.poll();
            client.poll();
            if !client.peers().is_empty() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    #[test]
    fn an_encrypted_session_is_entered_both_ways_with_the_address_it_prints() {
        let doors = open_doors("127.0.0.1:0", 0.01, &Encryption::Made).unwrap();
        let (mut server, words) = (doors.net, doors.words);
        let address = words.split(',').next().unwrap();
        // The link friends are given leads to the same place.
        let link = crate::with_invitation(&doors.way_in, "abc");
        assert_eq!(crate::address_of(&link), address);
        let mut fast = WtClient::connect(&ServerAddress::parse(address).unwrap()).unwrap();
        assert!(gets_in(server.as_mut(), &mut fast));
        let mut stream = WsClient::connect(&between_servers(address), 0.0).unwrap();
        assert!(gets_in(server.as_mut(), &mut stream));
        assert_eq!(server.peers().len(), 2);
        assert!(is_encrypted(address) && !is_encrypted("ws://a:1"));
    }

    #[test]
    fn certificate_files_that_do_not_read_are_told_of() {
        let files = Encryption::Files {
            certificate: "/no/such.pem".to_owned(),
            key: "/no/such.key".to_owned(),
        };
        let problem = open_doors("127.0.0.1:0", 0.0, &files).err().unwrap();
        assert!(problem.contains("/no/such.pem"), "{problem}");
        assert_eq!(between_servers("ws://a:1"), "ws://a:1");
    }

    #[test]
    fn a_link_never_names_the_address_that_stands_for_all() {
        assert_eq!(seen_from_outside("10.0.0.5:7777"), "10.0.0.5:7777");
        let seen = seen_from_outside("0.0.0.0:7777");
        assert!(
            seen.ends_with(":7777") && !seen.starts_with("0.0.0.0"),
            "{seen}"
        );
    }
}
