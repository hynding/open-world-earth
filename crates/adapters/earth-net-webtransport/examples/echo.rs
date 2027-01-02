//! A server that sends every message back the way it came, to try a browser's
//! WebTransport against (`ci/web-transport.mjs`).
//!
//! It writes its address, stops by itself after a minute, and puts out
//! whoever says "bye", with a last word.

use earth_net_webtransport::{WtServer, certificate_hash, make_certificate};
use ow_port_net::{Delivery, NetEvent, NetPort, ServerAddress};
use std::io::Write;
use std::time::{Duration, Instant};

fn main() -> Result<(), String> {
    let made = make_certificate(&["localhost"])?;
    let mut server = WtServer::listen("127.0.0.1:0", &made.certificate_pem, &made.key_pem)?;
    let mut address = ServerAddress::parse(&format!("https://{}", server.address()))?;
    address.certificate = Some(certificate_hash(&made.certificate_pem)?);
    writeln!(std::io::stdout(), "{address}").map_err(|error| error.to_string())?;
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(60) {
        for event in server.poll() {
            let NetEvent::Message {
                from,
                delivery,
                bytes,
            } = event
            else {
                continue;
            };
            if bytes == b"bye" {
                let last = vec![9; 100_000];
                let _ = server.send(from, Delivery::ReliableOrdered, last);
                server.disconnect(from);
            } else {
                let _ = server.send(from, delivery, bytes);
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}
