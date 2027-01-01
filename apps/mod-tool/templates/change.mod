# See docs/modding.md for what each line means, and check it with
#   earth-mod check THIS FILE
mod @NAME@
title @TITLE@
by @BY@
about The skate plaza with a longer rail and other words at its stand, and one more rail.
version 1.0
for 1
# The mod it changes has to be there, and comes by itself if it is found.
needs skate-plaza 1.0
# A model of it, to put up once more.
borrow skate-plaza rail

# What is between these lines goes in place of what has the same name there.
#   earth-mod show skate-plaza
# tells the names of all it has.
change skate-plaza
use stand 3 see what the stand has today
model rail
made-of steel
piece cylinder 0 0.6 0 0.06 7 0.06 0.9 0.5 0.1 tilt 90
piece box 0 0.3 -3 0.06 0.6 0.06 0.9 0.5 0.1
piece box 0 0.3 3 0.06 0.6 0.06 0.9 0.5 0.1
end model
end change

place second-rail rail @LAT@ @LON@ @DEG@
