# 1681: Leaves let light through, and foam is froth

Date: 2027-01-02. Status: accepted.

## Context

A tree with the sun behind it was nearly black, and all of its leaves had one green. Foam in the shallows was
a net of lines with sharp corners. The sun's light on the sea floor was a regular grid from above.

## Decision

- A leaf with the sun behind it is lit as its other side is, in a yellower and weaker light: its normal is
  turned over in the shader. Bevy's own diffuse transmission does this too, but
  asks for the shadow twice, and with crowns in front of crowns that is twice for every leaf drawn.
- Clumps and twigs of a crown are lighter and yellower or darker than the next, from noise in the shader.
- Foam has soft edges, and is made of fine bubbles with water between them.
- The sun's light on the sea floor comes from trains of waves that bend as they go and come and go along the
  way. Straight trains cross in a grid, which is plain to see from above.

## Consequences

No tile changed. A leaf asks for the shadow once, as before. The light of the sky is
counted more on leaves than on walls, for they take it in on two sides.
