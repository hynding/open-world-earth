#!/usr/bin/env bash
# The phase gate: runs the real applications and checks what they produce.
#
#   1. The desktop client draws the Earth from the built tileset at every
#      named view, from space down to the pavement, and saves a frame of
#      each. Views of the city must show buildings and stay within the
#      tier's tile memory.
#   2. The desktop client draws the map view.
#   3. The desktop client plays: a person is put on the beach, in the
#      village and under the bluff, a scripted
#      player runs into the sea and swims, and another gets into the car
#      and drives down the street. A player on a jetpack lifts off, one
#      rides the motorcycle, one swims out and takes the boat, one takes
#      off in the aeroplane from the airport, one takes a helicopter up
#      from beside the beach, and one starts high over the beach, falls,
#      opens the wingsuit and then the parachute, and comes down in the
#      sea. One walks in through the door of a shop and
#      buys something, with shops and people out around them, and one
#      types the name of a kind of place and is shown the way to it. The
#      client's log must say each happened and that nobody on the ground
#      is under it or over it.
#   4. The browser client draws four views in a WebGPU tab, within the
#      browser's tile memory, and puts a player on the beach.
#   5. Both still draw the phase 0 test scene.
#   6. The dedicated server ticks at its rate with no window, and keeps a
#      banned player out after it has been stopped and started again.
#   7. The living world: the desktop client stands a player on a street
#      on a rainy evening and on the same evening held clear, and the
#      rain must be told, traffic must be out and the wet frame must be
#      the darker. A scripted scenario written in Rhai is played and
#      recorded in the desktop client, and the dedicated server must play
#      the recording back to the same world. The dedicated server lets a
#      whole day pass on the real streets, and the day must have rain for
#      part of it, more cars at the rush than at night and people out by
#      day. And the whole run of the phase 4 gate: from the aeroplane at
#      the airport to freefall, wingsuit, parachute and the sea.
#      A mod is used, and its recording played back.
#      A challenge is run, and a second client finds the run and shows it.
#   8. Damage: a player drives a car into a young tree in Ocean Park and
#      brings it down, and the game is saved on the way out. A second run
#      carries on from the save and must find the tree still down without
#      anyone striking it. A third drives at speed into the wall of a
#      timber shop and must knock a hole in it, and a fourth drives into
#      a masonry wall in town, which must hold and leave the car the
#      worse for it.
#   9. Events: a car knocks someone down on a real street, who is thrown,
#      lies and is fined for. A player pushes a passer-by over with the
#      law set to answer at once, and an officer must come on foot and
#      hand out the penalty. The earthquake scenario shakes the street,
#      walls must come down, and a second run carried on from its save
#      must find them down. A player makes friends with the dog, which
#      must follow. The submersible is taken to the floor of the bay. A
#      fish is landed from the beach, the bicycle is ridden, and the
#      player's car runs into a car in traffic, which must stop. A wave
#      is caught and ridden, and the storm surge scenario floats the
#      player off the beach.
#  10. Together: the dedicated server listens on a WebSocket with 150 ms
#      of delay added each way, and eight players join it at once: six
#      desktop clients with nothing drawn, one drawn desktop client and
#      one browser tab. The server must count eight, each drawn client
#      must be told of eight and show the street, and what the server
#      says must reach a player.
#  11. Secure: everything in a session is encrypted. The browser's side of
#      the connection and of the microphone are tried by themselves. Then
#      a server is started with an address made for it, and two desktop
#      clients and a browser tab join it by that address. One player and
#      the tab speak, and each must be heard by the other two.
#  12. Memory: a player stands on five busy streets with what a browser
#      tab may keep in memory, and nothing drawn. The tiles must fit, and
#      the town must not be as coarse as it can get: then a new detail has
#      no room left.
#
#   ci/gate.sh             every part
#   ci/gate.sh desktop     only the desktop client
#   ci/gate.sh browser     only the browser client
#   ci/gate.sh server      only the dedicated server
#   ci/gate.sh play        only the play steps of both clients
#   ci/gate.sh living      only the living world: weather, traffic, the
#                          recorded scenario and the day
#   ci/gate.sh damage      only damage: a felled tree, a save, a hole in a
#                          wall and a crash
#   ci/gate.sh events      only events: a knock-down, the law, the
#                          earthquake, the dog and the submersible
#   ci/gate.sh greater     only greater Los Angeles: the third region, built
#                          from its region file if it is not there (most
#                          of an hour), places in it, and a browser tab
#                          on it packed into one file
#   ci/gate.sh servers     only two servers sharing the street, with players
#                          walking from one to the other
#   ci/gate.sh crossings   only three servers in a row, with an aeroplane
#                          flown and a boat and a submersible taken from
#                          one to the next;
#                          a few minutes, with no browser client to build
#   ci/gate.sh together    only the shared session: a server and eight
#                          players on desktop and in a browser
#   ci/gate.sh secure      only an encrypted session with voices, on desktop
#                          and in a browser
#   ci/gate.sh memory      only what busy streets take of a browser tab's
#                          memory; two minutes, with no browser needed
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
case "$part" in all|desktop|browser|server|play|living|damage|events|together|scale|servers|crossings|greater|secure|memory) ;; *) echo "usage: ci/gate.sh [desktop|browser|server|play|living|damage|events|together|scale|servers|crossings|greater|secure|memory]" >&2; exit 2 ;; esac
wanted() { [ "$part" = all ] || [ "$part" = "$1" ]; }
tiles="${TILES:-data/tiles}"
mkdir -p "$out"
# How long one run of the desktop client may take, in seconds. Software
# rendering on a busy machine needs most of an hour for the longest step.
patience="${GATE_PATIENCE_SECONDS:-3600}"
step() { printf '\n== %s\n' "$1"; }

if [ ! -f "$tiles/terrain/base/index.txt" ]; then
    echo "no tileset in $tiles; see the top of this script for how to build one" >&2
    exit 1
fi

# Fails when the renderer could not make something out of a shader: what it
# draws is then missing from the picture, which may look fine without it.
shaders_hold() {
    if grep -qE 'failed to process shader|Path not found: .*wesl' "$2"; then
        echo "$1: a shader does not hold:" >&2
        grep -EA 6 'failed to process shader|Path not found: .*wesl' "$2" >&2
        exit 1
    fi
}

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
    local log="$1" status=0; shift
    if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
        timeout "$patience" target/debug/earth-client "$@" > "$log" 2>&1 || status=$?
    else
        timeout "$patience" xvfb-run -a -s "-screen 0 1280x720x24" target/debug/earth-client "$@" > "$log" 2>&1 || status=$?
    fi
    if [ "$status" = 124 ]; then
        echo "the desktop client was stopped after $patience seconds without finishing; its log is $log" >&2
    elif [ "$status" != 0 ]; then
        echo "the desktop client ended with status $status; its log is $log" >&2
    fi
    return "$status"
}

# The frame each desktop capture is taken on. The terrain must have settled
# before it, which the client's log shows.
capture_frame=200
# How far apart two renderers' pictures of one view may be once both are
# shrunk to 32 by 18: the root mean square difference, as a fraction of
# full brightness.
renderers_apart_most=0.08
views="globe california bay street village pier palisades ridge"
# The views close enough to the region that its buildings must be drawn.
city_views="street village pier palisades ridge"
web_views="globe bay pier palisades"

# For a view of the city: buildings must be drawn, and the tiles held must
# fit the tier's allowance.
check_city() {
    local view="$1" log="$2" shown used allowed
    case " $city_views " in *" $view "*) ;; *) return 0 ;; esac
    if [ ! -f "$tiles/built/base/index.txt" ]; then
        echo "$view: the tileset has no built layer" >&2
        return 1
    fi
    shown="$(sed -n 's/.*built: \([0-9]*\) tiles shown.*/\1/p' "$log")"
    used="$(sed -n 's/.*tile memory \([0-9]*\) MB of \([0-9]*\) MB allowed.*/\1/p' "$log")"
    allowed="$(sed -n 's/.*tile memory \([0-9]*\) MB of \([0-9]*\) MB allowed.*/\2/p' "$log")"
    if [ -z "$shown" ] || [ "$shown" -lt 1 ]; then
        echo "$view: no built tiles are drawn" >&2
        return 1
    fi
    if [ -z "$used" ] || [ "$used" -gt "$allowed" ]; then
        echo "$view: tiles use ${used:-?} MB of ${allowed:-?} MB allowed" >&2
        return 1
    fi
    echo "  $shown built tiles drawn; tiles use $used MB of $allowed MB allowed"
}

cargo build --quiet -p earth-client -p earth-server -p earth-mod

# Nobody on foot, in a car or on a motorcycle is ever under the ground or
# in the air. The client says how high the player is each time what they
# are doing changes, once the ground there is drawn; $1 names the capture
# and $2 is its log. A log that never says so fails too, unless $3 is
# "if-said", for a run that need not touch the ground at all.
on_the_ground() {
    local above value
    above="$(sed -n 's/.*play: now \(on foot\|driving\|riding\) at .*, \(-\?[0-9.]*\) m above the ground/\2/p' "$2")"
    if [ -z "$above" ]; then
        [ "${3:-}" = "if-said" ] && return 0
        echo "$1: the log never says how high the player stands" >&2
        exit 1
    fi
    for value in $above; do
        if ! awk -v v="$value" 'BEGIN { exit !(v > -0.5 && v < 3.0) }'; then
            echo "$1: the player was $value m above the ground" >&2
            exit 1
        fi
    done
}

# Fails unless the browser capture named $1 kept its tiles within the
# browser's allowance, as its log reports them.
fits_browser_memory() {
    local used allowed
    used="$(sed -n 's/.*tile memory \([0-9]*\) MB of \([0-9]*\) MB allowed.*/\1/p' "$out/web-$1.log" | head -n 1)"
    allowed="$(sed -n 's/.*tile memory \([0-9]*\) MB of \([0-9]*\) MB allowed.*/\2/p' "$out/web-$1.log" | head -n 1)"
    if [ -z "$used" ] || [ "$used" -gt "$allowed" ]; then
        echo "$1: tiles use ${used:-?} MB of ${allowed:-?} MB allowed in the browser" >&2
        exit 1
    fi
    echo "  tiles use $used MB of $allowed MB allowed"
}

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
    shaders_hold "$view" "$out/native-$view.log"
    not_blank "$out/native-$view.png"
    echo "  settled at frame ${settled%% *}: ${settled#* }"
    check_city "$view" "$out/native-$view.log"
done

step "desktop client: the map view"
rm -f "$out/native-map.png"
desktop "$out/native-map.log" --tiles "$tiles" --view 34.0115,-118.4950,1,0,0 --map --fixed-detail \
    --capture "$out/native-map.png" --frames "$capture_frame"
grep -q 'terrain settled' "$out/native-map.log" || { echo "map: never settled" >&2; exit 1; }
not_blank "$out/native-map.png"
check_city pier "$out/native-map.log"
fi

if wanted desktop || [ "$part" = play ] || [ "$part" = living ] || [ "$part" = damage ] || [ "$part" = events ] || [ "$part" = scale ] || [ "$part" = greater ]; then
# Runs a scripted player and checks the log. $1 names the capture, $2 is
# what the player must end up doing; the rest are client arguments.
play() {
    local name="$1" doing="$2" log="$out/native-$1.log" last above; shift 2
    rm -f "$out/native-$name.png"
    desktop "$log" --tiles "$tiles" --fixed-detail --capture "$out/native-$name.png" "$@"
    if grep -q '^\[\(warning\|error\)\]' "$log"; then
        echo "$name: the client reported problems:" >&2
        grep '^\[\(warning\|error\)\]' "$log" >&2
        exit 1
    fi
    shaders_hold "$name" "$log"
    last="$(grep 'play: now ' "$log" | tail -n 1)"
    case "$last" in
        *"play: now $doing at"*) ;;
        *) echo "$name: the player should end up $doing; the log's last word is: ${last:-nothing}" >&2; exit 1 ;;
    esac
    case "$doing" in
        "on foot"|driving|riding) on_the_ground "$name" "$log" ;;
        *) on_the_ground "$name" "$log" if-said ;;
    esac
    not_blank "$out/native-$name.png"
    echo "  ${last#*earth_viewer: }"
}
# Fails unless the log of the capture named $1 says the player was, at some
# time, doing each of the things named after it.
went_through() {
    local name="$1" doing; shift
    for doing in "$@"; do
        if ! grep -q "play: now $doing at" "$out/native-$name.log"; then
            echo "$name: the player was never $doing" >&2
            exit 1
        fi
    done
}
# Fails unless the log of the capture named $1 has a line matching each
# of the patterns named after it.
said() {
    local name="$1" pattern; shift
    for pattern in "$@"; do
        if ! grep -q "$pattern" "$out/native-$name.log"; then
            echo "$name: the log never says: $pattern" >&2
            exit 1
        fi
    done
}
# Plays without drawing anything, with the log named after $1; the rest goes to the client.
play_unseen() {
    local log="$out/native-$1.log"; shift
    timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless "$@" \
        > "$log" 2>&1 || { cat "$log" >&2; exit 1; }
    if grep '^\[\(warning\|error\)\]' "$log" >&2; then
        echo "the client reported problems; its log is $log" >&2
        exit 1
    fi
}
# Fails if the log of the capture named $1 has a line matching the pattern $2.
did_not_say() {
    if grep "$2" "$out/native-$1.log" >&2; then
        echo "$1: the log says: $2" >&2
        exit 1
    fi
}
fi

if wanted desktop || [ "$part" = play ]; then
step "desktop client: play"
play play-beach "on foot" --play beach --frames 260
play play-village "on foot" --play village --frames 260
play play-bluff "on foot" --play bluff --frames 260
play play-swim "swimming" --play beach --frame-seconds 0.1 --frames 450 \
    --script '100:+w 100:+shift'
play play-drive "driving" --play street --frame-seconds 0.1 --frames 250 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w'
# The game is kept apart from the menu, the player walks off, and goes back to it.
rm -rf "$out/kept-games"
play play-saved-games "on foot" --play street --frame-seconds 0.1 --frames 260 \
    --saves "$out/kept-games" \
    --script '110:escape 115:9 117:4 120:1 125:+w 160:-w 165:escape 168:9 171:4 174:2 177:1'
said play-saved-games 'saves: play: Kept apart'
said play-saved-games 'saves: play: You are back in the game as it was saved'
# Things in play are looked at and changed by lines, and the recording of it plays back alike.
play_unseen play-inspect --play street --frame-seconds 0.1 --frames 420 \
    --record "$out/inspect.owrp" \
    --script '90:backquote 100:backquote 104:7 110:n 112:e 114:a 116:r 118:enter
        150:m 152:o 154:n 156:e 158:y 160:space 162:1 164:0 166:0 168:enter
        200:h 202:o 204:l 206:d 208:enter
        260:r 262:u 264:n 266:enter'
said play-inspect 'inspect: answered: 1: ' 'inspect: answered: You have \$' \
    'the console, given by .*: money 100' 'inspect: answered: The world stands still' 'inspect: answered: The world goes on'
target/debug/earth-server --replay "$out/inspect.owrp" --tiles "$tiles" > "$out/inspect-replay.log" 2>&1 \
    || { cat "$out/inspect-replay.log" >&2; exit 1; }
# A steering wheel with pedals that rest at one end is shown to the game in the
# settings, and then drives the car.
play play-steering-wheel "driving" --play street --frame-seconds 0.1 --frames 200 \
    --script '10:o 13:3 16:9 19:1 22:wheel.0=0 23:wheel.0=1 34:wheel.0=0
        36:wheel.2=0.98 37:wheel.2=0 38:wheel.2=-1 48:wheel.2=1
        50:wheel.5=0.98 52:wheel.5=-1 62:wheel.5=1 64:0 66:0 68:0
        100:+w 100:+d 125:-w 125:-d 128:e 135:wheel.2=-1'
said play-steering-wheel 'play: still driving at .* m further on'
# In Arabic, laid out from the right, a gamepad's B is given what X does in the
# settings, and then gets the player into the car.
play play-own-buttons "driving" --play street --frame-seconds 0.1 --frames 200 \
    --language ar --script '10:o 13:3 16:4 19:1 22:3 25:+pad.east 27:-pad.east
        30:0 33:0 36:0 39:0 100:+w 100:+d 125:-w 125:-d 128:+pad.east 130:-pad.east 135:+w'
# A phone that is tilted steers. Its owner turns that on in the settings, drives off
# with a finger on the button to go, and leans into a bend for a moment.
play play-tilt "driving" --play street --frame-seconds 0.1 --frames 210 \
    --script '9:tilt=0 10:o 13:3 16:2 19:4 22:0 25:0 28:0 100:+w 100:+d 125:-w 125:-d 128:e
        135:+finger1@1212,606 145:tilt=5 149:tilt=0'
said play-tilt 'play: still driving at .* m further on'
# From the world as it is looked at from above into the street below, in one run.
play play-step-in "on foot" --view 34.0145,-118.4965,900,45,-60 --frame-seconds 0.1 --frames 260 \
    --script '80:enter 150:+w 180:-w'
said play-step-in 'earth_viewer: stepping into the world at '
# Phase 4, stage 1: the gear, the vehicles and the way down from the sky.
play play-jetpack "on a jetpack" --play beach --frame-seconds 0.1 --frames 200 \
    --script '100:f 105:+space 150:-space 150:+w'
play play-ride "riding" --play street --frame-seconds 0.1 --frames 220 \
    --script '100:+a 108:-a 112:e 120:+w 145:-w 165:+s 200:-s'
# A world of the player's own is the Moon, as their settings say: a jump goes six times as
# high, so that they are still up when the picture is taken two seconds after it.
mkdir -p "$out/moon"
printf 'world_gravity_percent 17\nworld_air_percent 0\n' > "$out/moon/settings.txt"
play play-moon "falling" --play beach --settings "$out/moon" --frame-seconds 0.1 \
    --frames 102 --script '80:+space 82:-space'
said play-moon 'play: the laws of the world are changed: gravity 1.62 m/s2, air 0 kg/m3'
# The boat is moored in the first water deep enough off the beach. The
# player runs and swims out, trying the boat every three seconds; once it
# is under way it will not let them out again.
play play-boat "boating" --play beach --frame-seconds 0.1 --frames 620 \
    --script '100:+w 100:+shift 300:e 330:e 360:e 390:e 420:e 450:e 480:e 510:e 540:e'
went_through play-boat "on foot" swimming
# Up out of the water onto its deck, which goes up and down on the swell.
play play-deck "on foot" --play beach --frame-seconds 0.1 --frames 550 \
    --script '100:+w 100:+shift 450:+space 470:-space 470:-w'
went_through play-deck swimming climbing
# The dinghy is moored beside the boat: the player starts in the water, swims
# to it, hauls in the sail and turns it off the beach.
play play-sail "sailing" --play 34.00962,-118.50085,35 --time 2024-12-20T23:00Z \
    --rule weather.fixed=1 --frame-seconds 0.1 --frames 250 \
    --script '3:+w 170:e 180:+a 235:-a'
went_through play-sail swimming
# The jet ski is moored on the boat's other side.
play play-jet-ski "on a jet ski" --play 34.00922,-118.50125,325 --time 2024-12-20T23:00Z \
    --rule weather.fixed=1 --frame-seconds 0.1 --frames 200 \
    --script '3:+w 155:e 185:+a'
went_through play-jet-ski swimming
# And to the seaplane beyond them, which leaves two trails of foam. The water is
# deep there, so the player starts on its floor and comes up first.
play play-seaplane "flying" --play 34.0085,-118.5035,60 --time 2024-12-20T21:00Z \
    --frame-seconds 0.1 --frames 470 --script '95:+space 95:+w 200:-space 385:-w 387:e 397:+w'
went_through play-seaplane swimming
# Up to a horse at the stables, onto it, round to the left and off at a gallop.
play play-horse "riding" --play stables --rule time.fixed_hour=11 --weather clear \
    --frame-seconds 0.1 --frames 216 \
    --script '118:+w 158:-w 160:e 170:+a 184:-a 186:+w 200:+shift'
said play-horse 'play: a player got on a horse'

# A golf cart taken from its yard, and a dirt bike ridden up the trail.
play play-cart "driving" --play golf --rule traffic.density=0 --rule time.fixed_hour=10 \
    --weather clear --frame-seconds 0.1 --frames 185 --script '100:+w 138:-w 142:e 150:+w'
play play-trail "riding" --play trail --rule traffic.density=0 --rule time.fixed_hour=10 \
    --weather clear --frame-seconds 0.1 --frames 165 --script '100:+w 124:-w 128:e 134:+w'
play play-fly "flying" --play airport --frame-seconds 0.1 --frames 700 \
    --script '100:+d 100:+shift 140:-d 140:-shift 145:e 150:+w 150:+space'
went_through play-fly "on foot"
# From the menu to the place to practise in, where the player has nothing of their own and drives
# off in the car that stands there.
play play-practice "driving" --play airport --weather clear --frame-seconds 0.1 --frames 330 \
    --script '120:escape 125:6 130:2 200:+w 235:-w 236:+a 250:-a 253:e 260:+w'
said play-practice 'play: a player begins "The practice field"' 'play: money is now \$0.00'
# Somebody new chooses to step in and be shown how to play: they look around, drive the car
# by the beach, get out, open the menu and the map, take a picture, walk, run and jump.
rm -rf "$out/first-steps"
play play-first-steps "on foot" --welcome on --frame-seconds 0.1 --frames 540 \
    --settings "$out/first-steps" \
    --script '30:1 112:+right 121:-right 122:+left 128:-left 129:+w 153:-w 155:e 163:+w 300:-w 300:+s 316:-s 350:e 365:escape 370:escape 380:m 385:m 395:p 400:p 410:+down 412:-down 415:+s 440:+shift 470:-shift 470:-s 490:space'
said play-first-steps 'first step done: Look' 'first step done: Walk' 'first step done: Run' \
    'first step done: Jump'
grep -q 'first_step picture' "$out/first-steps/settings.txt" || {
    echo "play-first-steps: what was learnt is not kept" >&2; exit 1; }
