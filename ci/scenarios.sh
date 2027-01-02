#!/usr/bin/env bash
# Has the automatic player finish every timed scenario that ships and come to
# every ending of every mission, on the real map, and plays one of the recordings
# back on the other physics engines. Needs data/tiles and a built earth-server;
# takes about ten minutes on four cores.
set -euo pipefail
cd "$(dirname "$0")/.."

out="${1:-target/scenarios}"
mkdir -p "$out"
server=target/debug/earth-server
tiles="${TILES:-data/tiles}"

attempt() {
    "$server" --attempt "$1" --tiles "$tiles" --record "$out/$1.owrp" \
        > "$out/$1.log" 2>&1 || { tail -n 5 "$out/$1.log"; return 1; }
    # The medals are set by what the automatic player can do.
    grep -q '^finished after .*Gold!' "$out/$1.log" ||
        { echo "$1 was finished too slowly for gold"; return 1; }
    echo "  $1: $(tail -n 1 "$out/$1.log")"
}

# The automatic player drives badly in the thick of the traffic.
ending() {
    "$server" --attempt "$1" --ending "$2" --tiles "$tiles" --rule traffic.density=0.3 \
        "${@:3}" > "$out/$1-$2.log" 2>&1 ||
        { echo "$1 did not come to the ending $2"; tail -n 5 "$out/$1-$2.log"; return 1; }
    echo "  $1: $(tail -n 1 "$out/$1-$2.log")"
}

running=()
for file in $(grep -l '^medal ' scenarios/*.scenario); do
    attempt "$(basename "$file" .scenario)" &
    running+=("$!")
done
for one in "${running[@]}"; do wait "$one"; done

running=()
for file in missions/*.scenario; do
    # The endings of one mission one after another, the missions side by side.
    for name in $(sed -n 's/^end \([^ ]*\) .*/\1/p' "$file"); do
        mission="$(basename "$file" .scenario)"
        keeps=(--record "$out/$mission-$name.owrp")
        # One alone is too late for the emergency laid out for eight.
        case "$mission-$name" in
            after-the-shaking-stayed | after-the-shaking-done) keeps=(--players 8) ;;
        esac
        ending "$mission" "$name" "${keeps[@]}" || exit 1
    done &
    running+=("$!")
done
for one in "${running[@]}"; do wait "$one"; done

for engine in avian jolt; do
    "$server" --replay "$out/coast-drive.owrp" --tiles "$tiles" --physics "$engine" \
        > "$out/replay-$engine.log" 2>&1 || { tail -n 5 "$out/replay-$engine.log"; exit 1; }
    echo "  $(tail -n 1 "$out/replay-$engine.log")"
done

"$server" --replay "$out/down-from-the-ridge-walked.owrp" --tiles "$tiles" \
    > "$out/replay-mission.log" 2>&1 || { tail -n 5 "$out/replay-mission.log"; exit 1; }
echo "  $(tail -n 1 "$out/replay-mission.log")"
