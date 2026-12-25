//! One connection's bookkeeping: what to put in each datagram, what has
//! arrived, and what must be sent again.
//!
//! Nothing here touches a socket or a clock. Bytes come in and go out as
//! values and the time is passed in, so that a poor link can be played out
//! exactly in a test.
//!
//! A datagram is a header and then pieces of messages, one after another.
//! The header numbers the datagram and says which of the other end's last 64
//! have arrived. A piece of a reliable message is sent again, in a new
//! datagram, once the one that carried it is known to be lost; a piece of
//! an unreliable one never is.

use std::collections::{BTreeMap, VecDeque};

/// The most bytes in one datagram: what passes any ordinary path whole.
pub(crate) const DATAGRAM_BYTES: usize = 1_200;
/// The largest message carried, in bytes.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
/// The bytes before the pieces: the kind, the token, the number, the newest
/// heard and the 64 before it.
const HEADER_BYTES: usize = 1 + 8 + 4 + 4 + 8;
/// The first byte of a datagram that carries pieces.
pub(crate) const CARRIES: u8 = 4;
/// The first byte of a piece of a reliable message; the second value is for
/// the last piece of one.
const RELIABLE: u8 = 1;
const RELIABLE_LAST: u8 = 2;
/// The first byte of a piece of an unreliable message.
const UNRELIABLE: u8 = 3;
/// The bytes a reliable piece has before its contents: kind, number, length.
const RELIABLE_HEAD: usize = 1 + 4 + 2;
/// The same for an unreliable one: kind, message, place, count, length.
const UNRELIABLE_HEAD: usize = 1 + 4 + 2 + 2 + 2;
/// How many reliable pieces past the next one wanted are kept.
const KEEPS_AHEAD: u32 = 2_048;
/// How many unreliable messages may be waiting for their other pieces.
const HALF_HEARD: usize = 8;
/// An answer is sent at the latest after this many datagrams: the header has
/// room to name 65.
const ANSWERS_EVERY: u32 = 32;
/// A datagram counts as lost once this many after it have arrived.
const PASSED_BY: u32 = 3;
/// The first guess at the time there and back, in seconds.
const FIRST_ROUND_S: f64 = 0.1;
/// The least time to wait for an answer before sending again, in seconds:
/// long enough for the other end to have had a tick to answer in.
const LEAST_WAIT_S: f64 = 0.08;
/// The most pieces of reliable messages under way, in bytes: at first, at
/// least and at most.
const FIRST_WINDOW: f64 = 96.0 * 1024.0;
const LEAST_WINDOW: f64 = 8.0 * 1024.0;
const MOST_WINDOW: f64 = 1024.0 * 1024.0;
/// The share of the window kept when datagrams are lost.
const LOSS_KEEPS: f64 = 0.7;
/// Something is sent at least this often, in seconds.
const SPEAKS_EVERY_S: f64 = 1.0;

/// A message that has come in whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arrived {
    pub(crate) reliable: bool,
    pub(crate) bytes: Vec<u8>,
}

/// The other end does not keep to the format, or asks for too much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Garbled;

/// A piece of a reliable message on its way.
struct Piece {
    last: bool,
    bytes: Vec<u8>,
}

/// A datagram not yet answered for.
struct Under {
    sent_s: f64,
    pieces: Vec<u32>,
    bytes: usize,
}

/// An unreliable message some of whose pieces have come.
struct Half {
    pieces: Vec<Option<Vec<u8>>>,
}

/// One end of a connection.
pub(crate) struct Link {
    token: u64,
    // Sending.
    next_datagram: u32,
    next_piece: u32,
    next_message: u32,
    /// Every reliable piece not yet known to have arrived.
    pieces: BTreeMap<u32, Piece>,
    /// Those of them to send, soonest first.
    waiting: VecDeque<u32>,
    under_way: BTreeMap<u32, Under>,
    window: f64,
    flying: usize,
    /// Datagrams sent before this one say nothing new about the window.
    eased_at: u32,
    round_s: f64,
    wobble_s: f64,
    spoke_s: f64,
    // Receiving.
    newest: u32,
    heard: u64,
    unanswered: u32,
    wanted: u32,
    early: BTreeMap<u32, Piece>,
    building: Vec<u8>,
    halves: BTreeMap<u32, Half>,
    heard_s: f64,
}

