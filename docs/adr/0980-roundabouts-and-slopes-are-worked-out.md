# 0980: Roundabouts and the slopes of roads are worked out from the shape of the streets

Date: 2026-12-31. Status: accepted.

## Context

Overture draws a roundabout as streets like any others, and says nothing of how a road slopes from
side to side. The game now has both (open-world 1180, 1181).

## Decision

- **A roundabout is a small ring of streets that is round**: 22 to 180 m long, at least 0.88 of what
  a circle of that length would hold, with three or more streets that lead to it. Square blocks and
  loops with one way in are none. One whose streets all run with the clock is left as it is.
- **It is laid as arcs of one circle and one width**, one from each street to the next, with an
  island of grass in the middle and trees where there is room. Santa Monica, Venice, Brentwood and
  the Palisades have 19.
- **Streets fall 2 in 100 to their gutters**, at most 10 cm, and come to be level within 7 m of a
  junction and of tracks.
- **Main roads are tilted in bends**, higher on the outside, by up to 6 in 100. The ground is graded
  to it, so terrain tiles change too. Their version does not.
- `cargo run -p earth-pipeline --example roundabout_peek` lists rings in the source.

## Left out

Traffic circles that the source draws as a plain crossing.