# The helicopter stands on the open ground behind the start: into it, up
# with Space, and away over the car park and the beach.
play play-helicopter "flying a helicopter" --play 34.0105,-118.4985,315 \
    --frame-seconds 0.1 --frames 250 \
    --script '3:+right 15:-right 16:+w 86:e 90:-w 92:+space 180:+w 210:-space'
went_through play-helicopter "on foot"
# The same, straight up from where it stands, and the water bucket let down.
play play-bucket "flying a helicopter" --play 34.0105,-118.4985,315 \
    --weather clear --rule time.fixed_hour=11 --frame-seconds 0.1 --frames 245 \
    --script '3:+right 15:-right 16:+w 86:e 90:-w 92:+space 215:-space 216:f 217:+w 232:-w'
said play-bucket 'play: a helicopter lets its water bucket down'
# A jet from the south side of the airport: across to the runway, flaps out a notch, up over
# its end, and the wheels and the flaps in.
play play-jet "flying" --play jets --weather clear --rule time.fixed_hour=10 \
    --rule traffic.density=0 --frame-seconds 0.1 --frames 430 \
    --script '60:+w 125:-w 130:e 140:f 150:+w 190:-w 222:+a 257:-a 260:+w 322:+space 380:-space 400:g 410:f 415:f'
# The heavy helicopter there: up, over the car by the start, and away with it on a line.
play play-load "flying a helicopter" --play 34.014893,-118.451205,180 --weather clear \
    --rule time.fixed_hour=10 --rule traffic.density=0 --frame-seconds 0.1 --frames 590 \
    --script '91:+w 124:-w 131:e 141:+space 201:-space 222:+space 297:-space 313:+w 325:-w 351:+w 357:-w 371:+c 403:-c 422:+c 446:-c 452:+s 458:-s 495:g 510:+space 530:-space 570:g'
said play-load 'play: a helicopter hooks up something of' 'play: a helicopter lets its load go'
# A tower crane over a building site takes up a pallet of bricks and swings it round.
play play-tower-crane "working a machine" --play 34.040776,-118.442416,301 --weather clear \
    --rule time.fixed_hour=13 --rule traffic.density=0 --frame-seconds 0.1 --frames 420 \
    --script '110:e 118:+c 326:-c 330:g 336:+space 400:-space 370:+d 410:-d'
said play-tower-crane 'play: a machine takes up something of 900 kg'
# The car carrier at the City Yards winches up the car behind it and drives off with it.
play play-car-carrier "driving" --play 34.025866,-118.472101,135 --weather clear \
    --rule time.fixed_hour=13 --rule traffic.density=0 --frame-seconds 0.1 --frames 330 \
    --script '110:+w 150:-w 154:e 162:1 290:+w'
said play-car-carrier 'play: a player: The car goes up onto the bed.'
# The big wheel on the pier: the player starts on the deck, not in the
# water under it, walks to the foot of the wheel and is carried round.
play play-wheel "riding the big wheel" --play wheel --frame-seconds 0.2 --frames 235 \
    --time 2024-09-05T01:20Z --script '45:+w 73:-w 75:e'
went_through play-wheel "on foot"
# The roller coaster beside it: once the pier is drawn, the player climbs the
# steps to the platform, waits for the train, which is in from 57 to 92
# seconds of play, and is carried up the lift.
play play-coaster "on a fairground ride" --play coaster --frame-seconds 0.133 --frames 790 \
    --time 2024-09-04T22:30Z --script '250:+w 283:-w 480:e'
went_through play-coaster "on foot"
# The hall of the carousel on the same pier: in through the front door, up on
# to the deck, wait for it to stand, and on to a horse.
play play-carousel "riding the carousel" --play carousel --frame-seconds 0.133 --frames 640 \
    --time 2024-09-04T22:30Z --script '510:+w 538:-w 560:e'
went_through play-carousel "on foot"
# The drop tower: the player walks to it, waits until its seats are down, sits
# in one beside townspeople, and is drawn near the top.
play play-drop-tower "on a fairground ride" --play drop-tower --frame-seconds 0.133 --frames 470 \
    --time 2024-09-04T22:30Z --weather clear --script '20:+w 32:-w 200:e'
went_through play-drop-tower "on foot"
# The stalls on the same pier: up to the middle one, a ring thrown, and drawn
# with the bottles before them. Then the arcade: in through its door, and a
# machine at the back wall.
games="--frame-seconds 0.1 --rule time.fixed_hour=13 --rule traffic.density=0 --rule pier.others_share=0"
# shellcheck disable=SC2086
play play-stalls "playing a game" --play stalls $games --frames 80 \
    --script '40:+w 47:-w 50:e 60:q 68:q'
said play-stalls 'play: a player plays Ring toss for'
# shellcheck disable=SC2086
play play-arcade "playing a game" --play arcade $games --frames 120 \
    --script '40:+w 63:-w 64:+d 77:-d 80:+w 86:-w 90:e 100:+d 110:-d'
said play-arcade 'play: a player plays Claw crane for'
play play-freefall "in freefall" --play beach --aloft 1500 --frame-seconds 0.1 --frames 108
play play-wingsuit "gliding" --play beach --aloft 1500 --frame-seconds 0.1 --frames 300 \
    --script '110:f'
play play-parachute "under a parachute" --play beach --aloft 800 --frame-seconds 0.1 \
    --frames 250 --script '100:f 110:f'
# One unbroken fall from 1,500 m: freefall, wingsuit, parachute, sea.
play play-fall-to-sea "swimming" --play beach --aloft 1500 --frame-seconds 0.1 \
    --frames 1500 --script '110:f 500:f'
went_through play-fall-to-sea "in freefall" gliding "under a parachute"
# From the glass doors on Ocean Avenue up to a roof 57 m over it. A hall with flats is behind the
# same doors, so that the lift is the second line of the list there.
play play-lift "on foot" --play 34.016376,-118.500194,226 --frame-seconds 0.1 --frames 270 \
    --rule lift.sticks_share=0 --rule time.fixed_hour=17 --weather clear --script '110:e 118:2'
went_through play-lift "riding a lift"
said play-lift 'play: a player took a lift [0-9]* m up to a roof'
# From the sand beside the pier up one of its ladders.
play play-ladder "climbing" --play 34.008280,-118.497431,316 --frame-seconds 0.1 \
    --frames 160 --script '130:+w' --rule time.fixed_hour=14 --rule rescue.enabled=0
# Down from the edge of a roof in the Palisades by the hands. The player comes down between the
# solar panels and the edge.
play play-hang "climbing" --play 34.04567,-118.52576,225 --aloft 25 --frame-seconds 0.05 \
    --frames 365 --script '150:+w 165:+c' --rule character.safe_landing_speed_m_s=60 \
    --rule conflict.fall_knock_m_s=60 --rule time.fixed_hour=11 --weather clear
# Down from the edge of a roof in Santa Monica, hand over hand along it and round the
# corner of the building with one key held, and off its other side.
play play-corner "on foot" --play 34.022171,-118.486944,226 --aloft 25 --frame-seconds 0.05 \
    --frames 760 --script '150:+c 151:+w 330:-w 335:-c 380:+d 700:-d 705:c' \
    --rule character.safe_landing_speed_m_s=60 --rule conflict.fall_knock_m_s=60 \
    --rule time.fixed_hour=11 --weather clear
went_through play-corner climbing
said play-corner 'play: now falling at 34.0221[678], -118.4868[678]'
# Behind the wall of a house, along it and out round its end for a look.
play play-cover "on foot" --play 34.01485,-118.48361,315 --frame-seconds 0.05 --frames 210 \
    --script '100:+w 130:-w 132:+c 150:+d' --rule time.fixed_hour=11 --weather clear
# Onto the foot of an escalator at Expo/Bundy station, which carries them up.
play play-escalator "on foot" --play 34.031585,-118.453489,76 --frame-seconds 0.1 \
    --frames 190 --script '100:+w 125:-w' --rule time.fixed_hour=11 --weather clear
# Over the rim of the college's pool and into the water.
play play-pool "swimming" --play 34.01640,-118.47345,0 --frame-seconds 0.1 --frames 150 \
    --script '90:+w 91:+space 93:-space 125:-w' --rule time.fixed_hour=11 \
    --rule traffic.density=0 --weather clear
# A swimmer calls for help beside the player, and a lifeguard fetches them. They
# are quicker here than they are, for a shorter film.
play play-rescue "swimming" --play 34.00895,-118.4999,210 --frame-seconds 0.1 --frames 345 \
    --rule rescue.calls_an_hour=3600 --rule rescue.within_m=11 \
    --rule rescue.sets_out_after_s=1 --rule rescue.runs_m_s=15 --rule rescue.swims_m_s=5 \
    --rule time.fixed_hour=14 --weather clear
said play-rescue 'play: a swimmer is in trouble [0-9]* m off the beach' \
    'play: a lifeguard comes running from [0-9]* m away'
# Phase 4, stage 2: a real shop on the Third Street Promenade. The player
# walks in through its door, asks to be served and buys the first thing on
# the shelves; shops and people are out around them.
play play-shop "on foot" --play shop --frame-seconds 0.1 --frames 170 \
    --script '110:+w 127:-w 135:e 150:1'
said play-shop 'play: around the players [1-9][0-9]* shops have their doors open and [1-9][0-9]* people' \
    'play: a player bought a .* for \$[0-9.]* at .* and has \$[0-9.]* left' \
    'play: money is now \$'
echo "  $(grep -o 'a player bought .*' "$out/native-play-shop.log" | tail -n 1)"
# The third page of the counter: orders for people's front doors, customers to
# serve, and the shop itself.
play play-orders "on foot" --play shop --frame-seconds 0.1 --frames 175 \
    --rule time.fixed_hour=12.6 --script '110:+w 127:-w 135:e 145:9 152:9 158:1'
said play-orders 'play: a player set out with [1-9] orders* over [0-9]* m'
play play-own-shop "on foot" --play shop --frame-seconds 0.1 --frames 185 \
    --rule time.fixed_hour=12.6 --rule economy.starting_money=5000 \
    --script '110:+w 127:-w 135:e 145:9 152:9 160:3'
said play-own-shop 'play: a player bought a shop for \$[0-9.]*'
# Each customer asks for one thing of the one there is to reach for, whatever the shop sells.
play play-serve "on foot" --play shop --frame-seconds 0.1 --frames 285 \
    --rule time.fixed_hour=12.6 --rule till.within_reach=1 --rule till.most_of_each=1 \
    --script '110:+w 127:-w 135:e 145:9 152:9 158:2 240:1 250:1'
said play-serve 'play: money is now \$25[1-9]'
# The player turns round, types the name of a kind of place and is shown
# the way to the nearest one.
play play-find "on foot" --play shop --frame-seconds 0.1 --frames 165 \
    --script '110:+left 127:-left 130:t 132:c 134:a 136:f 138:e 140:enter'
said play-find 'play: the way to .* Cafe: [0-9]* m, about [0-9]* min on foot'
echo "  $(grep -o 'the way to .*' "$out/native-play-find.log" | tail -n 1)"
# The same with a gamepad, which spells the word with letters on the screen.
play play-find-pad "on foot" --play shop --frame-seconds 0.1 --frames 197 \
    --script '110:+left 127:-left 128:pad.start 130:pad.down 132:pad.down 134:pad.down
        136:pad.down
        138:pad.south 142:pad.down 144:pad.left 146:pad.left 148:pad.south 150:pad.up
        152:pad.left 154:pad.left 156:pad.south 158:pad.right 160:pad.right 162:pad.right
        164:pad.south 166:pad.up 168:pad.left 170:pad.south 172:pad.start'
said play-find-pad 'play: the way to .* Cafe: [0-9]* m, about [0-9]* min on foot'
# Goes through the menu to how the player looks, and chooses other hair, a top and a hat.
play play-look "on foot" --play 34.01628,-118.49685,135 --weather clear --frame-seconds 0.1 \
    --rule time.fixed_hour=12.6 --rule street.markets=0 --frames 110 \
    --script '40:escape 44:9 48:1 52:4 56:8 60:9 64:1 68:2'
# The player takes out the phone, looks at the weather and calls a cab to the
# beach, where cabs are not seen to drive.
play play-phone "on foot" --play shop --frame-seconds 0.1 --frames 300 \
    --script '110:n 114:1 118:9 122:3 126:2' --rule economy.starting_money=60 \
    --rule cab.drives=0
said play-phone 'play: a cab took a player to Santa Monica Beach for \$[0-9.]*'
# A cab comes along the streets, the player walks up to it and gets in, and it drives off
# with them.
play play-cab "riding a bus" --play 34.031433,-118.497671,199 --frame-seconds 0.1 --frames 1000 \
    --script '110:n 122:3 126:2 600:+w 650:-w 660:e' --rule economy.starting_money=90 \
    --rule time.fixed_hour=11 --rule traffic.parked_share=0
said play-cab 'play: a cab set out [0-9]* m from a player' \
    'play: a cab stands at .*, [0-9]* m from the player who called it' \
    'play: a player got on a cab' 'play: still riding a bus at .* further on'
# The player drives people for money: somebody near walks up to the car, and wants to go no
# farther than round the corner.
play play-fares "driving" --play street --frame-seconds 0.1 --frames 420 \
    --script '60:n 64:6 100:+w 100:+d 125:-w 125:-d 128:e' --rule time.fixed_hour=11 \
    --rule traffic.density=0 --rule fares.least_away_m=8 --rule fares.least_ride_m=5 \
    --rule fares.most_ride_m=39
said play-fares 'play: someone at .*, [0-9]* m from a player, wants a ride' \
    'play: a player drove someone to .* for \$[0-9.]*'
# Somebody snatches a bag in the street as soon as two people pass each other.
play play-thief "on foot" --play 34.01835,-118.49927,130 --rule time.fixed_hour=11 \
    --rule theft.every_minutes=0 --rule theft.snatches_within_m=12 --weather clear \
    --frame-seconds 0.1 --frames 125
said play-thief 'play: a thief snatched a bag at'
# The player walks over the sand with a metal detector until it tells of something.
play play-detector "on foot" --play beach --rule time.fixed_hour=11 --weather clear \
    --rule economy.starter_gear=0 --carry metal-detector --frame-seconds 0.1 --frames 300 \
    --script '100:+w 290:-w'
said play-detector 'play: a metal detector tells a player of something in the ground'
# By night skunks are about in town, and one sprays whoever is near.
play play-skunk "on foot" --play 34.033704,-118.496650,0 --time 2024-06-20T19:00Z \
    --rule time.fixed_hour=19.2 --rule wildlife.density=50 --rule wildlife.skunk_share=1 \
    --rule skunk.sprays_within_m=60 --rule wildlife.most_animals=120 \
    --weather clear --frame-seconds 0.1 --frames 100
said play-skunk 'play: a skunk is about [0-9]* m from a player' \
    'play: a skunk sprayed a player'
# Pelicans fly in a line over the bay and fall on fish beside the pier. In the picture four of them
# are over the player.
play play-pelicans "swimming" --play 34.00875,-118.49925,137 --time 2024-07-15T20:00Z \
    --rule time.fixed_hour=9 --rule wildlife.density=50 --rule wildlife.most_animals=60 \
    --weather clear --frame-seconds 0.1 --frames 98
said play-pelicans 'play: a pelican plunges for a fish at'
# A shoal of fish comes up off the beach, a dark patch that splashes under a wheel of birds, and
# gulls and pelicans come to it from farther off.
play play-shoal "swimming" --play 34.0053,-118.5029,225 --time 2024-07-15T20:00Z \
    --rule time.fixed_hour=14 --weather clear --frame-seconds 0.25 --frames 980
said play-shoal 'play: [a-z ]*s come to a shoal of fish [0-9]* m from a player'
# Hail comes down in a thunderstorm, bounces and lies about the player.
play play-hail "on foot" --play 34.01637,-118.49694,315 --time 2024-02-04T20:00Z \
    --rule time.fixed_hour=14 --weather storm --frame-seconds 0.25 --frames 470
# Early in the morning sea lions lie on the sand near the pier, and make for the
# water when the player walks up to them.
# The picture is taken while one still lies there.
play play-haulout-lies "on foot" --play 34.01132,-118.50023,225 --frame-seconds 0.1 --frames 215 \
    --script '110:+w' --rule time.fixed_hour=8.3 --rule haulout.beach_share=1 --rule haulout.seal_share=0 \
    --rule rescue.enabled=0 --weather clear
said play-haulout-lies 'play: sea lions on the sand [0-9]* m from a player'
play play-haulout "on foot" --play 34.01132,-118.50023,250 --frame-seconds 0.1 --frames 500 \
    --script '110:+w 400:-w' --rule time.fixed_hour=8.3 --rule haulout.beach_share=1 --rule haulout.seal_share=0 \
    --rule rescue.enabled=0 --weather clear
said play-haulout 'play: sea lions on the sand [0-9]* m from a player' \
    'play: the sea lions on the sand make for the water'
# The player takes a picture of the street with the phone and one of themselves, and
# the album is there the next time.
rm -rf "$out/kept-pictures"
play play-phone-camera "on foot" --play street --frame-seconds 0.1 --frames 170 \
    --settings "$out/kept-pictures" --weather clear \
    --script '110:n 118:9 124:1 130:space 136:v 142:space 150:p 156:n 162:9'
said play-phone-camera 'play: The picture is in your phone'
[ "$(grep -c '^picture' "$out/kept-pictures/studio/index")" = 2 ] \
    || { echo "play-phone-camera: the album does not hold two pictures" >&2; exit 1; }
# The player keeps what has just happened, cuts a second of it with the camera
# beside the road and the street behind blurred, and has a film written.
play play-cut-film "on foot" --play street --frame-seconds 0.1 --frames 520 \
    --settings "$out/kept-pictures" --pictures "$out/kept-pictures" \
    --script '100:+w 140:-w 145:f8 150:n 157:9 163:5 169:1 178:g 182:1 184:3 186:3 188:5 192:2
        196:7 200:0 204:0 208:6 214:3'
said play-cut-film 'album: [0-9.]* seconds are kept' 'film: 2[34] pictures, [0-9.]* s of sound. The film goes to .*kept-pictures'
# The player digs a hole in the sand with a spade.
play play-dig "on foot" --play beach --frame-seconds 0.1 --frames 194 \
    --rule economy.starter_gear=0 --carry spade \
    --script '105:+down 108:-down 110:r 119:r 128:r 137:r 146:r 155:r 164:r 173:r 183:+left 190:-left'
said play-dig 'play: a player digs in the sand at'
# The player builds a hut of lumber on the beach: a floor, a wall and a roof on it.
play play-build "on foot" --play beach --frame-seconds 0.1 --frames 190 --weather clear \
    --rule economy.starter_gear=0 --rule time.fixed_hour=15 --carry lumber:9 \
    --script '100:r 110:q 115:r 120:+left 128:-left 135:r 140:+right 156:-right 162:r 170:+down 176:-down'
said play-build 'play: a player put up a floor at' 'play: a player put up a wall at'
# The player tosses a coin into the fountain in the middle of the university.
play play-wish "on foot" --play 34.072150,-118.442550,0 --frame-seconds 0.1 --frames 105 \
    --weather clear --rule time.fixed_hour=11 --script '100:e'
said play-wish 'play: a player tossed a coin into a fountain at'
# The player gets out of the car at a parking meter, walks round to it and pays for an hour.
play play-meter "on foot" --play 34.017256,-118.496134,136 --frame-seconds 0.1 --frames 205 \
    --weather clear --rule time.fixed_hour=12 --rule traffic.density=0 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 140:e
              144:+w 157:-w 157:+d 172:-d 172:+s 185:-s 188:e'
said play-meter 'play: a player paid $2.00 at a parking meter'
# In January the player picks two oranges from a tree in a front garden.
play play-orange "on foot" --play 34.024054,-118.491088,0 --time 2024-01-20T19:00Z \
    --frame-seconds 0.1 --frames 118 --weather clear --script '100:e 110:e'
said play-orange 'play: a player picked an orange'
# They dig a bed in the same garden, sow beans in it, and plant a lemon tree.
play play-bed "on foot" --play 34.024054,-118.491088,180 --frame-seconds 0.1 --frames 130 \
    --rule time.fixed_hour=12 --weather clear --rule economy.starter_gear=0 \
    --carry bean-seeds --script '100:r'
said play-bed 'play: a player in a garden was told: You sow it. Keep the soil moist'
play play-young-tree "on foot" --play 34.024054,-118.491088,180 --frame-seconds 0.1 --frames 130 \
    --rule time.fixed_hour=12 --weather clear --rule economy.starter_gear=0 \
    --carry young-lemon-tree --script '100:r'
said play-young-tree 'play: a player in a garden was told: You plant it. It grows over the years'
# A storm tears a limb off a tree in the street.
play play-gale "on foot" --play 34.024054,-118.491088,0 --frame-seconds 0.1 --frames 300 \
    --rule time.fixed_hour=12 --weather storm --rule growth.storms_from_m_s=1
said play-gale 'play: the wind tore a limb off a'
# After days of a storm a bank in the canyon comes down, and mud runs over the road. It is a
# soft one: the banks of firm rock farther down the road mostly hold.
play play-mud "on foot" --play 34.0325,-118.5180,159 --frame-seconds 0.1 --frames 420 \
    --rule time.fixed_hour=12 --weather storm --rule slide.an_hour=5000
said play-mud 'play: mud runs out over the road at'
# The player builds a sandcastle on the beach, a bucketful at a time, and looks at it.
play play-sandcastle "on foot" --play beach --frame-seconds 0.1 --frames 236 --weather clear \
    --rule economy.starter_gear=0 --rule time.fixed_hour=15 --carry sand-bucket \
    --script '100:+down 105:-down 108:r 120:r 132:r 144:r 156:r 168:r 180:r 192:r 204:r 216:r'
said play-sandcastle 'play: a player finished a sandcastle at'
# The player gets into an electric car at the kerb, out again, and plugs it in at
# the street light beside it.
play play-charge "on foot" --play 34.007852,-118.487944,50 --rule time.fixed_hour=15 \
    --weather clear --frame-seconds 0.1 --frames 222 \
    --script '100:+w 160:-w 168:e 185:e 200:e 210:3'