/// Reads numbers off the front of some bytes.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Garbled> {
        let (front, rest) = self.0.split_at_checked(count).ok_or(Garbled)?;
        self.0 = rest;
        Ok(front)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Garbled> {
        self.take(N)?.try_into().map_err(|_| Garbled)
    }

    fn u8(&mut self) -> Result<u8, Garbled> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16, Garbled> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Result<u32, Garbled> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, Garbled> {
        self.array().map(u64::from_le_bytes)
    }
}

impl Link {
    /// A connection just made, known at both ends by `token`.
    pub(crate) fn new(token: u64, now_s: f64) -> Self {
        Self {
            token,
            next_datagram: 1,
            next_piece: 0,
            next_message: 0,
            pieces: BTreeMap::new(),
            waiting: VecDeque::new(),
            under_way: BTreeMap::new(),
            window: FIRST_WINDOW,
            flying: 0,
            eased_at: 0,
            round_s: FIRST_ROUND_S,
            wobble_s: FIRST_ROUND_S * 0.5,
            spoke_s: now_s,
            newest: 0,
            heard: 0,
            unanswered: 0,
            wanted: 0,
            early: BTreeMap::new(),
            building: Vec::new(),
            halves: BTreeMap::new(),
            heard_s: now_s,
        }
    }

    pub(crate) fn token(&self) -> u64 {
        self.token
    }

    /// When the other end was last heard, in seconds.
    pub(crate) fn heard_s(&self) -> f64 {
        self.heard_s
    }

    /// How many pieces of reliable messages have been taken to be sent.
    pub(crate) fn pieces_sent(&self) -> u32 {
        self.next_piece
    }

    /// Whether the first `count` pieces of the other end's reliable
    /// messages have all arrived.
    pub(crate) fn has_all(&self, count: u32) -> bool {
        self.wanted >= count
    }

    /// Whether every reliable message has arrived at the other end.
    pub(crate) fn is_settled(&self) -> bool {
        self.pieces.is_empty()
    }

    fn header(&mut self, now_s: f64) -> (u32, Vec<u8>) {
        let number = self.next_datagram;
        self.next_datagram += 1;
        self.unanswered = 0;
        self.spoke_s = now_s;
        let mut out = Vec::with_capacity(DATAGRAM_BYTES);
        out.push(CARRIES);
        out.extend_from_slice(&self.token.to_le_bytes());
        out.extend_from_slice(&number.to_le_bytes());
        out.extend_from_slice(&self.newest.to_le_bytes());
        out.extend_from_slice(&self.heard.to_le_bytes());
        (number, out)
    }

    /// A datagram with nothing in it: the other end is there.
    pub(crate) fn hail(&mut self, now_s: f64) -> Vec<u8> {
        self.header(now_s).1
    }

    /// Takes a message to be delivered once and in order. It goes out with
    /// the next [`Link::outgoing`].
    pub(crate) fn queue(&mut self, message: &[u8]) {
        let room = DATAGRAM_BYTES - HEADER_BYTES - RELIABLE_HEAD;
        let count = message.len().div_ceil(room).max(1);
        for place in 0..count {
            let from = place * room;
            let to = (from + room).min(message.len());
            self.pieces.insert(
                self.next_piece,
                Piece {
                    last: place + 1 == count,
                    bytes: message.get(from..to).unwrap_or_default().to_vec(),
                },
            );
            self.waiting.push_back(self.next_piece);
            self.next_piece += 1;
        }
    }

    /// The datagrams that carry a message which may be lost.
    pub(crate) fn once(&mut self, message: &[u8], now_s: f64) -> Vec<Vec<u8>> {
        let room = DATAGRAM_BYTES - HEADER_BYTES - UNRELIABLE_HEAD;
        let count = message.len().div_ceil(room).max(1);
        let number = self.next_message;
        self.next_message = self.next_message.wrapping_add(1);
        (0..count)
            .map(|place| {
                let from = place * room;
                let to = (from + room).min(message.len());
                let part = message.get(from..to).unwrap_or_default();
                let (_, mut out) = self.header(now_s);
                out.push(UNRELIABLE);
                out.extend_from_slice(&number.to_le_bytes());
                out.extend_from_slice(&(place as u16).to_le_bytes());
                out.extend_from_slice(&(count as u16).to_le_bytes());
                out.extend_from_slice(&(part.len() as u16).to_le_bytes());
                out.extend_from_slice(part);
                out
            })
            .collect()
    }

