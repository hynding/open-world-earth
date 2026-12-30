# Writing a mod

A mod adds to the world without changing the program: its own rules, items,
models, places and a script, in one text file. Whoever runs the world chooses
the mods. Those who join need to do nothing, for what there is to see is sent
to them.

```sh
cargo run -p earth-server -- --check-mod my.mod          # what it holds, and what is wrong with it
cargo run -p earth-client -- --play beach --mod my.mod   # play with it
cargo run -p earth-server -- --listen 0.0.0.0:7777 --play beach --mod my.mod
```

`--mod` may be given up to 12 times, and takes the name of a mod that ships
too. In a browser add `mod=skate-plaza` to the address. These ship, and are
good to begin from:

| Mod | What it shows |
| --- | --- |
| [`skate-plaza`](../mods/skate-plaza.mod) | Models, places, something to use, and a script that remembers |
| [`quiet-streets`](../mods/quiet-streets.mod) | Rules alone |
| [`surveyor`](../mods/surveyor.mod) | An item with a script. It tells you where you stand, for your `place` lines |

## The file

A line that starts with `#` is a comment. The file begins with what the mod
is. Only `mod`, `title`, `version` and `for` have to be there.

```
mod lemonade
title Lemonade stand
by Somebody
about A cold drink by the pier.
version 1.2
for 1
needs skate-plaza 1.0
may players
```

| Line | What it says |
| --- | --- |
| `mod NAME` | What the mod is known by: lower-case letters, digits and hyphens |
| `title WORDS` | What players see |
| `by WORDS`, `about WORDS` | Who made it, and what it is |
| `version 1.2.3` | One to three numbers |
| `for 1` | The version of this format |
| `needs NAME VERSION` | Another mod that has to be there, that version or a later one. It is laid down first |
| `may players weather disasters` | What the script may change; see below. Leave out what it does not need |

### Rules

```
rules
traffic.density 0.3
end rules
```

Any rule of the simulation may be set to 0, or to between a tenth and ten
times what it is; one that is 0 may go to between -1 and 1. Rules that begin
with `lobby.`, `voice.` or `view.` are for whoever runs the server. A rule a
person gives with `--rule`, and those of a scenario, go over a mod's.
`cargo run -p earth-server -- --list-rules` writes every rule with its value.

### Items

```
items
item lemonade
name Lemonade
mass 0.4
price 3.50
look box 0.07 0.12 0.07 0.95 0.9 0.4
effect eat 0.1 20
sold-by cafe general
end items
```

`name`, `mass` in kilograms and `price` in dollars have to be there. An item
with the name of one the world has takes its place. At most 64.

| Line | What it says |
| --- | --- |
| `look box WIDTH HEIGHT LENGTH RED GREEN BLUE` | How it looks: metres, and colours from 0 to 1 |
| `look MODEL WIDTH HEIGHT LENGTH RED GREEN BLUE` | The same with a model of the game for its shape, such as `look skateboard 0.21 0.1 0.8 0.5 0.1 0.1`: the words are below |
| `held`, `worn head 0` | It can be held in the hand, or worn |
| `pack N` | How many are bought at once |
| `effect eat HEALTH STAMINA` | Used up; a share of health, and seconds of sprinting |
| `effect light METRES`, `cut`, `dig`, `skateboard`, `gear parachute`, ... | What it does. Without this line, using it only calls the script |
| `swing`, `flies`, `strikes`, `fires` | For what is swung, thrown or shot |
| `sold-by KIND...` | Which shops sell it: general, cafe, sport, hardware, clothing, yard-sale, ... |

The models one can `look` like, each with the size it is made in and a main
colour that is yours to choose:

- To use: `bat`, `crowbar`, `broom`, `torch`, `slingshot`, `paint-marker`,
  `net-launcher`, `cutters`, `sledgehammer`, `wrench`, `skateboard`,
  `fishing-rod`, `surfboard`, `grapnel`, `rope-coil`, `net-bundle`,
  `spike-strip`, `toolbox`, `paint-tin`, `engine-kit`, `brake-kit`, `tyre`,
  `jerry-can`, `carton`, `crate`