went_through play-charge driving
said play-charge 'play: a player plugged an electric car in'
# On a warm afternoon a rattlesnake in the hills rattles at the player who comes
# up to it.
play play-snake "on foot" --play 34.057998,-118.560265,0 --frame-seconds 0.1 --frames 190 \
    --script '110:+w 184:-w' --rule snakes.hill_share=1 --rule time.fixed_hour=14.5 \
    --weather clear
said play-snake 'play: a rattlesnake rattles at a player'
# On the morning of 8 April 2024 the moon covered half of the sun over the pier.
play play-eclipse "on foot" --play 34.0106,-118.4966,150 --time 2024-04-08T18:12Z \
    --frame-seconds 0.1 --frames 134 --weather clear \
    --script '100:p 104:+up 113:-up 131:h'
said play-eclipse 'play: an eclipse over the players: The moon is passing before the sun'
# A tree by the street burns, and a fire engine comes and puts it out.
# The picture is taken as the engine arrives.
play play-tree-alight "on foot" --play 34.01835,-118.49927,178 --frame-seconds 0.1 --frames 330 \
    --scenario-file scenarios/what-if-tree-fire.scenario --rule fire.spread_scale=0.2 \
    --rule brigade.sets_out_after_s=1 --rule time.fixed_hour=14 --weather clear
said play-tree-alight 'play: a fire engine set out [0-9]* m from a fire'
play play-tree-fire "on foot" --play 34.01835,-118.49927,295 --frame-seconds 0.1 --frames 640 \
    --scenario-file scenarios/what-if-tree-fire.scenario --rule fire.spread_scale=0.2 \
    --rule brigade.sets_out_after_s=1 --rule time.fixed_hour=14 --weather clear
said play-tree-fire 'play: a fire engine came after [0-9]* s' 'play: a fire crew put out a tree'
# The player lifts a crate off the road, sets it down behind the parked car,
# ties the two together with a rope from the bag and drives off with it. The
# picture is of the road: nobody steers, and further on the car meets a tree.
play play-tow "driving" --play street --carry rope --frame-seconds 0.1 --frames 355 \
    --weather clear --rule economy.starter_gear=0 --rule traffic.density=0 \
    --script '60:+w 74:-w 85:+a 97:-a 110:+c 114:e 125:-c 130:+s 145:-s 150:+d 172:-d 180:e
              200:i 205:1 210:i 215:+d 221:-d 230:+w 246:-w 262:i 267:1 272:i 280:e 285:+w'
said play-tow 'play: a player lifted something of' 'play: a player tied a rope between two things' \
    'play: still driving at .* m further on'
did_not_say play-tow 'in a crash'
fi

if wanted desktop; then
step "desktop client: the test scene"
rm -f "$out/native-test-scene.png"
desktop "$out/native-test-scene.log" --test-scene --capture "$out/native-test-scene.png" --frames 120
not_blank "$out/native-test-scene.png"
fi

if wanted browser || [ "$part" = play ] || [ "$part" = together ] || [ "$part" = scale ] || [ "$part" = servers ] || [ "$part" = greater ] || [ "$part" = secure ]; then
step "browser client: build"
ci/build-web.sh > "$out/web-build.log" 2>&1
echo "built; see $out/web-build.log"
fi

if wanted browser; then
step "browser client: the Earth"
for view in $web_views; do
    rm -f "$out/web-$view.png"
    node ci/web-capture.mjs apps/client-web/dist "$out/web-$view.png" --tiles "$tiles" \
        --query "view=$view&fixed-detail" --wait-for "terrain settled" --seconds 1800 \
        | tee "$out/web-$view.log"
    not_blank "$out/web-$view.png"
    fits_browser_memory "$view"
done
fi

if wanted browser || [ "$part" = play ]; then
step "browser client: play"
rm -f "$out/web-play-beach.png"
node ci/web-capture.mjs apps/client-web/dist "$out/web-play-beach.png" --tiles "$tiles" \
    --query "play=beach&fixed-detail" --wait-for "terrain settled" --seconds 1800 \
    | tee "$out/web-play-beach.log"
not_blank "$out/web-play-beach.png"
if ! grep -q 'play: now on foot at' "$out/web-play-beach.log"; then
    echo "play in the browser: the player never stood on the beach" >&2
    exit 1
fi
on_the_ground "play in the browser" "$out/web-play-beach.log"
fits_browser_memory play-beach
fi

if wanted browser; then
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

step "dedicated server: a ban outlasts the server"
# Bo is banned, and the server is stopped and started again on the same
# list. The same device under another name must be told it is banned, and
# must be let in once the ban is lifted.
bans="$out/bans.txt"
moderators="$out/moderators.txt"
servers="$out/servers.txt"
console="$out/bans-console"
rm -f "$bans" "$moderators" "$servers" "$console" "$out"/bans-*.log
serving=""
stop_serving() {
    # In a group: a redirection on a bare exec would stay on the gate itself.
    { exec 9>&-; } 2>/dev/null || true
    [ -z "$serving" ] || { kill "$serving" 2>/dev/null || true; wait "$serving" 2>/dev/null || true; }
    serving=""
    rm -f "$console"
}
trap stop_serving EXIT
# Starts the server, writing its log to $1, and sets $address.
serve_bans() {
    mkfifo "$console"
    target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 --play street \
        --name "The door" --bans "$bans" --moderators "$moderators" < "$console" > "$1" 2>&1 &
    serving=$!
    exec 9> "$console"
    bans_say "$1" 'listening on ws://'
    address="$(sed -n 's/.*listening on \(ws:[^,]*\),.*/\1/p' "$1" | head -n 1)"
}
# Waits a minute at most for the log $1 to say $2.
bans_say() {
    local waited=0
    until grep -q "$2" "$1" 2>/dev/null; do
        [ "$waited" -lt 60 ] || { echo "bans: $1 never said \"$2\"" >&2; exit 1; }
        sleep 1
        waited=$((waited + 1))
    done
}
# Has the device numbered 9020 try to join as $1, writing its log to $2.
bans_join() {
    target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 600 \
        --connect "$address" --name "$1" --token 9020 > "$2" 2>&1 || true
}
serve_bans "$out/bans-first.log"
bans_join Bo "$out/bans-Bo.log" &
joining=$!
bans_say "$out/bans-first.log" 'lobby: Bo joined'
echo "ban Bo" >&9
wait "$joining"
grep -q 'session: refused: You have been banned from this server' "$out/bans-Bo.log" \
    || { echo "bans: Bo was never told of the ban" >&2; exit 1; }
stop_serving
serve_bans "$out/bans-second.log"
bans_join Robert "$out/bans-Robert.log"
grep -q 'session: refused: You are banned from this server' "$out/bans-Robert.log" \
    || { echo "bans: the banned device was let in after the server started again" >&2; exit 1; }
echo "unban Bo" >&9
bans_say "$out/bans-second.log" 'lobby: Bo may come back'
bans_join Bo "$out/bans-back.log"
grep -q 'session: welcomed to "The door" as Bo' "$out/bans-back.log" \
    || { echo "bans: Bo was kept out after the ban was lifted" >&2; exit 1; }

# Another device chooses this server from a list, by the number it has
# there: the first on the list is not there to be chosen. While it is in,
# whoever runs the server makes it a moderator, which is kept.
printf '# Servers\nws://127.0.0.1:1 nobody\n%s ours\n' "$address" > "$servers"
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 900 \
    --servers "$servers" --name Chooser --token 9021 --script '200:1 300:2' \
    > "$out/bans-chooser.log" 2>&1 &
joining=$!
bans_say "$out/bans-second.log" 'lobby: Chooser joined'
echo "moderator Chooser" >&9
bans_say "$out/bans-second.log" 'lobby: Chooser is a moderator'
wait "$joining"
grep -q 'session: welcomed to "The door" as Chooser' "$out/bans-chooser.log" \
    || { echo "servers: the server chosen from the list was not joined" >&2; exit 1; }
stop_serving
grep -q '^000000000000233d Chooser$' "$moderators" \
    || { echo "moderators: the moderator was not kept" >&2; exit 1; }
trap - EXIT
if [ "$(grep -vc '^#' "$bans")" -ne 0 ]; then
    echo "bans: the lifted ban is still in the file" >&2
    exit 1
fi
rm -f "$bans" "$moderators" "$servers"
echo "  Bo: $(sed -n 's/.*session: \(refused: .*\)/\1/p' "$out/bans-Bo.log" "$out/bans-Robert.log" | tr '\n' ' ')then welcomed, and chose the server from a list"

step "dedicated server: a challenge is shared, outlasts the server and is played by another"
# Ann lays a run out, tries it and shares it. The server is stopped and started again with the
# same file, and Bo finds the challenge there, plays it and is given the best time.
shared="$out/shared-challenges.txt"
rm -rf "$shared" "$out"/shared-*.log "$out/shared-Ann" "$out/shared-Bo"
trap stop_serving EXIT
serve_challenges() {
    mkfifo "$console"
    target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 \
        --play 34.01413,-118.49999,315 --name "The board" --challenges "$shared" \
        < "$console" > "$1" 2>&1 &
    serving=$!
    exec 9> "$console"
    bans_say "$1" 'listening on ws://'
    address="$(sed -n 's/.*listening on \(ws:[^,]*\),.*/\1/p' "$1" | head -n 1)"
}
# Has a player called $1 with the device $2 do $4 in $3 frames.
share_as() {
    target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames "$3" \
        --settings "$out/shared-$1" --connect "$address" --name "$1" --token "$2" \
        --script "$4" > "$out/shared-$1.log" 2>&1 || true
}
serve_challenges "$out/shared-first.log"
share_as Ann 9022 1900 \
    '200:+w 430:-w 460:u 480:1 500:1 520:+w 900:-w 930:u 950:1 980:u 1000:3 1080:+w 1700:-w 1720:u 1740:5 1760:1'
stop_serving
grep -q 'Ann shares the challenge' "$out/shared-first.log" && grep -q '^shared 1 ' "$shared" \
    || { echo "challenges: Ann's was not shared and kept" >&2; exit 1; }
serve_challenges "$out/shared-second.log"
share_as Bo 9023 1500 '200:u 220:4 260:1 300:1 380:+w 1100:-w'
stop_serving
trap - EXIT
grep -q 'Bo has the best time on "My challenge"' "$out/shared-second.log" && grep -q '^best .* Bo$' "$shared" \
    || { echo "challenges: Bo did not find and finish Ann's challenge" >&2; exit 1; }
grep 'best time' "$out/shared-second.log" | sed 's/.*play: /  /'

step "dedicated server: a world outlasts its server"
# Ann drives the car up the street and gets out. The server is asked to stop, and is started
# again on the same folder: she stands where she stood, and the car she left is beside her to
# get into.
world="$out/world"
rm -rf "$world" "$out"/world-*.log
trap stop_serving EXIT
serve_world() {
    mkfifo "$console"
    target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 --play street \
        --name "The lasting bay" --world "$world" < "$console" > "$1" 2>&1 &
    serving=$!
    exec 9> "$console"
    bans_say "$1" 'listening on ws://'
    address="$(sed -n 's/.*listening on \(ws:[^,]*\),.*/\1/p' "$1" | head -n 1)"
}
# Has Ann do $2 for $1 frames, writing her log to $3.
world_as_ann() {
    target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames "$1" \
        --connect "$address" --name Ann --token 9031 --script "$2" > "$3" 2>&1 || true
}
serve_world "$out/world-first.log"
world_as_ann 1100 "200:+w 200:+d 325:-w 325:-d 370:e 420:+w 560:-w 560:+space 1000:-space 1010:e" "$out/world-Ann.log"
kill -TERM "$serving"
bans_say "$out/world-first.log" '^stopping'
# A second request would end it at once, before it has saved.
wait "$serving" || true
stop_serving
ls "$world"/*.owsv > /dev/null 2>&1 || { echo "world: nothing was saved" >&2; exit 1; }
serve_world "$out/world-second.log"
# If it was knocked in traffic it is looked over first, and the first choice is to get in.
world_as_ann 500 '300:e 330:1' "$out/world-Ann-again.log"
stop_serving
# Where she last was on foot, and where she first was the next time, as one number each.
stood() { sed -n 's/.*play: now on foot at \([-0-9.]*\), \([-0-9.]*\),.*/\1 \2/p' "$1" | "$2" -n 1; }
echo "$(stood "$out/world-Ann.log" tail) $(stood "$out/world-Ann-again.log" head)" | awk '
    { n = ($3 - $1) * 111000; e = ($4 - $2) * 92000; m = sqrt(n * n + e * e) }
    END {
        if (NF != 4 || m > 5) { print "world: Ann came back " m " m from where she was" > "/dev/stderr"; exit 1 }
        printf "  Ann came back %.1f m from where she was\n", m
    }'
grep -q 'play: now driving' "$out/world-Ann-again.log" \
    || { echo "world: the car Ann left was not beside her" >&2; exit 1; }
if grep '^\[\(warning\|error\)\]' "$out"/world-*.log >&2; then
    echo "world: something was amiss" >&2
    exit 1
fi
trap - EXIT

step "dedicated server: friends come in by invitation, and into a player's own game"
# A server lets in only the invited. Ann comes by the link it prints and Bo after her: he starts
# beside her, is told of the place she marks, and is shown the way to her. A stranger is
# refused, and so is whoever comes by a link that was replaced. Then Dee opens a game of her own
# and Fay joins that.
rm -f "$out"/friends-*.log
friend() {
    # A player called $1 with the device $2 comes by the link $3 for $4 frames and does $5.
    target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames "$4" \
        --connect "$3" --name "$1" --token "$2" --script "$5" > "$out/friends-$1.log" 2>&1 || true
}
link_in() { sed -n 's/^friends come in by //p' "$1" | tail -n 1; }
mkfifo "$console"
target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 --play street --private \
    < "$console" > "$out/friends-server.log" 2>&1 &
serving=$!
trap stop_serving EXIT
exec 9> "$console"
bans_say "$out/friends-server.log" 'friends come in by'
link="$(link_in "$out/friends-server.log")"
friend Eve 9040 "${link%%/\?*}" 300 '1:l' &
stranger=$!
friend Ann 9041 "$link" 2700 '600:+w 900:-w 1500:j 1560:+shift 1562:+w 1950:-w' &
first=$!
bans_say "$out/friends-server.log" 'lobby: Ann joined'
sleep 14
friend Bo 9042 "$link" 1700 '1080:y 1110:1 1140:1' &
second=$!
wait "$stranger"
bans_say "$out/friends-server.log" 'lobby: Bo joined'
echo invitation >&9
sleep 2
friend Cy 9043 "$link" 300 '1:l'
wait "$first" "$second"
stop_serving
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 2000 --play beach \
    --host 127.0.0.1:0 --name Dee --token 9044 > "$out/friends-Dee.log" 2>&1 &
serving=$!
bans_say "$out/friends-Dee.log" 'play: now on foot'
friend Fay 9045 "$(link_in "$out/friends-Dee.log")" 900 '1:l'
wait "$serving"
serving=""
trap - EXIT
if grep '^\[\(warning\|error\)\]' "$out"/friends-*.log >&2; then
    echo "friends: problems were reported" >&2
    exit 1
fi
friend_said() {
    grep -q "$2" "$out/friends-$1.log" \
        || { echo "friends: the log of $1 never says: $2" >&2; exit 1; }
}
friend_said Eve 'session: refused: Only invited players'
friend_said Bo 'group: You are in a group with Ann'
friend_said Bo 'group: Ann marked a place'
friend_said Bo 'play: the way to Ann'
friend_said Ann 'group: You are in a group with Bo'
friend_said Cy 'session: refused: This invitation is not good any more'
friend_said Fay 'session: welcomed to "The game of Dee" as Fay'
friend_said Fay 'group: You are in a group with Dee'
friend_said Dee 'group: You are in a group with Fay'
echo "  $(grep -o 'the way to Ann: .*' "$out/friends-Bo.log" | head -n 1)"

step "dedicated server: a friend rides along, and two take on one mission"
# Ann gets in the car on the street and Bo gets in beside her. Then, on the beach, Ann takes on
# a mission with Bo next to her, who is told of it as she is.
two_friends() {
    # On $1, Ann does $2 and Bo, who comes by the same link a little later, does $3.
    target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 --play "$1" --private \
        --rule time.fixed_hour=14 < /dev/null > "$out/friends-server.log" 2>&1 &
    serving=$!
    trap stop_serving EXIT
    bans_say "$out/friends-server.log" 'friends come in by'
    link="$(link_in "$out/friends-server.log")"
    friend Ann 9041 "$link" 2400 "$2" &
    first=$!
    bans_say "$out/friends-server.log" 'lobby: Ann joined'
    sleep 6
    friend Bo 9042 "$link" 1500 "$3" &
    second=$!
    wait "$first" "$second"
    stop_serving
    trap - EXIT
    if grep '^\[\(warning\|error\)\]' "$out"/friends-{server,Ann,Bo}.log >&2; then
        echo "friends: problems were reported on $1" >&2
        exit 1
    fi
}
rm -f "$out"/friends-*.log
two_friends street '600:+w 600:+d 750:-w 750:-d 780:e' '400:+w 400:+a 450:-w 450:-a 500:e'
friend_said Ann 'play: now driving'
friend_said Bo 'play: now riding along'
friend_said server 'play: a player rides along with a friend'
two_friends 34.012628,-118.498505,225 '1000:e 1040:1' '1:l'
friend_said server 'play: a player takes on the mission "The ring in the sand"'
friend_said server 'play: a player joins the mission of a friend'
echo "  $(grep -o 'a player takes on the mission.*' "$out/friends-server.log")"

step "dedicated server: a desktop player over UDP on a poor line"
# Two in a hundred datagrams are lost each way and every one is 40 ms late.
# What the player presses must still reach the server, whose log says that
# they joined a game, and another player must come in over WebSocket at the
# same door.
rm -f "$out"/udp-*.log
target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 --play 34.009762,-118.498245,135 \
    --name "The sand" < /dev/null > "$out/udp-server.log" 2>&1 &
serving=$!
trap stop_serving EXIT
bans_say "$out/udp-server.log" 'listening on ws://'
address="$(sed -n 's/.*listening on \(ws:[^,]*\),.*/\1/p' "$out/udp-server.log" | head -n 1)"
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 1200 \
    --connect "udp${address#ws}" --loss-percent 2 --lag-ms 40 --name Uma --token 9031 \
    --script '700:e' > "$out/udp-Uma.log" 2>&1 &
joining=$!
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 1200 \
    --connect "$address" --name Wes --token 9032 > "$out/udp-Wes.log" 2>&1
wait "$joining"
stop_serving
trap - EXIT
if grep '^\[\(warning\|error\)\]' "$out"/udp-*.log >&2; then
    echo "udp: problems were reported" >&2
    exit 1
fi
for name in Uma Wes; do
    grep -q "session: welcomed to \"The sand\" as $name" "$out/udp-$name.log" \
        || { echo "udp: $name was never welcomed" >&2; exit 1; }
    grep -q 'session: 2 here' "$out/udp-$name.log" \
        || { echo "udp: $name was never told of the other" >&2; exit 1; }
    on_the_ground "udp: $name" "$out/udp-$name.log"
done
grep -q 'play: a player joined a volleyball game' "$out/udp-server.log" \
    || { echo "udp: what Uma pressed never reached the server" >&2; exit 1; }
echo "  $(grep -o 'lobby: Uma joined.*' "$out/udp-server.log")"
fi

if wanted living; then
step "living world: a street in the rain and in the dry"
# The evening of 5 February 2024 in the weather of seed 2024, which rains
# from the afternoon on. The same moment with the weather held clear must
# be the brighter frame.
evening="--play street --time 2024-02-06T01:20Z --weather-seed 2024 --rule traffic.density=3 --frames 300"
# shellcheck disable=SC2086
play play-rain "on foot" $evening
said play-rain 'play: it is 17:[0-9][0-9] on 5 February 2024: rain' \
    'play: [1-9][0-9]* cars are on the roads around the players'
# shellcheck disable=SC2086
play play-clear "on foot" $evening --weather clear
said play-clear 'play: it is 17:[0-9][0-9] on 5 February 2024: clear'
brightness() { convert "$1" -colorspace Gray -format '%[fx:mean]' info:; }
wet="$(brightness "$out/native-play-rain.png")"
dry="$(brightness "$out/native-play-clear.png")"
if ! awk -v w="$wet" -v d="$dry" 'BEGIN { exit !(w < d * 0.95) }'; then
    echo "the street in the rain (brightness $wet) is not darker than in the dry ($dry)" >&2
    exit 1
fi
echo "  brightness $wet in the rain, $dry in the dry"
echo "  $(grep -o 'it is 17:.*' "$out/native-play-rain.log" | head -n 1)"
echo "  $(grep -o '[0-9]* cars are on the roads.*' "$out/native-play-rain.log" | tail -n 1)"

step "living world: a front seen coming, dust in a dry wind, and hot air over a street"
play play-front "on foot" --play 34.00950,-118.49890,290 --time 2024-03-28T16:44Z \
    --frame-seconds 0.1 --frames 70
said play-front 'sky: rain or fog far off is in sight' \
    'play: it is 08:[0-9][0-9] on 28 March 2024: overcast'
play play-dust "on foot" --play 34.0112,-118.4995,150 --time 2024-11-01T17:35Z \
    --frame-seconds 0.1 --frames 70
said play-dust 'sky: the wind drives sand or dust along the ground'
play play-heat "on foot" --play street --time 2024-09-21T21:00Z \
    --frame-seconds 0.1 --frames 70
said play-heat 'sky: the air wavers over hot ground'

step "living world: low cloud off the sea from under it and over it, and lightning"
# A June morning on the beach is grey. Over the hills behind it, above the
# cloud, the same moment is clear, and the brighter for the white below.
june="--time 2024-06-10T15:30Z --weather marine-layer"
# shellcheck disable=SC2086
play play-under-cloud "on foot" --play 34.00985,-118.49862,330 $june \
    --frame-seconds 0.1 --frames 100
said play-under-cloud 'play: it is .*: low cloud off the sea'
# shellcheck disable=SC2086
play play-over-cloud "in freefall" --play 34.0150,-118.5450,330 --aloft 900 $june \
    --frame-seconds 0.1 --frames 60
