# 0016: A second renderer, thin, on wgpu, for the world viewer

Status: accepted (2026-12-20). Decided by Claude on Steve's behalf; he can
reverse it.

## Context

The plan has a second adapter built for each of the ports most at risk,
to show the seam can be swapped: physics (Avian, decision 0012),
scripting (WebAssembly, decision 0015) and "a thin wgpu renderer for the
world viewer only". The roadmap's risk list says why: if the rendering
port leaks Bevy's ideas, swapping the renderer becomes impractical, and
only a second renderer shows whether it does.

## Decision

- **`earth-render-wgpu` is the second adapter of the rendering port.** It
  is about a thousand lines over wgpu, the graphics library Bevy itself
  draws with. It names wgpu and nothing else; Bevy's crate does not name
  wgpu, so the one-library-one-crate rule holds as written.
- **It draws off screen, to one picture.** It has no window, takes no
  input and draws no text. Its host port runs the frames at a fixed
  length, gives new meshes and textures to the graphics device after
  each frame, draws once at the end and hands the picture to whoever
  asked. That is enough for the world viewer, and it needs no display:
  the gate runs it without the virtual screen Bevy needs.
- **What it draws.** Meshes with normals (worked out when a mesh has
  none), vertex colours and one texture with its smaller levels; up to
  four directional lights and the ambient light on matt surfaces; unlit
  surfaces; both-sided and see-through surfaces; distance fog; the
  port's depth bias, by drawing a surface nearer along its own line of
  sight. Every position is measured from the camera in 64 bits before it
  is narrowed, so `set_origin` has nothing to do. Depth runs from 1 at
  the near plane to 0 at the far plane, which keeps ground apart from
  orbit down to the street in one 32-bit buffer.
- **What it leaves out.** Point and spot lights, shadows, metal and
  roughness, and the interface. Light is folded to the screen by a plain
  curve, not Bevy's, so the two renderers' colours differ a little.
- **The desktop client chooses it by `--renderer wgpu`**, with
  `--capture`. Beside it stand the null interface and sound and a still
  platform that reports the picture's size and no input. Play, a server
  and `--headless` are refused with it.
- **The gate draws three views with both renderers** (the globe, the
  pier, the Palisades) and fails if the pictures, shrunk to 32 by 18 so
  that names and fine edges do not count, are more than 0.08 of full
  brightness apart in the root mean square. They measure 0.03 to 0.04.

## What it showed about the port

Nothing in open-world changed. The port's plain data (meshes, textures,
glTF-like materials, lights in lux and lumens, a camera with an exposure
value, world positions in 64 bits) was enough to write a renderer from,
and none of it needed a Bevy idea to make sense of. Two things are the
port's own conventions and not obvious: ambient light is given in lux
and a renderer must know a matt surface returns its colour over pi of
it; and the exposure value needs the photographic constant 1.2. Both are
stated in the adapter.

## Consequences

- A picture of the world viewer takes about two seconds on this machine
  with the thin renderer, against minutes with Bevy on a software
  graphics device. Checks that only need the viewer's picture could use
  it; none has been moved.
- The viewer's place names and attribution line are drawn by the
  interface port, which this adapter does not serve, so its pictures
  carry neither. A picture meant for others to see must add the
  attribution some other way.
- It is not built for the browser.
