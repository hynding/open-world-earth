//! Reaching the servers on a list without holding the window up.

use earth_composition::{NetPort, Reach, Reached};
use earth_net_tungstenite::WsClient;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Makes each connection on a thread of its own: finding and calling a
/// server that is not there can take seconds.
pub(crate) fn reach(delay_seconds: f64) -> Reach {
    let mut under_way: BTreeMap<String, Receiver<Result<WsClient, String>>> = BTreeMap::new();
    Box::new(move |address| {
        let answer = under_way.entry(address.to_owned()).or_insert_with(|| {
            let (done, answer) = channel();
            let address = address.to_owned();
            std::thread::spawn(move || {
                let _ = done.send(WsClient::connect(&address, delay_seconds));
            });
            answer
        });
        let reached = match answer.try_recv() {
            Err(TryRecvError::Empty) => return Reached::Waiting,
            Ok(Ok(net)) => Reached::Here(Box::new(net) as Box<dyn NetPort>),
            Ok(Err(why)) => Reached::Down(why),
            Err(TryRecvError::Disconnected) => Reached::Down("no answer".to_owned()),
        };
        under_way.remove(address);
        reached
    })
}