under="$(brightness "$out/native-play-under-cloud.png")"
over="$(brightness "$out/native-play-over-cloud.png")"
if ! awk -v u="$under" -v o="$over" 'BEGIN { exit !(o > u * 1.2) }'; then
    echo "it is no brighter over the low cloud ($over) than under it ($under)" >&2
    exit 1
fi
echo "  brightness $under under the low cloud, $over over it"
# Lightning falls at the same moments for everyone: 4.4 seconds in, 2.8 km off.
play play-lightning "on foot" --play 34.00985,-118.49862,253 --time 2024-02-06T02:05Z \
    --weather storm --frame-seconds 0.04 --frames 112
said play-lightning 'earth_viewer: lightning 2\.8 km away'
echo "  $(grep -o 'lightning .* away' "$out/native-play-lightning.log" | head -n 1)"

step "living world: a scripted scenario, recorded and played back"
# The scenario's script sets the hour, speaks to the player, pays for each
# step and brings on a storm. The player walks, runs and waits for it.
rm -f "$out/storm-run.owrp"
play play-storm "on foot" --play street --scenario-file scenarios/storm-run.scenario \
    --record "$out/storm-run.owrp" --frame-seconds 0.1 --frames 420 \
    --script '110:+w 150:+shift 200:-w 200:-shift'
said play-storm 'play: script: the storm breaks' 'play: the weather turns at .*: a storm' \
    'play: money is now \$280.00' 'play: recorded the session to '
echo "  $(grep -o 'recorded the session.*' "$out/native-play-storm.log")"
target/debug/earth-server --replay "$out/storm-run.owrp" --tiles "$tiles" \
    > "$out/server-replay.log" 2> "$out/server-replay.err" || {
    cat "$out/server-replay.log" "$out/server-replay.err" >&2
    echo "the server did not play the recording back to the same world" >&2
    exit 1
}
if grep -q '^\[\(warning\|error\)\]' "$out/server-replay.err"; then
    echo "the replay reported problems:" >&2
    grep '^\[\(warning\|error\)\]' "$out/server-replay.err" >&2
    exit 1
fi
grep -q 'the replay matched the recording' "$out/server-replay.log"
sed 's/^/  /' "$out/server-replay.log"

step "living world: a mod is used, recorded and played back"
# The skate plaza that ships: its stand lends the player a board, and a
# recording that holds the mod comes to the same world without its file. A mod
# with a fault is found before it is played.
rm -f "$out/mod.owrp"
target/debug/earth-server --check-mod mods/skate-plaza.mod > "$out/check-mod.log"
printf 'mod bad\ntitle Bad\nversion 1\nfor 1\nrules\ntrafic.density 1\nend rules\n' > "$out/bad.mod"
if target/debug/earth-server --check-mod "$out/bad.mod" > /dev/null 2> "$out/bad-mod.log"; then
    echo "a mod with a rule that is not there passed" >&2
    exit 1
fi
grep -q 'there is no rule trafic.density' "$out/bad-mod.log"
play play-mod "on foot" --play 34.0113666,-118.4983865,315 --mod skate-plaza --mod quiet-streets \
    --record "$out/mod.owrp" --frame-seconds 0.1 --frames 200 --script '150:e'
said play-mod 'mods: skate-plaza 1.0.0 is in use' 'session: Mods in this world: Skate plaza, Quiet streets' \
    'mods: skate-plaza: a board is lent'
target/debug/earth-server --replay "$out/mod.owrp" --tiles "$tiles" > "$out/server-mod-replay.log" \
    2> "$out/server-mod-replay.err"
echo "  $(tail -1 "$out/server-mod-replay.log")"

step "living world: mods are begun, put in one file and played together"
# One of every kind is begun and passes as it is. The one with an event goes
# into a bundle and is played from there: its board is read, a hunt is begun on
# the panel, and everybody near is told. With it is the contest, which changes
# the skate plaza and brings it. The mods are then played back from the
# recording, without their files.
rm -rf "$out/mods" "$out/mods.owrp"
for kind in stand place item rules event change; do
    target/debug/earth-mod new "a-$kind" --kind "$kind" --out "$out/mods" > /dev/null
