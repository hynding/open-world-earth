# A tool for whoever makes mods: it says where you stand, to be written on a
# place line.
mod surveyor
title Surveyor
by the makers of the game
about A pole that tells you the latitude and longitude of your feet.
version 1.0
for 1
may players

items
item survey-pole
name Survey pole
mass 1.2
price 40
look box 0.04 0.04 1.6 0.9 0.2 0.15
held
end items

script
fn joined() {
    if !has("survey-pole") { give("survey-pole"); }
    say("Use the survey pole among your things to learn where you stand.");
}

fn used_item(item) {
    let words = "place NAME MODEL " + latitude() + " " + longitude() + " 0";
    say(words);
    log(words);
}
end script
