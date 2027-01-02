use super::*;
use ow_conformance::check_net_pair;
use std::time::Instant;

fn server() -> (WtServer, ServerAddress) {
    let made = make_certificate(&["localhost"]).unwrap();
    let server = WtServer::listen("127.0.0.1:0", &made.certificate_pem, &made.key_pem).unwrap();
    let mut address = ServerAddress::parse(&format!("https://{}", server.address())).unwrap();
    address.certificate = Some(certificate_hash(&made.certificate_pem).unwrap());
    (server, address)
}

/// Polls both ends until `done`, for at most `seconds`, and gives back what
/// each saw.
fn until(
    server: &mut WtServer,
    client: &mut WtClient,
    seconds: f64,
    done: impl Fn(&[NetEvent], &[NetEvent]) -> bool,
) -> (Vec<NetEvent>, Vec<NetEvent>) {
    let began = Instant::now();
    let (mut at_server, mut at_client) = (Vec::new(), Vec::new());
    while !done(&at_server, &at_client) && began.elapsed().as_secs_f64() < seconds {
        at_server.extend(server.poll());
        at_client.extend(client.poll());
        std::thread::sleep(Duration::from_millis(1));
    }
    (at_server, at_client)
}

fn joined() -> (WtServer, WtClient, PeerId) {
    let (mut server, address) = server();
    let mut client = WtClient::connect(&address).unwrap();
    until(&mut server, &mut client, 5.0, |server, client| {
        !server.is_empty() && !client.is_empty()
    });
    let peer = server.peers()[0];
    assert_eq!(client.peers(), vec![SERVER]);
    (server, client, peer)
}

#[test]
fn a_server_and_a_client_pass_the_network_conformance_checks() {
    let (mut server, address) = server();
    let mut client = WtClient::connect(&address).unwrap();
    check_net_pair(&mut server, &mut client)
        .into_result()
        .unwrap();
}

#[test]
fn unreliable_messages_of_every_size_get_there_on_a_good_line() {
    let (mut server, mut client, peer) = joined();
    for bytes in [0, 1, 1_000, 5_000, 200_000, MAX_MESSAGE_BYTES] {
        server
            .send(peer, Delivery::Unreliable, vec![7; bytes])
            .unwrap();
        let (_, heard) = until(&mut server, &mut client, 5.0, |_, client| {
            !client.is_empty()
        });
        assert_eq!(
            heard,
            vec![NetEvent::Message {
                from: SERVER,
                delivery: Delivery::Unreliable,
                bytes: vec![7; bytes],
            }],
        );
    }
    assert!(matches!(
        server.send(peer, Delivery::Unreliable, vec![0; MAX_MESSAGE_BYTES + 1]),
        Err(NetError::MessageTooLarge { .. })
    ));
}

#[test]
fn a_server_with_another_certificate_is_not_believed() {
    let (mut server, mut address) = server();
    address.certificate = Some(ow_port_net::CertificateHash([9; 32]));
    let mut client = WtClient::connect(&address).unwrap();
    let (at_server, at_client) = until(&mut server, &mut client, 10.0, |_, client| {
        !client.is_empty()
    });
    assert!(at_server.is_empty(), "{at_server:?}");
    assert!(
        matches!(at_client.as_slice(), [NetEvent::Disconnected(SERVER, _)]),
        "{at_client:?}"
    );
    // Nor is one nobody vouches for, when the address does not say which.
    address.certificate = None;
    if let Ok(mut client) = WtClient::connect(&address) {
        let (at_server, at_client) = until(&mut server, &mut client, 10.0, |_, client| {
            !client.is_empty()
        });
        assert!(at_server.is_empty(), "{at_server:?}");
        assert!(
            matches!(at_client.as_slice(), [NetEvent::Disconnected(SERVER, _)]),
            "{at_client:?}"
        );
    }
}

#[test]
fn last_words_arrive_before_the_connection_ends() {
    let (mut server, mut client, peer) = joined();
    let words = vec![3; 300_000];
    server
        .send(peer, Delivery::ReliableOrdered, words.clone())
        .unwrap();
    server.disconnect(peer);
    assert!(server.peers().is_empty());
    let (_, heard) = until(&mut server, &mut client, 5.0, |_, client| client.len() >= 2);
    assert!(
        matches!(
            heard.as_slice(),
            [
                NetEvent::Message { bytes, .. },
                NetEvent::Disconnected(SERVER, _)
            ] if *bytes == words
        ),
        "{} events",
        heard.len()
    );
}

#[test]
fn a_client_that_stops_is_missed_at_once() {
    let (mut server, client, peer) = joined();
    drop(client);
    let began = Instant::now();
    let mut heard = Vec::new();
    while heard.is_empty() && began.elapsed() < Duration::from_secs(5) {
        heard = server.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        matches!(heard.as_slice(), [NetEvent::Disconnected(gone, _)] if *gone == peer),
        "{heard:?}"
    );
    assert!(began.elapsed() < Duration::from_secs(1));
}

#[test]
fn a_certificate_and_a_key_that_do_not_belong_together_are_refused() {
    let (one, other) = (
        make_certificate(&["localhost"]).unwrap(),
        make_certificate(&["localhost"]).unwrap(),
    );
    for (certificate, key) in [
        (one.certificate_pem.as_str(), other.key_pem.as_str()),
        ("", one.key_pem.as_str()),
        (one.certificate_pem.as_str(), "not a key"),
    ] {
        assert!(WtServer::listen("127.0.0.1:0", certificate, key).is_err());
    }
}