done
target/debug/earth-mod check "$out"/mods/* plaza-contest > "$out/check-mods.log" 2> "$out/check-mods.err"
grep -q 'They are laid down in this order: ' "$out/check-mods.log"
target/debug/earth-mod bundle "$out/mods/a-event" --out "$out/mods/a-event.zip" > /dev/null 2>&1
play_unseen mods --play 34.01075,-118.49794,315 --mod "$out/mods/a-event.zip" --mod plaza-contest \
    --record "$out/mods.owrp" --frame-seconds 0.1 --frames 300 --script '150:e 170:1'
said mods 'mods: a-event 1.0.0 is in use' 'mods: skate-plaza 1.0.0 is in use' \
    'session: Mods in this world: .*A event.*Plaza contest' 'mods: a-event: the event hunt begins'
target/debug/earth-server --replay "$out/mods.owrp" --tiles "$tiles" > "$out/server-mods-replay.log" \
    2> "$out/server-mods-replay.err"
echo "  $(tail -1 "$out/server-mods-replay.log")"

step "living world: every timed scenario can be finished"
ci/scenarios.sh "$out/scenarios"

step "living world: a run is kept, and watched again another day"
# The player sprints out along the beach path and back with nothing drawn, and the run is
# kept. A second client finds it, and the player watches it from the list.
rm -rf "$out/kept-runs"
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --settings "$out/kept-runs" --scenario beach-sprint --frame-seconds 0.1 --frames 640 \
    --script "30:+w 30:+shift 293:-w 297:+left 314:-left 315:pad.rx=-0.4745 317:pad.rx=0 319:+w" \
    > "$out/kept-run.log" 2>&1
grep -q 'challenge: the run of beach-sprint took .*; kept as the best and last' "$out/kept-run.log" ||
    { echo "the sprint was not finished, or its run was not kept" >&2; exit 1; }
play play-watch "on foot" --settings "$out/kept-runs" --scenario beach-sprint \
    --frame-seconds 0.1 --frames 160 --script '60:u 65:2'
said play-watch 'challenge: the best run of beach-sprint so far took ' \
    'challenge: watching your best run'

step "living world: a player makes a challenge and passes it on as a file"
# The player lays a run of two places out along the beach path, tries it and finishes it, which
# makes it theirs to share; then a second player, with nothing kept, takes the file in and
# plays it.
rm -rf "$out/maker" "$out/taker" "$out/passed-on"
passing() {
    target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --settings "$out/$1" \
        --challenges "$out/passed-on" --play 34.01413,-118.49999,315 --frame-seconds 0.1 \
        --frames "$2" --script "$3" > "$out/challenge-$1.log" 2>&1
}
passing maker 380 '40:+w 75:-w 80:u 82:1 84:1 90:+w 150:-w 155:u 157:1 165:u 167:3 180:+w 330:-w 340:u 342:5 344:1'
grep -q 'challenges: You can share it now' "$out/challenge-maker.log" \
    && grep -q 'challenges: my-challenge.scenario is in ' "$out/challenge-maker.log" \
    && [ -s "$out/passed-on/my-challenge.scenario" ] ||
    { echo "a player could not make a challenge and share it" >&2; exit 1; }
passing taker 260 '40:u 42:4 50:u 52:4 54:1 56:1 70:+w 220:-w'
grep -q 'challenges: My challenge is with yours' "$out/challenge-taker.log" \
    && grep -q 'a player finished "My challenge"' "$out/challenge-taker.log" ||
    { echo "a player could not take a challenge in and finish it" >&2; exit 1; }

step "living world: a player makes a mission and passes it on as a file"
# Ann is put down by the beach path, asks for a parcel further along it, and it rains after a
# while. The player tries it, comes to its end, which makes it theirs to share, and a second
# player, with nothing kept, takes the file in and comes to its end too.
rm -rf "$out/teller" "$out/listener" "$out/passed-on"
passing teller 445 '40:+w 70:-w 78:u 81:2 84:1 87:1 90:1 93:1 96:a 97:n 98:n 100:enter 104:0 107:u 110:+w 150:-w 158:u 161:2 164:3 167:1 170:2 173:0 176:3 179:1 182:1 185:0 188:0 191:3 194:1 197:3 200:1 203:7 206:1 209:1 212:2 215:2 218:2 221:2 224:0 227:0 230:0 233:5 248:e 254:1 260:+d 271:-d 276:+w 319:-w 322:+a 333:-a 340:e 346:+s 389:-s 394:e 400:1 413:u 416:6 419:3 422:1'
grep -q 'challenges: You came to its end. You can share it now' "$out/challenge-teller.log" \
    && grep -q '^do weather rain$' "$out/passed-on/my-mission.scenario" ||
    { echo "a player could not make a mission and share it" >&2; exit 1; }
passing listener 259 '40:u 43:4 50:u 53:4 56:1 59:1 74:e 80:1 86:+d 97:-d 102:+w 145:-w 148:+a 159:-a 166:e 172:+s 215:-s 220:e 226:1'
grep -q 'challenges: My mission is with yours' "$out/challenge-listener.log" \
    && grep -q 'the weather turns at .*: rain' "$out/challenge-listener.log" \
    && grep -q 'a player finished the mission "My mission": e1' "$out/challenge-listener.log" ||
    { echo "a player could not take a mission in and finish it" >&2; exit 1; }

step "living world: a player builds a place and passes it on as a file"
# The player puts a house and somebody who dances down on the beach at the camera they build
# at, and makes a file of it; then a second player, with nothing kept, takes the file in, has
# the place in their own world too, and is stopped by the wall of the house.
rm -rf "$out/builder" "$out/neighbour" "$out/passed-on"
passing builder 200 '60:escape 64:9 68:7 72:1 76:1 80:1 84:1 92:click@640,330 96:c 100:escape 104:2 108:3 114:click@980,430 124:escape 128:7 132:2'
grep -q 'places: my-place.mod is in ' "$out/challenge-builder.log" \
    && grep -q '^place house-1 house ' "$out/passed-on/my-place.mod" \
    && grep -q '^person rosa .* dances$' "$out/passed-on/my-place.mod" ||
    { echo "a player could not build a place and share it" >&2; exit 1; }
passing neighbour 330 '60:escape 64:9 68:7 72:2 80:escape 90:+w 320:-w'
grep -q 'places: My place is with your places' "$out/challenge-neighbour.log" \
    && cmp "$out/passed-on/my-place.mod" "$out/neighbour/places/my-place.mod" ||
    { echo "a player could not take a place in" >&2; exit 1; }
echo "  $(sed -n 's/.*places: \(.*\)/\1/p' "$out/challenge-builder.log" "$out/challenge-neighbour.log" | tr '\n' ';')"

step "living world: a player changes what the map has and passes it on"
# In a street of the map the player takes a tree and puts it down farther along, takes a shop
# building away, takes that back and does it again, and makes a file of it; then a second
# player, with nothing kept, takes the file in and has the street changed the same way.
rm -rf "$out/mover" "$out/visitor" "$out/passed-on"
passing_in_a_street() {
    target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --settings "$out/$1" \
        --challenges "$out/passed-on" --play 34.0195,-118.5005,38 --frame-seconds 0.1 \
        --rule traffic.density=0 --frames "$2" --script "$3" > "$out/challenge-$1.log" 2>&1
}
passing_in_a_street mover 150 '60:escape 64:9 68:7 72:1 76:0 84:click@291,285 90:click@380,480 96:click@1000,185 100:backspace 104:z 108:y 114:escape 118:8 122:2'
grep -q 'places: my-place.mod is in ' "$out/challenge-mover.log" \
    && grep -q '^without tree ' "$out/passed-on/my-place.mod" \
    && grep -q '^tree Italian-cypress ' "$out/passed-on/my-place.mod" \
    && grep -q '^without building ' "$out/passed-on/my-place.mod" ||
    { echo "a player could not change what the map has and share it" >&2; exit 1; }
passing_in_a_street visitor 100 '60:escape 64:9 68:7 72:2'
grep -q 'places: My place is with your places' "$out/challenge-visitor.log" \
    && cmp "$out/passed-on/my-place.mod" "$out/visitor/places/my-place.mod" ||
    { echo "a player could not take in a place that changes the map" >&2; exit 1; }
echo "  $(sed -n 's/.*places: \(.*\)/\1/p' "$out/challenge-mover.log" "$out/challenge-visitor.log" | tr '\n' ';')"

step "living world: from the aeroplane to the sea in one run"
# The first clause of the phase 4 gate, whole: the player runs to the
# aeroplane at Santa Monica Airport, takes off toward the sea, climbs for
# four minutes, jumps out over the water, opens the wingsuit, then the
# parachute, and comes down in the sea.
play play-plane-to-sea "swimming" --play airport --frame-seconds 0.1 --frames 4300 \
    --script '100:+d 100:+shift 140:-d 140:-shift 145:e 150:+w 150:+space 2600:-w 2600:-space 2600:e 2630:f 3050:f'
went_through play-plane-to-sea "on foot" flying "in freefall" gliding "under a parachute"
grep 'play: now ' "$out/native-play-plane-to-sea.log" | sed 's/.*play: now /  /'

step "living world: a day on the real streets"
target/debug/earth-server --day street --time 2024-02-05T07:54Z --weather-seed 2024 \
    --tiles "$tiles" > "$out/server-day.log" 2> "$out/server-day.err"
if grep -q '^\[\(warning\|error\)\]' "$out/server-day.err"; then
    echo "the day reported problems:" >&2
    grep '^\[\(warning\|error\)\]' "$out/server-day.err" >&2
    exit 1
fi
cat "$out/server-day.log"
awk '
    $1 ~ /^[0-9]+$/ {
        hours += 1
        # The last five columns are numbers; the weather before them may
        # be several words.
        rain = $(NF - 4); people = $(NF - 3); cars = $(NF - 2)
        if (rain > 0.5) wet += 1; else dry += 1
        if ($1 >= 1 && $1 <= 4 && cars > night_cars) night_cars = cars
        if (($1 == 8 || $1 == 17 || $1 == 18) && cars > rush_cars) rush_cars = cars
        if ($1 >= 1 && $1 <= 4) night_people += people
        if ($1 >= 11 && $1 <= 14) day_people += people
    }
    /the player ended OnFoot/ { ended = 1 }
    END {
        if (hours != 24) { print "the day has " hours " hours" > "/dev/stderr"; exit 1 }
        if (wet < 3 || dry < 3) { print "the day is not part wet and part dry: " wet " wet hours, " dry " dry" > "/dev/stderr"; exit 1 }
        if (rush_cars < 10 || rush_cars <= 2 * night_cars) { print "traffic: " rush_cars " cars at the rush, " night_cars " at night" > "/dev/stderr"; exit 1 }
        if (day_people <= night_people) { print "people: " day_people " out around midday, " night_people " before dawn" > "/dev/stderr"; exit 1 }
        if (!ended) { print "the player did not end the day on foot" > "/dev/stderr"; exit 1 }
    }' "$out/server-day.log"
fi

if wanted damage; then
step "damage: a car brings a tree down in a street of houses, and the game is saved"
# A young tree stands 75 m ahead of the start, and the way to it is clear. The brakes go on as
# the tree is reached.
# The player gets into the car, drives at it, brakes, backs up to where
# it fell and gets out.
rm -f "$out/felled.owsv"
play play-fell "on foot" --play 34.030349,-118.500360,130 --frame-seconds 0.1 --frames 360 \
    --rule traffic.parked_share=0 --save "$out/felled.owsv" \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w 193:-w 193:+s 262:-s 262:+space 300:-space 310:e'
said play-fell 'play: a car at [0-9]* m/s brought down a [0-9]* m tree; 1 down in this session' \
    'earth_viewer: 1 things in the world are not as built; [1-9][0-9]* tiles drawn again' \
    'play: saved the game to '
echo "  $(grep -o 'a car at .* brought down.*' "$out/native-play-fell.log")"
echo "  $(grep -o 'saved the game.*' "$out/native-play-fell.log")"

step "damage: carrying on from the save, the tree is still down"
play play-fell-again "on foot" --load "$out/felled.owsv" --frames 200
said play-fell-again 'play: carrying on from a save: 1 things in the world are not as built'
if grep -q 'brought down' "$out/native-play-fell-again.log"; then
    echo "play-fell-again: a tree was struck; it should have been down from the start" >&2
    exit 1
fi
echo "  $(grep -o 'carrying on from a save.*' "$out/native-play-fell-again.log")"

step "damage: a car takes a leg off a lifeguard tower"
cat > "$out/tower.scenario" <<'END'
scenario tower
title Into the tower
start 34.012703 -118.501940 315
place car 34.012717 -118.501922 315
step enter | Get in.
step drive 60 | Go.
END
play play-landmark "driving" --scenario-file "$out/tower.scenario" --frame-seconds 0.133 \
    --time 2024-09-04T22:30Z --weather clear --frames 146 --script '60:e 70:+w 128:-w 131:+s'
said play-landmark 'play: a car at [0-9]* m/s broke a piece of the Lifeguard tower'

step "damage: a boat breaks a pile of the pier"
# Half as strong as usual, as a boat only weakens a sound one at first.
cat > "$out/pile.scenario" <<'END'
scenario pile
title Into the pile
start 34.007585 -118.498521 45
place boat 34.007571 -118.498505 45
step enter | Get in.
step drive 60 | Go.
END
play play-pile "boating" --scenario-file "$out/pile.scenario" --frame-seconds 0.133 \
    --rule destruction.strength_scale=0.5 --time 2024-09-04T22:30Z --weather clear \
    --frames 122 --script '60:e 70:+w'
said play-pile 'play: a boat at [0-9]* m/s struck a pier pile, which has 0% of its strength left'

step "damage: a car at speed knocks a hole in the wall of a timber shop"
# A low pitched-roof building by the beach with a clear run of 125 m to its
# wall. The car reaches it at about 25 m/s, more than a timber wall takes.
play play-breach "driving" --play 34.017032,-118.502986,316 --frame-seconds 0.1 --frames 300 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w 250:-w'
said play-breach 'play: a car at [0-9]* m/s broke through the timber wall of a building; 1 holes' \
    'earth_viewer: 1 things in the world are not as built; [1-9][0-9]* tiles drawn again'
echo "  $(grep -o 'a car at .* broke through.*' "$out/native-play-breach.log")"

step "damage: a car knocks a hydrant off, and water shoots up out of the pipe"
# A hydrant on the kerb of a street in the Palisades, with no parked cars before it. The car goes over it, stops and backs up
# until the water is before it.
play play-hydrant "driving" --play 34.038461,-118.537214,10 --rule traffic.parked_share=0 --frame-seconds 0.1 --frames 229 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w 138:+a 140:-a 182:-w 182:+s 217:-s 217:+space'
said play-hydrant 'play: a car at [0-9]* m/s brought down a [0-9]* m hydrant' \
    'play: water shoots out of a broken hydrant'
echo "  $(grep -o 'a car at .* brought down.*hydrant.*' "$out/native-play-hydrant.log")"

step "damage: a car driven into a wall is the worse for it"
play play-crash "driving" --play street --frame-seconds 0.1 --frames 500 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w 200:+a 228:-a 400:-w'
said play-crash 'play: a car at [0-9]* m/s struck the wall of a building, which held'
said play-crash 'play: a car going [0-9]* m/s lost [0-9]* m/s in a crash and has [0-9]*% of its strength left'
grep -o 'a car going .*' "$out/native-play-crash.log" | sed 's/^/  /'
fi

if wanted events; then
step "events: a car knocks someone down on Wilshire Boulevard"
# The same way into the car as the other drives, then at someone on the
# street. The frame is taken with them on the ground in front of the car.
play play-knock "driving" --play street --rule traffic.density=0 --frame-seconds 0.1 --frames 262 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w 150:+a 153:-a 164:+d 172:-d 195:-w 232:+s'
said play-knock 'play: a car at [0-9]* m/s knocked someone down; [0-9]* people ran; the driver was fined \$75.00' \
    'play: someone knocked down came to rest [0-9]* m on' \
    'play: someone called the police about a player, who was warned'
echo "  $(grep -o 'a car at .* knocked someone down.*' "$out/native-play-knock.log")"
echo "  $(grep -o 'someone knocked down came to rest.*' "$out/native-play-knock.log")"

step "events: a push, an officer and a penalty"
# With the rules as shipped the first push earns a warning and it takes
# several to send an officer, which the headless check shows. Here the
# law is set to send one at the first push, so one passer-by is enough.
# The player walks up the Third Street Promenade pressing the push control until
# someone is in front of them, then stands and waits. The run is recorded
# because a recorded one waits for its tiles, so the same people are out
# every time, however busy the machine is.
pushes=""
for frame in $(seq 125 4 300); do pushes="$pushes $frame:q"; done
play play-push "on foot" --play 34.01637,-118.49694,315 --rule traffic.density=0 --rule law.sought_at=1 \
    --record "$out/push.owrp" --frame-seconds 0.1 --frames 575 \
    --script "103:+w$pushes 300:-w"
said play-push 'play: a player pushed someone over' \
    'play: an officer set out on foot [0-9]* m from a player' \
    'play: an officer who set out [0-9]* m away reached a player after [0-9]* s; the penalty was \$[1-9]'
# Being stopped costs $100 and every push before it $50 more.
pushed=$(sed '/an officer who set out/q' "$out/native-play-push.log" | grep -c 'a player pushed someone over')
said play-push "the penalty was \\\$$((100 + 50 * pushed)).00 for pushing people"
echo "  $(grep -o 'an officer who set out.*' "$out/native-play-push.log")"

step "events: what if there were an earthquake"
rm -f "$out/shaken.owsv"
play play-quake "on foot" --play 34.015460,-118.496450,301 --frame-seconds 0.1 --frames 320 \
    --scenario-file scenarios/what-if-earthquake.scenario --save "$out/shaken.owsv" \
    --script '230:+d 264:-d 264:+a 298:-a'
said play-quake 'play: an earthquake of magnitude 6.7 began 10 km below the players' \
    'play: the earthquake is over: [1-9][0-9]* wall sections have come down in this session' \
    'earth_viewer: [1-9][0-9]* things in the world are not as built' \
    'play: saved the game to '
echo "  $(grep -o 'an earthquake of magnitude .*' "$out/native-play-quake.log")"
echo "  $(grep -o 'the earthquake is over.*' "$out/native-play-quake.log")"

step "events: carrying on from the save, the walls are still down"
play play-quake-again "on foot" --load "$out/shaken.owsv" --frames 200
said play-quake-again 'play: carrying on from a save: [1-9][0-9]* things in the world are not as built'
if grep -q 'an earthquake' "$out/native-play-quake-again.log"; then
    echo "play-quake-again: the ground shook again; the walls should have been down from the start" >&2
    exit 1
fi
echo "  $(grep -o 'carrying on from a save.*' "$out/native-play-quake-again.log")"

step "events: an earthquake brings the wing of a large building down"
# A block of flats of 16 m on six wings, 50 m ahead. Large buildings are far weaker here than
# they are, so that those around lose a wing each, and strike their neighbours.
play play-wing "on foot" --play 34.018153,-118.499923,155 --frame-seconds 0.1 --frames 320 \
    --rule structure.quake_frame_m_s=0.3 --rule structure.quake_timber_m_s=99 \
    --rule structure.quake_masonry_m_s=99 --scenario-file scenarios/what-if-earthquake.scenario
said play-wing 'play: the earthquake is over: .* and [1-9][0-9]* wings of large ones' \
    'earth_viewer: [1-9][0-9]* things in the world are not as built'
echo "  $(grep -o 'the earthquake is over.*' "$out/native-play-wing.log")"

step "events: making friends with the dog"
# The stray sits behind the start and to its left. The player backs up
# to it, makes friends and walks up the street.
play play-dog "on foot" --play street --frame-seconds 0.1 --frames 212 \
    --script '100:+s 111:-s 111:+a 117:-a 120:e 130:+w 200:-w'
said play-dog 'play: a player made friends with a dog' 'play: the dog is now following'

step "events: the submersible goes to the floor of the bay"
# A start out in the bay, where the submersible is moored 20 m away.
# The player comes up, swims to it, gets in, takes it down to the sea
# floor, lifts off and drives on.
play play-sub "in a submersible" --play 34.0060,-118.5035,45 --frame-seconds 0.1 --frames 520 \
    --script '100:+space 100:+w 100:+shift 140:-space 175:-w 175:-shift 180:e 190:+c 400:-c 400:+space 412:-space 412:+w'
said play-sub 'play: the submersible is moored at ' \
    'play: the submersible settled on the sea floor, [1-9][0-9]* m down'
echo "  $(grep -o 'the submersible settled.*' "$out/native-play-sub.log")"

step "events: a cast from the beach and a fish landed"
# Down the sand to the water's edge, a cast into the surf, a wait for
# the bite, and a strike.
play play-fish "on foot" --play beach --frame-seconds 0.1 --frames 392 \
    --script '100:+w 100:+shift 246:-w 246:-shift 275:e 378:e'
said play-fish 'play: a player cast a line into [0-9.]* m of water' \
    "play: a fish took a player's bait" \
    'play: a player landed a .* cm and let it go'
echo "  $(grep -o 'a player landed.*' "$out/native-play-fish.log")"

step "events: a ride on the bicycle"
# The bicycle is parked behind the start and to its left. The player
# walks to it, gets on, pedals up the street and sprints.
play play-cycle "riding" --play street --frame-seconds 0.1 --frames 174 \
    --script '100:+s 106:-s 106:+a 127:-a 130:e 140:+w 160:+shift'
said play-cycle 'play: a player got on a bicycle'

step "events: a crash with a car in traffic"
# Into the car, up to speed along Wilshire Boulevard, and off the
# throttle: the car runs into the traffic ahead.
play play-collide "driving" --play street --frame-seconds 0.1 --frames 405 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 150:+w 220:-w'
said play-collide 'play: a car ran into a car in traffic at [0-9]* m/s, which ' \
    'play: someone called the police about a player, who was warned'
echo "  $(grep -o 'a car ran into.*' "$out/native-play-collide.log")"

step "events: a parked car taken from a residential street"
# Across to the pavement, past the player's own car and up to the one that
# is parked beyond it, in, and away along the road. The car is somebody's,
# so the police hear of it.
play play-kerb "driving" --play 34.0227,-118.4933,315 --frame-seconds 0.1 \
    --frames 300 --script '100:+w 100:+d 125:-d 167:-w 172:e 182:+w'
said play-kerb "play: a player drove off in someone's parked car" \
    'play: someone called the police about a player, who was warned'

step "events: an ambulance comes for someone taken ill"
# The rules have somebody near the shop go down at once and the ambulance
# start nearer than it would, so that the frame shows its crew at work.
play play-ambulance "on foot" --play 34.01546,-118.49645,28 --weather clear \
    --frame-seconds 0.1 --frames 640 --rule emergency.calls_an_hour=3600 \
    --rule emergency.within_m=22 --rule emergency.sets_out_after_s=1 \
    --rule emergency.comes_from_m=110 --rule emergency.out_of_sight_m=60 \
    --rule emergency.treats_s=60 --rule time.fixed_hour=15
said play-ambulance 'play: someone was taken ill in the street' \
    'play: an ambulance set out [0-9]* m from someone taken ill' \
    'play: an ambulance came to someone taken ill after [0-9]* s'
echo "  $(grep -o 'an ambulance came to.*' "$out/native-play-ambulance.log")"

step "events: a crew leaves its fire station and backs in again"
# Without a picture. Somebody is taken ill on the pavement by Fire Station 59. The ambulance that
# stands inside drives out by its own door, and when it is done round the block and back in.
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --play 34.036202,-118.444811,43 --weather clear --frame-seconds 0.1 --frames 2600 \
    --rule time.fixed_hour=11 --rule traffic.density=0 --rule traffic.parked_share=0 \
    --rule emergency.calls_an_hour=60 --rule emergency.most_calls=1 \
    > "$out/native-play-station.log" 2>&1
said play-station 'play: a fire engine stands in Fire Station 59' \
    'play: an ambulance stands in Fire Station 59' 'play: an ambulance set out' \
    'play: a crew has backed into its bay'
did_not_say play-station '^\[\(warning\|error\)\]'

step "events: a police car stops a player who drives off in a car"
# The rules make taking the car enough for an officer to come. The player
# drives on, pulls up, and looks back at the car behind them.
play play-police "driving" --play 34.0227,-118.4933,315 --weather clear \
    --frame-seconds 0.1 --frames 780 --rule law.take_car_heat=3 \
    --rule time.fixed_hour=15 \
    --script '100:+w 100:+d 125:-d 167:-w 172:e 182:+w 192:-w 192:+space 428:+left 443:-left'
said play-police 'play: a police car set out [0-9]* m from a player' \
    'play: an officer who set out [0-9]* m away reached a player after [0-9]* s'

step "events: the police close the road ahead of a player who drives on"
# Every car in traffic is a police car that sees far, and little is too fast, so the player is
# seen on Wilshire Boulevard and drives on, until they pull up before a road block.
play play-road-block "driving" --play street --weather clear --frame-seconds 0.1 --frames 324 \
    --rule time.fixed_hour=15 --rule traffic.density=0.2 --rule law.patrol_share=1 \
    --rule law.patrol_sees_m=300 --rule law.too_fast_times=0.4 --rule law.too_fast_s=0.3 \
    --rule law.speeding_heat=9 --rule law.block_from=1 --rule law.block_after_s=1 \
    --rule law.block_ahead_m=60 \
    --script '110:+w 110:+d 125:-d 132:-w 160:e 165:+w 290:-w 290:+space'
said play-road-block 'play: a police car on patrol saw a player driving too fast' \
    'play: the police closed the road [0-9]* m ahead of a player with [2-4] cars'

step "events: an ice cream from the truck"
# On a warm afternoon the truck stops in a street with houses, and people come out and stand
# in line. The player walks across to its window, and buys one.
play play-ice-cream "on foot" --play 34.032502,-118.499082,43 --weather clear \
    --frame-seconds 0.1 --frames 345 --rule time.fixed_hour=15 \
    --rule traffic.density=0 --rule traffic.parked_share=0 \
    --script '200:+w 322:-w 332:e'
said play-ice-cream 'play: an ice cream truck is on its round at ' \
    'play: people line up at an ice cream truck, at ' \
    'play: a player bought an ice cream for \$4.00'

step "events: a yard sale"
# On a morning of sales the player walks along the street to a table on the
# grass before a house, and buys the first thing on it.
play play-yard-sale "on foot" --play 34.031720,-118.498415,141 --weather clear \
    --frame-seconds 0.1 --frames 130 --rule time.fixed_hour=10 \
    --rule traffic.density=0 --rule street.yard_sale_days_a_week=7 \
    --rule street.yard_sale_share=1 --script '30:+w 90:-w 100:e 110:1'
said play-yard-sale 'play: a yard sale is held at ' \
    'play: a player bought a .* for \$[0-9.]* at .* and has \$[0-9.]* left'

step "events: a street on the last evening of October"
# Houses are dressed up, and children in costume come along the pavement before the player.
play play-halloween "on foot" --play 34.032050,-118.497080,108 --weather clear \
    --frame-seconds 0.1 --frames 65 --rule holiday.every_day=2 \
    --rule holiday.house_share=1 --rule holiday.treats_groups=30 \
    --rule time.fixed_hour=18.4 --rule traffic.density=0 --rule traffic.parked_share=0
said play-halloween 'play: children go from door to door at '

step "events: a street in December"
play play-december "on foot" --play 34.032540,-118.497230,318 --weather clear \
    --frame-seconds 0.1 --frames 65 --rule holiday.every_day=3 \
    --rule holiday.house_share=1 --rule time.fixed_hour=18.8

step "events: a parade"
# On 4 July flags, drums and floats go along the Third Street Promenade.
play play-parade "on foot" --play 34.015850,-118.496300,138 --weather clear \
    --frame-seconds 0.1 --frames 60 --rule holiday.every_day=1 --rule time.fixed_hour=11
said play-parade 'play: a parade goes at '

step "events: a beach clean-up and a wedding"
play play-clean-up "on foot" --play 34.009830,-118.498780,255 --weather clear \
    --frame-seconds 0.1 --frames 80 --rule time.fixed_hour=10 \
    --rule beach.clean_up_days_a_week=7
said play-clean-up 'play: people clean the beach at '
play play-wedding "on foot" --play 34.010000,-118.498790,205 --weather clear \
    --frame-seconds 0.1 --frames 60 --time 2024-09-23T22:00Z --rule time.fixed_hour=17.6 \
    --rule beach.wedding_days_a_week=7
said play-wedding 'play: people marry on the beach at '

step "events: a wallet somebody drops"
# The player walks up to it and picks it up, and is told whose it is. The shops are those of
# the map, so that the same people are out as ever.
play play-wallet "on foot" --play 34.01628,-118.49685,128 --weather clear \
    --frame-seconds 0.1 --frames 125 --rule time.fixed_hour=11 --rule street.markets=0 \
    --rule finds.not_before_s=0 --rule finds.wallet_every_s=2 \
    --rule tenancy.enabled=0 --script '60:+w 106:-w 108:e'
said play-wallet 'play: somebody drops a wallet at ' \
    'play: a player is told: The wallet of '

step "events: a march for a cause"
# Around noon people go along the Third Street Promenade with signs and a banner.
play play-march "on foot" --play 34.015850,-118.496300,138 --weather clear \
    --frame-seconds 0.1 --frames 80 --rule march.days_a_week=7 --rule time.fixed_hour=12.2
said play-march 'play: people march at '

step "events: a road that falls in"
play play-sinkhole "on foot" --play 34.032545,-118.497380,312 --weather clear \
    --frame-seconds 0.1 --frames 175 --rule sinkhole.every_s=1 --rule sinkhole.sags_s=1 \
    --rule time.fixed_hour=12 --rule traffic.parked_share=0 \
    --script '80:p 82:+e 97:-e 97:+w 155:-w'
said play-sinkhole 'play: a road sags at ' 'play: a road falls in at '

step "events: trouble in the streets"
# A storm brings a tree down, the lights of a junction fail, and somebody runs from the police.
play play-fallen-tree "on foot" --play 34.032545,-118.497380,312 --weather storm \
    --frame-seconds 0.1 --frames 120 --rule windfall.every_s=1 --rule windfall.gusts_from_m_s=0 \
    --rule time.fixed_hour=12 --rule traffic.parked_share=0
said play-fallen-tree 'play: the wind brings a tree down over a road at '
play_unseen play-lights-fail --play 34.015850,-118.491300,138 --weather clear \
    --frame-seconds 0.1 --frames 200 --rule signal_fault.every_s=1 \
    --rule signal_fault.not_before_s=0 --rule time.fixed_hour=12
said play-lights-fail 'play: the traffic lights of a junction fail at '
play_unseen play-getaway --play 34.015850,-118.491300,138 --weather clear \
    --frame-seconds 0.1 --frames 500 --rule getaway.every_s=1 --rule getaway.not_before_s=0 \
    --rule getaway.runs_s=10 --rule time.fixed_hour=12
said play-getaway 'play: a driver runs from the police at '

step "events: bees that hang in a tree"
play play-bees "on foot" --play 34.031206,-118.497727,153 --weather clear \
    --frame-seconds 0.1 --frames 220 --rule bees.square_share=1 --rule bees.all_year=1 \
    --rule time.fixed_hour=12 --script '55:p 57:+e 70:-e 70:+w 212:-w'
said play-bees 'play: bees hang in a tree at '

step "events: a walker who is missing, and an aeroplane in trouble"
# Nothing is drawn here: the checks of the physics engines play both to their end.
play_unseen play-lost-hiker --play 34.070709,-118.542796,355 \
    --weather clear --frame-seconds 0.1 --frames 120 --rule lost_hiker.every_s=1 \
    --rule lost_hiker.not_before_s=0 --rule time.fixed_hour=12
said play-lost-hiker 'play: a walker is missing and sits at ' 'play: whoever waits for them '
play_unseen play-landing --play 34.009830,-118.498780,230 \
    --weather clear --frame-seconds 0.1 --frames 200 --rule forced_landing.every_s=1 \
    --rule forced_landing.not_before_s=0 --rule forced_landing.ditch_share=0 \
    --rule time.fixed_hour=12
said play-landing 'play: an aeroplane comes down at '

step "events: a mail carrier"
# In the morning somebody brings the mail to the houses of the street the player stands in.
play play-mail "on foot" --play 34.033290,-118.496640,225 --weather clear \
    --frame-seconds 0.1 --frames 220 --rule time.fixed_hour=10 \
    --rule street.mail_days_a_week=7
said play-mail 'play: a mail carrier is on their round at ' \
    'play: a mail carrier left the mail at a house'

step "events: people shop and stop to talk"
# At noon on the Third Street Promenade the player walks up to people who know each other.
play play-shoppers "on foot" --play 34.01628,-118.49685,135 --weather clear \
    --frame-seconds 0.1 --frames 130 --rule time.fixed_hour=12.6 \
    --rule street.markets=0 --script '30:+w 118:-w'
said play-shoppers 'play: somebody goes into a shop, at ' \
    'play: two people stop to talk, at '

step "events: shops that close down, and coffee that is short"
# Every shop sells out at half price while the ships with the coffee wait outside the harbour.
play play-closing "on foot" --play shop --weather clear --frame-seconds 0.1 --frames 170 \
    --rule tenancy.everywhere=1 --rule supply.always=1 --script '110:+w 127:-w 135:e 150:1'
said play-closing 'play: of the shops round the players [1-9][0-9]* close down' \
    'play: in all the shops: Coffee is short' \
    'play: a player bought a .* for \$[0-9.]* at '

step "events: the Lantern Festival"
# On an evening in February the player comes up to the gate of the festival.
play play-festival "on foot" --play 34.01620,-118.49668,315 --weather clear \
    --frame-seconds 0.1 --frames 130 --time 2025-02-23T03:30Z \
    --rule economy.starter_gear=0
said play-festival 'play: the Lantern Festival is held under [1-9][0-9]* garlands at '

step "events: a guess at the Harvest Festival"
# The player steps up to the booth where pumpkins are weighed by eye and says a number.
play_unseen play-guess --play 34.016417,-118.496921,44 --weather clear \
    --frame-seconds 0.1 --frames 190 --time 2025-02-22T21:30Z \
    --rule festival.every_day=4 --script '160:e 170:1'
said play-guess 'play: at the Harvest Festival a guessing game is played at ' \
    'play: a player guessed \(right\|wrong\) at a festival'

step "events: houses that are being built"
# Every house that can be is a timber frame, and people are at work in them.
play_unseen play-building --play 34.038766,-118.489986,315 --weather clear \
    --frame-seconds 0.1 --frames 150 --time 2027-01-05T19:00Z \
    --rule rebuild.everywhere=4
said play-building 'play: [1-9] are at work on a house (Framed) at '

step "events: somebody leaves their house"
# In the morning somebody comes out of the front door before the player, and down the path.
play play-leaves-home "on foot" --play 34.032435,-118.497395,218 --weather clear \
    --frame-seconds 0.1 --frames 88 --rule time.fixed_hour=8 \
    --rule daily.sets_out_every_s=3
said play-leaves-home 'play: somebody comes out of their house, at '

step "events: a street sweeper"
# Two working days after the bins a sweeper goes along the streets with houses.
play play-sweeper "on foot" --play 34.031400,-118.497820,300 --weather clear \
    --frame-seconds 0.1 --frames 250 --rule time.fixed_hour=10 \
    --rule collection.days_a_week=0 --rule collection.swept_days_a_week=7 \
    --rule collection.sweepers_apart_m=60
said play-sweeper 'play: a street sweeper is on its round at '

step "events: window cleaners"
# On a working day two people hang before the wall of a tall building.
play play-cleaners "on foot" --play 34.015620,-118.497050,146 --weather clear \
    --frame-seconds 0.1 --frames 132 --rule time.fixed_hour=10 \
    --rule street.cleaners_days_a_week=7 --rule street.cleaners_share=1 \
    --script '60:p 62:+e 102:-e 102:+w 128:-w'
said play-cleaners 'play: window cleaners are at work at '

step "hills: up a flight of steps, through a passage into a courtyard, a house on stilts"
# Forty metres of steps between two streets, climbed on foot. Then the way into the court of a block of
# flats, which the building goes on over. Then a house that stands on posts.
play play-steps "on foot" --play 34.009411,-118.494181,46 --weather clear --frame-seconds 0.1 \
    --frames 260 --rule time.fixed_hour=12 --rule traffic.density=0 --script '100:+w'
play play-courtyard "on foot" --play 34.005867,-118.489694,76 --weather clear --frame-seconds 0.1 \
    --frames 160 --rule time.fixed_hour=12 --rule traffic.density=0 --script '100:+w 130:-w'
play play-stilts "on foot" --play 34.044922,-118.543799,103 --weather clear --frame-seconds 0.1 \
    --frames 120 --rule time.fixed_hour=12 --rule traffic.density=0

step "events: a gym people walk into"
# The door is open, somebody works at the desk, and an hour on the machines costs twelve dollars.
play play-gym "on foot" --play 34.017887,-118.490265,-45 --weather clear --frame-seconds 0.1 \
    --frames 190 --rule time.fixed_hour=12 --rule traffic.density=0 \
    --script '100:+w 118:-w 125:+d 132:-d 145:e 155:1'
said play-gym 'play: a player paid \$12.00 at a gym'

step "events: asking people things in a library"
# Somebody who sits reading there is asked what goes on, then where the pier is in the player's own words.
play play-asking "on foot" --play 34.014552,-118.463460,-36 --weather clear --frame-seconds 0.1 \
    --frames 260 --rule time.fixed_hour=12 --rule traffic.density=0 \
    --script '100:+w 125:-w 140:e 150:3 160:3 170:8 180:p 183:i 186:e 189:r 195:enter'
said play-asking 'play: a player says something to somebody in their own words'

step "events: a coin telescope"
# At the end of the pier a dollar opens the telescope, and moving steps back from it.
play play-telescope "on foot" --play telescope --weather clear --frame-seconds 0.1 \
    --frames 170 --rule time.fixed_hour=14 --script '80:e 90:+left 152:-left'
said play-telescope 'play: a player looks through a telescope for \$1.00'

step "events: a line launcher, an axe, binoculars and a ball for the dog"
# One end of a line goes to the parked car and the other high up the wall across the pavement, and the winch
# hangs the car there.
alone="--weather clear --rule economy.starter_gear=0 --rule time.fixed_hour=14 --rule traffic.density=0
    --rule traffic.parked_share=0 --frame-seconds 0.1"
play play-line "on foot" --play street $alone --carry line-launcher --frames 175 \
    --script '80:+right 83:-right 84:+up 85:-up 87:r 90:+right 92:-right 98:+up 101:-up 110:r 120:q 124:+a 142:-a'
said play-line 'play: a player shot a line of [0-9]* m between two things'
# Three balloons on the same car, as strong as they go: they carry it off over the street.
play play-balloons "on foot" --play street $alone --carry line-launcher --frames 126 \
    --script '60:+c 63:q 65:-c 67:7 69:3 71:3 73:0 80:+right 83:-right 84:+up 85:-up 87:r 91:r 95:r 99:q 116:+left 119:-left 119:+up 121:-up'
said play-balloons 'play: a player hung a balloon on something of [0-9]* kg'
# And three thrusters, which are pointed along the street and send it away.
play play-thrusters "on foot" --play street $alone --carry line-launcher --frames 112 \
    --script '60:+c 63:q 65:-c 67:7 69:7 71:4 73:4 75:0 80:+right 83:-right 84:+up 85:-up 87:r 91:r 95:r 97:+c 99:q 100:-c 102:6 104:2 106:0'
said play-thrusters 'play: a player hung a thruster on something of [0-9]* kg'
# A dozen blows bring a street tree down.
play play-axe "on foot" --play 34.031381,-118.497752,241 $alone --carry axe --frames 215 \
    --script '30:+w 40:-w 70:r 79:r 88:r 97:r 106:r 115:r 124:r 133:r 142:r 151:r 160:r 169:r 178:r 187:r 196:r'
said play-axe 'play: a player felled a tree with an axe'
play play-binoculars "on foot" --play beach $alone --carry binoculars --frames 100 --script '80:r'
said play-binoculars 'play: a player looks through binoculars'
# The player makes friends with the stray, walks up the street with it and throws a ball.
play play-ball "on foot" --play street $alone --carry tennis-ball --frames 300 \
    --script '100:+s 111:-s 111:+a 117:-a 120:e 130:+w 170:-w 190:r'
said play-ball 'play: the dog brought back what its owner threw'

step "events: pets of several kinds"
# The player lets a cat, a rabbit and a parrot out of their carriers one after another and walks up the street with
# all of them.
play play-pets "on foot" --play street $alone --carry shelter-cat,shelter-rabbit,shelter-parrot,pet-whistle \
    --frames 200 --script '80:i 84:1 88:1 92:1 96:i 110:+w 150:-w 180:i 184:1'
said play-pets 'play: a player adopted a cat' 'play: a player adopted a rabbit' 'play: a player adopted a parrot' \
    'play: a player whistled for their pets, and 3 heed it'

step "events: a game of chess"
# On the beach by the pier the player walks up to a table and sits down where somebody waits for a game, moves the
# king's pawn two squares, and is answered.
play play-chess "on foot" --play chess --weather clear --frame-seconds 0.1 --frames 200 \
    --rule time.fixed_hour=14 --rule chess.play_share=0 --rule chess.waits_share=1 \
    --script '86:+w 122:-w 126:e 130:5 134:2 138:5 142:4'
said play-chess 'play: a player sat down to a game of chess'

step "events: along the rings of Muscle Beach"
# The player takes hold of the first ring and swings on from ring to ring.
play play-rings "on the rings" --play rings --weather clear --frame-seconds 0.1 --frames 210 \
    --rule time.fixed_hour=14 --rule rings.used_share=0 --script '80:e 84:+w'
said play-rings 'play: a player took hold of a ring'

step "events: on a swing in Santa Monica"
# The player sits down beside somebody of the town and kicks.
play play-swing "on a swing" --play 34.028346,-118.500398,-135 --weather clear \
    --frame-seconds 0.1 --frames 200 --rule time.fixed_hour=12 \
    --rule playground.used_share=1 --script '100:e 110:+w'
said play-swing 'play: a player sat down on a swing' 'play: somebody is at the swings at '

step "events: hand over hand along the bars"
# The player takes hold of the bars of the playground by the beach and goes along them.
play play-bars "on the bars" --play 34.0082745,-118.4941847,-63 --weather clear \
    --frame-seconds 0.1 --frames 120 --rule time.fixed_hour=15 --script '100:e 104:+w'
said play-bars 'play: a player took hold of the bars'

step "events: down a manhole and along the storm drain"
# The player lifts the cover they stand by, climbs down and walks on toward the next.
play play-drain "in a storm drain" --play 34.0067275,-118.4911278,138 --weather clear \
    --frame-seconds 0.1 --frames 190 --rule time.fixed_hour=12 \
    --rule traffic.parked_share=0 --script '100:e 150:+w'
said play-drain 'play: a player climbed down into a storm drain at '

step "events: down into a sewer"
# The covers of the larger streets lead into the sewer, those of the small ones into a drain.
play play-sewer "in a sewer" --play 34.019434,-118.488281,45 --weather clear \
    --frame-seconds 0.1 --frames 130 --rule time.fixed_hour=14 --script '30:e 75:+w'
said play-sewer 'play: a player climbed down into a sewer at '

step "events: yoga in Tongva Park"
# One who leads and those who follow, on their mats, two hours after sunrise.
play play-yoga "on foot" --play 34.01110,-118.49351,0 --weather clear \
    --frame-seconds 0.1 --frames 70 --rule time.fixed_hour=8 --rule exercise.meets_share=1
said play-yoga 'play: [0-9]* people do yoga on the grass at '

step "events: diving over the eelgrass"
# The bed lies some 11 m down on the sand off Las Tunas, beside the kelp.
play play-eelgrass "diving" --play 34.0349,-118.5990,90 --weather clear \
    --frame-seconds 0.1 --frames 130 --rule time.fixed_hour=12 --script '5:+c'

step "events: a bridge gives way with a player on it"
# The player walks out on the bridge of 4th Street and goes down with the part that falls.
play play-bridge "on foot" --play 34.01228,-118.49035,300 --weather clear \
    --frame-seconds 0.1 --frames 230 --rule time.fixed_hour=14 --script '5:+w 45:-w' \
    --scenario-file scenarios/what-if-bridge-falls.scenario
said play-bridge 'play: a part of a bridge gives way at ' 'play: a part of a bridge [0-9]* m long fell '

step "events: a tent on the beach"
# The player takes the tent out of the bag and puts it up.
play play-tent "on foot" --play 34.0083045,-118.4955,40 --weather clear \
    --frame-seconds 0.1 --frames 135 --rule time.fixed_hour=12 --carry tent \
    --script '100:i 106:7 114:i'
said play-tent 'play: a player pitched a tent'

step "events: up a jacaranda"
# The player jumps at the trunk, climbs to the first limb and sits down there.
play play-treetop "up a tree" --play 34.0288165,-118.5002452,0 --weather clear \
    --frame-seconds 0.1 --frames 220 --rule time.fixed_hour=12 \
    --script '100:+w 101:space 180:-w 185:e'
said play-treetop 'play: a player sat down in a tree'

step "events: a rose from a front garden"
# A plant gives three flowers a day; the third press takes the last.
play play-flower "on foot" --play 34.0326622,-118.4918159,46 --weather clear \
    --frame-seconds 0.1 --frames 180 --rule time.fixed_hour=12 \
    --script '100:e 120:e 140:e'
said play-flower 'play: a player picked a rose'

step "events: somebody asks for help, and the player says yes"
# On the beach Rosa has lost a ring. The player hears her out and takes it on.
play play-mission "on foot" --scenario ring-in-the-sand --play 34.012628,-118.498505,225 \
    --weather clear --frame-seconds 0.1 --frames 150 --rule time.fixed_hour=12 \
    --script '110:e 118:1'
said play-mission 'play: a player takes on the mission "The ring in the sand"'

step "events: the phone rings about what came of an earlier mission"
# In the park on the bluff Marisol rings up. The player answers and promises to go after Dex.
play play-call "on foot" --scenario who-cut-the-rope --play 34.01405,-118.49838,315 \
    --weather clear --frame-seconds 0.1 --frames 150 --rule time.fixed_hour=15 \
    --script '110:n 118:1'
said play-call 'play: a player takes on the mission "Who cut the rope?"'

step "events: a house is bought and a window of it broken"
# At the front door of a house the player buys it, steps back, and fires a slingshot at a
# window beside the door, a little higher each time.
play play-house "on foot" --play 34.018974,-118.499775,35 --weather clear \
    --frame-seconds 0.1 --frames 262 --rule time.fixed_hour=13 \
    --rule traffic.density=0 --rule economy.starting_money=5000 \
    --rule economy.starter_gear=0 --carry slingshot,rubber-balls:8 \
    --script '110:e 120:1 130:0 140:+s 158:-s 165:+right 167:-right 170:+up 171:-up 180:r 184:+up 185:-up 190:r 194:+up 195:-up 200:r 204:+up 205:-up 210:r 214:+up 215:-up 220:r 224:+up 225:-up 230:r 234:+up 235:-up 240:r 244:+up 245:-up 250:r'
said play-house 'play: a player bought a house for ' \
    "play: the front door of a player's house stands open" \
    'play: something thrown broke a window'

step "events: a player opens the garage of a house of theirs"
# At the front door of a house with a garage the player buys it, goes along the wall to the
# garage door, opens it and steps back.
play play-garage "on foot" --play 34.0307343,-118.4763787,48 --weather clear \
    --frame-seconds 0.1 --frames 230 --rule time.fixed_hour=13 \
    --rule traffic.density=0 --rule traffic.parked_share=0 \
    --rule economy.starting_money=3000 \
    --script '110:e 120:1 130:0 150:+a 166:-a 180:e 184:+s 200:-s'
said play-garage "play: the front door of a player's house stands open" \
    'play: a player worked a garage door'

step "events: a player sleeps the night at home"
# In the same house, late in the evening: whoever is alone in the world sleeps until eight.
play play-sleep "on foot" --play 34.0307343,-118.4763787,48 --weather clear \
    --frame-seconds 0.1 --frames 220 --time 2024-06-06T06:00Z \
    --rule traffic.density=0 --rule traffic.parked_share=0 \
    --rule economy.starting_money=3000 --script '110:e 120:1 135:5'
said play-sleep 'play: now asleep at' 'play: everybody slept for 9.9 hours, until 08:00'

step "events: a shop is broken into at night"
# Up to the wall of a shop that is shut, and through it with a sledgehammer.
play play-alarm "on foot" --play 34.015151,-118.496663,105 --weather clear \
    --frame-seconds 0.1 --frames 148 --rule time.fixed_hour=3 \
    --rule traffic.density=0 --rule traffic.parked_share=0 --rule bells.shop_share=1 \
    --rule economy.starter_gear=0 --carry sledgehammer \
    --script '90:+w 115:-w 118:i 122:1 126:i 128:+s 141:-s'
said play-alarm 'play: a player knocked through a wall' \
    'play: the burglar alarm of a building went off'

step "events: a guest in somebody's home"
# Rosa Whitlow of number 324 answers the bell and is glad of company.
play play-visit "on foot" --play 34.031097,-118.476012,226 --weather clear \
    --frame-seconds 0.1 --frames 214 --rule time.fixed_hour=15 \
    --rule traffic.density=0 --rule traffic.parked_share=0 \
    --rule visits.in_by_day=1 --rule visits.couple_share=1 \
    --script '90:+w 112:-w 125:e 130:2 175:+w 186:-w'
said play-visit 'play: somebody let a player into their home' \
    "play: the front door of somebody's home stands open"

step "events: a flat broken into at night"
# Two people are asleep in it. The street door leads into the hall, with the flat to its left.
# Whoever is woken calls the police.
play play-burglar "on foot" --play 34.022895,-118.495197,40 --weather clear \
    --frame-seconds 0.1 --frames 300 --rule time.fixed_hour=3 \
    --rule traffic.density=0 --rule traffic.parked_share=0 \
    --rule visits.in_by_night=1 --rule visits.couple_share=1 \
    --script '90:+w 112:-w 125:e 130:1 150:+w 160:-w 161:+a 170:-a 175:e 180:2 188:2 196:2 204:2 212:2 220:2 228:2'
said play-burglar 'play: a building of flats is there to walk about in' \
    'play: a player broke the front door of a home open' \
    'play: somebody at home called the police about a player'

step "events: up in a lift to a flat on the fourth floor"
# In through the street door of a tower of eight floors, into the lift behind the hall, and out of
# it on the fourth, where flat 402 is broken into. The picture is from inside it.
play play-upstairs "on foot" --play 34.015061,-118.491914,225.7 --weather clear \
    --frame-seconds 0.1 --frames 446 --rule time.fixed_hour=3 \
    --rule traffic.density=0 --rule traffic.parked_share=0 \
    --rule visits.in_by_night=1 --rule visits.couple_share=1 \
    --script '100:e 105:1 125:+w 136:-w 137:+d 143:-d 146:e 180:+w 192:-w 195:e 200:4 310:+s 324:-s 326:+right 336:-right 338:+w 344:-w 350:e 355:2 363:2 371:2 379:2 387:2 395:2 403:2 411:2 426:+a 429:-a 430:+w 442:-w'
said play-upstairs 'play: a building of flats is there to walk about in' \
    'play: a lift let somebody out on another floor of a building of flats' \
    'play: a player broke the front door of a home open, on floor 4' \
    'play: somebody at home called the police about a player'

step "events: the police come up to the fourth floor"
# The same, played on without a picture. The officer finds the street door on the far side of the
# block, climbs three flights and stops the player in the flat they broke into.
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --play 34.015061,-118.491914,225.7 --weather clear --frame-seconds 0.1 --frames 1000 \
    --rule time.fixed_hour=3 --rule traffic.density=0 --rule traffic.parked_share=0 \
    --rule visits.in_by_night=1 --rule visits.couple_share=1 --rule law.officer_from_m=60 \
    --script '100:e 105:1 125:+w 136:-w 137:+d 143:-d 146:e 180:+w 192:-w 195:e 200:4 310:+s 324:-s 326:+right 336:-right 338:+w 344:-w 350:e 355:2 363:2 371:2 379:2 387:2 395:2 403:2 411:2 426:+a 429:-a 430:+w 442:-w' \
    > "$out/native-play-chased.log" 2>&1
said play-chased 'play: an officer went into a building after a player' \
    'play: an officer who set out .* reached a player .* for breaking into a home'
did_not_say play-chased '^\[\(warning\|error\)\]'
echo "  $(grep -o 'an officer who set out.*' "$out/native-play-chased.log")"

step "events: a drive from a tee of the golf course"
# 330 m to the flag: with nearly all the power the driver leaves less than half of it.
play play-golf "on foot" --play 34.079669,-118.442828,343 --weather clear \
    --frame-seconds 0.1 --frames 226 --rule time.fixed_hour=10 \
    --script '90:e 100:q 101:-q 112:q 113:-q'
said play-golf 'play: a player tees off on a hole of 3[0-9]* m, par 4' \
    'play: golf: On the [a-z]*, 1[0-9]* m from the flag'

step "events: a player fetched off the bluff by a helicopter"
# On the face of the bluff the phone's seventh line calls for a crew, which here comes from
# near by. The picture is of the player on its line.
play play-fetched "being rescued" --play 34.016771,-118.501834,150 --weather clear \
    --frame-seconds 0.1 --frames 352 --rule time.fixed_hour=12 \
    --rule far_rescue.ropes_share=0 --rule far_rescue.cliff_calls_an_hour=0 --rule far_rescue.adrift_calls_an_hour=0 \
    --rule far_rescue.flies_from_m=160 --rule far_rescue.player_sets_out_after_s=1 \
    --script '110:n 114:7'
said play-fetched 'play: A rescue helicopter is on its way from Van Nuys' \
    'play: a rescue crew has them after '

step "events: a game of volleyball on the sand"
# On to the nearer court, into the game, and up to the net to wait for a
# ball: the locals play on around the player.
play play-volley "on foot" --play 34.009762,-118.498245,135 --frame-seconds 0.1 \
    --frames 330 --script '100:e 120:+w 128:-w'
said play-volley 'play: a player joined a volleyball game at Santa Monica Beach'

step "events: grunion on the sand"
# Two nights after the full moon of May 2024, an hour after high water, at the
# edge of the sea.
play play-grunion "on foot" --play 34.00950,-118.49890,300 --time 2024-05-26T06:35Z \
    --weather clear --frame-seconds 0.1 --frames 125 --script '100:+down 105:-down'
said play-grunion 'play: the grunion are running on the beaches'

step "events: a wave caught and ridden at the beach"
# Down the sand and out through the shallows, round to face the beach,
# and paddling when a breaker arrives, which one does every 12 s. The rip
# there takes a swimmer out to where the first is not steep yet, so they
# paddle in for the next. The frame is taken on the wave.
play play-surf "surfing" --play beach --frame-seconds 0.1 --frames 600 \
    --script '95:+left 97:-left 100:+w 100:+shift 480:-w 480:-shift 481:+left 498:-left 500:+w'
said play-surf 'play: a player caught a wave in [0-9.]* m of water, its face [0-9.]* m tall'
echo "  $(grep -o 'a player caught a wave.*' "$out/native-play-surf.log")"

# At low water a rip current beside the pier carries a swimmer out who lies still, and lets
# go of them past the breakers.
play_unseen play-rip --play 34.00880,-118.49972,225 --time 2024-02-20T23:00Z \
    --weather clear --rule sea.waves=1 --rule sea.swell_m=1 --frame-seconds 0.1 --frames 700
said play-rip 'play: a rip current let go of a player [1-9][0-9] m from where it took them'

step "events: what if there were a storm surge"
# The scenario asks for a sea 3 m over its level. The player walks down
# the beach and is floated off the sand where they stood.
play play-surge "swimming" --play beach --frame-seconds 0.1 --frames 400 \
    --rule surge.rise_seconds=20 --rule surge.hold_seconds=60 \
    --scenario-file scenarios/what-if-storm-surge.scenario \
    --script '100:+w 100:+shift 240:-w 240:-shift'
said play-surge 'play: a storm surge began: the sea rises 3.0 m over 20 s'
echo "  $(grep -o 'a storm surge began.*' "$out/native-play-surge.log")"

step "events: what if there were a waterspout"
# It comes down 900 m off over the bay, in a storm, and is seen from the beach.
play play-waterspout "on foot" --play beach --frame-seconds 0.1 --frames 335 \
    --scenario-file scenarios/what-if-waterspout.scenario --script '310:+up 313:-up 315:+left 316:-left'
said play-waterspout 'play: a waterspout comes down at' 'sky: a waterspout is in sight'
# One nearer by throws whoever rides a jet ski into it off.
sed 's/seconds >= 4 && seconds < 5/seconds >= 17 \&\& seconds < 18/; s/waterspout(900.0)/waterspout(140.0)/' \
    scenarios/what-if-waterspout.scenario > "$out/near-waterspout.scenario"
play play-waterspout-ski "diving" --play 34.00922,-118.50125,325 --frame-seconds 0.1 \
    --frames 420 --scenario-file "$out/near-waterspout.scenario" --script '3:+w 155:e 185:+a'
went_through play-waterspout-ski 'on a jet ski' falling
said play-waterspout-ski 'play: a waterspout threw a rider off a craft'

step "events: what if there were a tsunami"
# The sea draws back and comes up to 3 m over its level, sooner here than it
# would. Someone who stays on the beach is afloat at its height.
play play-tsunami "swimming" --play beach --frame-seconds 0.1 --frames 375 \
    --rule tsunami.warns_s=5 --rule tsunami.wave_s=40 \
    --scenario-file scenarios/what-if-tsunami.scenario \
    --script '100:+w 100:+shift 220:-w 220:-shift'
said play-tsunami 'play: a tsunami advisory: in 5 s the sea begins to rise, up to 3.0 m'

step "events: what if a water main burst, and a film in the street"
play play-water-main "on foot" --play 34.015460,-118.496450,72 --frame-seconds 0.1 \
    --frames 150 --weather clear --rule time.fixed_hour=11 \
    --scenario-file scenarios/what-if-water-main.scenario
said play-water-main 'play: a water main burst [0-9]* m from a player'
play play-film "on foot" --play 34.016580,-118.49724,133 --frame-seconds 0.1 --frames 150 \
    --weather clear --rule time.fixed_hour=11 --rule street.film_days_a_week=7 \
    --rule street.markets=0 --script '100:+w 125:-w'
said play-film 'play: a film crew shoots a scene before [0-9]* people'

step "events: what if a gas main leaked and caught fire"
play play-gas "on foot" --play 34.015460,-118.496450,224 --frame-seconds 0.1 \
    --frames 200 --weather clear --rule time.fixed_hour=11 \
    --scenario-file scenarios/what-if-gas-leak.scenario
said play-gas 'play: a gas main leaks at' 'play: the gas out of a main has caught fire'

step "events: what if a car caught fire"
play play-car-fire "on foot" --play 34.015460,-118.496450,224 --frame-seconds 0.1 \
    --frames 950 --weather clear --rule time.fixed_hour=11 \
    --scenario-file scenarios/what-if-car-fire.scenario
said play-car-fire 'play: a car begins to smoke at' 'play: a crew closes off' \
    'play: a fire crew put out a car'

step "events: what if gas had gathered under the road before it was lit"
# The frame is taken a moment after it goes off, with the cloud over it.
play play-blast "on foot" --play 34.015460,-118.496450,47 --frame-seconds 0.1 \
    --frames 275 --weather clear --rule time.fixed_hour=11 \
    --scenario-file scenarios/what-if-gas-explosion.scenario
said play-blast 'play: gas went off with'

step "events: what if the power went out"
# The scenario cuts the power five seconds in. The frame is taken in the
# dark, at the foot of the big wheel with its lamps out.
play play-power-cut "on foot" --play wheel --frame-seconds 0.2 --frames 130 \
    --time 2024-09-05T03:20Z --scenario-file scenarios/what-if-power-cut.scenario
said play-power-cut 'play: The power has gone out'

step "events: a street at night, lit and in a power cut"
# The same moment on the same street. With the power on, the lamps, the
# road under them and the walls beside them are lit, so that frame must be
# clearly the brighter.
night="--play street --frame-seconds 0.2 --frames 130 --time 2024-02-06T04:30Z --weather clear"
# shellcheck disable=SC2086
play play-street-lit "on foot" $night
# shellcheck disable=SC2086
play play-street-dark "on foot" $night --scenario-file scenarios/what-if-power-cut.scenario
said play-street-dark 'play: The power has gone out'
# The road ahead and the walls beside it, clear of the words on the screen.
street_brightness() {
    convert "$1" -crop 420x90+440+205 +repage -colorspace Gray -format '%[fx:mean]' info:
}
lit="$(street_brightness "$out/native-play-street-lit.png")"
dark="$(street_brightness "$out/native-play-street-dark.png")"
if ! awk -v l="$lit" -v d="$dark" 'BEGIN { exit !(l > d * 1.3) }'; then
    echo "the lit street (brightness $lit) is not brighter than the dark one ($dark)" >&2
    exit 1
fi
echo "  brightness $lit with the lights on, $dark in the power cut"

step "events: a dark quarter beside one with its lights on"
# The quarter ends 25 m ahead: its houses are dark, and those behind them lit.
play play-quarter-dark "on foot" --play 34.039500,-118.498261,255 --frame-seconds 0.2 \
    --frames 75 --time 2024-02-06T04:30Z --weather clear \
    --scenario-file scenarios/what-if-dark-quarter.scenario
said play-quarter-dark 'play: Power fails in a quarter'
fi

if wanted together; then
step "together: a server and eight players, 150 ms away"
# Everything this part starts, to be stopped however it ends.
started=""
console="$out/together-console"
stop_started() {
    local pid
    exec 9>&- 2>/dev/null || true
    for pid in $started; do kill "$pid" 2>/dev/null || true; done
    rm -f "$console"
}
trap stop_started EXIT
# Waits until the file $1 has a line matching $2, for at most $3 seconds.
await_line() {
    local waited=0
    until grep -q "$2" "$1" 2>/dev/null; do
        if [ "$waited" -ge "$3" ]; then
            echo "together: $1 never said \"$2\" in $3 seconds" >&2
            exit 1
        fi
        sleep 1
        waited=$((waited + 1))
    done
}
# The server takes what its operator types from a pipe held open here.
rm -f "$console" "$out"/together-*.log "$out/native-together.png" "$out/web-together.png"
mkfifo "$console"
target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 --play street \
    --name "The gate" --lag-ms 150 < "$console" > "$out/together-server.log" 2>&1 &
started="$started $!"
exec 9> "$console"
await_line "$out/together-server.log" 'listening on ws://' 300
address="$(sed -n 's/.*listening on \(ws:[^,]*\),.*/\1/p' "$out/together-server.log" | head -n 1)"
echo "  the server listens on $address"

