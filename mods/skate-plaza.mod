# A small skate plaza by the sand, with a stand that lends boards.
# See docs/modding.md for what each line means.
mod skate-plaza
title Skate plaza
by the makers of the game
about Ramps, a rail and a stand that lends boards, by the beach in Santa Monica.
version 1.0
for 1
may players

model plaza
made-of concrete
# The floor reaches down so that no edge hangs over a slope, and up so that
# the sand does not come over it.
piece box 0 -0.3 0 18 1.3 12 0.62 0.62 0.6
# The way up from the path.
piece box 0 0 7.9 6 0.1 4 0.58 0.58 0.57 tilt 9
# A bank at each end, high on the outside, and a hump in the middle.
piece box -7.4 0.72 0 3.4 0.3 8 0.45 0.55 0.62 lean 20
piece box 7.4 0.72 0 3.4 0.3 8 0.45 0.55 0.62 lean -20
piece roof 0 0.65 1.5 4 0.6 4 0.75 0.55 0.3
# A low wall to ride along, with a painted edge.
piece box 0 0.5 -4.2 8 0.3 0.6 0.7 0.68 0.64
piece box 0 0.67 -4.2 8 0.04 0.62 0.85 0.3 0.15
end model

model rail
made-of steel
piece cylinder 0 0.45 0 0.06 5 0.06 0.8 0.8 0.82 tilt 90
piece box 0 0.22 -2 0.06 0.44 0.06 0.8 0.8 0.82
piece box 0 0.22 2 0.06 0.44 0.06 0.8 0.8 0.82
end model

model stand
made-of wood
piece box 0 0.5 0 2.4 1 0.7 0.85 0.45 0.2
piece box -1.15 1.2 0.5 0.1 2.4 0.1 0.4 0.3 0.2
piece box 1.15 1.2 0.5 0.1 2.4 0.1 0.4 0.3 0.2
piece box 0 2.45 0.1 2.8 0.1 1.6 0.95 0.9 0.8 tilt 8
# A lamp under the roof, and two boards on show.
piece box 0 2.3 0 1.6 0.06 0.1 1 0.85 0.6 lit
piece box -0.5 1.05 0 0.21 0.05 0.8 0.75 0.2 0.12 turn 70
piece box 0.4 1.05 0 0.21 0.05 0.8 0.15 0.4 0.6 turn 100
end model

place plaza plaza 34.01143 -118.49831 315
place rail rail 34.011396 -118.498328 315 raised 0.35
place stand stand 34.011357 -118.498398 45
use stand 3 borrow a board, or give it back

script
fn joined() {
    if kept("board") != true { keep("board", false); }
}

fn used(place) {
    if kept("board") {
        if take("skateboard") {
            keep("board", false);
            say("Thanks. Come again.");
        } else {
            say("Where did you leave our board?");
        }
    } else if give("skateboard") {
        keep("board", true);
        log("a board is lent");
        say("It is yours for the day. Find it among your things and step on.");
    } else {
        say("You carry too much to take a board.");
    }
}
end script
