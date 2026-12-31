// A connection to a session's server over the browser's WebTransport.
//
// It follows earth-net-webtransport: one two-way stream, opened here, whose
// first byte is the version, carries reliable messages, each after its
// length as four bytes, least first. An unreliable message is a datagram, or
// a one-way stream of its own when it is too large for one.

const VERSION = 1;
const MAX_MESSAGE_BYTES = 1024 * 1024;
// How long the server has to answer, in milliseconds.
const CONNECT_MS = 8000;
// How long a large unreliable message may take before it is given up, in
// milliseconds.
const STALE_MS = 1000;
// The most large unreliable messages under way at once.
const MAX_LARGE_OUT = 16;

/** Whether this browser has WebTransport. */
export function webTransportIsHere() {
  return typeof WebTransport === "function";
}

/** Everything a stream brings, or null if it is more than a message may be. */
async function readWhole(stream) {
  const reader = stream.getReader();
  const pieces = [];
  let length = 0;
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    length += value.length;
    if (length > MAX_MESSAGE_BYTES) {
      reader.cancel().catch(() => {});
      return null;
    }
    pieces.push(value);
  }
  const whole = new Uint8Array(length);
  let at = 0;
  for (const piece of pieces) {
    whole.set(piece, at);
    at += piece.length;
  }
  return whole;
}

// How many datagrams may wait to go out, and how long each may, in milliseconds,
// before they are thrown away: what they say is then old.
const MAX_DATAGRAMS_WAITING = 32;
const DATAGRAM_AGE_MS = 300;

export class TransportSession {
  /**
   * Starts connecting. `hash` is the SHA-256 of the one certificate to take,
   * or undefined to have the browser judge the server by its name.
   */
  constructor(url, hash, opened, arrived, closed) {
    this.over = false;
    this.largeOut = 0;
    this.datagramsWaiting = 0;
    this.arrived = arrived;
    this.closed = closed;
    const options = { congestionControl: "low-latency" };
    if (hash) {
      options.serverCertificateHashes = [{ algorithm: "sha-256", value: hash }];
    }
    this.transport = new WebTransport(url, options);
    this.transport.closed.then(
      (how) => this.end(how.reason || "closed by peer"),
      (problem) => this.end(`connection lost: ${problem}`),
    );
    this.timer = setTimeout(
      () => this.end("the server did not answer in time"),
      CONNECT_MS,
    );
    this.start(opened).catch((problem) =>
      this.end(`cannot reach the server at ${url}: ${problem}`),
    );
  }

  async start(opened) {
    await this.transport.ready;
    const datagrams = this.transport.datagrams;
    // Newer browsers make the writer on request; older ones have one ready.
    const out = datagrams.createWritable
      ? datagrams.createWritable()
      : datagrams.writable;
    this.datagramsOut = out.getWriter();
    try {
      // The writable has it in newer browsers, all datagrams in older ones.
      (("outgoingMaxAge" in out) ? out : datagrams).outgoingMaxAge = DATAGRAM_AGE_MS;
    } catch {
      // They then wait as long as the browser likes.
    }
    const stream = await this.transport.createBidirectionalStream();
    this.reliableOut = stream.writable.getWriter();
    await this.reliableOut.write(new Uint8Array([VERSION]));
    if (this.over) return;
    clearTimeout(this.timer);
    opened();
    this.readReliable(stream.readable).then(
      (why) => this.end(why),
      (problem) => this.end(`connection lost: ${problem}`),
    );
    // These end when the session does, which is told by the others.
    this.readDatagrams(datagrams.readable).catch(() => {});
    this.readLarge().catch(() => {});
  }

  deliver(bytes, reliable) {
    if (!this.over) this.arrived(bytes, reliable);
  }

  async readReliable(readable) {
    const reader = readable.getReader();
    // What has come and is not yet a whole message: pieces, and their length.
    let pieces = [];
    let held = 0;
    const take = (count) => {
      const taken = new Uint8Array(count);
      let at = 0;
      while (at < count) {
        const piece = pieces[0];
        const part = piece.subarray(0, count - at);
        taken.set(part, at);
        at += part.length;
        if (part.length === piece.length) pieces.shift();
        else pieces[0] = piece.subarray(part.length);
      }
      held -= count;
      return taken;
    };
    let wanted = null;
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return "closed by peer";
      if (value.length === 0) continue;
      pieces.push(value);
      held += value.length;
      for (;;) {
        if (wanted === null) {
          if (held < 4) break;
          const length = take(4);
          wanted = new DataView(length.buffer).getUint32(0, true);
          if (wanted > MAX_MESSAGE_BYTES) {
            return `the server began a message of ${wanted} bytes`;
          }
        }
        if (held < wanted) break;
        this.deliver(take(wanted), true);
        wanted = null;
      }
    }
  }

  async readDatagrams(readable) {
    const reader = readable.getReader();
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return;
      this.deliver(value, false);
    }
  }

  async readLarge() {
    const streams = this.transport.incomingUnidirectionalStreams.getReader();
    for (;;) {
      const { value, done } = await streams.read();
      if (done) return;
      readWhole(value).then(
        (bytes) => bytes && this.deliver(bytes, false),
        // Given up by the server.
        () => {},
      );
    }
  }

  /** Sends one message. The bytes are the caller's, so they are copied. */
  send(bytes, reliable) {
    if (this.over || !this.reliableOut) return;
    if (reliable) {
      const framed = new Uint8Array(4 + bytes.length);
      new DataView(framed.buffer).setUint32(0, bytes.length, true);
      framed.set(bytes, 4);
      // A connection that has ended is told of once, by `end`.
      this.reliableOut.write(framed).catch(() => {});
    } else if (bytes.length <= this.transport.datagrams.maxDatagramSize) {
      if (this.datagramsWaiting >= MAX_DATAGRAMS_WAITING) return;
      this.datagramsWaiting += 1;
      this.datagramsOut
        .write(bytes.slice())
        .catch(() => {})
        .finally(() => (this.datagramsWaiting -= 1));
    } else if (this.largeOut < MAX_LARGE_OUT) {
      this.largeOut += 1;
      this.sendLarge(bytes.slice())
        .catch(() => {})
        .finally(() => (this.largeOut -= 1));
    }
  }

  async sendLarge(bytes) {
    const stream = await this.transport.createUnidirectionalStream();
    const writer = stream.getWriter();
    const stale = setTimeout(() => writer.abort().catch(() => {}), STALE_MS);
    try {
      await writer.write(bytes);
      await writer.close();
    } finally {
      clearTimeout(stale);
    }
  }

  /** Tells once that the session is over, and why. */
  end(why) {
    if (this.over) return;
    this.over = true;
    clearTimeout(this.timer);
    this.shut();
    this.closed(why);
  }

  /** Closes the session from this end. Nothing is reported after it. */
  close() {
    if (this.over) return;
    this.over = true;
    clearTimeout(this.timer);
    // What was said last still goes, and the server then sees the end.
    if (this.reliableOut) {
      this.reliableOut.close().then(
        () => this.shut(),
        () => this.shut(),
      );
    } else {
      this.shut();
    }
  }

  shut() {
    try {
      this.transport.close();
    } catch {
      // It never opened, or has closed already.
    }
  }
}
