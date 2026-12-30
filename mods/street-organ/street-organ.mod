# A street organ on the promenade by the beach. It brings files of its own: a
# model, a picture and two sounds, which lie beside this file. make.py made
# them. See docs/modding.md for what each line means.
mod street-organ
title The street organ
by the makers of the game
about An old organ on wheels that plays a waltz by the beach. A dollar rings its bell.
version 1.0
for 1
may players

file organ.glb
file poster.png
file waltz.ogg an organ plays a waltz
file bell.wav a bell

model organ
made-of wood
# What is seen. Models in glTF look along +Z, and here the front is -Z.
mesh organ.glb 0 0 0 1 turn 180
# What is solid under it, and never seen. The server knows of nothing else: the
# organ breaks solid by solid, and the part of the model at each goes with it.
# The wheels and the floor on them.
solid box -0.78 0.24 -0.24 0.08 0.48 0.48
solid box 0.78 0.24 -0.24 0.08 0.48 0.48
solid box -0.78 0.24 0.24 0.08 0.48 0.48
solid box 0.78 0.24 0.24 0.08 0.48 0.48
solid box 0 0.5 0 1.64 0.08 0.74
# The case: its front, back and sides, the shelf on top, and the pipes.
solid box 0 0.99 -0.29 1.5 0.92 0.05
solid box 0 0.99 0.29 1.5 0.92 0.05
solid box -0.73 0.99 0 0.05 0.92 0.54
solid box 0.73 0.99 0 0.05 0.92 0.54
solid box 0 1.48 0 1.64 0.07 0.74
solid box 0 1.87 -0.05 1.5 0.72 0.36
# The posts, and the roof on them.
solid box -0.86 1.45 -0.55 0.04 1.96 0.04
solid box 0.86 1.45 -0.55 0.04 1.96 0.04
solid box -0.86 1.45 0.38 0.04 1.96 0.04
solid box 0.86 1.45 0.38 0.04 1.96 0.04
solid box 0 2.52 -0.08 1.96 0.2 1.08
end model

model sign
made-of wood
piece box -0.36 0.95 0.03 0.05 1.9 0.05 0.2 0.12 0.08
piece box 0.36 0.95 0.03 0.05 1.9 0.05 0.2 0.12 0.08
piece box 0 1.25 0 0.84 1.24 0.03 0.2 0.12 0.08
picture poster.png 0 1.25 -0.017 0.8 1.2 lit
picture poster.png 0 1.25 0.017 0.8 1.2 turn 180 lit
end model

place organ organ 34.01150 -118.49860 225
place sign sign 34.0115120 -118.4986145 225
use organ 3 put in a dollar

# The waltz goes on and on, and is heard 45 metres away.
sound organ waltz.ogg 45

script
fn used(place) {
    if money() < 100 { say("You have no dollar."); return; }
    give_money(-100);
    play_sound_at("organ", "bell.wav", 60);
    say("The bell rings for you.");
}
end script
