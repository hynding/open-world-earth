# A contest on the skate plaza. It builds on that mod, and shows an event, a
# panel, a line that stays on the screen, and how one mod changes another.
mod plaza-contest
title Plaza contest
by the makers of the game
about A minute on the boards of the skate plaza: who rolls the longest way?
version 1.0
for 1
needs skate-plaza 1.0
may players

# Its rail once more, by the other edge.
borrow skate-plaza rail

# The stand of the plaza says where the contest is.
change skate-plaza
use stand 3 borrow a board for the contest, or give it back
end change

model board
made-of wood
piece box -0.7 0.9 0 0.1 1.8 0.1 0.4 0.3 0.2
piece box 0.7 0.9 0 0.1 1.8 0.1 0.4 0.3 0.2
piece box 0 1.5 0 1.5 0.9 0.06 0.15 0.3 0.45
piece box 0 2.02 0 1.3 0.06 0.1 1 0.85 0.6 lit
end model

place second-rail rail 34.01146 -118.49827 315 raised 0.35
place board board 34.011372 -118.498420 45
use board 3 read about the contest

# While somebody is near it may begin by itself, every ten minutes of play.
event contest
title Skate contest
about Roll as far as you can on the plaza, for a minute.
every 10 minutes
chance 60
between 9 20
lasts 60 seconds
near board 60
end event

panel board
title Who rolls the longest way?
text Nobody has tried yet.
text Take a board from the stand first.
button begin Begin a contest
button own How far have I come?
end panel

script
fn words_for_best() {
    let best = kept_for_all("best");
    if best == () { return "Nobody has tried yet."; }
    "The most so far: " + best + " m, by " + kept_for_all("who") + "."
}

fn used(place) {
    set_words("board", "text", words_for_best());
    if going_on("contest") { set_words("board", "begin", "Join in"); }
    else { set_words("board", "begin", "Begin a contest"); }
    show_panel("board");
}

fn pressed(panel, button) {
    if button == "own" {
        let own = kept("own");
        if own == () { say("You have not rolled yet."); }
        else { say("Your longest way is " + own + " m."); }
    } else if going_on("contest") {
        say("It goes on: roll!");
    } else {
        begin_event("contest");
    }
}

fn event_began(event) {
    keep("way", 0.0);
    keep("rolls", true);
}

fn tick(seconds) {
    if kept("rolls") != true { return; }
    // Once a second: how far that was, if it was on the plaza.
    if activity() == "riding" && metres_to("second-rail") < 14.0 {
        keep("way", kept("way") + speed());
    }
    show_board("You have rolled " + kept("way").to_int() + " m.");
}

fn event_ended(event) {
    if kept("rolls") != true { return; }
    keep("rolls", false);
    show_board("");
    let way = kept("way").to_int();
    if way == 0 { say("The contest is over."); return; }
    if kept("own") == () || way > kept("own") { keep("own", way); }
    let best = kept_for_all("best");
    if best == () || way > best {
        keep_for_all("best", way);
        keep_for_all("who", name());
        give_money(1000);
        tell_all(name() + " has rolled " + way + " m, which is the most so far.");
        // Other mods can hear of it: fn heard(mod, name, value).
        raise("best", way);
    } else {
        say("You have rolled " + way + " m. The most is " + best + " m.");
    }
}
end script