- To wear: `sun-hat`, `cycle-helmet`, `cap`, `jacket`, `shirt`, `knee-pads`,
  `snorkel`, `scuba-tank`, `pack`, `jetpack`, `satchel`, `handbag`
- To eat, drink and carry: `bottle`, `cup`, `sandwich`, `fruit-bag`,
  `shopping-bag`, `first-aid-kit`, `towel`
- To play with: `tennis-ball`, `basketball`, `volleyball`, `beach-ball`
- From the street: `bench`, `litter-bin`, `hydrant`, `letter-box`,
  `parking-meter`, `bus-shelter`, `stop-sign`, `bus-stop`,
  `drinking-fountain`, `bicycle-stand`, `fuel-pump`, `bollard`,
  `vending-machine`, `information-board`, `picnic-table`
- From homes: `bed`, `wardrobe`, `kitchen`, `dining-table`, `couch`,
  `bookcase`
- To sell from and play for coins: `shop-counter`, `stall-table`, `guitar-case`

The sizes are in `crates/core/ow-props/src/prop.rs` of open-world.

The items of the game are written the same way, in
`crates/core/ow-inventory/src/catalogue.rs` of open-world.

### Models and places

```
model stand
made-of wood
piece box 0 0.5 0 2.4 1 0.7 0.85 0.45 0.2
piece roof 0 2.6 0 2.8 0.5 1.6 0.9 0.3 0.2
piece box 0 2.2 0 1.6 0.06 0.1 1 0.85 0.6 lit
end model
place stand stand 34.01072 -118.49796 135
use stand 3 buy a lemonade
```

`piece SHAPE X Y Z WIDTH HEIGHT LENGTH RED GREEN BLUE` is one solid. X, Y and
Z are the middle of it in metres: X to the right of someone who looks out from
the front, Y up from the ground, and minus Z out of the front. Shapes are
`box`, `cylinder`, `cone`, `roof`, `dome`, `prism SIDES` and `pyramid SIDES`.
After the colour may come:

- `turn DEGREES`: about the upright, clockwise from above
- `tilt DEGREES`: the front goes up
- `lean DEGREES`: over to its right
- `lit`: it shines at night

Everything is solid. With `made-of wood`, `steel`, `aluminium`, `concrete`,
`stone`, `plastic`, `glass` or `cloth` it breaks as that would, and what stood
on a broken piece comes down. Without it nothing breaks it.

`place NAME MODEL LATITUDE LONGITUDE FACING` puts a model on the ground, its
front facing that many degrees clockwise from north. `raised METRES` at the end
puts it higher. `use PLACE METRES WORDS` lets a player that near press E; the
words follow "Press E to".

A mod has at most 32 models of 512 pieces and 64 places, and all mods of a
world together put up at most 8,192 pieces.

### The script

