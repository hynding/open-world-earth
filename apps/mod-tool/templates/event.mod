# See docs/modding.md for what each line means, and check it with
#   earth-mod check THIS FILE
mod @NAME@
title @TITLE@
by @BY@
about A treasure hunt that begins now and then, and a board to ask about it.
version 1.0
for 1
may players

model board
made-of wood
piece box -0.7 0.9 0 0.1 1.8 0.1 0.4 0.3 0.2
piece box 0.7 0.9 0 0.1 1.8 0.1 0.4 0.3 0.2
piece box 0 1.5 0 1.5 0.8 0.06 0.85 0.75 0.5
piece box 0 1.98 0 1.2 0.06 0.1 1 0.85 0.6 lit
end model

place board board @LAT@ @LON@ @DEG@
use board 3 read the board

# It may begin by itself every ten minutes of play while somebody is near.
event hunt
title Treasure hunt
about Find the coin within 40 m of the board.
every 10 minutes
chance 50
between 8 20
lasts 3 minutes
near board 300
end event

panel board
title What is on
text There is no hunt now.
button hunt Begin one
button time What time is it?
end panel

script
fn used(place) {
    let words = "There is no hunt now.";
    if going_on("hunt") { words = "A hunt is on. Look round!"; }
    set_words("board", "text", words);
    show_panel("board");
}

fn pressed(panel, button) {
    if button == "time" { say("It is past " + hour().to_int() + " o'clock."); }
    if button == "hunt" && !begin_event("hunt") { say("One goes on already."); }
}

fn event_began(event) {
    // Somewhere within 40 m of the board, for each player another place.
    keep("north", @LAT@ + (random() - 0.5) * 0.0005);
    keep("east", @LON@ + (random() - 0.5) * 0.0005);
    keep("hunts", true);
}

fn tick(seconds) {
    if kept("hunts") != true { return; }
    let metres = distance_to(kept("north"), kept("east"));
    if metres > 3.0 {
        show_board("The coin is " + metres.to_int() + " m away.");
        return;
    }
    keep("hunts", false);
    show_board("");
    give_money(500);
    say("You have found it: $5.00.");
}

fn event_ended(event) {
    if kept("hunts") == true { say("Nobody found it in time."); }
    keep("hunts", false);
    show_board("");
}
end script
