#!/usr/bin/env bash
# The phase gate: runs the real applications and checks what they produce.
#
#   1. The desktop client draws the scene and saves a frame.
#   2. The browser client does the same in a WebGPU tab.
#   3. The dedicated server ticks at its rate with no window.
#
# Evidence is left in ci/out/. Without a display, the desktop client runs
# under xvfb-run; a software Vulkan driver is enough. Needs ImageMagick,
# Node with Playwright, and what ci/build-web.sh needs.
set -euo pipefail
cd "$(dirname "$0")/.."
out=ci/out
mkdir -p "$out"
step() { printf '\n== %s\n' "$1"; }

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

step "desktop client"
cargo build --quiet -p earth-client -p earth-server
rm -f "$out/native.png"
run_client=(target/debug/earth-client --capture "$out/native.png" --frames 120)
if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
    timeout 300 "${run_client[@]}" > "$out/native.log" 2>&1
else
    timeout 300 xvfb-run -a -s "-screen 0 1280x720x24" "${run_client[@]}" > "$out/native.log" 2>&1
fi
not_blank "$out/native.png"

step "browser client"
ci/build-web.sh > "$out/web-build.log" 2>&1
rm -f "$out/web.png"
node ci/web-capture.mjs apps/client-web/dist "$out/web.png" 25
not_blank "$out/web.png"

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

printf '\nGate passed. Evidence is in %s.\n' "$out"
