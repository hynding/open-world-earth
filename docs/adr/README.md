# Decision records

Decisions specific to this repository. Decisions about the core, the ports
and the runtime are in open-world's `docs/adr/`.

| Number | Decision |
| --- | --- |
| [0001](0001-bevy-adapter-shape.md) | One Bevy crate implements the render, platform and host ports; calls are queued and applied at the end of the frame |
| [0002](0002-adapter-boundaries.md) | Where third-party libraries may be named, and the two exceptions |
| [0003](0003-toolchain.md) | Both repositories pin the same stable Rust release |
