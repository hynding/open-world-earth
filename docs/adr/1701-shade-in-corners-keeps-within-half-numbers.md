# 1701: Shade in corners keeps within half numbers

Date: 2027-01-02. Status: accepted.

## Context

The shade in corners is worked out at half the picture's size and kept with each point's distance,
so that it can be spread without running over edges. Both are numbers of 16 bits, of which the largest
is 65,504. The sky was given a million metres. What a graphics card makes of a number that
does not fit is its own affair: endless on one, the largest on another.

## Decision

- **Nothing is further off than 60 km** for this shade, the sky and the ends of the globe alike.

## Consequences

- All cards spread the shade alike. Shade of a corner is a matter of metres, so nothing near changes.
- Any number a shader keeps in a picture of 16 bits has to be held below 65,504 by the shader.
