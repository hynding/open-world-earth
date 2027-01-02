# See docs/modding.md for what each line means, and check it with
#   earth-mod check THIS FILE
mod @NAME@
title @TITLE@
by @BY@
about A stand that sells lemonade.
version 1.0
for 1
may players

items
item @NAME@-cup
name Lemonade
mass 0.4
price 3.50
look cup 0.09 0.14 0.09 0.95 0.9 0.4
effect eat 0.1 20
end items

model stand
made-of wood
piece box 0 0.5 0 2.4 1 0.7 0.85 0.45 0.2
piece box -1.15 1.2 0.3 0.1 2.4 0.1 0.4 0.3 0.2
piece box 1.15 1.2 0.3 0.1 2.4 0.1 0.4 0.3 0.2
piece box 0 2.45 0 2.8 0.1 1.6 0.95 0.9 0.8 tilt 8
piece box 0 2.3 0 1.6 0.06 0.1 1 0.85 0.6 lit
prop cup 0.5 1 0 0.95 0.9 0.4
end model

place stand stand @LAT@ @LON@ @DEG@
use stand 3 buy a lemonade

script
fn used(place) {
    if money() < 350 { say("A lemonade is $3.50."); return; }
    if give("@NAME@-cup") {
        give_money(-350);
        say("Here you are.");
    } else {
        say("You carry too much to take one.");
    }
}
end script