    /// The datagrams to send now: reliable pieces as far as the window
    /// allows, and an answer or a sign of life where one is due.
    pub(crate) fn outgoing(&mut self, now_s: f64) -> Vec<Vec<u8>> {
        self.find_overdue(now_s);
        let mut datagrams = Vec::new();
        while !self.waiting.is_empty() && (self.flying as f64) < self.window {
            let (number, mut out) = self.header(now_s);
            let mut carried = Vec::new();
            while let Some(next) = self.waiting.front().copied() {
                let Some(piece) = self.pieces.get(&next) else {
                    // It arrived after all.
                    self.waiting.pop_front();
                    continue;
                };
                if out.len() + RELIABLE_HEAD + piece.bytes.len() > DATAGRAM_BYTES {
                    break;
                }
                out.push(if piece.last { RELIABLE_LAST } else { RELIABLE });
                out.extend_from_slice(&next.to_le_bytes());
                out.extend_from_slice(&(piece.bytes.len() as u16).to_le_bytes());
                out.extend_from_slice(&piece.bytes);
                carried.push(next);
                self.waiting.pop_front();
            }
            self.flying += out.len();
            self.under_way.insert(
                number,
                Under {
                    sent_s: now_s,
                    pieces: carried,
                    bytes: out.len(),
                },
            );
            datagrams.push(out);
        }
        if datagrams.is_empty() && (self.unanswered > 0 || now_s - self.spoke_s > SPEAKS_EVERY_S) {
            datagrams.push(self.header(now_s).1);
        }
        datagrams
    }

    /// Takes in one datagram. Whatever has come in whole is added to
    /// `arrived`; the answer is a datagram that is due at once, if any.
    pub(crate) fn incoming(
        &mut self,
        datagram: &[u8],
        now_s: f64,
        arrived: &mut Vec<Arrived>,
    ) -> Result<Option<Vec<u8>>, Garbled> {
        let mut reader = Reader(datagram);
        if reader.u8()? != CARRIES || reader.u64()? != self.token {
            // Someone else's, or left over from another connection.
            return Ok(None);
        }
        let number = reader.u32()?;
        let (newest, heard) = (reader.u32()?, reader.u64()?);
        if number == 0 || self.has_heard(number) {
            return Ok(None);
        }
        // A piece too far ahead cannot be kept, so the datagram is not
        // answered for and will be sent again.
        let pieces = reader.0;
        if Self::furthest(pieces)?
            .is_some_and(|piece| piece >= self.wanted.saturating_add(KEEPS_AHEAD))
        {
            return Ok(None);
        }
        self.heard_s = now_s;
        if number > self.newest {
            let by = number - self.newest;
            // The one that was newest moves into the 64 before.
            self.heard = match by {
                1..=63 => (self.heard << by) | (u64::from(self.newest > 0) << (by - 1)),
                64 => u64::from(self.newest > 0) << 63,
                _ => 0,
            };
            self.newest = number;
        } else {
            self.heard |= 1 << (self.newest - number - 1);
        }
        self.answered(newest, heard, now_s);
        self.take_pieces(pieces, arrived)?;
        // A bare answer needs no answer of its own.
        if !pieces.is_empty() {
            self.unanswered += 1;
        }
        Ok((self.unanswered >= ANSWERS_EVERY).then(|| self.header(now_s).1))
    }

    /// Whether a datagram has come before, or is too old to tell.
    fn has_heard(&self, number: u32) -> bool {
        match self.newest.checked_sub(number) {
            None => false,
            Some(0) => true,
            Some(back) if back <= 64 => self.heard & (1 << (back - 1)) != 0,
            Some(_) => true,
        }
    }

    /// The highest number of the reliable pieces in a datagram.
    fn furthest(pieces: &[u8]) -> Result<Option<u32>, Garbled> {
        let mut reader = Reader(pieces);
        let mut furthest = None;
        while !reader.0.is_empty() {
            match reader.u8()? {
                RELIABLE | RELIABLE_LAST => furthest = furthest.max(Some(reader.u32()?)),
                UNRELIABLE => {
                    reader.take(UNRELIABLE_HEAD - 1 - 2)?;
                }
                _ => return Err(Garbled),
            }
            let length = reader.u16()?;
            reader.take(usize::from(length))?;
        }
        Ok(furthest)
    }

