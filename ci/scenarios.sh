#!/usr/bin/env bash
# Has the automatic player finish every timed scenario that ships, on the
# real map, and plays one of the recordings back on the other physics
# engine. Needs data/tiles and a built earth-server; takes about a minute.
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

running=()
for file in $(grep -l '^medal ' scenarios/*.scenario); do
    attempt "$(basename "$file" .scenario)" &
    running+=("$!")
done
for one in "${running[@]}"; do wait "$one"; done

"$server" --replay "$out/coast-drive.owrp" --tiles "$tiles" --physics avian \
    > "$out/replay.log" 2>&1 || { tail -n 5 "$out/replay.log"; exit 1; }
echo "  $(tail -n 1 "$out/replay.log")"
