# 0430: Styles of buildings come from their neighbourhood

Status: accepted
Date: 2026-12-30

## Context

A building in a tile has a style (open-world ADR 0630), and the source of the buildings does not
say one. It says how high a building is, for a few the shape of the roof, and what it is for.

## Decision

- The region file says how often each style is met, for houses with `house-styles` and for what is
  larger with `block-styles`, in a box of degrees or for the whole region. The first line that holds
  is taken, so small neighbourhoods come before large ones.
- The shares are our own estimates of what is known of these neighbourhoods: Spanish and
  traditional houses north of Montana Avenue, cottages and Craftsman houses in Ocean Park, ranch
  houses in the hills, Art Deco and Spanish blocks downtown. No survey was read.
- Each building draws one by its own number, so that it is the same in every build of the tiles.
  What the source says wins: a pitched roof rules out the styles with flat ones, a height those that
  are never so high, and a roof that looks red from above makes a Spanish house likelier.
- The style then says which roofs are pitched and how steep, and which paints there are, where
  the source does not.

## Consequences

- One house is often not in the style it has in truth, while a street is close to what stands there.
- Landmarks, churches, schools, offices, workshops, towers and sheds have none.
- A region without such lines has plain buildings, as before.
