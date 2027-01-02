use super::*;
use crate::link::DATAGRAM_BYTES;
use ow_conformance::check_net_pair;
use std::time::{Duration, Instant};

const SOON: Duration = Duration::from_secs(10);

fn pair(weather: Weather) -> (UdpServer, UdpClient) {
    let server = UdpServer::listen("127.0.0.1:0", weather).unwrap();
    let client = UdpClient::connect(&server.address().unwrap(), weather).unwrap();
    (server, client)
}

/// Polls both ends as a game does, sixty times a second or so, until
/// `done` with what they were told.
fn until(
    server: &mut UdpServer,
    client: &mut UdpClient,
    mut done: impl FnMut(&[NetEvent], &[NetEvent]) -> bool,
) -> (Vec<NetEvent>, Vec<NetEvent>) {
    let (mut at_server, mut at_client) = (Vec::new(), Vec::new());
    let began = Instant::now();
    while began.elapsed() < SOON {
        at_server.extend(server.poll());
        at_client.extend(client.poll());
        if done(&at_server, &at_client) {
            return (at_server, at_client);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("it did not happen: the server had {at_server:?} and the client {at_client:?}");
}

fn connect(server: &mut UdpServer, client: &mut UdpClient) -> PeerId {
    until(server, client, |a, b| !a.is_empty() && !b.is_empty());
    server.peers()[0]
}

#[test]
fn a_server_and_a_client_pass_the_network_conformance_checks() {
    let (mut server, mut client) = pair(Weather::CLEAR);
    // The checks poll one end and then the other, so the handshake, which
    // takes both, is done before them and told of again here.
    let peer = connect(&mut server, &mut client);
    server.news.push(NetEvent::Connected(peer));
    client.news.push(NetEvent::Connected(SERVER));
    check_net_pair(&mut server, &mut client)
        .into_result()
        .unwrap();
}

#[test]
fn reliable_messages_arrive_once_and_in_order_over_a_poor_link() {
    let (mut server, mut client) = pair(Weather {
        delay_seconds: 0.01,
        loss: 0.15,
    });
    let peer = connect(&mut server, &mut client);
    let sent: Vec<Vec<u8>> = (0..200_usize)
        .map(|number| vec![number as u8; number * number % 5_000])
        .collect();
    for bytes in &sent {
        server
            .send(peer, Delivery::ReliableOrdered, bytes.clone())
            .unwrap();
        client
            .send(SERVER, Delivery::ReliableOrdered, bytes.clone())
            .unwrap();
    }
    let (at_server, at_client) = until(&mut server, &mut client, |a, b| {
        a.len() >= sent.len() && b.len() >= sent.len()
    });
    for events in [at_server, at_client] {
        let got: Vec<Vec<u8>> = events
            .into_iter()
            .filter_map(|event| match event {
                NetEvent::Message { bytes, .. } => Some(bytes),
                _ => None,
            })
            .collect();
        assert!(got == sent, "{} of {} came", got.len(), sent.len());
    }
}

#[test]
fn a_lost_message_that_may_be_lost_holds_up_no_other() {
    let (mut server, mut client) = pair(Weather {
        delay_seconds: 0.0,
        loss: 0.2,
    });
    let peer = connect(&mut server, &mut client);
    let mut came = Vec::new();
    for number in 0..100_u8 {
        // Three datagrams' worth now and then, which must come whole.
        let long = if number % 10 == 0 {
            DATAGRAM_BYTES * 2
        } else {
            1
        };
        server
            .send(peer, Delivery::Unreliable, vec![number; long])
            .unwrap();
        for event in client.poll() {
            if let NetEvent::Message {
                bytes, delivery, ..
            } = event
            {
                assert_eq!(delivery, Delivery::Unreliable);
                let long = if bytes[0] % 10 == 0 {
                    DATAGRAM_BYTES * 2
                } else {
                    1
                };
                assert_eq!(bytes.len(), long);
                // It came on the poll after it was sent, or not at all.
                assert_eq!(bytes[0], number);
                came.push(bytes[0]);
            }
        }
        server.poll();
    }
    assert!((40..95).contains(&came.len()), "{} came", came.len());
}

#[test]
fn what_was_said_before_a_goodbye_still_arrives() {
    let (mut server, mut client) = pair(Weather {
        delay_seconds: 0.01,
        loss: 0.2,
    });
    let peer = connect(&mut server, &mut client);
    let said = vec![5; 40_000];
    server
        .send(peer, Delivery::ReliableOrdered, said.clone())
        .unwrap();
    server.disconnect(peer);
    assert!(server.peers().is_empty());
    let (_, at_client) = until(&mut server, &mut client, |_, b| {
        b.iter()
            .any(|event| matches!(event, NetEvent::Message { .. }))
    });
    assert!(matches!(&at_client[0], NetEvent::Message { bytes, .. } if *bytes == said));
}

#[test]
fn a_client_that_is_dropped_is_gone_at_once_and_a_server_that_is_not_there_is_told_of() {
    let (mut server, mut client) = pair(Weather::CLEAR);
    let peer = connect(&mut server, &mut client);
    drop(client);
    let began = Instant::now();
    let mut gone = false;
    while !gone && began.elapsed() < Duration::from_secs(2) {
        gone = server
            .poll()
            .iter()
            .any(|event| matches!(event, NetEvent::Disconnected(who, _) if *who == peer));
    }
    assert!(gone);

    let address = server.address().unwrap();
    drop(server);
    let mut client = UdpClient::connect(&address, Weather::CLEAR).unwrap();
    let began = Instant::now();
    let mut told = Vec::new();
    while told.is_empty() && began.elapsed() < SOON {
        told = client.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        matches!(&told[..], [NetEvent::Disconnected(SERVER, why)] if why.contains("not answer"))
    );
}

#[test]
fn a_stranger_is_let_in_only_with_the_cookie_sent_to_its_address() {
    let mut server = UdpServer::listen("127.0.0.1:0", Weather::CLEAR).unwrap();
    let to = server.address().unwrap();
    let stranger = UdpSocket::bind("127.0.0.1:0").unwrap();
    stranger
        .set_read_timeout(Some(SOON))
        .unwrap();
    // Guesses, scraps and a datagram of an unknown connection.
    for datagram in [
        greeting(PROOF, &[1, 2]),
        greeting(HELLO, &[1])[..20].to_vec(),
        vec![CARRIES; 60],
        vec![],
        vec![BYE],
    ] {
        stranger.send_to(&datagram, &to).unwrap();
    }
    std::thread::sleep(Duration::from_millis(50));
    assert!(server.poll().is_empty() && server.peers().is_empty());

    // The answer to a hello is no longer than the hello, and lets it in.
    stranger.send_to(&greeting(HELLO, &[1]), &to).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert!(server.poll().is_empty() && server.peers().is_empty());
    let mut answer = [0; 2_000];
    let length = stranger.recv(&mut answer).unwrap();
    assert!(length <= HELLO_BYTES);
    let cookie = number_in(&answer[..length], 1).unwrap();
    let proof = greeting(PROOF, &[1, cookie]);
    stranger.send_to(&proof, &to).unwrap();
    let began = Instant::now();
    let mut told = Vec::new();
    while told.is_empty() && began.elapsed() < SOON {
        std::thread::sleep(Duration::from_millis(5));
        told = server.poll();
    }
    assert_eq!(told, [NetEvent::Connected(PeerId(1))]);

    // The same cookie is no use from anywhere else.
    let other = UdpSocket::bind("127.0.0.1:0").unwrap();
    other.send_to(&proof, &to).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert!(server.poll().is_empty());
}

#[test]
fn garbage_on_a_connection_ends_it_and_nothing_else() {
    let mut now_s = 0.0;
    let (mut a, mut b) = (Link::new(9, 0.0), Link::new(9, 0.0));
    let mut arrived = Vec::new();
    a.queue(b"hello");
    let good = a.outgoing(now_s).remove(0);
    // Every cut and every changed byte is refused, passed over, or read as
    // something else; none of it stops the program.
    for cut in 0..good.len() {
        let _ = Link::new(9, 0.0).incoming(&good[..cut], now_s, &mut Vec::new());
        for value in [0, 1, 2, 3, 0x7F, 0xFF] {
            let mut bad = good.clone();
            bad[cut] = value;
            let _ = Link::new(9, 0.0).incoming(&bad, now_s, &mut Vec::new());
        }
    }
    b.incoming(&good, now_s, &mut arrived).unwrap();
    assert_eq!(arrived.len(), 1);
    // The same datagram again changes nothing.
    b.incoming(&good, now_s, &mut arrived).unwrap();
    assert_eq!(arrived.len(), 1);
    now_s += 0.02;
    let answer = b.outgoing(now_s).remove(0);
    assert!(!a.is_settled());
    a.incoming(&answer, now_s, &mut Vec::new()).unwrap();
    assert!(a.is_settled());
}

#[test]
fn a_large_message_crosses_a_lossy_link_in_good_time() {
    // Played out without sockets or waiting: 50 ms each way, 5% lost, both
    // ends at 60 ticks a second.
    let (mut a, mut b) = (Link::new(1, 0.0), Link::new(1, 0.0));
    let message: Vec<u8> = (0..500_000_usize).map(|n| (n % 251) as u8).collect();
    a.queue(&message);
    let mut there: VecDequeOf = Default::default();
    let mut back: VecDequeOf = Default::default();
    let mut arrived = Vec::new();
    let mut count = 0_u32;
    let mut now_s = 0.0;
    while arrived.is_empty() && now_s < 60.0 {
        now_s += 1.0 / 60.0;
        let mut send = |road: &mut VecDequeOf, datagrams: Vec<Vec<u8>>| {
            for datagram in datagrams {
                assert!(datagram.len() <= DATAGRAM_BYTES);
                count += 1;
                if !count.is_multiple_of(20) {
                    road.push_back((now_s + 0.05, datagram));
                }
            }
        };
        while there.front().is_some_and(|(due_s, _)| *due_s <= now_s) {
            let (_, datagram) = there.pop_front().unwrap();
            let answer = b.incoming(&datagram, now_s, &mut arrived).unwrap();
            send(&mut back, answer.into_iter().collect());
        }
        while back.front().is_some_and(|(due_s, _)| *due_s <= now_s) {
            let (_, datagram) = back.pop_front().unwrap();
            let answer = a.incoming(&datagram, now_s, &mut Vec::new()).unwrap();
            send(&mut there, answer.into_iter().collect());
        }
        send(&mut there, a.outgoing(now_s));
        send(&mut back, b.outgoing(now_s));
    }
    assert!(arrived[0].bytes == message);
    assert!(now_s < 8.0, "it took {now_s:.1} s");
}

type VecDequeOf = std::collections::VecDeque<(f64, Vec<u8>)>;