    fn take_pieces(&mut self, pieces: &[u8], arrived: &mut Vec<Arrived>) -> Result<(), Garbled> {
        let mut reader = Reader(pieces);
        while !reader.0.is_empty() {
            let kind = reader.u8()?;
            let number = reader.u32()?;
            if kind == UNRELIABLE {
                let (place, count) = (reader.u16()?, reader.u16()?);
                let length = reader.u16()?;
                let bytes = reader.take(usize::from(length))?;
                self.take_half(number, place, count, bytes, arrived)?;
                continue;
            }
            let length = reader.u16()?;
            let bytes = reader.take(usize::from(length))?.to_vec();
            if number >= self.wanted {
                self.early.entry(number).or_insert(Piece {
                    last: kind == RELIABLE_LAST,
                    bytes,
                });
            }
        }
        while let Some(piece) = self.early.remove(&self.wanted) {
            self.wanted += 1;
            self.building.extend_from_slice(&piece.bytes);
            if self.building.len() > MAX_MESSAGE_BYTES {
                return Err(Garbled);
            }
            if piece.last {
                arrived.push(Arrived {
                    reliable: true,
                    bytes: std::mem::take(&mut self.building),
                });
            }
        }
        Ok(())
    }

    fn take_half(
        &mut self,
        message: u32,
        place: u16,
        count: u16,
        bytes: &[u8],
        arrived: &mut Vec<Arrived>,
    ) -> Result<(), Garbled> {
        let room = DATAGRAM_BYTES - HEADER_BYTES - UNRELIABLE_HEAD;
        if place >= count || usize::from(count) > MAX_MESSAGE_BYTES.div_ceil(room) {
            return Err(Garbled);
        }
        if count == 1 {
            arrived.push(Arrived {
                reliable: false,
                bytes: bytes.to_vec(),
            });
            return Ok(());
        }
        let half = self.halves.entry(message).or_insert_with(|| Half {
            pieces: vec![None; usize::from(count)],
        });
        let slot = half.pieces.get_mut(usize::from(place)).ok_or(Garbled)?;
        *slot = Some(bytes.to_vec());
        if half.pieces.iter().all(Option::is_some)
            && let Some(whole) = self.halves.remove(&message)
        {
            arrived.push(Arrived {
                reliable: false,
                bytes: whole.pieces.into_iter().flatten().flatten().collect(),
            });
        }
        while self.halves.len() > HALF_HEARD {
            self.halves.pop_first();
        }
        Ok(())
    }

    /// Takes in what the other end says it has heard.
    fn answered(&mut self, newest: u32, heard: u64, now_s: f64) {
        if newest == 0 || newest >= self.next_datagram {
            return;
        }
        if let Some(under) = self.under_way.get(&newest) {
            let took_s = (now_s - under.sent_s).max(0.0);
            self.wobble_s += ((took_s - self.round_s).abs() - self.wobble_s) * 0.25;
            self.round_s += (took_s - self.round_s) * 0.125;
        }
        let named = std::iter::once(newest).chain(
            (0..64)
                .filter(|bit| heard & (1 << bit) != 0)
                .filter_map(|bit| newest.checked_sub(bit + 1)),
        );
        for number in named {
            let Some(under) = self.under_way.remove(&number) else {
                continue;
            };
            self.flying = self.flying.saturating_sub(under.bytes);
            self.window = (self.window
                + (DATAGRAM_BYTES * under.bytes) as f64 / self.window.max(1.0))
            .min(MOST_WINDOW);
            for piece in under.pieces {
                self.pieces.remove(&piece);
            }
        }
        // What was passed by is taken for lost.
        let lost: Vec<u32> = self
            .under_way
            .range(..newest.saturating_sub(PASSED_BY - 1))
            .map(|(number, _)| *number)
            .collect();
        self.lose(&lost);
    }

    fn find_overdue(&mut self, now_s: f64) {
        let wait_s = (self.round_s + 4.0 * self.wobble_s).max(LEAST_WAIT_S);
        let lost: Vec<u32> = self
            .under_way
            .iter()
            .filter(|(_, under)| now_s - under.sent_s > wait_s)
            .map(|(number, _)| *number)
            .collect();
        if !lost.is_empty() && now_s - self.heard_s > wait_s {
            // Nothing at all comes back: ask less of the link each time.
            self.wobble_s = (self.wobble_s * 1.5).min(1.0);
        }
        self.lose(&lost);
    }

    /// Puts what some lost datagrams carried back in front of the queue.
    fn lose(&mut self, lost: &[u32]) {
        for number in lost.iter().rev() {
            let Some(under) = self.under_way.remove(number) else {
                continue;
            };
            self.flying = self.flying.saturating_sub(under.bytes);
            for piece in under.pieces.iter().rev() {
                if self.pieces.contains_key(piece) {
                    self.waiting.push_front(*piece);
                }
            }
            // One easing for each round, however many went astray in it.
            if *number >= self.eased_at {
                self.eased_at = self.next_datagram;
                self.window = (self.window * LOSS_KEEPS).max(LEAST_WINDOW);
            }
        }
    }
}
