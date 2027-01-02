# See docs/modding.md for what each line means, and check it with
#   earth-mod check THIS FILE
mod @NAME@
title @TITLE@
by @BY@
about A bench under a roof, and somebody who sits there.
version 1.0
for 1

# X to the right, Y up and minus Z out of the front, in metres; then how wide,
# high and long, and a colour from 0 to 1.
model shelter
made-of wood
piece box -1.4 1.2 0.5 0.12 2.4 0.12 0.4 0.3 0.2
piece box 1.4 1.2 0.5 0.12 2.4 0.12 0.4 0.3 0.2
piece box 0 2.45 0 3.2 0.1 1.8 0.75 0.3 0.2 tilt 6
piece box 0 2.3 0 1.6 0.06 0.1 1 0.85 0.6 lit
piece box 0 0.42 0.1 2.4 0.08 0.5 0.6 0.4 0.25
piece box -1 0.19 0.1 0.1 0.38 0.45 0.4 0.3 0.2
piece box 1 0.19 0.1 0.1 0.38 0.45 0.4 0.3 0.2
end model

# The mod surveyor gives you something that tells where you stand.
place shelter shelter @LAT@ @LON@ @DEG@
person guest @LAT@ @LON@ @DEG@ looks 7 sits
says guest What a view.
says guest Have a seat.
