# 1430: Shaders are put together beside the page

Date: 2027-01-01. Status: accepted. Adds to 0080.

## Context

Bevy puts the text of a shader together from all that it imports, once for each way of drawing. On
the desktop a thread does it. In a browser the page's one thread does, in 37 to 46 ms, in the frame
in which a kind of thing is first seen. That was the longest single cause of hitches there.

## Decision

- A way of drawing that Bevy asks for is given a shader that is not there yet, and a helper of the
  page is sent an errand to put it together, with Bevy's own `ShaderCache`. When the text is back
  it is added as that shader, and Bevy goes on by itself.
- Every shader that the page holds goes along, for shaders name others within their text as well as
  in their imports.
- One that a helper could not put together is asked for again when more shaders have come.
- Only a page with helpers does this. Everywhere else Bevy works as it did.

## Consequences

- A kind of thing that is new to the page is seen some tenths of a second late, as on the desktop.
- A material of ours has to call `composing::make_beside` in its `specialize`, or its shaders are
  put together in the page.
- What the browser itself does to build a way of drawing is as it was.
