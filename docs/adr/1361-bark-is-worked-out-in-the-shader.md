# 1361: Bark is worked out in the shader

Date: 2027-01-01. Status: accepted.

## Context

Trunks were smooth and of one colour. Trees are among the heaviest things in a browser tab, so they
have no room for texture coordinates or more corners.

## Decision

The material of leaves and wood (`wind.wesl`) already tells wood from leaves. On wood it works furrows
and cracks out of the place in the world, along the way that is up there, and bends the light by them.
They fade out before they are smaller than a point of the picture.

## Consequences

Every species has the same bark in its own colour. No picture is loaded and no mesh grows, but for
trunks with six sides instead of five.
