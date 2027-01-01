#!/usr/bin/env bash
# Holds the speed and the memory of this version against an earlier one, on the
# fixed flights in flights/. Fails if the later one is worse.
#
#   ci/speed.sh before [COMMIT]   builds the earlier version (the one before the
#                                 last commit or merge, unless named) and keeps its program
#   ci/speed.sh [COMMIT]          that, and then both versions by turns
#   ci/speed.sh alone             this version only, and what it measured
#
# FLIGHTS="walk drive" goes only those. ROUNDS (3) is how often each is gone by each
# version: three are needed to tell a slower version from a busy machine. DRAWN=1 draws
# in a window, where there is a graphics card; otherwise nothing is drawn, and what is
# measured is all the game itself does in a frame. TILES is the tileset (data/tiles) and
# TILES_BEFORE that of the earlier version, where the format of tiles changed between them.
#
# A flight takes 40 seconds of the clock, so the whole takes 20 minutes, and building the
# earlier version as long again the first time. Nothing else should run meanwhile. What was
# measured is left in target/speed/.
set -euo pipefail
cd "$(dirname "$0")/.."
kept="$PWD/target/speed"
mkdir -p "$kept/bin"
tiles="${TILES:-data/tiles}"
rounds="${ROUNDS:-3}"
step() { printf '\n== %s\n' "$1"; }

mode=both
case "${1:-}" in
    before) mode=before; shift ;;
    alone) mode=alone; shift ;;
esac

if [ "$mode" != alone ]; then
    named="${1:-HEAD^1}"
    before="$(git rev-parse --short=12 "$named^{commit}")"
    program="$kept/bin/earth-client-$before"
    if [ ! -x "$program" ]; then
        step "the earlier version, $before"
        source="$kept/source"
        git worktree remove --force "$source" 2>/dev/null || true
        git worktree add --detach --force "$source" "$before"
        # A folder of its own, so that the next build of this version is not held up.
        (cd "$source" && CARGO_TARGET_DIR="$kept/build" cargo build --release --quiet -p earth-client)
        cp "$kept/build/release/earth-client" "$program"
        git worktree remove --force "$source"
    fi
    # Asked for nothing it knows, the program lists its options and fails.
    options="$("$program" --help-of-none 2>&1 || true)"
    if ! grep -q -- --speed-file <<<"$options"; then
        echo "$before cannot go a flight yet: that came with decision record 1270" >&2
        exit 2
    fi
    if [ "$mode" = before ]; then echo "$program"; exit 0; fi
fi

step "this version"
cargo build --release --quiet -p earth-client -p earth-speed
# Another build in the middle of it does not change what is measured.
cp target/release/earth-client "$kept/bin/earth-client-now"

if [ "${DRAWN:-0}" = 1 ]; then how=(); else how=(--headless --real-time); fi
go() {
    local file="$kept/$1.speed" flight="$3"
    if ! "$2" "${how[@]}" --flight "$flight" --tiles "$4" --speed-file "$file" >"$kept/$1.log" 2>&1; then
        tail -n 20 "$kept/$1.log" >&2
        echo "$1 did not go $flight" >&2
        exit 2
    fi
}

flights=()
if [ -n "${FLIGHTS:-}" ]; then
    for name in $FLIGHTS; do flights+=("flights/$name.flight"); done
else
    flights=(flights/*.flight)
fi
rm -f "$kept/before.speed" "$kept/now.speed"
for round in $(seq "$rounds"); do
    for flight in "${flights[@]}"; do
        step "round $round: $(basename "$flight" .flight)"
        # By turns, and not always the same one first: a machine that warms up slows the second.
        if [ "$mode" = alone ]; then
            go now "$kept/bin/earth-client-now" "$flight" "$tiles"
        elif [ $((round % 2)) = 1 ]; then
            go before "$program" "$flight" "${TILES_BEFORE:-$tiles}"
            go now "$kept/bin/earth-client-now" "$flight" "$tiles"
        else
            go now "$kept/bin/earth-client-now" "$flight" "$tiles"
            go before "$program" "$flight" "${TILES_BEFORE:-$tiles}"
        fi
    done
done

if [ "$mode" = alone ]; then
    target/release/earth-speed history "$kept/now.speed"
else
    step "$before against this version"
    target/release/earth-speed compare "$kept/before.speed" "$kept/now.speed"
fi
