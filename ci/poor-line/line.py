"""A poor network line between two network namespaces of this machine.

    line.py NEAR FAR CONTROL

NEAR and FAR are namespaces that exist already ("-" for the machine's own). Each is given
one end of the line: 10.77.0.1 in NEAR and 10.77.0.2 in FAR. Whole packets are carried, so
TCP, QUIC and plain datagrams all meet the line as they would a real one. Needs root.

CONTROL is a file that is read again whenever it changes, of words such as

    delay=80 jitter=40 loss=3 burst=2 rate=1000 queue=300 reorder=0 cut=0

delay, jitter: milliseconds each way, jitter being the most that is added at random
loss: percent of packets lost; burst: how many go together on average
rate: kilobits a second each way, 0 for no limit; queue: milliseconds of it that may wait
reorder: 1 lets packets overtake each other; cut: 1 carries nothing
down.X=... sets X for what goes from NEAR to FAR alone, up.X=... for the other way.
Prints each second what went over it, as JSON.
"""
import ctypes, fcntl, heapq, json, os, random, select, struct, subprocess, sys, time

libc = ctypes.CDLL(None, use_errno=True)
DEFAULT = dict(delay=0.0, jitter=0.0, loss=0.0, burst=1.0, rate=0.0, queue=300.0, reorder=0.0, cut=0.0)
MTU = 1400


def tun(name, namespace, address):
    """Opens one end in a namespace; the descriptor keeps working outside it."""
    own = os.open("/proc/self/ns/net", os.O_RDONLY)
    if namespace != "-":
        there = os.open(f"/var/run/netns/{namespace}", os.O_RDONLY)
        if libc.setns(there, 0):
            raise OSError(ctypes.get_errno(), "setns")
    fd = os.open("/dev/net/tun", os.O_RDWR | os.O_NONBLOCK)
    fcntl.ioctl(fd, 0x400454CA, struct.pack("16sH22x", name.encode(), 0x0001 | 0x1000))
    for command in (f"addr add {address}/24 dev {name}", f"link set {name} mtu {MTU} txqueuelen 2000 up"):
        subprocess.run(["ip", *command.split()], check=True)
    libc.setns(own, 0)
    return fd


class Way:
    def __init__(self, name, seed):
        self.name, self.random = name, random.Random(seed)
        self.free = self.last = 0.0
        self.losing = False
        self.at = dict(DEFAULT)
        self.count = dict(packets=0, bytes=0, lost=0, full=0, waited_ms=0.0)

    def lose(self):
        share, burst = self.at["loss"] / 100, max(self.at["burst"], 1.0)
        if share <= 0:
            return False
        if share >= 1:
            return True
        # Two states, so that losses come in runs of `burst` and make up `share` in all.
        if self.losing:
            self.losing = self.random.random() > 1 / burst
        else:
            self.losing = self.random.random() < share / (1 - share) / burst
        return self.losing

    def due(self, now, size):
        """When a packet comes out at the other end, or None."""
        if self.at["cut"] or self.lose():
            self.count["lost"] += 1
            return None
        start = max(now, self.free)
        if self.at["rate"] > 0:
            if (start - now) * 1000 > self.at["queue"]:
                self.count["full"] += 1
                return None
            self.free = start + size * 8 / (self.at["rate"] * 1000)
            start = self.free
        self.count["waited_ms"] = max(self.count["waited_ms"], (start - now) * 1000)
        due = start + (self.at["delay"] + self.random.random() * self.at["jitter"]) / 1000
        if not self.at["reorder"]:
            due = self.last = max(due, self.last)
        self.count["packets"] += 1
        self.count["bytes"] += size
        return due


def read_control(path, ways):
    try:
        words = open(path).read().split()
    except OSError:
        return
    fresh = {way.name: dict(DEFAULT) for way in ways}
    for word in words:
        key, _, value = word.partition("=")
        way, _, own = key.rpartition(".")
        for name in [way] if way else list(fresh):
            if own in DEFAULT and name in fresh:
                fresh[name][own] = float(value)
    for way in ways:
        way.at = fresh[way.name]


def main():
    near, far, control = sys.argv[1:4]
    ends = [tun("line0", near, "10.77.0.1"), tun("line1", far, "10.77.0.2")]
    ways = {ends[0]: Way("down", 1), ends[1]: Way("up", 2)}
    other = {ends[0]: ends[1], ends[1]: ends[0]}
    held, number, stamp, told = [], 0, None, time.monotonic()
    print(json.dumps({"ready": True}), flush=True)
    while True:
        now = time.monotonic()
        try:
            changed = os.stat(control).st_mtime_ns
        except OSError:
            changed = None
        if changed != stamp:
            stamp = changed
            read_control(control, ways.values())
        if now - told >= 1:
            told = now
            line = {"t": round(time.time(), 1)}
            for way in ways.values():
                line[way.name] = {k: round(v) for k, v in way.count.items()}
                way.count = dict.fromkeys(way.count, 0)
            print(json.dumps(line), flush=True)
        while held and held[0][0] <= now:
            _, _, out, packet = heapq.heappop(held)
            try:
                os.write(out, packet)
            except OSError:
                pass
        wait = min(held[0][0] - now if held else 0.05, 0.05)
        ready, _, _ = select.select(ends, [], [], max(wait, 0))
        now = time.monotonic()
        for end in ready:
            for _ in range(64):
                try:
                    packet = os.read(end, 65536)
                except OSError:
                    break
                if packet[0] >> 4 != 4:
                    continue
                due = ways[end].due(now, len(packet))
                if due is not None:
                    number += 1
                    heapq.heappush(held, (due, number, other[end], packet))


main()
