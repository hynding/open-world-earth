#!/usr/bin/env bash
# Two players on the far end of a poor line walk and talk with a real server, and what the
# listening one's client says of the line is printed: how late others are shown, how evenly, and how
# much of the speech was made up. Nothing leaves this machine.
#
#   sudo ci/poor-line/play.sh WAY "LINE" [SECONDS] ["SECOND:LINE" ...]
#
# WAY is udp, ws or https. LINE is as line.py takes it, such as "delay=40 jitter=80 loss=6 burst=3".
# Each "SECOND:LINE" changes the line that long after the players set out: "20:cut=1" cuts it.
# Needs Linux, root (for a network of its own), the tileset and debug builds of client and server.
set -euo pipefail
cd "$(dirname "$0")/../.."
way="${1:?udp, ws or https}" line="${2-}" seconds="${3:-45}"
shift $(( $# < 3 ? $# : 3 ))
work="$(mktemp -d)" far="poor-$$"
control="$work/line"
started=()
stop() {
    kill "${started[@]}" 2>/dev/null || true
    wait 2>/dev/null || true
    ip netns del "$far" 2>/dev/null || true
}
trap stop EXIT
ip netns add "$far"
ip netns exec "$far" ip link set lo up
echo "" > "$control"
python3 ci/poor-line/line.py - "$far" "$control" > "$work/line.log" &
started+=($!)
until grep -q ready "$work/line.log"; do sleep 0.1; done
encrypt=()
if [ "$way" = https ]; then encrypt=(--encrypt); fi
mkfifo "$work/console"
target/debug/earth-server --tiles data/tiles --listen 10.77.0.1:7900 --play street \
    --rule time.fixed_hour=14 "${encrypt[@]}" < "$work/console" > "$work/server.log" 2>&1 &
started+=($!)
exec 9> "$work/console"
until grep -q 'listening on' "$work/server.log"; do sleep 0.1; done
address="$(grep -o "$way://10[^,; ]*" "$work/server.log" | head -n 1)"
echo "$line" > "$control"
join() {
    ip netns exec "$far" target/debug/earth-client --tiles data/tiles --fixed-detail --headless \
        --real-time --frames 1000000 --connect "$address" --name "$1" --token "$2" "${@:3}" \
        > "$work/$1.log" 2>&1 &
    started+=($!)
}
# Ada holds the key to speak and walks up and down.
walk="60:+b"
for lap in $(seq 0 99); do
    at=$((300 + lap * 280))
    walk="$walk $at:+w $((at + 120)):-w $((at + 140)):+s $((at + 260)):-s"
done
join Ada 41 --microphone tone --script "$walk"
join Ben 42
SECONDS=0
for change in "$@"; do
    while [ "$SECONDS" -lt "${change%%:*}" ]; do sleep 0.2; done
    echo "${change#*:}" > "$control"
done
while [ "$SECONDS" -lt "$seconds" ]; do sleep 0.2; done
echo "over $way, $line:"
grep -E 'session: (the line|the connection)|session: (back|lost)' "$work/Ben.log" || echo "  Ben never got in; see $work"
