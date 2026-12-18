#!/usr/bin/env bash
# The phase gate: runs the real applications and checks what they produce.
#
#   1. The desktop client draws the Earth from the built tileset at every
#      named view, from space down to the pier, and saves a frame of each.
#   2. The browser client does the same in a WebGPU tab for three views.
#   3. Both still draw the phase 0 test scene.
#   4. The dedicated server ticks at its rate with no window.
#
#   ci/gate.sh             every part
#   ci/gate.sh desktop     only the desktop client
#   ci/gate.sh browser     only the browser client
#   ci/gate.sh server      only the dedicated server
#
# Needs a tileset in data/tiles (or the folder named by TILES); build one
# with: cargo run --release -p earth-pipeline -- build --region regions/santa-monica-palisades.region
#
# Evidence is left in ci/out/. Without a display, the desktop client runs
# under xvfb-run; a software Vulkan driver is enough. Needs ImageMagick,
# Node with Playwright, and what ci/build-web.sh needs.
set -euo pipefail
cd "$(dirname "$0")/.."
out=ci/out
part="${1:-all}"
case "$part" in all|desktop|browser|server) ;; *) echo "usage: ci/gate.sh [desktop|browser|server]" >&2; exit 2 ;; esac
wanted() { [ "$part" = all ] || [ "$part" = "$1" ]; }
tiles="${TILES:-data/tiles}"
mkdir -p "$out"
step() { printf '\n== %s\n' "$1"; }

if [ ! -f "$tiles/terrain/base/index.txt" ]; then
    echo "no tileset in $tiles; see the top of this script for how to build one" >&2
    exit 1
fi

# Fails unless the image has real variety in it: a blank or single-colour
# frame has a standard deviation of zero.
minimum_deviation=0.03
not_blank() {
    local deviation
    deviation="$(convert "$1" -colorspace Gray -format '%[fx:standard_deviation]' info:)"
    if ! awk -v d="$deviation" -v m="$minimum_deviation" 'BEGIN { exit !(d > m) }'; then
        echo "$1 looks blank (standard deviation $deviation)" >&2
        return 1
    fi
    echo "$1 drawn (standard deviation $deviation)"
}

# Runs the desktop client with the given arguments, under a virtual display
# when there is no real one. The log goes to the file named first.
desktop() {
    local log="$1"; shift
    if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
        timeout 900 target/debug/earth-client "$@" > "$log" 2>&1
    else
        timeout 900 xvfb-run -a -s "-screen 0 1280x720x24" target/debug/earth-client "$@" > "$log" 2>&1
    fi
}

# The frame each desktop capture is taken on. The terrain must have settled
# before it, which the client's log shows.
capture_frame=300
views="globe california bay pier palisades ridge"
web_views="globe bay palisades"

cargo build --quiet -p earth-client -p earth-server

if wanted desktop; then
step "desktop client: the Earth at each view"
for view in $views; do
    rm -f "$out/native-$view.png"
    desktop "$out/native-$view.log" --tiles "$tiles" --view "$view" --fixed-detail \
        --capture "$out/native-$view.png" --frames "$capture_frame"
    settled="$(sed -n 's/.*terrain settled after \([0-9]*\) frames: \(.*\)/\1 \2/p' "$out/native-$view.log")"
    if [ -z "$settled" ]; then
        echo "$view: the terrain never settled; see $out/native-$view.log" >&2
        exit 1
    fi
    if [ "${settled%% *}" -ge "$capture_frame" ]; then
        echo "$view: the terrain settled after the capture (frame ${settled%% *})" >&2
        exit 1
    fi
    if grep -q '^\[\(warning\|error\)\]' "$out/native-$view.log"; then
        echo "$view: the client reported problems:" >&2
        grep '^\[\(warning\|error\)\]' "$out/native-$view.log" >&2
        exit 1
    fi
    not_blank "$out/native-$view.png"
    echo "  settled at frame ${settled%% *}: ${settled#* }"
done

step "desktop client: the test scene"
rm -f "$out/native-test-scene.png"
desktop "$out/native-test-scene.log" --test-scene --capture "$out/native-test-scene.png" --frames 120
not_blank "$out/native-test-scene.png"
fi

if wanted browser; then
step "browser client: the Earth"
ci/build-web.sh > "$out/web-build.log" 2>&1
for view in $web_views; do
    rm -f "$out/web-$view.png"
    node ci/web-capture.mjs apps/client-web/dist "$out/web-$view.png" --tiles "$tiles" \
        --query "view=$view&fixed-detail" --wait-for "terrain settled" --seconds 240
    not_blank "$out/web-$view.png"
done

step "browser client: the test scene"
rm -f "$out/web-test-scene.png"
node ci/web-capture.mjs apps/client-web/dist "$out/web-test-scene.png" --query "scene=test" --seconds 25
not_blank "$out/web-test-scene.png"
fi

if wanted server; then
step "dedicated server"
# Five seconds of frames; the last status line must show the world advancing
# at the tick rate, give or take a tenth.
target/debug/earth-server --frames 300 | tee "$out/server.log"
tail -n 1 "$out/server.log" | awk '
    { tick = $2; entities = $4 }
    END {
        if (tick < 270 || tick > 300) { print "server reached tick " tick ", expected about 300" > "/dev/stderr"; exit 1 }
        if (entities < 1) { print "server world is empty" > "/dev/stderr"; exit 1 }
    }'
fi

printf '\nGate passed (%s). Evidence is in %s.\n' "$part" "$out"
