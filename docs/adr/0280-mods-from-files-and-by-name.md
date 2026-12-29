# 0280: Mods come from files or by name, and scripts have smaller limits

Date: 2026-12-29. Status: accepted. Builds on open-world 0480 and 0481.

## Context

The core lays mods over a world. The apps have to say which, people who write
one have to find out what is wrong with it, and the scripting adapters run
what strangers wrote.

## Decision

- **`--mod` takes a file or the name of a mod that ships**, on the desktop and
  the server. A page takes `mod=` with names of those that ship: it reads no
  files, and a link that made a page load a stranger's mod from an address
  would be a way in.
- **Three ship** in `mods/`, as examples as much as for play: a skate plaza, a
  set of rules, and a pole that tells where one stands.
- **`earth-server --check-mod FILE`** says what a mod holds and what its script
  may change, reads the script, and lists what is wrong. `--list-rules` writes
  every rule. `docs/modding.md` is the guide; checks hold it to the functions
  there are and read its example.
- **A list in a Rhai script holds 100 things and a text 4,096 bytes**, and a
  function has 256 variables. An operation may copy or compare a whole list, so
  a script's operations say how long it takes only if lists are short.

## Consequences

- A call of 5,000 operations takes 0.02 ms doing sums and at most 23 ms, by
  comparing whole lists with one another, where it was made to be slow (4-core
  cloud machine). With lists of 500 and 20,000 operations it was 470 ms. At 64
  calls a second a mod written for it can still make a server late. The cure is
  to leave the mod out; a budget by the clock would make replays differ.
- A WebAssembly script may hold up to 16 MB, so twelve such mods hold 192 MB.
- Scripts of scenarios have the same limits. None of those that ship comes
  near them.