Between `script` and `end script` stands a script in
[Rhai](https://rhai.rs/book/), or a WebAssembly module in its text format.
These of its functions are called, where it has them:

| Function | When |
| --- | --- |
| `fn start()` | Once, when somebody is in the world |
| `fn joined()` | For each player who comes in |
| `fn tick(seconds)` | Once a second for each player |
| `fn used(place)` | When a player uses one of the mod's places |
| `fn used_item(item)` | When a player uses an item the mod brought |

```
script
fn used(place) {
    if money() < 350 { say("A lemonade is $3.50."); return; }
    if give("lemonade") { give_money(-350); }
}
end script
```

"The player" is the one it is called for. A script remembers nothing between
calls but what it keeps. Players see the mod's title before all it says.

It may always call these:

| Function | What it does |
| --- | --- |
| `log(text)` | writes a line to the server's log |
| `say(text)` | shows the player a line for a few seconds |
| `seconds()` | seconds of play since the session started |
| `hour()` | the hour of the local day, 0 to 24 |
| `weather()` | the kind of weather in words, such as "rain" |
| `rain()` | the rain rate, in millimetres per hour |
| `wind()` | the wind speed, in metres per second |
| `temperature()` | the air temperature, in degrees Celsius |
| `activity()` | what the player is doing in words, such as "on foot" |
| `speed()` | the player's speed, in metres per second |
| `height()` | the player's height above the ground, in metres |
| `health()` | the player's health, 0 to 1 |
| `latitude()` | the player's latitude, in degrees |
| `longitude()` | the player's longitude, in degrees |
| `distance_to(latitude, longitude)` | metres over the ground to a place given in degrees |
| `money()` | the player's money, in cents |
| `count(item)` | how many of an item the player carries |
| `has(item)` | whether the player carries an item |
| `people()` | how many people are out on the streets around the players |
| `cars()` | how many cars are in traffic around the players |
| `fires()` | how many things are on fire |
| `shaking()` | how fast the ground is moving, in metres per second |
| `flood()` | how far the sea stands over its level, in metres |
| `power()` | whether the power is on |
| `keep(name, value)` | keeps a truth, a number or text for this player under a name, as long as the world runs |
| `kept(name)` | what was kept for the player under a name, or nothing |
| `name()` | what the player is called |
| `players()` | how many players are in the world |
| `tell_all(text)` | shows every player a line for a few seconds |
| `metres_to(place)` | metres over the ground from the player to one of the mod's places |
| `random()` | a number from 0 up to 1, another each time |
| `keep_for_all(name, value)` | keeps a truth, a number or text for the mod as long as the world runs |
| `kept_for_all(name)` | what was kept for the mod under a name, or nothing |

With `may players`:

| Function | What it does |
| --- | --- |
| `give_money(cents)` | gives the player money; a negative amount takes it |
| `give(item)` | gives the player one of an item; false if it cannot be carried |
| `take(item)` | takes one of an item from the player; false if they have none |
| `send_to(latitude, longitude)` | puts the player on the ground at a place given in degrees; false while they ride, drive or are carried |

With `may weather`:

| Function | What it does |
| --- | --- |
| `set_hour(hour)` | moves the clock forward to that hour of the local day |
| `set_weather(words)` | holds a kind of weather; "" lets it change again |

With `may disasters`:

| Function | What it does |
| --- | --- |
| `light_fire(metres)` | sets fire to the nearest standing tree within that many metres of the player; false if there is none |
| `quake(magnitude)` | starts an earthquake under the player; false if one is going on or they are switched off |
| `landslide()` | brings a steep bank by a road near the players down; false if the rules have none |
| `surge(metres)` | starts a storm surge that rises that far; false if one is under way or they are switched off |
| `tsunami(metres)` | warns of a tsunami that comes up that far; false if the sea is off its level already or the rules have none |
| `cut_power(seconds)` | cuts the power for that long; false if it is off already or cuts are switched off |
| `burst_main()` | bursts a water main under the road near the player; false if the rules have none |
| `leak_gas()` | has a gas main leak under the road near by; false if none may |
| `light_gas()` | has gas that leaks catch fire; false if none does |

A script has no files, no network and no clock. A call may take 5,000 steps
and call 256 of the functions above; lists hold 100 things and text 4,096
bytes. There are 64 calls a second, so with more players than that `tick` goes
round. A script that runs out of steps three times, or fails twenty times, is
stopped, and the world goes on without it: the server's log says why.

## Good to know

- Mods run on the server, or on your own machine when you play by yourself.
  A player's machine is sent only models and places, in words, and reads them
  with the same limits.
- When two mods set the same rule or item, the later has its way and the log
  says so.
- A saved game keeps things from a mod that is not there, out of sight, until
  it is there again. What a script kept is not saved.
- A recording holds its mods, and plays back without the files.
- A mod is text that others may read. Say who made it, and only copy what you
  may.
