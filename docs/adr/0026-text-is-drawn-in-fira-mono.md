# 0026: Text is drawn in Fira Mono, whole

Date: 2026-12-26. Status: accepted.

## Context

The engine's built-in font is Fira Mono Medium cut down to the letters of English. With
Spanish on the screen (open-world 0224), and names in the map such as "Cañon", accented
letters were left out.

## Decision

The renderer's adapter holds the whole Fira Mono Medium, with its licence beside it, in
`crates/adapters/earth-render-bevy/assets/`. It takes the place of the engine's font for
all text. It is the same typeface under the same licence, the SIL Open Font License 1.1.

## Consequences

- The program and the page grow by about 170 kB before packing.
- It has Latin, Greek and Cyrillic letters. Other scripts need another font.
