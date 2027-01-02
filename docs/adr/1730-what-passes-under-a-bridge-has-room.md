# 1730: What passes under a bridge has room

Date: 2027-01-02. Status: accepted.

## Context

A bridge ran straight from the ground at one end to the ground at the other, as the map gives both.
Where two freeways meet that puts one deck on the road below it, or through the other deck, and
where a ramp leaves, its deck soon stood beside the freeway like a wall. In greater Los Angeles
about 2,000 streets and freeways could not be driven along, the coast road by Santa Monica's pier
among them.

## Decision

After the bridges have the heights of their ends, and the railways are lifted:

- **A deck that leaves too little room is lifted** (`built/clearance.rs`): to 5.4 m over a road, 7 m
  over a railway and, for people on foot, 4.9 m over a road. Which of two decks is the upper one is
  in the map (`level_rules`). It is level over what it crosses and comes down along every road that
  leads there, at 5% on a freeway, 7% on a street and 12% on a footway. A road that is lifted
  off the ground for it goes on a deck there.
  **No street is lifted for a footbridge**, nor a place on the ground where footways part: the
  footbridge comes down to it at 15.5%, or stays lower where there is no room for that. Lanes of
  a car park by the beach stood on ramps with railings before that rule.
- **Where roads part they are one surface** (`built/forks.rs`): the narrower is as high as the wider
  for as long as they lie over each other. The middle of a crossing of streets on a deck is level.
- **What is left of steps is filled** (`built/easing.rs`), to 16%, or as steep as a street up a
  hillside already was, up to 36%. A crossing of streets on a deck is level as far as they lie over
  each other. A footway ends at the edge of a street on a deck instead of putting its railings
  across it.
- **A building under a bridge ends below its deck** (`built/under_decks.rs`). The survey from the air
  sees the freeway over it and not its roof, and stores under the Santa Monica Freeway stood through
  its lanes. One that has less than 2.4 m is left out.
- **Tracks that are under the ground are said by the region**, for an area: `no-track WEST SOUTH EAST
  NORTH WORDS`. The map does not say so, and streets would be lifted over trams that are not there.
- `cargo run --release -p earth-pipeline --example street_check -- TILES` walks every street of a
  built layer and says where it cannot be driven. Run it after changing anything about roads.

## Consequences

- Terrain and built tiles of every region are made again. No format changes. Make both: the ground
  is graded for the roads as they lie, and with the old ground a street ends in a step.
- On the way from Santa Monica to downtown about a dozen places are left where something stands across
  every lane, of some 200. In Santa Monica and the hills there is one, where there were nine.
- Bridges whose ends the map has wrong are higher than the real ones by up to some metres.