# The browser tab first: it is the slowest to arrive. It waits to be told
# of eight, and for its street to be drawn, before its picture is taken.
node ci/web-capture.mjs apps/client-web/dist "$out/web-together.png" --tiles "$tiles" \
    --query "connect=$address&name=Hal&fixed-detail" --wait-for "session: 8 here" --and-for "terrain settled" --seconds 1800 \
    > "$out/together-web.log" 2>&1 &
web=$!
started="$started $web"

# Six with nothing drawn, each walking its own way and back for as long
# as the part runs.
turn=0
for name in Ada Ben Cy Dee Eli Fay; do
    case $((turn % 3)) in 0) side=a ;; 1) side=d ;; *) side=w ;; esac
    target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 400000 \
        --connect "$address" --name "$name" \
        --script "$((120 + turn * 40)):+w $((120 + turn * 40)):+$side $((300 + turn * 40)):-$side $((600 + turn * 60)):-w" \
        > "$out/together-$name.log" 2>&1 &
    started="$started $!"
    turn=$((turn + 1))
done
await_line "$out/together-server.log" 'lobby: Hal joined' 1800
await_line "$out/together-server.log" '; 7 in the session' 600

# The eighth is drawn on the desktop, and its last frame is kept.
desktop "$out/native-together.log" --tiles "$tiles" --fixed-detail --connect "$address" --name Gil \
    --capture "$out/native-together.png" --frames 300 &
