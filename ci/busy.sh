#!/usr/bin/env bash
# Has players without screens come and go for hours on a server that runs here, and says
# whether it held: nobody lost, everybody told the same, nothing grown that should not.
#
#   ci/busy.sh [HOURS]      so many hours of the clock (2)
#
# PLAYERS is how many are in at once (32), STEPS how many steps the server takes a second
# (30), STAY how many seconds somebody stays (300), HAPPENS how many seconds lie between two
# things happening near somebody (15), TILES the tileset (data/tiles). In the middle the server
# is stopped and started again from what it kept, unless RESTART=0. What they try is in
# apps/crowd, where they go in ci/busy-places.txt, what happens in ci/busy-happenings.txt.
# One line for every minute is left in target/busy/, by the server and by the players.
set -euo pipefail
cd "$(dirname "$0")/.."
hours="${1:-2}"
players="${PLAYERS:-32}"
address="127.0.0.1:${PORT:-7791}"
kept=target/busy
mkdir -p "$kept"
rm -rf "$kept"/world "$kept"/server-*.soak "$kept"/server-*.log
cargo build --release --quiet -p earth-server -p earth-crowd -p earth-speed
# Copies, so that the next build does not change what runs.
cp target/release/earth-server target/release/earth-crowd "$kept/"
"$kept/earth-crowd" --spread "$kept/world" --players "$players"

server=
crowd=
trap 'kill $server $crowd 2>/dev/null || true' EXIT
serve() {
    "$kept/earth-server" --listen "$address" --play street --world "$kept/world" \
        --tiles "${TILES:-data/tiles}" --steps "${STEPS:-30}" --timings \
        --rule session.max_players=1000 --soak-file "$kept/server-$1.soak" \
        >"$kept/server-$1.log" 2>&1 </dev/null &
    server=$!
    until grep -q listening "$kept/server-$1.log"; do
        kill -0 "$server" || { tail -n 20 "$kept/server-$1.log" >&2; exit 1; }
        sleep 0.2
    done
}
serve 1
"$kept/earth-crowd" "ws://$address" --players "$players" --hours "$hours" \
    --stay "${STAY:-300}" --happens "${HAPPENS:-15}" --log "$kept/crowd.soak" \
    --places ci/busy-places.txt --happenings ci/busy-happenings.txt >"$kept/crowd.log" 2>&1 &
crowd=$!
again=0
if [ "${RESTART:-1}" = 1 ]; then
    sleep "$(awk "BEGIN { print $hours * 1800 }")"
    kill -TERM "$server"
    wait "$server"
    serve 2
    again=1
fi
failed=0
wait "$crowd" || { tail -n 20 "$kept/crowd.log" >&2; failed=1; }
crowd=
kill -TERM "$server" && wait "$server" || { echo "the server did not go to its end" >&2; failed=1; }
server=

for log in "$kept"/server-*.soak; do
    printf '\n== %s\n' "$log"
    if [ "$(wc -l <"$log")" -lt 10 ]; then
        echo "too short to say whether anything grows"
    else
        target/release/earth-speed soak "$log" --frame 15 || failed=1
    fi
done
printf '\n== players\n'
# A server that is started again loses everybody who was in, once.
awk -v may="$((again * players))" '
    { for (i = 2; i <= NF; i++) { split($i, of, "="); sum[of[1]] += of[2] } }
    END {
        lost = sum["crowd.lost"]
        otherwise = sum["crowd.told_otherwise"] + sum["crowd.shown_otherwise"]
        printf "%d came in, %d were lost (%d at most by the restart), ", sum["crowd.joined"], lost, may
        printf "%d times somebody was told otherwise than the others\n", otherwise
        exit lost > may || otherwise > 0
    }' "$kept/crowd.soak" || failed=1
exit "$failed"
