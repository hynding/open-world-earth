# 0028: Bright things have a glare, and the picture is developed on film

Date: 2026-12-27. Status: accepted.

## Context

A headlight, a street lamp and a white wall at noon were all drawn as the
same white. Nothing at night looked as if it shone, and days looked washed out.

## Decision

The renderer's adapter draws into a target that keeps light brighter than
white, and scatters a small share of it over what is round it before the
picture is made, with the engine's own bloom. Seven hundredths of the light
is scattered and none is added, so a scene without bright spots looks as it
did.

The picture is then developed with the ACES film curve in place of the engine's
usual one: its shade is deeper and its colours stronger. That shade is too deep
for a night, so the light from all around is made stronger as the exposure goes
down, up to 1.7 stops at the exposure of a night. Lamps and headlights are left
as they are.

The colours of the sky, of the haze and of the background are meant for the
screen as they are. They are taken backwards through the curve first
(`film.rs`), so that they come out of it as they were given.

## Consequences

- Lamps, headlights, flames and the sun on water have a soft halo.
- The target takes twice the memory it did, 14 MB at 1920 by 1080 before
  its samples for smooth edges are counted.
- What stands on the screen, such as words and the map, has no glare.