native=$!
await_line "$out/together-server.log" 'lobby: Gil joined; 8 in the session' 1800
echo "say Welcome, all eight" >&9
await_line "$out/together-Ada.log" 'session: the server said: Welcome, all eight' 120
await_line "$out/together-server.log" ' players 8$' 120
if ! wait "$web"; then
    echo "together: the browser tab failed; see $out/together-web.log" >&2
    exit 1
fi
if ! wait "$native"; then
    echo "together: the drawn desktop client failed; see $out/native-together.log" >&2
    exit 1
fi
stop_started
trap - EXIT

for log in "$out/together-server.log" "$out/native-together.log" "$out"/together-[A-Z]*.log; do
    if grep -q '^\[\(warning\|error\)\]' "$log"; then
        echo "together: $log reports problems:" >&2
        grep '^\[\(warning\|error\)\]' "$log" >&2
        exit 1
    fi
done
grep -q 'session: welcomed to "The gate" as Gil' "$out/native-together.log" \
    || { echo "together: the drawn desktop client was never welcomed" >&2; exit 1; }
grep -q 'session: 8 here' "$out/native-together.log" \
    || { echo "together: the drawn desktop client was never told of eight" >&2; exit 1; }
grep -q 'session: 8 here' "$out/together-web.log" \
    || { echo "together: the browser tab was never told of eight" >&2; exit 1; }
on_the_ground "together on the desktop" "$out/native-together.log"
not_blank "$out/native-together.png"
not_blank "$out/web-together.png"
echo "  $(grep -o 'lobby: Gil joined.*' "$out/together-server.log")"
echo "  $(grep -o 'session: 8 here.*' "$out/native-together.log" | head -n 1)"
echo "  the browser: $(grep -o 'session: welcomed.*' "$out/together-web.log" | head -n 1)"
echo "  $(grep ' players 8$' "$out/together-server.log" | tail -n 1)"
fi

# Phase 7: the same application on a second region, on tiles packed into
# one file, and on a second physics engine, each chosen by an argument.
if wanted scale; then
second="${SECOND_TILES:-data/tiles-downtown-los-angeles}"
cargo build --quiet -p earth-pipeline
step "scale: a second region, built from its region file alone"
if [ ! -f "$second/terrain/base/index.txt" ]; then
    cargo run --release -p earth-pipeline -- build \
        --region regions/downtown-los-angeles.region --out "$second"
fi
target/debug/earth-pipeline validate --out "$second" | tail -n 2
first="$tiles"
tiles="$second"
play scale-downtown "on foot" --play 34.0494,-118.2530,45 --frame-seconds 0.1 --frames 220 \
    --script '100:+w 100:+shift 200:-w 200:-shift'
tiles="$first"

step "scale: the first region from one packed file"
rm -f "$out/region.owpk"
target/debug/earth-pipeline pack --out "$first" --pack "$out/region.owpk" | tail -n 1
tiles="$out/region.owpk"
play scale-pack "driving" --play street --frame-seconds 0.1 --frames 250 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w'
tiles="$first"
rm -f "$out/region.owpk"

step "scale: the same drive on the other physics engines"
for engine in avian jolt; do
    play "scale-$engine" "driving" --play street --physics "$engine" --frame-seconds 0.1 \
        --frames 250 --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w'
    said "scale-$engine" "bodies are simulated by $engine"
done
said scale-pack 'bodies are simulated by rapier'

step "scale: the scripted scenario on the second scripting engine, recorded and played back"
# The storm run with its script in WebAssembly text. The script sets the
# hour, speaks, pays for each step and brings on the storm, as the Rhai
# one does in the living part of the gate.
rm -f "$out/storm-run-wasm.owrp"
play scale-storm-wasm "on foot" --play street --scenario-file scenarios/storm-run-wasm.scenario \
    --record "$out/storm-run-wasm.owrp" --frame-seconds 0.1 --frames 420 \
    --script '110:+w 150:+shift 200:-w 200:-shift'
said scale-storm-wasm 'play: script: the storm breaks' 'play: the weather turns at .*: a storm' \
    'play: money is now \$280.00' 'play: recorded the session to '
target/debug/earth-server --replay "$out/storm-run-wasm.owrp" --tiles "$tiles" \
    > "$out/server-replay-wasm.log" 2> "$out/server-replay-wasm.err" || {
    cat "$out/server-replay-wasm.log" "$out/server-replay-wasm.err" >&2
    echo "the server did not play the WebAssembly-scripted recording back to the same world" >&2
    exit 1
}
echo "  $(grep -o 'the replay.*' "$out/server-replay-wasm.log" | tail -n 1)"

step "scale: the same script in a browser tab"
# The page runs the WebAssembly script. It runs Rhai too, as earth ADR 0070
# tells.
rm -f "$out/web-storm.png"
node ci/web-capture.mjs apps/client-web/dist "$out/web-storm.png" --tiles "$tiles" \
    --query "play=street&fixed-detail&scenario=storm-run" \
    --wait-for "script: the storm breaks" --seconds 1800 \
    | tee "$out/web-storm.log" | grep 'script: \|weather turns\|saved' || true
not_blank "$out/web-storm.png"
if ! grep -q 'script: the storm breaks' "$out/web-storm.log"; then
    echo "the script did not bring on the storm in the browser" >&2
    exit 1
fi

step "scale: the world viewer on the second renderer, beside the first"
# The thin wgpu renderer draws the viewer off screen, with no window.
# Each view is drawn by both renderers and the two pictures, shrunk until
# names and fine edges no longer count, must be close to each other.
for view in globe pier palisades; do
    rm -f "$out/thin-$view.png" "$out/native-thin-$view.png"
    timeout "$patience" target/debug/earth-client --tiles "$tiles" --view "$view" --fixed-detail \
        --renderer wgpu --frames "$capture_frame" \
        --capture "$out/thin-$view.png" > "$out/thin-$view.log" 2>&1 \
        || { echo "$view: the thin renderer failed; see $out/thin-$view.log" >&2; exit 1; }
    desktop "$out/native-thin-$view.log" --tiles "$tiles" --view "$view" --fixed-detail \
        --capture "$out/native-thin-$view.png" --frames "$capture_frame"
    for log in "$out/thin-$view.log" "$out/native-thin-$view.log"; do
        settled="$(sed -n 's/.*terrain settled after \([0-9]*\) frames.*/\1/p' "$log")"
        if [ -z "$settled" ] || [ "$settled" -ge "$capture_frame" ]; then
            echo "$view: the terrain had not settled before the picture; see $log" >&2
            exit 1
        fi
        if grep -q '^\[\(warning\|error\)\]' "$log"; then
            echo "$view: $log reports problems:" >&2
            grep '^\[\(warning\|error\)\]' "$log" >&2
            exit 1
        fi
    done
    grep -q 'quality tier .* on wgpu on ' "$out/thin-$view.log" \
        || { echo "$view: the thin renderer did not name itself; see $out/thin-$view.log" >&2; exit 1; }
    not_blank "$out/thin-$view.png"
    # The root mean square difference as a fraction of full brightness.
    # compare ends with a failure whenever two pictures differ at all.
    apart="$({ compare -metric RMSE \( "$out/native-thin-$view.png" -resize '32x18!' \) \
        \( "$out/thin-$view.png" -resize '32x18!' \) null: 2>&1 || true; } \
        | sed -n 's/.*(\(.*\)).*/\1/p')"
    if [ -z "$apart" ] || ! awk -v apart="$apart" -v most="$renderers_apart_most" \
        'BEGIN { exit !(apart <= most) }'; then
        echo "$view: the two renderers' pictures are ${apart:-not comparable} apart; at most $renderers_apart_most is allowed" >&2
        exit 1
    fi
    echo "  $view: the two renderers are $apart apart, of $renderers_apart_most allowed"
done

step "scale: a hundred players, with the server's ticks timed in an optimised build"
cargo test --release --quiet -p earth-physics-rapier -p earth-physics-avian -p earth-physics-jolt a_hundred_players \
    | grep 'test result'
fi

# Phase 7: a region the size of a city. Its tiles are built here if they
# are not there yet, which takes most of an hour.
if wanted greater; then
third="${GREATER_TILES:-data/tiles-greater-los-angeles}"
# The most of the packed region a browser tab may read to show one street,
# in megabytes.
GREATER_TAB_MOST_MB=60
cargo build --quiet --release -p earth-pipeline
step "greater: greater Los Angeles, built from its region file alone"
if [ ! -f "$third/terrain/base/index.txt" ] || [ ! -f "$third/built/base/index.txt" ]; then
    target/release/earth-pipeline build --region regions/greater-los-angeles.region --out "$third"
fi
target/release/earth-pipeline validate --out "$third" | tail -n 2
first="$tiles"
tiles="$third"
# Neither place is in the first two regions.
play greater-hollywood "on foot" --play 34.1016,-118.3387,90 --frame-seconds 0.1 --frames 220 \
    --script '100:+w 100:+shift 200:-w 200:-shift'
# A drive east along Hollywood Boulevard from the same start: into the
# car, and at least 200 m up the road in it (0.0022 degrees of longitude
# there), among that street's own traffic and people. The log says where the
# car is every 50 m or so.
play greater-hollywood-drive "driving" --play 34.1016,-118.3387,90 --frame-seconds 0.1 --frames 300 \
    --script '100:+w 100:+d 125:-w 125:-d 128:e 135:+w 230:-w 230:+space 280:-space'
drove_to="$(grep 'play: \(now\|still\) driving at' "$out/native-greater-hollywood-drive.log" | tail -n 1 | sed 's/.*driving at [0-9.]*, \(-[0-9.]*\),.*/\1/')"
if ! awk -v at="$drove_to" 'BEGIN { exit !(at != "" && at > -118.3365 && at < -118.3300) }'; then
    echo "greater-hollywood-drive: the car ended at longitude ${drove_to:-unknown}, not 200 m to 800 m east of the start" >&2
    exit 1
fi
echo "  drove east to longitude $drove_to"
play greater-long-beach "on foot" --play 33.7692,-118.1920,90 --frame-seconds 0.1 --frames 200 \
    --script '100:+w 128:-w'
# Each of these is coloured from a different scene than the two above.
play greater-pomona "on foot" --play 34.0553,-117.7500,90 --frame-seconds 0.1 --frames 200 \
    --script '100:+w 128:-w'
play greater-santa-clarita "on foot" --play 34.4164,-118.5560,90 --frame-seconds 0.1 --frames 200 \
    --script '100:+w 128:-w'

# The whole region as one file, read by a browser tab a part at a time.
step "greater: a browser tab on the region packed into one file"
rm -f "$out/greater.owpk" "$out/web-greater.png"
target/release/earth-pipeline pack --out "$third" --pack "$out/greater.owpk" | tail -n 1
node ci/web-capture.mjs apps/client-web/dist "$out/web-greater.png" --tiles "$out/greater.owpk" \
    --query "tiles=tiles.owpk&play=34.1016,-118.3387,90&fixed-detail" \
    --wait-for "terrain settled" --seconds 1800 | tee "$out/web-greater.log"
rm -f "$out/greater.owpk"
not_blank "$out/web-greater.png"
if ! grep -q 'play: now on foot at' "$out/web-greater.log"; then
    echo "greater: the player in the browser tab never stood on Hollywood Boulevard" >&2
    exit 1
fi
on_the_ground "greater in the browser" "$out/web-greater.log"
# A tab that fetched the file whole would have asked for over a gigabyte.
read_mb="$(sed -n 's/^pack: [0-9]* parts read, \([0-9]*\)\.[0-9]* MB$/\1/p' "$out/web-greater.log")"
if [ -z "$read_mb" ] || [ "$read_mb" -gt "$GREATER_TAB_MOST_MB" ]; then
    echo "greater: the browser tab read ${read_mb:-no} MB of the pack, more than $GREATER_TAB_MOST_MB" >&2
    exit 1
fi
tiles="$first"
fi

# Phase 7: servers that share a map.
if wanted servers || wanted crossings; then
started=""
west_port="${SERVERS_PORT:-47801}"
west_console="$out/servers-west-console"
east_console="$out/servers-east-console"
stop_started() {
    local pid
    # In a group: a redirection on a bare exec would stay on the gate itself
    # and hide everything it says afterwards.
    { exec 4>&- 5>&- 6>&- 7>&- 8>&-; } 2>/dev/null || true
    for pid in $started; do kill "$pid" 2>/dev/null || true; done
    rm -f "$west_console" "$east_console" "$out"/servers-air-console-*
}
await_line() {
    local waited=0
    until grep -q "$2" "$1" 2>/dev/null; do
        if [ "$waited" -ge "$3" ]; then
            echo "gate: $1 never said \"$2\" in $3 seconds" >&2
            exit 1
        fi
        sleep 1
        waited=$((waited + 1))
    done
}
fi

# Phase 7: two servers with half of the street each. One player is drawn
# on the first and sees a player of the second over the edge. One walks
# over the edge and back with nothing drawn; another is drawn on the
# desktop and crosses once.
if wanted servers; then
step "servers: two servers share the street, and players walk between them"
started=""
trap stop_started EXIT
# The edge runs north to south, 15 m east of the street start. The
# second server's own start is 40 m along the street from the first's,
# straight ahead of someone standing on the first's.
edge=-118.4991074
west_area="33.9,-118.7,34.2,$edge"
east_area="33.9,$edge,34.2,-118.3"
# The first server starts at its usual moment, 20:30 UTC on that day.
east_time="2024-09-04T21:06Z"
east_port=$((west_port + 1))
rm -f "$out"/servers-*.log "$out"/native-servers*.png "$west_console" "$east_console"
# The first server's bodies are simulated by Avian and the second's by
# Rapier: whoever crosses is handed from one library to the other.
# Each server reads its operator's lines from a pipe held open here.
mkfifo "$west_console" "$east_console"
target/debug/earth-server --tiles "$tiles" --listen "127.0.0.1:$west_port" \
    --play street --name West --area "$west_area" --server-key 7 --physics avian \
    --neighbour "East=ws://127.0.0.1:$east_port=$east_area" \
    < "$west_console" > "$out/servers-west.log" 2>&1 &
started="$started $!"
exec 7> "$west_console"
target/debug/earth-server --tiles "$tiles" --listen "127.0.0.1:$east_port" \
    --play 34.0186015,-118.4989665,45 --name East --area "$east_area" --server-key 7 \
    --time "$east_time" \
    --neighbour "West=ws://127.0.0.1:$west_port=$west_area" \
    < "$east_console" > "$out/servers-east.log" 2>&1 &
started="$started $!"
exec 8> "$east_console"
await_line "$out/servers-west.log" 'listening on ws://' 300
grep -q 'bodies are simulated by avian' "$out/servers-west.log" \
    || { echo "servers: the first server does not say its bodies are simulated by Avian" >&2; exit 1; }
await_line "$out/servers-east.log" 'listening on ws://' 300
grep -q 'bodies are simulated by rapier' "$out/servers-east.log" \
    || { echo "servers: the second server does not say its bodies are simulated by rapier" >&2; exit 1; }
# The second server's clock starts 36 minutes ahead of the first's, which
# must put its own forward and not the other way about.
await_line "$out/servers-west.log" 'the clock is put forward [0-9]* s to keep time with East' 60

# Each player has a private number of their own: on one machine they
# would otherwise share the device's, and be taken for one another.
# Ben stays on the second server for the others to find there.
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 400000 \
    --connect "ws://127.0.0.1:$east_port" --name Ben --token 9001 > "$out/servers-Ben.log" 2>&1 &
started="$started $!"
await_line "$out/servers-east.log" 'lobby: Ben joined; 1 in the session' 600

# The first server is shown Ben, 40 m off on the other side of the edge,
# and Hal, drawn on the first server, looks up the street at him.
await_line "$out/servers-west.log" 'the neighbouring servers show 1 of their players' 120
desktop "$out/native-servers-across.log" --tiles "$tiles" --fixed-detail \
    --connect "ws://127.0.0.1:$west_port" --name Hal --token 9004 \
    --capture "$out/native-servers-across.png" --frames 150
await_line "$out/servers-east.log" 'the neighbouring servers show 1 of their players' 10
await_line "$out/servers-east.log" 'the neighbouring servers show 0 of their players' 60

# Ada walks north-east over the edge, then backwards over it again.
timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --frames 5400 --connect "ws://127.0.0.1:$west_port" --name Ada --token 9002 \
    --script '200:+w 1500:-w 1500:+s 3600:-s' > "$out/servers-Ada.log" 2>&1 \
    || { echo "servers: the walking client failed; see $out/servers-Ada.log" >&2; exit 1; }
await_line "$out/servers-west.log" 'lobby: Ada left' 60

# Kay steps left and ahead to the first server's motorcycle, clear of the
# bicycle beyond it, gets on and rides up
# the street and over the edge. The motorcycle goes with her. She goes
# before Ivy, whose car is left standing in this lane just past the edge.
timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --frames 1500 --connect "ws://127.0.0.1:$west_port" --name Kay --token 9006 \
    --script '200:+a 200:+w 235:-w 260:-a 300:e 330:+w 1200:-w 1200:+space' \
    > "$out/servers-Kay.log" 2>&1 \
    || { echo "servers: the riding client failed; see $out/servers-Kay.log" >&2; exit 1; }
await_line "$out/servers-east.log" 'lobby: Kay left' 60
if ! grep -q 'Kay is handed over to East riding' "$out/servers-west.log" \
    || ! grep -q 'a player handed over riding has what they rode' "$out/servers-east.log"; then
    echo "servers: Kay and her motorcycle were not handed from West to East" >&2
    exit 1
fi
rode="$(grep -o 'welcomed to "[A-Za-z]*" as Kay\|play: now riding' "$out/servers-Kay.log" | tr '\n' '|')"
if [ "$rode" != 'welcomed to "West" as Kay|play: now riding|welcomed to "East" as Kay|play: now riding|' ]; then
    echo "servers: Kay's ride went: $rode" >&2
    exit 1
fi

# Ivy walks to the first server's car, gets in and drives up the street
# and over the edge. The car goes with her. She is at its door from frame
# 290 to 365, and stops in the middle of that. A car may stand in her way:
# so she then backs off, pulls out to the left and goes on past it, which
# takes her only further up the street when nothing did.
ivy_drives='420:+w 600:-w 600:+space 650:-space'
ivy_passes='650:+s 800:-s 800:+space 850:-space 850:+w 880:+a 945:-a 965:+d 995:-d 1120:-w 1120:+space'
ivy_goes_on='1300:-space 1300:+w 1480:-w 1480:+space 1700:-space'
timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --frames 2100 --connect "ws://127.0.0.1:$west_port" --name Ivy --token 9005 \
    --script "200:+w 200:+d 325:-w 325:-d 370:e $ivy_drives $ivy_passes $ivy_goes_on" \
    > "$out/servers-Ivy.log" 2>&1 \
    || { echo "servers: the driving client failed; see $out/servers-Ivy.log" >&2; exit 1; }
await_line "$out/servers-east.log" 'lobby: Ivy left' 60
if ! grep -q 'Ivy is handed over to East at the wheel' "$out/servers-west.log" \
    || ! grep -q 'a player handed over at the wheel has their car' "$out/servers-east.log"; then
    echo "servers: Ivy and her car were not handed from West to East" >&2
    exit 1
fi
drove="$(grep -o 'welcomed to "[A-Za-z]*" as Ivy\|play: now driving' "$out/servers-Ivy.log" | tr '\n' '|')"
if [ "$drove" != 'welcomed to "West" as Ivy|play: now driving|welcomed to "East" as Ivy|play: now driving|' ]; then
    echo "servers: Ivy's drive went: $drove" >&2
    exit 1
fi

# Gil is drawn, crosses once, and his last frame is kept.
desktop "$out/native-servers.log" --tiles "$tiles" --fixed-detail \
    --connect "ws://127.0.0.1:$west_port" --name Gil --token 9003 --script '60:+w 200:-w' \
    --capture "$out/native-servers.png" --frames 300

