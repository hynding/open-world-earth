# 0003: The Rust toolchain

Status: accepted, 2026-12-18.

Both repositories pin the same stable release in `rust-toolchain.toml`,
currently 1.100.1, so that formatting, lints and builds are the same on
every machine. Bevy 0.20.1 needs 1.97.1 or newer. The pin is raised in both
repositories together, in a change that does nothing else.
