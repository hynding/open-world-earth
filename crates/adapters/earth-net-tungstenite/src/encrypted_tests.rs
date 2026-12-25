use super::*;
use earth_net_webtransport::{certificate_hash, make_certificate};
use ow_conformance::check_net_pair;

fn server() -> (WsServer, ServerAddress) {
    let made = make_certificate(&["localhost"]).unwrap();
    let server =
        WsServer::listen_encrypted("127.0.0.1:0", 0.0, &made.certificate_pem, &made.key_pem)
            .unwrap();
    let mut address = ServerAddress::parse(&format!("wss://{}", server.address())).unwrap();
    address.certificate = Some(certificate_hash(&made.certificate_pem).unwrap());
    (server, address)
}

/// Polls both ends until the client hears something, and gives back what
/// each saw.
fn first_news(server: &mut WsServer, client: &mut WsClient) -> (Vec<NetEvent>, Vec<NetEvent>) {
    let began = Instant::now();
    let (mut at_server, mut at_client) = (Vec::new(), Vec::new());
    while at_client.is_empty() && began.elapsed() < Duration::from_secs(5) {
        at_server.extend(server.poll());
        at_client.extend(client.poll());
    }
    (at_server, at_client)
}

#[test]
fn an_encrypted_pair_passes_the_network_conformance_checks() {
    let (mut server, address) = server();
    let mut client = WsClient::connect(&address.to_string(), 0.0).unwrap();
    // The two halves of the handshake go in turn, so both are polled here
    // where the checks would wait for one alone.
    let began = Instant::now();
    let mut early = Vec::new();
    while (server.links.is_empty() || client.link.is_none())
        && began.elapsed() < Duration::from_secs(5)
    {
        let events = server.poll();
        early.extend(events);
        if client.is_connecting() {
            let news = client.poll();
            client.news.extend(news);
        }
    }
    let mut server = Told(early, server);
    check_net_pair(&mut server, &mut client)
        .into_result()
        .unwrap();
}

/// A server whose first events were taken before the checks began.
struct Told(Vec<NetEvent>, WsServer);

impl NetPort for Told {
    fn capabilities(&self) -> NetCapabilities {
        self.1.capabilities()
    }
    fn send(&mut self, to: PeerId, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        self.1.send(to, delivery, bytes)
    }
    fn broadcast(&mut self, delivery: Delivery, bytes: Vec<u8>) -> Result<(), NetError> {
        self.1.broadcast(delivery, bytes)
    }
    fn poll(&mut self) -> Vec<NetEvent> {
        let mut events = std::mem::take(&mut self.0);
        events.extend(self.1.poll());
        events
    }
    fn peers(&self) -> Vec<PeerId> {
        self.1.peers()
    }
    fn disconnect(&mut self, peer: PeerId) {
        self.1.disconnect(peer);
    }
}

#[test]
fn a_server_the_client_cannot_be_sure_of_is_not_joined() {
    let (mut server, address) = server();
    let other = ServerAddress {
        certificate: Some(ow_port_net::CertificateHash([9; 32])),
        ..address.clone()
    };
    let unsaid = ServerAddress {
        certificate: None,
        ..address
    };
    for address in [other, unsaid] {
        // A machine with no authorities at all refuses sooner.
        let Ok(mut client) = WsClient::connect(&address.to_string(), 0.0) else {
            continue;
        };
        let (at_server, at_client) = first_news(&mut server, &mut client);
        assert!(at_server.is_empty(), "{at_server:?}");
        assert!(
            matches!(at_client.as_slice(), [NetEvent::Disconnected(SERVER, _)]),
            "{at_client:?}"
        );
    }
}

#[test]
fn an_encrypted_server_does_not_speak_in_the_clear() {
    let (mut server, address) = server();
    let mut client = WsClient::connect(&format!("ws://{}", address.machine()), 0.0).unwrap();
    let (at_server, at_client) = first_news(&mut server, &mut client);
    assert!(at_server.is_empty(), "{at_server:?}");
    assert!(
        matches!(at_client.as_slice(), [NetEvent::Disconnected(SERVER, _)]),
        "{at_client:?}"
    );
    // And a certificate is never asked for and then not checked.
    let mut plain = address;
    plain.scheme = "ws".to_owned();
    assert!(WsClient::connect(&plain.to_string(), 0.0).is_err());
}