# Joy is a browser tab. Once she stands on the first server's street the
# W key is held down in the tab until the second server has welcomed
# her, and the picture is taken there.
node ci/web-capture.mjs apps/client-web/dist "$out/web-servers.png" --tiles "$tiles" \
    --query "connect=ws://127.0.0.1:$west_port&name=Joy&fixed-detail" \
    --wait-for 'welcomed to "West" as Joy' --and-for "terrain settled" \
    --hold-key w --until 'welcomed to "East" as Joy' --seconds 900 \
    > "$out/servers-web.log" 2>&1 \
    || { echo "servers: the browser tab did not cross; see $out/servers-web.log" >&2; tail -n 5 "$out/servers-web.log" >&2; exit 1; }
await_line "$out/servers-east.log" 'lobby: Joy left' 60
stop_started
trap - EXIT

for log in "$out"/servers-*.log "$out"/native-servers*.log; do
    if grep -q '^\[\(warning\|error\)\]' "$log" || grep -q 'was lost\|cannot be reached' "$log"; then
        echo "servers: $log reports problems:" >&2
        grep '^\[\(warning\|error\)\]\|was lost\|cannot be reached' "$log" >&2
        exit 1
    fi
done
# In the order they must come, in Ada's own log.
order="$(grep -o 'welcomed to "[A-Za-z]*" as Ada[a-z ,]*' "$out/servers-Ada.log" | tr '\n' '|')"
expected='welcomed to "West" as Ada|welcomed to "East" as Ada|welcomed to "West" as Ada, back where they were|'
if [ "$order" != "$expected" ]; then
    echo "servers: Ada was welcomed in this order: $order" >&2
    exit 1
fi
grep -q 'session: 2 here: Ben, Ada' "$out/servers-Ada.log" \
    || { echo "servers: Ada was never told of Ben on the second server" >&2; exit 1; }
[ "$(grep -c 'play: Ada is handed over to East' "$out/servers-west.log")" = 1 ] \
    && [ "$(grep -c 'play: Ada is handed over to West' "$out/servers-east.log")" = 1 ] \
    || { echo "servers: Ada was not handed over once each way" >&2; exit 1; }
# 36 minutes is 2160 s; the servers did not start at the same instant,
# and a server that stands still a moment is put forward a little again.
forward="$(sed -n 's/.*the clock is put forward \([0-9]*\) s to keep time with East.*/\1/p' "$out/servers-west.log" | head -n 1)"
if [ -z "$forward" ] || [ "$forward" -lt 2100 ] || [ "$forward" -gt 2200 ]; then
    echo "servers: the first server put its clock forward ${forward:-not at all}, not about 2160 s" >&2
    exit 1
fi
# Each server is shown the other's townspeople, traffic and parked
# vehicles, so that whoever looks over the edge sees one street.
for name in west east; do
    grep -q 'the neighbouring servers show [1-9][0-9]* of their townspeople' "$out/servers-$name.log" \
        || { echo "servers: the $name server was never shown the other's townspeople and traffic" >&2; exit 1; }
done
# Ada, Ivy, Kay, Gil and Joy each arrive on the second server once.
[ "$(grep -c 'a player was handed over from another server' "$out/servers-east.log")" = 5 ] \
    || { echo "servers: the second server did not place five handed players" >&2; exit 1; }
# The tab is handed over once, the first server sees it go, and it is
# told who is on the second.
[ "$(grep -c 'play: Joy is handed over to East' "$out/servers-west.log")" = 1 ] \
    && grep -q 'lobby: Joy left' "$out/servers-west.log" \
    || { echo "servers: the browser tab was not handed over once and seen to leave the first server" >&2; exit 1; }
grep -q 'session: 2 here: Ben, Joy' "$out/servers-web.log" \
    || { echo "servers: the browser tab was never told of Ben on the second server" >&2; exit 1; }
not_blank "$out/web-servers.png"
grep -q 'welcomed to "East" as Gil' "$out/native-servers.log" \
    || { echo "servers: the drawn client never reached the second server" >&2; exit 1; }
grep -q 'session: 2 here: Ben, Gil' "$out/native-servers.log" \
    || { echo "servers: the drawn client was never told of Ben" >&2; exit 1; }
# Those over the edge are named to whoever can see them.
grep -q 'session: in sight on another server: .*Ada on West' "$out/servers-Ben.log" \
    || { echo "servers: Ben was never told that Ada was in sight on the first server" >&2; exit 1; }
grep -q 'session: in sight on another server: Ben on East' "$out/native-servers-across.log" \
    || { echo "servers: the player looking over the edge was not told who was there" >&2; exit 1; }
on_the_ground "servers on the desktop" "$out/native-servers.log"
on_the_ground "servers, looking over the edge" "$out/native-servers-across.log"
grep -q 'session: 1 here: Hal' "$out/native-servers-across.log" \
    || { echo "servers: the player looking over the edge was not alone on the first server" >&2; exit 1; }
not_blank "$out/native-servers.png"
not_blank "$out/native-servers-across.png"

echo "  West: $(grep -o 'the neighbouring servers show 1 of.*' "$out/servers-west.log" | head -n 1)"
echo "  $(grep -o 'play: Ada is handed over to East' "$out/servers-west.log")"
echo "  $(grep -o 'play: Ada is handed over to West' "$out/servers-east.log")"
echo "  West: $(grep -o 'the clock is put forward.*' "$out/servers-west.log" | head -n 1)"
echo "  West: $(grep -o 'the neighbouring servers show [1-9][0-9]* of their townspeople.*' "$out/servers-west.log" | head -n 1)"
echo "  Hal: $(grep -o 'session: in sight on another server.*' "$out/native-servers-across.log" | head -n 1)"
echo "  Ada: $order"
echo "  Ivy: $drove"
echo "  Kay: $rode"
echo "  Gil: $(grep -o 'session: 2 here: Ben, Gil' "$out/native-servers.log" | head -n 1)"
echo "  Joy, in a browser tab: $(grep -o 'welcomed to "East" as Joy' "$out/servers-web.log" | head -n 1)"
fi

if wanted crossings; then
step "crossings: an aeroplane, a boat and a submersible go from server to server"
# Three servers in a row share the map from the airport to the sea:
# Field has the airport, Shore the town and the beach, Sea the water
# from 80 m off the sand. Shore, in the middle, has a neighbour on each
# side, and its bodies are simulated by Avian.
field_edge=-118.45455
sea_edge=-118.5002
field_area="33.9,$field_edge,34.2,-118.3"
shore_area="33.9,$sea_edge,34.2,$field_edge"
sea_area="33.9,-118.7,34.2,$sea_edge"
field_port=$((west_port + 4))
shore_port=$((west_port + 5))
sea_port=$((west_port + 6))
started=""
trap stop_started EXIT
rm -f "$out"/servers-air-console-* "$out"/servers-{field,shore,sea,Amy,Bo,Cy}.log
mkfifo "$out/servers-air-console-field" "$out/servers-air-console-shore" "$out/servers-air-console-sea"
target/debug/earth-server --tiles "$tiles" --listen "127.0.0.1:$field_port" \
    --play airport --name Field --area "$field_area" --server-key 9 \
    --neighbour "Shore=ws://127.0.0.1:$shore_port=$shore_area" \
    < "$out/servers-air-console-field" > "$out/servers-field.log" 2>&1 &
started="$started $!"
exec 4> "$out/servers-air-console-field"
target/debug/earth-server --tiles "$tiles" --listen "127.0.0.1:$shore_port" \
    --play beach --name Shore --area "$shore_area" --server-key 9 --physics avian \
    --neighbour "Field=ws://127.0.0.1:$field_port=$field_area" \
    --neighbour "Sea=ws://127.0.0.1:$sea_port=$sea_area" \
    < "$out/servers-air-console-shore" > "$out/servers-shore.log" 2>&1 &
started="$started $!"
exec 5> "$out/servers-air-console-shore"
target/debug/earth-server --tiles "$tiles" --listen "127.0.0.1:$sea_port" \
    --play 34.0075,-118.5015,225 --name Sea --area "$sea_area" --server-key 9 \
    --neighbour "Shore=ws://127.0.0.1:$shore_port=$shore_area" \
    < "$out/servers-air-console-sea" > "$out/servers-sea.log" 2>&1 &
started="$started $!"
exec 6> "$out/servers-air-console-sea"
for name in field shore sea; do
    await_line "$out/servers-$name.log" 'listening on ws://' 300
done

# Amy steps to the aeroplane at the airport on Field, takes off down the
# runway toward the sea and flies over the edge, 700 m to the west, in
# the air. The aeroplane goes with her and flies on over Shore.
timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --frames 3600 --connect "ws://127.0.0.1:$field_port" --name Amy --token 9007 \
    --script '600:+d 600:+shift 840:-d 840:-shift 870:e 900:+w 900:+space' \
    > "$out/servers-Amy.log" 2>&1 &
amy=$!

# Bo runs down the beach on Shore, swims out to the boat and sails it
# over the edge to Sea. The boat goes with him.
timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --frames 4200 --connect "ws://127.0.0.1:$shore_port" --name Bo --token 9008 --play beach \
    --script '600:+w 600:+shift 1200:e 1380:e 1560:e 1740:e 1920:e 2100:e 2280:e 2460:e 2640:e' \
    > "$out/servers-Bo.log" 2>&1 &
bo=$!

# Cy swims on past where the boat lay to the submersible, trying it every
# two and a half seconds, and dives at once: under water it lets nobody out.
# Cy drives under water over the edge to Sea.
timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless \
    --frames 6700 --connect "ws://127.0.0.1:$shore_port" --name Cy --token 9010 --play beach \
    --script '600:+w 600:+shift 3600:e 3615:+c 3645:-c 3750:e 3765:+c 3795:-c 3900:e 3915:+c 3945:-c 4050:e 4065:+c 4095:-c 4200:e 4215:+c 4245:-c 4350:e 4365:+c 4395:-c 4500:e 4515:+c 4545:-c 4650:e 4665:+c 4695:-c 4800:e 4815:+c 4845:-c 4950:e 4965:+c 4995:-c 5100:e 5115:+c 5145:-c' \
    > "$out/servers-Cy.log" 2>&1 &
cy=$!
started="$started $amy $bo $cy"
wait "$amy" || { echo "crossings: the flying client failed; see $out/servers-Amy.log" >&2; exit 1; }
wait "$bo" || { echo "crossings: the sailing client failed; see $out/servers-Bo.log" >&2; exit 1; }
wait "$cy" || { echo "crossings: the diving client failed; see $out/servers-Cy.log" >&2; exit 1; }

if ! grep -q 'Amy is handed over to Shore flying' "$out/servers-field.log" \
    || ! grep -q 'a player handed over riding has what they rode' "$out/servers-shore.log"; then
    echo "crossings: Amy and her aeroplane were not handed from Field to Shore" >&2
    exit 1
fi
# For the moment before the aeroplane is under her again she may be told
# to wait; she must not be told that she stands or falls.
flew="$(grep -o 'welcomed to "[A-Za-z]*" as Amy\|play: now [a-z ]*' "$out/servers-Amy.log" | grep -v 'play: now waiting at' | tr '\n' '|')"
if [ "$flew" != 'welcomed to "Field" as Amy|play: now on foot at |play: now on foot at |play: now flying at |welcomed to "Shore" as Amy|play: now flying at |' ]; then
    echo "crossings: Amy's flight went: $flew" >&2
    exit 1
fi
# She arrives in the air, not on the ground under where she was.
flew_up="$(sed -n 's/.*play: now flying at .*, \([0-9]*\)\.[0-9]* m above the ground.*/\1/p' "$out/servers-Amy.log" | tail -n 1)"
if [ -z "$flew_up" ] || [ "$flew_up" -lt 50 ]; then
    echo "crossings: Amy arrived over Shore ${flew_up:-no} m above the ground, not in the air" >&2
    exit 1
fi

if ! grep -q 'Bo is handed over to Sea at the helm' "$out/servers-shore.log" \
    || ! grep -q 'a player handed over riding has what they rode' "$out/servers-sea.log"; then
    echo "crossings: Bo and his boat were not handed from Shore to Sea" >&2
    exit 1
fi
sailed="$(grep -o 'welcomed to "[A-Za-z]*" as Bo\|play: now [a-z ]*' "$out/servers-Bo.log" | tr '\n' '|')"
case "$sailed" in
    *'welcomed to "Shore" as Bo|'*'play: now boating at |welcomed to "Sea" as Bo|play: now boating at |') ;;
    *'welcomed to "Shore" as Bo|'*'play: now boating at |welcomed to "Sea" as Bo|play: now waiting at |play: now boating at |') ;;
    *) echo "crossings: Bo's trip went: $sailed" >&2; exit 1 ;;
esac

if ! grep -q 'Cy is handed over to Sea in a submersible' "$out/servers-shore.log" \
    || [ "$(grep -c 'a player handed over riding has what they rode' "$out/servers-sea.log")" -ne 2 ]; then
    echo "crossings: Cy and the submersible were not handed from Shore to Sea" >&2
    exit 1
fi
dived="$(grep -o 'welcomed to "[A-Za-z]*" as Cy\|play: now [a-z ]*' "$out/servers-Cy.log" | grep -v 'play: now waiting at' | tr '\n' '|')"
case "$dived" in
    *'play: now in a submersible at |welcomed to "Sea" as Cy|play: now in a submersible at |') ;;
    *) echo "crossings: Cy's dive went: $dived" >&2; exit 1 ;;
esac
# Afloat there the submersible rides more than 4 m above the sea floor;
# arriving under water it is nearer the floor than that.
under="$(sed -n 's/.*play: now in a submersible at .*, \([0-9]*\)\.[0-9]* m above the ground.*/\1/p' "$out/servers-Cy.log" | tail -n 1)"
if [ -z "$under" ] || [ "$under" -ge 4 ]; then
    echo "crossings: Cy arrived on Sea ${under:-no} m above the sea floor, not under water" >&2
    exit 1
fi
for name in field shore sea; do
    if grep -q '^\[\(warning\|error\)\]' "$out/servers-$name.log"; then
        echo "crossings: the $name server warned; see $out/servers-$name.log" >&2
        exit 1
    fi
done
stop_started
trap - EXIT
echo "  Amy: $flew$flew_up m up"
echo "  Bo: $sailed"
echo "  Cy: $dived"
fi

if wanted secure; then
step "secure: the browser's connection and microphone by themselves"
cargo build --quiet -p earth-net-webtransport --example echo
node ci/web-transport.mjs target/debug/examples/echo
node ci/web-microphone.mjs

step "secure: an encrypted session in which players speak"
started=""
console="$out/secure-console"
stop_started() {
    local pid
    # In a group: a redirection on a bare exec would stay on the gate itself.
    { exec 9>&-; } 2>/dev/null || true
    for pid in $started; do kill "$pid" 2>/dev/null || true; done
    rm -f "$console"
}
trap stop_started EXIT
# Waits until the file $1 has a line matching $2, for at most $3 seconds.
await_line() {
    local waited=0
    until grep -q "$2" "$1" 2>/dev/null; do
        if [ "$waited" -ge "$3" ]; then
            echo "secure: $1 never said \"$2\" in $3 seconds" >&2
            exit 1
        fi
        sleep 1
        waited=$((waited + 1))
    done
}
rm -f "$console" "$out"/secure-*.log "$out/web-secure.png"
mkfifo "$console"
target/debug/earth-server --tiles "$tiles" --listen 127.0.0.1:0 --play street \
    --name "The vault" --encrypt < "$console" > "$out/secure-server.log" 2>&1 &
started="$started $!"
exec 9> "$console"
await_line "$out/secure-server.log" 'listening on https://' 300
address="$(sed -n 's/.*listening on \(https:[^,]*\),.*/\1/p' "$out/secure-server.log" | head -n 1)"

# Ada holds B down and Ben only listens. Both stay until they are stopped.
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 400000 \
    --connect "$address" --name Ada --token 9041 --microphone tone --script '60:+b' \
    > "$out/secure-Ada.log" 2>&1 &
started="$started $!"
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 400000 \
    --connect "$address" --name Ben --token 9042 > "$out/secure-Ben.log" 2>&1 &
started="$started $!"
await_line "$out/secure-Ben.log" 'session: speaking nearby: Ada' 300

# Hal is a browser tab whose microphone is open. The certificate's hash
# follows a # in the address, so the address goes last in the page's own.
# The tab is small, because what is tried here is what it hears.
node ci/web-capture.mjs apps/client-web/dist "$out/web-secure.png" --tiles "$tiles" \
    --query "name=Hal&fixed-detail&voice=open&connect=$address" --microphone beeps --size 480x270 \
    --wait-for 'session: speaking nearby: Ada' --and-for "terrain settled" --seconds 1800 \
    > "$out/secure-web.log" 2>&1 \
    || { echo "secure: the browser tab failed; see $out/secure-web.log" >&2; tail -n 5 "$out/secure-web.log" >&2; exit 1; }
for name in Ada Ben; do
    await_line "$out/secure-$name.log" 'session: speaking nearby: .*Hal' 10
done
stop_started
trap - EXIT

for log in "$out"/secure-*.log; do
    if grep '^\[\(warning\|error\)\]' "$log" >&2; then
        echo "secure: $log reports problems" >&2
        exit 1
    fi
done
# Whoever fell back to the slower encrypted connection says so.
if grep 'no answer over WebTransport' "$out"/secure-*.log >&2; then
    echo "secure: a player did not get through over WebTransport" >&2
    exit 1
fi
if grep -q 'speaking nearby: .*Ada' "$out/secure-Ada.log"; then
    echo "secure: Ada was played her own voice" >&2
    exit 1
fi
not_blank "$out/web-secure.png"
echo "  Ben: $(grep -o 'session: speaking nearby.*' "$out/secure-Ben.log" | head -n 1)"
echo "  Hal, in a browser tab: $(grep -o 'session: speaking nearby.*' "$out/secure-web.log" | head -n 1)"
echo "  Ada: $(grep -o 'session: speaking nearby.*' "$out/secure-Ada.log" | head -n 1)"

step "secure: voices over the edge between two servers"
# The two halves of the street the servers part of the gate has. Ada
# speaks on the first server and Ben, on the second, hears her.
started=""
trap stop_started EXIT
rm -f "$out"/secure-edge-*.log
edge=-118.4991074
west_port="${SERVERS_PORT:-47801}"
east_port=$((west_port + 1))
west_area="33.9,-118.7,34.2,$edge"
east_area="33.9,$edge,34.2,-118.3"
target/debug/earth-server --tiles "$tiles" --listen "127.0.0.1:$west_port" --play street \
    --name West --area "$west_area" --server-key 7 --rule voice.range_m=60 \
    --neighbour "East=ws://127.0.0.1:$east_port=$east_area" \
    < /dev/null > "$out/secure-edge-west.log" 2>&1 &
started="$started $!"
target/debug/earth-server --tiles "$tiles" --listen "127.0.0.1:$east_port" \
    --play 34.0186015,-118.4989665,45 --name East --area "$east_area" --server-key 7 \
    --rule voice.range_m=60 --neighbour "West=ws://127.0.0.1:$west_port=$west_area" \
    < /dev/null > "$out/secure-edge-east.log" 2>&1 &
started="$started $!"
await_line "$out/secure-edge-west.log" 'listening on ws://' 300
await_line "$out/secure-edge-east.log" 'listening on ws://' 300
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 400000 \
    --connect "ws://127.0.0.1:$east_port" --name Ben --token 9044 --play 34.0186015,-118.4989665,45 \
    > "$out/secure-edge-Ben.log" 2>&1 &
started="$started $!"
await_line "$out/secure-edge-east.log" 'lobby: Ben joined' 300
target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --frames 400000 \
    --connect "ws://127.0.0.1:$west_port" --name Ada --token 9043 --microphone tone \
    --script '60:+b' > "$out/secure-edge-Ada.log" 2>&1 &
started="$started $!"
await_line "$out/secure-edge-Ben.log" 'session: speaking nearby: Ada' 120
stop_started
trap - EXIT
if grep '^\[\(warning\|error\)\]' "$out"/secure-edge-*.log >&2; then
    echo "secure: problems were reported at the edge" >&2
    exit 1
fi
echo "  Ben on East: $(grep -o 'session: speaking nearby.*' "$out/secure-edge-Ben.log" | head -n 1)"
fi

if wanted memory; then
# How coarse the town may get on a busy street in a browser, as the client says it. At 6.00 it
# has nothing left to leave out, and tiles then go over what is allowed.
MEMORY_COARSEST=6.00
step "memory: busy streets with what a browser tab may keep"
# Stands a player at the place $2, named $1, as in a browser tab.
in_a_tab() {
    local log="$out/memory-$1.log" settled used allowed coarse
    timeout "$patience" target/debug/earth-client --tiles "$tiles" --fixed-detail --headless --as-a-tab \
        --quality medium --frames 1500 --play "$2" --weather clear > "$log" 2>&1 || {
        echo "memory at $1: the client failed; its log is $log" >&2
        return 1
    }
    settled="$(grep 'terrain settled after' "$log" | head -n 1 || true)"
    read -r used allowed <<< "$(sed -n 's/.*tile memory \([0-9]*\) MB of \([0-9]*\) MB allowed.*/\1 \2/p' <<< "$settled")" || true
    # It says nothing of detail that need not be reduced.
    coarse="$(sed -n 's/.*detail reduced to fit.* built x\([0-9.]*\).*/\1/p' <<< "$settled")"
    coarse="${coarse:-1.00}"
    if [ -z "$used" ]; then
        echo "memory at $1: the streets never settled; the log is $log" >&2
        return 1
    fi
    if [ "$used" -gt "$allowed" ] || awk -v c="$coarse" -v m="$MEMORY_COARSEST" 'BEGIN { exit !(c >= m) }'; then
        echo "memory at $1: tiles use $used MB of $allowed MB, with the town drawn $coarse times as coarse as asked;" >&2
        echo "what weighs most is in the line 'built detail drawn' of $log" >&2
        return 1
    fi
    echo "  $1: $used MB of $allowed MB, the town at x$coarse"
}
in_a_tab wilshire 34.0245,-118.4935,45
in_a_tab street street
in_a_tab spanish-street 34.035881,-118.501341,46
in_a_tab san-vicente 34.045188,-118.497135,227
in_a_tab craftsman-street 34.009716,-118.484379,51
fi

printf '\nGate passed (%s). Evidence is in %s.\n' "$part" "$out"
