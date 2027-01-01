#!/usr/bin/env bash
# Plays for hours and says whether anything grew that should not: memory, the time of a
# frame, how much is in the world.
#
#   ci/soak.sh [HOURS]      so many hours of the world on every flight named (4)
#
# FLIGHTS="walk drive" names them (walk coast). Nothing is drawn unless DRAWN=1, and then an
# hour of the world takes an hour of the clock; otherwise it goes as fast as it
# will, in frames of a tenth of a second with six steps of the world in each. TILES is
# the tileset (data/tiles). One line for every minute is left in target/soak/.
set -euo pipefail
cd "$(dirname "$0")/.."
hours="${1:-4}"
kept=target/soak
mkdir -p "$kept"
cargo build --release --quiet -p earth-client -p earth-speed
cp target/release/earth-client "$kept/earth-client"
if [ "${DRAWN:-0}" = 1 ]; then how=(); else how=(--headless --frame-seconds 0.1); fi
failed=0
# The flights go side by side: how long a frame takes is then not to be compared with a run
# of another kind, and whether it grows still shows.
declare -A running=()
for flight in ${FLIGHTS:-walk coast}; do
    "$kept/earth-client" "${how[@]}" --flight "flights/$flight.flight" --soak "$hours" \
        --soak-file "$kept/$flight.soak" --tiles "${TILES:-data/tiles}" >"$kept/$flight.log" 2>&1 &
    running[$flight]=$!
done
for flight in "${!running[@]}"; do
    printf '\n== %s for %s hours\n' "$flight" "$hours"
    if ! wait "${running[$flight]}"; then
        tail -n 20 "$kept/$flight.log" >&2
        echo "$flight did not go to its end" >&2
        failed=1
        continue
    fi
    grep '^soak:' "$kept/$flight.log" || true
    target/release/earth-speed soak "$kept/$flight.soak" || failed=1
done
exit "$failed"
