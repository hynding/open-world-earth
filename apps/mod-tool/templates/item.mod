# See docs/modding.md for what each line means, and check it with
#   earth-mod check THIS FILE
mod @NAME@
title @TITLE@
by @BY@
about A whistle that tells how far you are from where you first blew it.
version 1.0
for 1

items
item @NAME@
name @TITLE@
mass 0.05
price 4
held
look torch 0.04 0.2 0.04 0.8 0.3 0.1
sold-by general sport
end items

script
fn used_item(item) {
    // Nothing is remembered between calls but what is kept.
    if kept("latitude") == () {
        keep("latitude", latitude());
        keep("longitude", longitude());
        say("Here is where you begin.");
        return;
    }
    let metres = distance_to(kept("latitude"), kept("longitude"));
    say("You are " + metres.to_int() + " m from where you began.");
}
end script
