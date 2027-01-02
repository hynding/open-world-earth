# Writing a mod

A mod adds to the world without changing the program: its own rules, items,
models, places, people and a script, in one text file, with the models, pictures and
sounds it brings beside it. Whoever runs the world chooses the mods. Those who
join need to do nothing, for what there is to see and hear is sent to them.

The quickest way in is to begin with one that works and change it:

```sh
cargo run -p earth-mod -- new lemonade --kind stand      # begins lemonade/lemonade.mod
cargo run -p earth-mod -- check lemonade                 # what it holds, and what is wrong with it
cargo run -p earth-client -- --play beach --mod lemonade # play with it
cargo run -p earth-server -- --listen 0.0.0.0:7777 --play beach --mod lemonade
cargo run -p earth-mod -- bundle lemonade                # lemonade.zip, to pass on
```

[The tool](#the-tool) does more than that. `--mod` may be given up to 12 times. It
takes a mod file, a folder that holds one of its own name, a bundle, or the name
of a mod that ships. In a browser add `mod=skate-plaza` to the address. These ship, and are
good to begin from:

| Mod | What it shows |
| --- | --- |
| [`skate-plaza`](../mods/skate-plaza.mod) | Models, places, something to use, and a script that remembers |
| [`street-organ`](../mods/street-organ/street-organ.mod) | A model, a picture and sounds from files |
| [`tin-robot`](../mods/tin-robot/tin-robot.mod) | Somebody to play as |
| [`plaza-contest`](../mods/plaza-contest.mod) | A mod that changes another, with an event, a panel and a line on the screen |
| [`quiet-streets`](../mods/quiet-streets.mod) | Rules alone |
| [`surveyor`](../mods/surveyor.mod) | An item with a script. It tells you where you stand, for your `place` lines |

A mod of places and people alone can be built in the game: open the menu, then
"Building, your look, pictures and saving" and "Build a place". "Make a file to
send to friends" gives the text of the mod, which goes on from there by hand if
you like, and anybody takes it in from the same list or starts a world with it.

## The tool

`cargo run -p earth-mod -- COMMAND`, or `earth-mod COMMAND` once it is built. It reads
and judges mods with the game's own code, so what it passes the game takes.

| Command | What it does |
| --- | --- |
| `new NAME` | Begins a mod that works as it is. `--kind` is `stand`, `place`, `item`, `rules`, `event` or `change`. `--title`, `--by` and `--at LATITUDE,LONGITUDE,DEGREES` do what they say, and `--out FOLDER` puts it elsewhere |
| `check MOD...` | Says what mods hold and what is wrong with them, each and all together: what cannot be used, in which order they are laid down, and what more than one of them sets |
| `show MOD` | The names of all it has, for a mod that changes it |
| `bundle MOD` | One file of a mod and all it brings, if nothing is wrong with it. `--out FILE` |
| `unpack FILE` | The other way round. `--out FOLDER` |
| `version MOD minor` | Raises its version: `major`, `minor`, `patch`, or a number |
| `list` | The mods that ship |
| `reference` | Writes pages on every line, function, rule, item and model there is, into `target/reference`. `--out FOLDER` |

The reference pages come from the game's own tables, so they are always those of
the game you have: what every rule is, its value and what a mod may make of it,
and what every model is.

A bundle is a ZIP archive whose files are not compressed, since models, pictures
and sounds are so already. One that another program made is read too, if that
compressed nothing ("store").

What a mod needs is brought by itself: from the mods that ship, and else from
beside it, as `NAME.mod`, `NAME/NAME.mod` or `NAME.zip`.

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
| `after NAME` | A mod that is laid down first if it is there. This one then has its way where both set the same |
| `not-with NAME` | A mod it cannot be together with. The later of the two is left out |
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
`earth-mod reference` writes every rule with what it is, its value and its limits.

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
| `effect light METRES`, `cut`, `dig`, `fell`, `look`, `line`, `tent`, `skateboard`, `gear parachute`, `treat`, `whistle`, `pet cat`, ... | What it does. Without this line, using it only calls the script |
| `swing`, `flies`, `strikes`, `fires` | For what is swung, thrown or shot |
| `sold-by KIND...` | Which shops sell it: general, cafe, sport, hardware, clothing, yard-sale, ... |

The models one can `look` like, each with the size it is made in and a main
colour that is yours to choose:

- To use: `bat`, `crowbar`, `broom`, `torch`, `slingshot`, `paint-marker`,
  `net-launcher`, `cutters`, `sledgehammer`, `wrench`, `skateboard`,
  `fishing-rod`, `surfboard`, `grapnel`, `rope-coil`, `net-bundle`,
  `spike-strip`, `toolbox`, `paint-tin`, `engine-kit`, `brake-kit`, `tyre`,
  `jerry-can`, `carton`, `crate`, `axe`, `binoculars`, `line-launcher`,
  `car-jack`, `spare-wheel`
- To wear: `sun-hat`, `cycle-helmet`, `cap`, `jacket`, `shirt`, `knee-pads`,
  `snorkel`, `scuba-tank`, `pack`, `jetpack`, `satchel`, `handbag`
- To eat, drink and carry: `bottle`, `cup`, `sandwich`, `fruit-bag`,
  `shopping-bag`, `first-aid-kit`, `towel`
- To play with: `tennis-ball`, `basketball`, `volleyball`, `beach-ball`
- From the street: `bench`, `litter-bin`, `hydrant`, `letter-box`,
  `parking-meter`, `bus-shelter`, `stop-sign`, `give-way-sign`, `bus-stop`,
  `drinking-fountain`, `bicycle-stand`, `fuel-pump`, `bollard`,
  `vending-machine`, `information-board`, `picnic-table`
- From homes: `bed`, `wardrobe`, `kitchen`, `dining-table`, `couch`,
  `bookcase`
- From offices, clinics and other public rooms: `pew`, `workplace`,
  `school-desk`, `table-for-two`, `hospital-bed`, `treadmill`, `weight-rack`,
  `armchair`, `waiting-bench`, `potted-plant`, `painting`, `blackboard`,
  `altar`, `barber-chair`, `mirror`, `reception`
- To sell from and play for coins: `shop-counter`, `stall-table`, `guitar-case`

These stand with their foot on the ground, or hang on a wall as high as a
picture does, and have their front away from the wall:

- Food: `cereal-box`, `soup-tin`, `soda-can`, `jar`, `milk-carton`,
  `juice-bottle`, `wine-bottle`, `egg-box`, `loaf`, `baguettes`, `croissant`,
  `cupcake`, `cake`, `pie`, `doughnut`, `cheese`, `crisps`, `coffee-bag`,
  `apple`, `orange`, `bananas`, `pineapple`, `watermelon`, `pumpkin`,
  `lettuce`, `carrots`, `fruit-crate`, `greens-crate`, `ice-cream-tub`,
  `pizza`, `burger`, `hot-dog`, `sauce-bottle`, `rice-sack`, `cup-stack`,
  `wine-rack`
- For a home: `book`, `book-row`, `book-stack`, `magazines`, `plates`, `mug`,
  `teapot`, `frying-pan`, `cooking-pot`, `knife-block`, `toaster`, `kettle`,
  `coffee-machine`, `blender`, `microwave`, `radio`, `television`, `laptop`,
  `telephone`, `camera`, `headphones`, `record-player`, `speaker`,
  `table-lamp`, `wall-clock`, `alarm-clock`, `vase`, `bouquet`, `candles`,
  `photo-frame`, `umbrella`, `suitcase`, `gift`, `pill-bottle`, `soap-bottle`,
  `tissues`, `cactus`, `fish-tank`
- Clothes and shoes: `trainers`, `boots`, `sandals`, `trousers`, `dress`,
  `coat`, `folded-shirts`, `clothes-rail`, `shop-dummy`, `hat-stand`,
  `sunglasses`
- Sport, toys and music: `gridiron-ball`, `soccer-ball`, `tennis-racket`,
  `dumbbells`, `kettlebell`, `boxing-gloves`, `yoga-mat`, `swim-fins`,
  `bodyboard`, `roller-skates`, `kick-scooter`, `teddy-bear`, `toy-car`,
  `toy-train`, `toy-robot`, `toy-bricks`, `globe`, `guitar`, `drum-kit`,
  `piano`, `chess-set`, `pool-table`, `easel`, `telescope`
- Tools and the garden: `hammer`, `hand-saw`, `power-drill`, `screwdrivers`,
  `step-ladder`, `paint-roller`, `pail`, `lantern`, `watering-can`,
  `garden-rake`, `wheelbarrow`, `hose-reel`, `garden-gnome`, `seedlings`,
  `traffic-cone`, `pallet`, `oil-drum`
- Furniture: `soft-bed`, `brass-bed`, `bunk-bed`, `cot`, `leather-sofa`,
  `slim-sofa`, `wing-chair`, `rocking-chair`, `bar-stool`, `open-shelves`,
  `television-stand`, `coffee-table`, `chest-of-drawers`, `bedside-table`,
  `writing-desk`, `round-table`, `refrigerator`, `washing-machine`,
  `floor-lamp`, `arc-lamp`, `rug`, `round-rug`, `fireplace`, `pier-picture`,
  `portrait`, `shapes-picture`, `round-mirror`, `wall-shelf`, `fern`,
  `broad-plant`, `waste-basket`, `laundry-basket`, `dog-bed`
- Offices, clinics, churches, gyms and other halls: `filing-cabinet`,
  `water-cooler`, `photocopier`, `whiteboard`, `meeting-table`,
  `cash-machine`, `queue-rope`, `drip-stand`, `wheelchair`, `medical-trolley`,
  `skeleton`, `hospital-scales`, `lectern`, `candle-rack`, `font`, `bust`,
  `sculpture`, `display-case`, `exercise-bike`, `weight-bench`,
  `punching-bag`, `rowing-machine`, `gym-balls`, `luggage-trolley`, `lockers`,
  `notice-board`, `fire-extinguisher`, `world-map`, `hair-dryer`,
  `wash-basin`, `towel-rack`, `hall-flag`
- Shops: `drinks-cooler`, `freezer-chest`, `bakery-case`, `shopping-cart`,
  `shopping-baskets`, `postcard-rack`, `magazine-rack`, `espresso-machine`,
  `menu-board`, `gumball-machine`, `arcade-machine`, `jukebox`, `board-rack`,
  `shop-shelves`, `book-table`, `tool-board`, `cable-reels`, `flower-stand`
- Streets and cafes: `steel-bench`, `stone-bench`, `dome-bin`, `twin-bin`,
  `news-boxes`, `utility-box`, `street-clock`, `pavement-sign`,
  `round-planter`, `flower-trough`, `parasol-table`, `cafe-chair`,
  `road-barrier`, `dumpster`, `book-house`
- For a fair: `milk-bottle`, `rope-ring`, `toy-balloon`, `dart`, `gopher`,
  `soft-mallet`, `crane-claw`, `plush-dolphin`, `plush-octopus`, `fair-stall`,
  `bottle-shelf`, `bottle-table`, `dart-board`, `ball-lane`, `claw-case`,
  `gopher-garden`, `game-cabinet`. They are only to look at: nobody can play
  at one that is put up like that
- From the third library, by letter: `air-hockey`, `amplifier`, `avocados`,
  `bar-cart`, `barbecue`, `baseball-glove`, `bath-scales`, `bath-set`,
  `beach-parasol`, `beanbag`, `beer-glass`, `beer-taps`, `bench-table`,
  `bird-bath`, `bird-cage`, `bird-house`, `blow-dryer`, `bongos`, `bonsai`,
  `book-trolley`, `bottle-bank`, `bowling-set`, `bread-shelves`,
  `breakfast`, `brick-stack`, `broccoli`, `butter`, `button-sofa`,
  `cable-drum`, `calendar`, `camp-chair`, `camp-stove`, `card-wall`,
  `cat-tree`, `cement-mixer`, `champagne`, `china-cabinet`, `chocolate`,
  `church-organ`, `circular-saw`, `cocktail`, `coffee-press`,
  `coffee-station`, `cold-frame`, `compost-bin`, `cooker`, `cookies`,
  `cool-box`, `corn`, `cowboy-hat`, `cross-trainer`, `crutches`,
  `cuckoo-clock`, `cutting-board`, `dartboard`, `deck-chair`,
  `defibrillator`, `desk-chair`, `desk-lamp`, `desktop-computer`,
  `dining-chair`, `dish-rack`, `dishwasher`, `dog-station`, `doll-house`,
  `dressing-table`, `drone`, `duffel-bag`, `electric-fan`,
  `electric-guitar`, `emergency-phone`, `exam-lamp`, `eye-chart`,
  `farm-kitchen`, `fire-pit`, `fish-counter`, `fish-tin`, `flour`,
  `flower-pots`, `flying-disc`, `football-helmet`, `football-table`,
  `footstool`, `fossil`, `fridge-wall`, `fries`, `fruit-bowl`,
  `game-console`, `garden-shears`, `garden-shovel`, `garden-swing`,
  `garment-tower`, `generator`, `glass-table`, `golf-bag`,
  `grandfather-clock`, `grapes`, `gravel-bag`, `hairbrush`, `hat-boxes`,
  `high-chair`, `high-heels`, `hockey-sticks`, `honey`, `hoodie`,
  `hot-dog-roller`, `hourglass`, `hymn-board`, `ice-chest`,
  `ice-cream-cone`, `ironing-board`, `jeans`, `jersey-barrier`,
  `jewellery-box`, `jewellery-case`, `jigsaw`, `juice-box`, `juice-press`,
  `key-cabinet`, `key-rack`, `kitchen-scales`, `kite`, `lab-bench`, `latte`,
  `lava-lamp`, `lawnmower`, `leg-press`, `lemonade`, `light-tower`,
  `lollipops`, `macarons`, `mantel-clock`, `mat-rack`, `meat-slicer`,
  `microphone`, `microscope`, `milkshake`, `mirror-wardrobe`,
  `mobile-phone`, `model-ship`, `muffins`, `mushrooms`, `music-box`,
  `nail-drawers`, `necklace`, `noodles`, `office-screen`, `olive-oil`,
  `orchid`, `paint-brushes`, `pancakes`, `paper-shredder`, `parcel-lockers`,
  `pasta`, `pear`, `peppers`, `perfume`, `phone-booth`, `piggy-bank`,
  `pizza-oven`, `plank-bench`, `playing-cards`, `pliers`, `plush-rabbit`,
  `popcorn`, `popcorn-machine`, `portable-toilet`, `poster-bed`,
  `poster-pillar`, `pretzel`, `printer`, `projector`, `projector-screen`,
  `pull-up-frame`, `recliner`, `repair-post`, `roast-chicken`,
  `robot-cleaner`, `rocking-horse`, `rubber-duck`, `rubber-plant`, `safe`,
  `salad`, `sandbags`, `sander`, `sawhorse`, `saxophone`, `scanner-arch`,
  `scarf`, `scooter-rack`, `server-rack`, `serving-trolley`, `sewing-table`,
  `shampoo`, `shoe-rack`, `shoe-stand`, `shop-scales`, `sideboard`,
  `six-pack`, `skipping-rope`, `skirt`, `slat-bed`, `sleeping-bag`,
  `slippers`, `slush-machine`, `snack-machine`, `snake-plant`, `snow-globe`,
  `snowboard`, `socks`, `soft-serve-machine`, `solar-bin`, `spice-jars`,
  `spirit-level`, `stand-mixer`, `statue`, `steak`, `strawberries`,
  `stretcher`, `succulents`, `sun-lounger`, `sun-mirror`, `sunglasses-rack`,
  `surf-poster`, `sushi`, `sweet-jar`, `sweet-jars`, `swimsuit`,
  `synthesizer`, `tablet`, `tacos`, `tape-measure`, `tapestry`, `tea-box`,
  `tennis-table`, `terrarium`, `three-pictures`, `ticket-machine`, `ties`,
  `till`, `toilet-rolls`, `tomatoes`, `tool-chest`, `toothbrushes`,
  `toy-boat`, `toy-chest`, `toy-plane`, `tree-seat`, `trophy`,
  `trophy-case`, `trumpet`, `tumble-dryer`, `typewriter`, `ukulele`,
  `urn-on-pillar`, `utensils`, `vacuum-cleaner`, `violin`, `wall-lamp`,
  `wall-plates`, `wallet`, `watch`, `water-pack`, `water-pistol`,
  `wicker-sofa`, `wine-glasses`, `wok`, `wood-stove`, `workbench`, `yogurts`
- From the fourth library, by letter: `accordion`, `advert-totem`, `agave`,
  `air-compressor`, `ant-hill`, `arched-bridge`, `arrow-board`,
  `baby-mobile`, `bagel`, `balloon-stand`, `bandstand`, `banjo`,
  `barrel-cactus`, `barrier-arm`, `basketball-hoop`, `beach-hut`,
  `beach-shower`, `beach-tent`, `bee-hives`, `bench-vise`, `bike-locker`,
  `bike-share`, `bird-feeder`, `bird-nest`, `birthday-cake`, `boat-oars`,
  `bottle-message`, `branch-heap`, `brick-oven`, `bubble-tea`, `burrito`,
  `butterfly-case`, `cabbages`, `cairn`, `calla-lilies`, `camera-mast`,
  `campfire-ring`, `canoe`, `car-charger`, `cello`, `cement-bags`,
  `chainsaw`, `changing-table`, `cheese-board`, `chest-freezer`,
  `child-bike`, `clawfoot-tub`, `climbing-wall`, `clock-tower`,
  `clothes-line`, `coconut-drink`, `column-drill`, `conch`,
  `concrete-rings`, `corner-sofa`, `crab-pot`, `curry`, `daisies`,
  `delineators`, `dentist-chair`, `dim-sum`, `dinosaur-skull`,
  `diving-helmet`, `dj-decks`, `dock-box`, `dock-cleat`, `dog-house`,
  `door-mat`, `dove-house`, `driftwood`, `duck-house`, `empanadas`,
  `engine-hoist`, `falafel`, `fallen-log`, `field-stone`, `finger-post`,
  `firewood`, `fish-crates`, `flamingos`, `flip-chart`, `flower-bed`,
  `flower-cart`, `forklift`, `gaming-chair`, `garden-arch`,
  `garden-pergola`, `garden-shed`, `garden-sofa`, `garden-urn`, `gas-lamp`,
  `giant-chess`, `gingerbread-house`, `glass-floats`, `glazed-ham`, `gong`,
  `grand-piano`, `greenhouse`, `guard-booth`, `hammock`, `harbor-buoy`,
  `harp`, `hay-bale`, `hen-house`, `hero-statue`, `horse-statue`,
  `hot-dog-cart`, `hot-tub`, `house-for-sale-sign`, `hydrangea`,
  `inflatable-dinghy`, `jackhammer`, `kebab`, `kelp-heap`, `kettle-grill`,
  `kitchen-island`, `lasagna`, `lavender`, `lawn-chair`, `lawn-sprinkler`,
  `leaf-blower`, `life-ring`, `lifeguard-chair`, `lifeguard-hut`, `lobster`,
  `loft-bed`, `log-bench`, `log-store`, `loudspeaker-tower`, `meteorite`,
  `mini-digger`, `model-rocket`, `mossy-rock`, `music-stand`,
  `nested-tables`, `net-heap`, `newspaper-kiosk`, `no-parking-sign`,
  `obelisk`, `office-cubicle`, `old-cannon`, `outboard-motor`, `oysters`,
  `paddleboard`, `paddling-pool`, `paella`, `pampas-grass`,
  `park-map-stone`, `pastry-basket`, `patio-heater`, `patio-set`,
  `peg-basket`, `phone-pod`, `pipe-stack`, `plaster-boards`,
  `plate-compactor`, `play-tipi`, `play-tower`, `playpen`, `plaza-fountain`,
  `poke-bowl`, `popcorn-cart`, `poppies`, `porch-swing`, `pressure-washer`,
  `prickly-pear`, `pull-wagon`, `rabbit-hutch`, `rain-barrel`, `raised-bed`,
  `ramen`, `range-hood`, `rattan-egg-chair`, `reading-nook`, `rebar-bundle`,
  `reeds`, `rescue-can`, `ribs`, `road-roller`, `rock-group`, `roof-tiles`,
  `room-divider`, `rose-bush`, `rowing-boat`, `sand-heap`, `sand-toys`,
  `sand-turtle`, `sandpit`, `sarcophagus`, `scaffold`, `scarecrow`,
  `scissor-lift`, `sea-shells`, `sea-star`, `shelter-seat`, `ship-anchor`,
  `ship-bollard`, `ship-wheel`, `shipping-container`, `shoeshine-stand`,
  `shore-power-post`, `shower-cabin`, `shrimp-cocktail`, `site-cabin`,
  `site-dumper`, `site-fence`, `site-sign`, `skate-ramp`, `sleeping-tent`,
  `small-catamaran`, `smoothie`, `space-suit`, `sphere-sculpture`,
  `spin-bike`, `spring-rider`, `spring-rolls`, `stair-climber`,
  `standing-desk`, `steel-beams`, `stone-chess-table`, `stone-fountain`,
  `stone-lion`, `stone-seat`, `suit-of-armor`, `sundae`, `sundial`,
  `sunflowers`, `table-saw`, `tall-cactus`, `tilted-parasol`,
  `timber-stack`, `toadstools`, `toilet`, `topiary`, `toy-kitchen`,
  `trail-signs`, `trampoline`, `tree-stump`, `trellis`, `tricycle`,
  `trolley-jack`, `tulips`, `tumbleweed`, `turkey`, `tyre-stack`,
  `vanity-unit`, `waffles`, `waste-skip`, `water-heater`, `water-lilies`,
  `water-scooter`, `whale-bones`, `whale-sculpture`, `wheeled-bins`,
  `windbreak`, `wine-fridge`, `wishing-well`
- From the fifth library, by letter: `agave-trough`, `air-bed`, `angel-statue`,
  `arch-sculpture`, `ash-post`, `bait-tank`, `balance-beam`, `balanced-stones`,
  `ball-fountain`, `banner-post`, `barometer`, `beach-bins`, `beach-cabana`,
  `beach-fire-ring`, `beach-goal`, `beach-locker-wall`, `beach-snack-bar`,
  `beach-tractor`, `beach-wagon`, `bean-bag-boards`, `bear-statue`, `bike-pump`,
  `boardwalk-mat`, `boat-fenders`, `boat-hoist`, `boat-on-stands`, `book-cart`,
  `bougainvillea-pot`, `bounce-net`, `buoy-heap`, `cab-rank-sign`, `cargo-bike`,
  `chain-heap`, `chained-posts`, `changing-hut`, `channel-marker`,
  `charging-bench`, `climbing-rope-frame`, `clipped-box-pot`, `coffee-cart`,
  `compass-box`, `cone-pile`, `coral-branch`, `corn-cart`, `corner-mirror`,
  `cotton-candy-cart`, `crab-shell`, `crossing-button`, `crowd-rail`,
  `cube-sculpture`, `curved-bench`, `dancer-statue`, `deer-statue`,
  `delivery-robot`, `detour-sign`, `dinghy-trailer`, `dock-cart`, `dock-ladder`,
  `dock-steps`, `dolphin-fountain`, `dolphin-statue`, `dune-grass`,
  `eagle-statue`, `elephant-statue`, `explorer-statue`, `first-aid-hut`,
  `fish-cleaning-table`, `fish-drying-rack`, `fish-scale`, `fisherman-statue`,
  `fishing-skiff`, `foot-wash`, `fruit-cart`, `fuel-dock-pump`, `gangway-gate`,
  `giant-propeller`, `ground-jets`, `hand-truck`, `hanging-baskets`,
  `hanging-rings`, `harbor-bell`, `harbor-light`, `hat-cart`, `high-bars`,
  `hole-guard`, `hooded-beach-chair`, `hosts-stand`, `ice-cream-cart`,
  `ice-plant`, `iron-bench`, `juice-cart`, `kayak-rack`, `knot-sculpture`,
  `lavender-box`, `lemonade-stand`, `life-jacket`, `life-ring-post`,
  `lobster-trap-stack`, `lounger-pair`, `low-beach-chair`, `memorial-wall`,
  `menu-case`, `mist-arch`, `mobility-scooter`, `moon-gate`, `mooring-pile`,
  `mooring-ring-stone`, `mosaic-bench`, `mounted-fish`, `musician-statue`,
  `net-rack`, `oil-skin-hat`, `outdoor-rower`, `owl-post`, `oyster-baskets`,
  `paddle-ball-set`, `paddle-rack`, `painters-stand`, `paradise-flower-pot`,
  `parallel-bars`, `patio-rail`, `pedicab`, `pelican-statue`, `plant-stall`,
  `potted-olive`, `potted-orange-tree`, `potted-palm`, `pretzel-cart`,
  `quay-crane`, `racing-shell`, `reading-statue`, `rescue-board`, `ring-toss`,
  `rip-current-sign`, `road-light-trailer`, `road-plates`, `roadworks-sign`,
  `rope-barrel`, `rope-mat`, `runner-statue`, `sail-rack`, `sail-sculpture`,
  `sailing-dinghy`, `sand-castle-large`, `sand-dollar`, `sand-dolphins`,
  `sand-fence`, `sand-sled`, `sand-wheelchair`, `sea-chart`, `sea-glass`,
  `sea-kayak`, `sea-lion-statue`, `sea-urchin`, `sextant`, `ship-bell`,
  `ship-in-a-bottle`, `shirt-stand`, `shopping-trolley-bag`, `signal-mast`,
  `sit-up-bench`, `sorting-bins`, `souvenir-cart`, `speed-display`,
  `spiral-sculpture`, `steel-flower`, `step-posts`, `stone-lantern`,
  `stone-ping-pong`, `stone-seats`, `stranded-jellyfish`, `straw-parasol`,
  `street-deck`, `street-piano`, `stretch-post`, `stroller`, `succulent-bowl`,
  `sun-shelter`, `surfboard-rack`, `surfer-statue`, `swan-pedal-boat`,
  `sweepers-cart`, `swim-ring`, `swing-bench`, `taco-stand`, `ticket-hut`,
  `tide-board`, `tide-pool-rock`, `tortoise-statue`, `towel-and-bag`,
  `traffic-drum`, `tram-totem`, `trunk-guard`, `valet-stand`, `wall-fountain`,
  `warning-flags`, `water-barrier`, `water-hose-post`, `water-refill-post`,
  `wave-sculpture`, `way-pillar`, `wetsuit-rail`, `wind-spinner`
- From the sixth library, by letter: `african-lilies`, `aloe-plant`,
  `archery-target`, `azalea-bush`, `ball-scoreboard`, `ball-washer`,
  `balloon-arch`, `bamboo-clump`, `banana-plant`, `barber-pole`,
  `barrel-smoker`, `batting-backstop`, `bay-window`, `beach-way-sign`,
  `bean-poles`, `bear-proof-bin`, `bends-sign`, `bike-pump-track`,
  `bike-route-sign`, `birthday-table`, `blossom-tree`, `blue-fescue`,
  `board-gate`, `bounce-castle`, `bread-stand`, `brick-chimney`,
  `brick-mailbox`, `bubbling-cauldron`, `bump-ahead-sign`, `bus-bench`,
  `butterfly-bush`, `camellia-bush`, `camp-grill`, `candy-canes`,
  `carved-pumpkin`, `century-bloom`, `christmas-tree`, `climbing-dome`,
  `climbing-roses`, `clipped-hedge`, `cloth-ghost`, `cone-topiary`,
  `cooling-unit`, `corn-and-pumpkins`, `corn-rows`, `crawl-tunnel`,
  `curb-mailbox`, `curb-ramp`, `cut-flower-stall`, `daffodils`, `dahlias`,
  `dance-lights`, `dead-end-sign`, `deer-sign`, `disabled-parking-sign`,
  `diving-board`, `dormer-window`, `double-street-lamp`, `dragon-tree`,
  `drinks-tub`, `dry-stone-wall`, `egg-stand`, `elephant-ears`,
  `fallen-log-seat`, `farm-tool-rack`, `farm-tractor`, `farm-windmill`,
  `field-gate`, `field-goal-posts`, `fig-tree`, `fire-danger-board`,
  `fireworks-rack`, `flag-bunting`, `flashing-beacon`, `floodlight-mast`,
  `flowering-hedge`, `foxgloves`, `freeway-entrance-sign`, `front-steps`,
  `fruit-stand`, `game-panel`, `garden-gazebo`, `gas-meter`, `gate-pillar`,
  `geranium-bed`, `giant-spider`, `glass-tower`, `globe-street-lamp`,
  `golden-poppies`, `grain-silo`, `grandstand`, `grape-vines`, `grind-rail`,
  `ground-transformer`, `hanging-fern`, `hanging-shop-sign`, `hanging-tire`,
  `hanukkah-lamp`, `haunted-sign`, `hay-rack`, `hay-wagon`, `heart-arch`,
  `hedge-arch`, `herb-spiral`, `hibiscus-bush`, `high-jump`, `highway-shield`,
  `hitching-rail`, `hollyhocks`, `home-battery`, `home-plate`, `honey-stand`,
  `horse-wash-post`, `hospital-sign`, `ice-swan`, `iris-bed`, `iron-balcony`,
  `iron-gate`, `iron-railing`, `ivy-wall`, `joshua-tree`, `keep-right-sign`,
  `kicker-ramp`, `koi-pond`, `lantana-bush`, `large-dish-antenna`, `lemon-tree`,
  `lettuce-rows`, `lights-ahead-sign`, `lion-dance-head`, `manhole-cover`,
  `manure-cart`, `manzanita-bush`, `marigolds`, `market-canopy`, `market-scale`,
  `milk-churns`, `milk-crate-planter`, `monkey-bars`, `mounting-block`,
  `neon-open-sign`, `no-entry-sign`, `no-u-turn-sign`, `number-stone`,
  `old-plow`, `oleander-bush`, `one-way-sign`, `outdoor-kitchen`,
  `outdoor-shower`, `packed-tent-site`, `painted-eggs`, `paper-lantern-string`,
  `paper-pinata`, `paradise-clump`, `parcel-drop-box`, `parking-place-sign`,
  `party-lights`, `party-marquee`, `party-stage`, `path-light`, `phone-mast`,
  `photo-booth`, `picket-fence`, `picket-gate`, `pile-of-gifts`,
  `pipeline-marker`, `pitching-machine`, `planter-barrier`, `pool-pump`,
  `pool-slide`, `porch-bench`, `porch-lantern-post`, `porch-roof`,
  `potato-sack`, `potting-bench`, `power-pole`, `propane-tank`, `pumpkin-patch`,
  `pumpkin-pile`, `putting-flag`, `quarter-pipe`, `rabbit-topiary`,
  `raised-hen-house`, `red-carpet`, `red-maple`, `red-sleigh`,
  `remembrance-altar`, `road-tubes`, `roof-aerial`, `roof-fan-box`,
  `roof-skylight`, `roof-vent`, `roof-water-heater`, `roof-water-tank`,
  `rope-pyramid`, `rosemary-bush`, `round-hay-bale`, `saddle-stand`,
  `sage-brush`, `sago-palm`, `sand-digger`, `sand-net`, `satellite-dish`,
  `school-sign`, `show-jump`, `skate-box`, `slippery-sign`, `snowman`,
  `soccer-goal`, `solar-street-lamp`, `spanish-yucca`, `speed-hump`,
  `speed-limit-sign`, `spinning-roundabout`, `spiral-slide`, `spiral-topiary`,
  `spun-sugar-cart`, `staked-sapling`, `stall-front`, `standby-generator`,
  `starting-blocks`, `steep-hill-sign`, `stepping-stones`, `strawberry-tower`,
  `street-cleaning-sign`, `street-drain`, `street-name-sign`, `striped-awning`,
  `team-shelter`, `telephone-cabinet`, `tennis-net`, `timber-steps`,
  `tomato-plants`, `toy-gravestones`, `toy-soldier`, `track-hurdle`,
  `traffic-light`, `trail-map-board`, `trail-toilet`, `tree-fern`, `tree-grate`,
  `tree-house`, `turn-lanes-sign`, `umpire-chair`, `vegetable-stand`,
  `velvet-rope-line`, `viewpoint-sign`, `walk-signal`, `walkers-ahead-sign`,
  `wall-clock-sign`, `wall-flag`, `water-trough`, `water-valves`,
  `weather-vane`, `welcome-plank`, `welcome-to-town`, `wheel-stop`,
  `white-birch`, `window-box`, `window-cooler`, `wire-fence-panel`,
  `wire-reindeer`, `wooden-shutters`, `wooden-stile`, `wrong-way-sign`
- The two parts of a diving board that springs: `diving-stand`, `diving-plank`
- From the seventh library, by letter: `acorn-tree`, `air-and-water-post`,
  `air-bottle-rack`, `art-table`, `atlas-stand`, `baby-bath`, `baby-bouncer`,
  `baby-play-arch`, `badminton-net`, `ball-pit`, `banquet-table`, `bat-house`,
  `battle-ropes`, `bed-curtain`, `bicycle-hook`, `bicycle-wall`, `bird-blind`,
  `blanket-box`, `boat-on-trailer`, `bocce-lane`, `body-scanner`, `book-bins`,
  `book-return`, `boss-desk`, `bottled-gas-cage`, `bounce-board`, `boxing-ring`,
  `bread-oven`, `bread-tray-stack`, `breakfast-buffet`, `brochure-rack`,
  `broken-chair`, `bucket-drums`, `bumper-rail`, `burst-trash-bag`,
  `butchers-counter`, `cable-machine`, `camera-crane`, `camera-dolly`,
  `car-on-stands`, `car-vacuum`, `car-wash-arch`, `caravan`, `card-catalogue`,
  `cardboard-bale`, `cardboard-heap`, `cart-return`, `cat-litter-box`,
  `chaise-longue`, `chalk-drawing`, `choir-steps`, `cinema-seats`,
  `clapperboard`, `cleaned-clothes-rail`, `clothes-airer`, `coat-cubbies`,
  `coin-counter`, `colour-cards`, `coloured-window`, `confessional`,
  `costume-rail`, `counting-frame`, `covered-car`, `covered-motorbike`,
  `crash-barrels`, `crew-bunk`, `crew-food-table`, `croquet-set`, `crown-case`,
  `cube-shelves`, `curb-sofa`, `day-bed`, `dead-tree`, `deep-fryer`,
  `deposit-boxes`, `diner-booth`, `diner-counter`, `directors-chair`,
  `disc-basket`, `dog-a-frame`, `dog-crate`, `dog-drinking-post`, `dog-hurdle`,
  `dog-seesaw`, `dog-tunnel`, `dog-tyre-jump`, `dog-walk-plank`,
  `dog-weave-poles`, `door-alarm-posts`, `dough-mixer`, `drain-grille-and-curb`,
  `drinks-cabinet`, `drinks-fountain`, `dry-creek-stones`, `electric-meters`,
  `empty-bottles`, `eucalyptus-bark`, `exit-gore-sign`, `fallen-palm-fronds`,
  `false-front`, `file-shelves`, `film-camera`, `film-generator`, `film-light`,
  `film-reader`, `fire-pole`, `firewood-stand`, `first-motor-car`,
  `folding-bed`, `food-storage-locker`, `foot-bath-chair`, `four-in-a-row`,
  `free-stuff-box`, `freeway-call-box`, `fuel-price-sign`, `giant-ammonite`,
  `giant-tumbling-tower`, `grease-bin`, `greek-vase`, `greeting-cards`,
  `grill-table`, `guard-rail-end`, `guitar-wall`, `hair-wash-chair`,
  `hamster-cage`, `handbag-shelves`, `hanging-chair`, `hanging-mobile`,
  `hanging-pots`, `heart-monitor`, `heat-lamp-pass`, `hollow-log`,
  `horseshoe-stakes`, `hose-drying-rack`, `hot-coal-bin`, `housekeeping-cart`,
  `hummingbird-feeder`, `ice-bath`, `ice-box-outside`, `incubator`,
  `insect-hotel`, `jigsaw-table`, `jumping-boxes`, `keg-stack`, `key-cutter`,
  `ladder-shelf`, `ladder-toss`, `large-abstract-canvas`, `large-cooker`,
  `laundry-sink`, `library-steps`, `loose-goods-bins`, `lot-entrance-sign`,
  `lot-lamp`, `lot-pay-booth`, `luggage-rack`, `lunch-table`, `magicians-table`,
  `makeup-station`, `mammoth`, `massage-table`, `meat-spit`, `medicine-balls`,
  `message-board`, `mile-post`, `milk-crate-stack`, `minibar`, `model-railway`,
  `model-town`, `money-cart`, `monitor-tent`, `mop-bucket`, `motorbike-stand`,
  `moving-boxes`, `moving-container`, `mushroom-log`, `nail-table`,
  `nativity-scene`, `oil-can-shelf`, `old-biplane`, `old-fridge`,
  `old-mattress`, `old-television`, `old-toilet`, `one-man-band`,
  `operating-lamp`, `operating-table`, `outdoor-film-screen`, `oxygen-bottles`,
  `pack-rat-nest`, `park-toilets`, `parking-island`, `pedal-go-kart`,
  `pet-bowls`, `pharmacy-counter`, `phone-display`, `photo-light-and-backdrop`,
  `picnic-blanket`, `picnic-shelter`, `pigeonholes`, `pinball-machine`,
  `pine-cones`, `planet-model`, `poker-table`, `polish-rack`, `pottery-kiln`,
  `prayer-desk`, `preparing-table`, `press-microphones`, `pulpit`,
  `puppet-theatre`, `push-sled`, `racing-seat`, `ranger-booth`, `ready-boots`,
  `reflector-posts`, `rescue-tools`, `roll-cage`, `rolled-carpet`,
  `roof-box-and-racks`, `room-service-table`, `row-of-carts`,
  `row-of-folding-chairs`, `salad-bar`, `sauce-stand`, `sauna-cabin`,
  `scattered-litter`, `science-bench`, `shoe-bench`, `shredded-tyre`,
  `shuffleboard-table`, `slot-car-track`, `soft-light`, `sound-cart`,
  `spider-web`, `sports-rack`, `stage-truss`, `star-trailer`, `stone-grill`,
  `storage-boxes`, `story-mat`, `study-booth`, `sushi-belt`, `swallow-nests`,
  `swept-leaves`, `teardrop-camper`, `television-wall`, `teller-window`,
  `tetherball-pole`, `thistle-patch`, `three-sinks`, `ticket-barrier-post`,
  `tipped-bin`, `towel-warmer`, `train-table`, `trainers-wall`,
  `trash-bag-heap`, `tray-stand`, `try-on-room`, `ultrasound-machine`,
  `uprooted-tree`, `utility-trailer`, `vault-door`, `vaulting-box`, `wall-bed`,
  `wall-of-garden-tools`, `wall-vents`, `wallpaper-rolls`, `washer-wall`,
  `wasp-nest`, `water-softener`, `wedding-dress`, `wig-heads`, `wind-machine`,
  `window-wash-stand`, `x-ray-arm`, `yard-waste-bags`
- Of what supplies a quarter: `pump-house`, `substation-gantry`,
  `substation-transformer`, `switch-cabinets`
- From the eighth library, by letter: `aeroplane-tied-down`, `aircraft-stairs`,
  `airfield-radar`, `airfield-windsock`, `ambulance-only-sign`,
  `apron-floodlights`, `aquarium-wall`, `back-bar`, `baggage-tug`,
  `balance-stumps`, `bar-chalkboard`, `bar-nuts`, `bar-with-stools`,
  `bargain-bin`, `barrel-planter-pair`, `barrel-table`, `basket-of-loaves`,
  `beer-fridge`, `beer-mugs`, `bench-with-baskets`, `bike-cage`,
  `bike-locked-to-post`, `board-of-bread-and-cheese`, `bowl-of-cereal`,
  `bowl-of-keys`, `bowl-of-noodle-soup`, `bowl-of-salad`, `box-of-crayons`,
  `branch-coat-stand`, `breakfast-tray`, `broken-glass`, `buckets-of-bouquets`,
  `bulb-arrow-sign`, `candle-and-wine`, `cards-and-chips`, `cat-on-a-cushion`,
  `celtic-cross`, `cemetery-gateway`, `chemistry-hood`, `class-garden`,
  `cocktail-shaker`, `cocktail-station`, `concierge-desk`, `crate-of-empties`,
  `crates-of-flowers`, `cups-of-gelato`, `curved-sofa`, `dialysis-chair`,
  `dog-water-bowl`, `door-rope-and-stand`, `dropped-ice-cream`,
  `emergency-sign`, `fallen-scooters`, `family-grave`, `feather-flag`,
  `fire-bottle-on-wheels`, `fish-and-chips`, `fish-on-ice`, `flame-heater`,
  `flattened-cans`, `flowers-and-balloons`, `folded-newspaper`, `framed-family`,
  `fruit-cup`, `fuel-bowser`, `gallery-of-hats`, `gas-bottle-trolley`,
  `gene-sequencer`, `glass-washer`, `globe-of-the-night-sky`, `grave-lanterns`,
  `grave-with-flowers`, `ground-power-cart`, `guitar-on-stand`,
  `hand-drawn-fire-pump`, `handball-wall`, `hanging-glasses`, `hearing-booth`,
  `heat-pump-row`, `high-bar-table`, `home-office-printer-stand`,
  `hopscotch-squares`, `horned-dinosaur`, `hospital-canopy`, `hotel-fountain`,
  `ice-bucket`, `ice-well`, `inflatable-flamingo`, `iron-printing-press`,
  `jet-engine-on-stand`, `karaoke-corner`, `keg-seats`, `kitchen-exhaust-fan`,
  `ladder-and-paint-by-wall`, `lift-motor-house`, `linen-cage`,
  `loaded-baggage-cart`, `loaded-hand-truck`, `loading-ramp`,
  `long-lunch-table`, `long-skylight`, `lost-cat-poster`, `lost-glove-on-post`,
  `lost-shoe`, `lost-umbrella`, `maintenance-steps`, `mausoleum`,
  `memorial-bench`, `mirror-ball`, `model-of-a-mountain`, `moon-lander`,
  `neon-wave`, `notebook-and-mug`, `old-newspapers-blown`, `one-armed-bandit`,
  `outdoor-daybed`, `oxygen-tank`, `pack-of-batteries`, `paint-by-numbers-set`,
  `pallet-jack`, `pallet-of-boxes`, `pallet-of-drinks`, `paper-globe-lamp`,
  `parcel-heap`, `pasta-pot-and-plates`, `pens-in-a-pot`, `phone-cases-row`,
  `photo-strip-wall`, `pigeon-loft`, `pile-of-move-out-stuff`, `pile-of-post`,
  `pilots-bench`, `place-settings`, `planetarium-projector`, `plants-for-sale`,
  `police-tape`, `pool-net-on-hooks`, `pool-rules-board`, `portable-classroom`,
  `potters-wheel`, `praying-angel-grave`, `propeller-on-a-stand`,
  `pyramid-skylight`, `queue-number-stand`, `rack-of-warm-bread`,
  `reading-glasses-on-book`, `red-waste-bins`, `ring-and-noodles`,
  `roadside-memorial`, `robot-vacuum-dock`, `rolled-pool-towels`,
  `roller-conveyor`, `roof-air-unit`, `roof-antenna-mast`, `roof-bar-hut`,
  `roof-beehives`, `roof-cooling-tower`, `roof-dish-cluster`, `roof-duct-run`,
  `roof-garden-beds`, `roof-hatch-and-ladder`, `roof-lounge`, `roof-pipes`,
  `roof-sun-sail`, `roof-washing`, `roof-water-drum`, `roof-yoga-deck`,
  `rotisserie-box`, `round-booth`, `row-of-beer-bottles`,
  `row-of-lockers-and-bench`, `row-of-roof-vents`, `row-of-typewriters`,
  `row-of-wheelchairs`, `runway-edge-lights`, `sale-chalkboard`, `sale-rail`,
  `samurai-armour`, `scented-candles`, `school-marquee`,
  `shelf-of-plants-hanging`, `shop-bench-and-pots`, `shot-glasses`,
  `side-table-with-drinks`, `sliced-lemons`, `small-sea-shells-dish`,
  `small-stage-corner`, `smoke-free-sign`, `smoke-vent-dome`,
  `snorkel-set-in-a-box`, `soup-in-a-cup`, `spilled-groceries`, `squat-rack`,
  `stack-of-doughnut-boxes`, `stack-of-gold`, `stack-of-pallets`,
  `stack-of-postcards`, `stack-of-sacks`, `stack-of-vegetable-crates`,
  `standing-ashtray-barrel`, `steam-engine`, `stone-tablet`,
  `string-light-posts`, `sun-tube-heater`, `sunscreen-and-balm`,
  `tall-beer-taps`, `tall-thin-shelf`, `tall-totem-of-screens`, `tattoo-chair`,
  `taxiway-sign`, `tea-for-two`, `theatre-throne`, `three-tier-plant-stand`,
  `tip-jar`, `totem-pole`, `tow-bar`, `toy-shelf`, `tray-of-canapes`,
  `tripod-lamp`, `vase-of-sunflowers`, `velvet-armchair`, `viking-boat-prow`,
  `wall-of-urns`, `water-jug-rack`, `weaving-loom`, `whale-skeleton`,
  `wheel-chocks`, `whiskey-decanter`, `white-ghost-bike`, `wind-tee-and-circle`,
  `window-cleaners-arm`, `window-seat`, `wine-wall`, `wooden-toy-animals`,
  `wrapped-pallet`, `wrapped-sandwiches`, `yard-sale-sign`, `yard-sale-table`,
  `yard-school-bell`, `yoga-corner`
- From the ninth library, by letter: `adding-machine`,
  `air-outlet-in-the-ceiling`, `aisle-of-cereal`, `aisle-of-crisps`,
  `aisle-of-lamps`, `aisle-of-paper`, `aisle-of-pipes`, `aisle-of-screws`,
  `aisle-of-tins`, `baby-food-jars`, `bag-of-frozen-peas`, `bag-of-pet-food`,
  `bags-on-blocks`, `ball-on-a-long-wire`, `balloons-at-the-ceiling`,
  `balls-of-wool`, `band-in-the-garage`, `banners-by-the-altar`,
  `bare-bulb-on-a-cord`, `bars-to-climb`, `basket-of-rolls`,
  `basket-of-soft-toys`, `bath-of-plants`, `beanbags-in-a-ring`,
  `bed-like-a-car`, `bells-to-ring-by-hand`, `belts-in-rolls`,
  `bench-with-a-board`, `bicycle-on-a-step`, `bicycle-with-a-great-wheel`,
  `big-tin-shade`, `bikes-on-a-rack`, `bins-of-socks`, `bishops-chair`,
  `board-of-coloured-notes`, `bowl-of-sweets`, `box-for-offerings`,
  `box-for-sewing`, `box-of-chocolates`, `boxes-for-the-holidays`,
  `bucket-and-floor-sign`, `bunch-of-radishes`, `buttoned-bench`,
  `cabinet-of-curiosities`, `cage-of-balls`, `cake-on-a-stand`,
  `calendar-on-a-desk`, `camping-things-on-a-shelf`, `can-to-water-with`,
  `candles-and-scents`, `candles-by-a-blanket`, `cart-in-the-drain`,
  `cash-box-and-receipts`, `cat-of-bronze`, `ceiling-fan-with-a-lamp`,
  `chair-heaped-with-clothes`, `chair-like-an-egg`, `chair-with-a-reading-lamp`,
  `chairs-under-hoods`, `chest-at-the-foot-of-a-bed`, `cinnamon-rolls`,
  `climbing-wall-for-a-room`, `coffee-to-go-and-a-bun`, `coloured-glass-lamp`,
  `combs-and-scissors-on-a-wall`, `corner-for-a-record-player`,
  `corner-for-music`, `corner-with-coffee`, `crew-recliners`,
  `crystal-chandelier`, `cups-of-noodles`, `deep-freezer-with-things-on-top`,
  `desk-for-forms`, `drinks-on-a-pallet`, `drum-of-cloth`, `energy-drinks`,
  `files-in-a-tray`, `fire-hose-in-a-case`, `first-computers`,
  `fish-painted-on-the-wall`, `floor-of-small-stones`, `flowers-in-a-low-bowl`,
  `flowers-on-a-pillar`, `folding-table-with-a-machine`,
  `gallery-of-small-plates`, `gherkins-in-a-jar`, `goggles-and-cap`,
  `grill-on-show`, `gym-bench-with-towels`, `hair-and-skin-care`,
  `half-a-melon`, `half-eaten-pizza`, `half-mended-motorbike`,
  `hall-board-with-notes`, `hall-table-and-mirror`, `hand-gel-stand`,
  `hats-on-a-tree`, `helmets-and-pads-on-hooks`, `high-backed-pair`,
  `hose-on-a-wheel`, `house-of-blankets`, `house-of-cards`,
  `iron-ring-of-candles`, `island-freezer`, `island-of-cheese`,
  `island-of-fruit`, `island-of-toys`, `island-of-vegetables`, `jar-of-marbles`,
  `jewellery-island`, `kayak-on-a-wall`, `kit-of-bricks`, `kitchen-cart`,
  `knitting-in-a-basket`, `ladder-of-growing`, `ladder-on-hooks`,
  `ladder-with-towels`, `lamp-like-a-moon`, `lamp-with-three-globes`,
  `lantern-on-a-chain`, `long-tube-lamp`, `lost-and-found-box`,
  `love-seat-in-velvet`, `magnifier-and-stamps`, `maker-of-ice`,
  `map-with-small-lamps`, `masks-and-hoses-on-a-wall`, `mats-and-rollers`,
  `mirror-with-bulbs`, `model-of-a-spine`, `mower-and-its-can`,
  `mushrooms-in-a-box`, `mushrooms-in-the-damp`, `name-on-the-wall`,
  `nest-of-great-eggs`, `newspapers-on-sticks`, `number-plates-on-a-wall`,
  `old-things-under-a-sheet`, `pack-of-nappies`, `padlocks-on-a-card`,
  `painting-by-the-window`, `paper-stars-on-threads`, `parcels-by-the-wall`,
  `peanut-butter`, `petals-of-paper`, `phones-to-try`, `pillow-in-a-bag`,
  `pipe-with-a-wheel`, `plants-on-a-table`, `player-with-a-great-horn`,
  `pot-of-melted-cheese`, `pot-of-soup-with-a-ladle`, `pots-and-pans-island`,
  `power-tools-on-show`, `pram-by-the-wall`, `pyramid-of-paint`,
  `racket-island`, `rats-nest-in-a-pipe`, `records-in-bins`, `red-tool-cabinet`,
  `remote-and-glasses`, `ring-of-dresses`, `rolls-of-tape`, `roots-from-above`,
  `ropes-and-chains`, `round-air-pipe`, `round-lamp-on-the-ceiling`,
  `row-of-house-bins`, `row-of-joined-seats`, `row-of-small-shades`,
  `row-of-spotlights`, `salt-pepper-and-napkins`, `scales-and-parcels`,
  `school-backpack`, `seeds-and-pots`, `shelf-of-paint-and-oil`,
  `shelf-of-small-dolls`, `shoes-on-steps`, `sign-on-two-wires`,
  `skateboard-somebody-lost`, `small-desk-with-crayons`, `small-fan-on-a-desk`,
  `small-plant-in-a-mug`, `small-volcano`, `smoke-alarm-and-sprinkler`,
  `soap-and-sponges`, `sofa-for-a-dog`, `souvenirs-on-an-island`,
  `square-of-light`, `stack-of-tortillas`, `stack-of-towels`,
  `stapler-and-clips`, `star-of-bulbs`, `steel-shelves-of-boxes`,
  `stones-that-glow`, `stools-at-a-tall-desk`, `surf-island`,
  `surfboards-on-a-wall`, `sushi-on-a-board`, `table-for-a-puzzle`,
  `table-of-jeans`, `table-of-new-books`, `table-of-sweaters`,
  `table-of-warm-bread`, `talking-speaker`, `tall-cupboard-of-books`,
  `tall-plant-for-a-hall`, `telephone-with-a-cord`, `tent-for-reading`,
  `tent-on-show`, `three-on-a-step`, `tin-of-biscuits`, `tools-for-the-garden`,
  `tools-for-the-yard-on-hooks`, `tower-of-files`, `tower-of-hotel-towels`,
  `tower-of-tyres`, `toys-for-a-dog`, `toys-for-those-who-wait`,
  `trainers-on-an-island`, `trolley-of-colours`, `two-tubes-in-a-cage`,
  `two-way-radios`, `umbrellas-in-a-pot`, `wall-of-drawings`,
  `wall-of-keys-and-letters`, `wall-of-letter-boxes`, `wall-of-living-plants`,
  `wall-of-masks`, `wall-of-mirrors-with-a-bar`, `wall-of-screens-to-watch`,
  `washed-up-rubbish`, `washer-dryer-and-baskets`, `water-flasks`,
  `weights-on-a-stand`, `wheel-for-spinning`, `wicker-lamp`,
  `wine-and-glasses-on-a-wall`, `wine-in-open-crates`, `workshop-shop-vacuum`
- From the tenth library, by letter: `arch-of-paper-flowers`,
  `arrow-and-bowling-pin`, `bag-on-its-legs`, `ball-of-blue-glass`,
  `balls-of-moss`, `bamboo-that-tips`, `barrel-that-turns-compost`,
  `barrow-of-soil`, `basket-swing`, `bath-full-of-flowers`, `bays-of-mulch`,
  `bear-cut-with-a-saw`, `bed-of-cactus-and-gravel`, `bed-that-swings`,
  `bell-on-a-bent-post`, `belt-and-heap`, `bench-round-a-tree`,
  `berries-under-a-net`, `bicycle-with-flowers`, `big-cat-sign`,
  `bills-of-coming-films`, `bleached-skull`, `block-and-axe`, `blue-lupins`,
  `boards-and-a-chalk-sign`, `boat-full-of-flowers`, `boat-that-swings-high`,
  `boulder-and-grasses`, `boulder-with-chalk-marks`, `box-for-tickets`,
  `box-of-fire-tools`, `box-of-worms`, `box-that-holds-a-trench`,
  `box-with-a-visitors-book`, `bridge-like-a-bow`, `bridge-of-logs`,
  `bridge-of-planks`, `bundles-of-planks`, `burnt-tree`, `cafe-pair`,
  `cage-of-steel-bars`, `cages-of-rock`, `calm-stone-face`, `canyon-gate`,
  `car-wash-star-sign`, `cars-pressed-flat`, `cart-with-a-pump-handle`,
  `cart-with-plants`, `castle-of-boards`, `cats-in-a-run`, `chimes-on-a-hook`,
  `chimney-of-brick`, `container-on-wheels`, `corner-sofa-outdoors`,
  `covered-slope`, `coyote-brush`, `coyote-den`, `crates-of-oranges`,
  `cubes-of-liquid`, `cups-that-spin`, `curtain-of-willow`, `dome-for-stars`,
  `doors-and-windows-waiting`, `ducks-to-hook`, `end-of-the-line`,
  `fallen-oak-over-a-stream`, `falling-rocks-sign`, `finder-of-lost-coins`,
  `fire-lookout`, `first-tee`, `flower-pots-on-stairs`,
  `fountain-of-stacked-slate`, `garden-of-raked-gravel`, `gate-of-dragons`,
  `giant-boot`, `giant-doughnut`, `giant-hot-dog`, `giant-ice-cream`,
  `giant-surfer`, `glass-that-measures`, `golden-winner`, `goose-in-a-bonnet`,
  `great-oil-jar`, `green-to-putt-on`, `ground-that-sprays`, `hands-in-cement`,
  `hanging-chair-on-a-frame`, `heap-of-clay-pots`, `heap-of-cut-brush`,
  `heap-of-scrap`, `heap-of-seaweed`, `hitched-dog-cart`, `hopper-for-grain`,
  `hose-in-a-heap`, `house-of-birds`, `house-of-shade-cloth`, `hut-for-a-mast`,
  `hut-of-a-signalman`, `hut-of-driftwood`, `hut-on-a-duck-pond`,
  `hut-with-striped-roof`, `iron-candle-tree`, `jump-for-mountain-bikes`,
  `kitchen-for-mud`, `kite-and-its-board`, `ladder-and-rail-of-a-pool`,
  `lamp-mast-of-a-port`, `lamp-that-sweeps-the-sky`, `lemon-in-a-blue-pot`,
  `lever-of-a-switch`, `lion-on-a-drum`, `long-table-under-vines`,
  `looker-for-a-coin`, `lounge-net-in-a-frame`, `map-cast-in-bronze`,
  `mats-to-practise-on`, `mermaid-of-sand`, `mirror-that-bends-you`,
  `mooring-hands-hut`, `motel-sign`, `mower-that-mows-alone`,
  `mushrooms-to-hop-on`, `net-to-drive-into`, `newsstand-of-the-world`,
  `oak-seedling-in-a-tube`, `oil-pump`, `painted-stones-in-a-row`,
  `pair-of-rockers`, `paving-with-a-sun`, `pen-with-goats`, `pipe-down-a-slope`,
  `pipes-that-sing`, `planter-in-three-rounds`, `playhouse-with-a-porch`,
  `pole-of-red-lanterns`, `pond-with-frogs`, `potted-trees-in-rows`,
  `pump-and-water-run`, `pump-for-concrete`, `quad-of-the-lifeguards`,
  `rack-of-pipes`, `radio-mast`, `rails-in-a-stack`, `rake-in-the-leaves`,
  `red-wooden-gate`, `reel-of-film-in-bronze`, `reel-of-water-hose`,
  `resting-stones`, `ring-the-bell-tower`, `rock-fall-net`, `rocket-to-climb`,
  `roller-for-a-pool-cover`, `rolls-of-steel`, `rooster-of-scrap`,
  `rope-swing-tree`, `ropes-as-thick-as-arms`, `roses-in-a-little-fence`,
  `round-tank-with-stairs`, `row-of-canvas-chairs`, `row-of-little-goals`,
  `row-of-pinwheels`, `run-for-a-tortoise`, `sails-over-the-sand`,
  `sand-and-a-rake`, `sandbag-channel`, `seat-by-a-stone-table`,
  `ship-to-climb`, `shop-front-with-curtains`, `shutters-for-concrete`,
  `sieve-and-screened-soil`, `sign-for-a-film-crew`, `sign-for-a-graduate`,
  `sign-of-an-alarm-firm`, `sign-that-says-vote`, `signal-of-a-railway`,
  `siren-on-a-pole`, `sleepers-in-a-stack`, `slide-round-a-tower`,
  `small-carousel`, `small-cold-pool`, `small-wind-turbine`,
  `small-windmill-hole`, `snake-warning-sign`, `space-age-diner-sign`,
  `spreader-in-its-stand`, `stall-for-a-pony`, `stall-of-paper-stars`,
  `star-in-the-pavement`, `steps-of-rough-stone`, `sticky-monkey-flowers`,
  `stone-of-the-summit`, `stone-with-grinding-holes`, `strap-to-walk-on`,
  `sun-following-panels`, `sunken-seats`, `table-for-water-play`,
  `table-with-a-flame`, `tables-of-seedlings`, `tall-dry-grass`,
  `tank-for-helicopters`, `tank-on-a-hill`, `tea-house`,
  `tent-of-a-fortune-teller`, `tent-of-beans`, `tiled-bench`,
  `tiled-star-fountain`, `timber-crib-wall`, `tortoise-to-climb`,
  `tower-of-containers`, `tower-of-stone-roofs`, `tower-of-water-for-a-studio`,
  `toyon-with-berries`, `truck-that-lifts-containers`, `tube-to-talk-through`,
  `tunnel-of-film`, `two-tall-silos`, `uphill-steps-of-logs`, `wagon-for-goods`,
  `wall-half-built`, `wall-of-painted-birds`, `wall-of-running-water`,
  `water-bike-on-its-trailer`, `water-over-rocks`, `water-slide-of-air`,
  `way-out-in-a-fire-sign`, `weather-station`, `welder-and-bottles`,
  `well-head`, `well-with-a-wheel`, `wheel-of-an-old-wagon`,
  `wheels-of-a-wagon`, `white-road-posts`, `wild-buckwheat`,
  `wild-cucumber-vine`, `wild-mustard`, `wire-to-ride-on`, `wood-chipper`
- From the eleventh library, by letter: `basket-of-luggage`,
  `bicycles-behind-a-car`, `bicycles-on-a-roof`, `canoe-on-a-roof`,
  `carpets-on-a-roof`, `cooler-over-a-cab`, `dirt-bike-in-a-bed`,
  `driving-school-sign`, `fruit-in-a-bed`, `hay-in-a-bed`, `kayak-on-a-roof`,
  `ladders-on-a-rack`, `lamps-and-a-spare-wheel`, `longboard-on-a-roof`,
  `lumber-in-a-bed`, `mattress-on-a-roof`, `moving-house-in-a-bed`,
  `mower-and-garden-tools`, `pipes-on-a-rack`, `pizza-sign-on-a-roof`,
  `roof-box`, `soil-in-a-bed`, `spare-wheel-with-a-cover`,
  `surfboards-on-a-rack`, `tent-on-a-roof`, `tool-chest-and-cones`,
  `tray-behind-a-car`, `water-tank-in-a-bed`

The sizes are in `models.md` of the reference pages that `earth-mod reference`
writes, and the items of the game, which are written the same way, in `items.md`.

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

`prop WORD X Y Z RED GREEN BLUE` is a model of the game in its own size, such
as `prop table-lamp 0 0.75 0 0.9 0.85 0.7 lit`. The words are those one can
`look` like, above. X, Y and Z are the place of its foot. The same words may
come after the colour. With `lit` only its shade, glass or flame shines, on
the lamps, the lanterns, the candles and the fireplace.

Everything is solid but rugs. With `made-of wood`, `steel`, `aluminium`, `concrete`,
`stone`, `plastic`, `glass` or `cloth` it breaks as that would, and what stood
on a broken piece comes down. Without it nothing breaks it.

`place NAME MODEL LATITUDE LONGITUDE FACING` puts a model on the ground, its
front facing that many degrees clockwise from north. `raised METRES` at the end
puts it higher, `sized TIMES` makes it larger or smaller, from 0.25 to 4, and
`coloured RED GREEN BLUE` takes the place of the first colour of the model. `use PLACE METRES WORDS` lets a player that near press E; the
words follow "Press E to".

A mod has at most 32 models of 512 pieces and 200 places, and all mods of a
world together put up at most 8,192 pieces. A `prop` counts as one piece for
every 100 triangles it has, so a heavy one counts as up to 30.

These models are there without a `model` of yours, as in
`place hall hall 34.01072 -118.49796 135`. One of your own with the same name
goes first. They are in the lists of "Build a place" in
this order, the first seven themes on its first page and the rest behind "More kinds of things".
"Look for a thing by its name" there finds any of them. The lantern
one carries is `hand-lantern` here.

| Theme | Group | Models |
| --- | --- | --- |
| Buildings and shapes | Buildings | `house`, `tall-house`, `cabin`, `shop`, `hall`, `tower`, `stall`, `container`, `tent` |
| | Walls and floors | `wall`, `wall-with-door`, `wall-with-window`, `floor`, `roof`, `stairs`, `pillar`, `fence`, `low-wall` |
| | Plain shapes | `block`, `slab`, `beam`, `post`, `drum`, `point`, `half-ball`, `pyramid`, `wedge` |
| For a home | Furniture | `bench`, `table`, `chair`, `couch`, `bed`, `shelves`, `counter`, `parasol`, `campfire` |
| | Beds and cupboards | `soft-bed`, `brass-bed`, `bunk-bed`, `cot`, `chest-of-drawers`, `bedside-table`, `open-shelves`, `wall-shelf`, `dog-bed` |
| | Sofas, chairs and tables | `leather-sofa`, `slim-sofa`, `wing-chair`, `rocking-chair`, `bar-stool`, `coffee-table`, `round-table`, `writing-desk`, `television-stand` |
| | Rugs, pictures and mirrors | `rug`, `round-rug`, `fireplace`, `pier-picture`, `portrait`, `shapes-picture`, `round-mirror`, `wall-clock`, `photo-frame` |
| | Lamps and house plants | `table-lamp`, `floor-lamp`, `arc-lamp`, `candles`, `hand-lantern`, `fern`, `broad-plant`, `cactus`, `bouquet` |
| | For the kitchen | `plates`, `mug`, `teapot`, `frying-pan`, `cooking-pot`, `knife-block`, `kettle`, `toaster`, `blender` |
| | Machines for a home | `coffee-machine`, `microwave`, `refrigerator`, `washing-machine`, `television`, `radio`, `record-player`, `speaker`, `laptop` |
| | Books and small things | `book`, `book-row`, `book-stack`, `magazines`, `telephone`, `camera`, `headphones`, `alarm-clock`, `globe` |
| | Baskets and odds and ends | `vase`, `fish-tank`, `tissues`, `soap-bottle`, `pill-bottle`, `waste-basket`, `laundry-basket`, `gift`, `umbrella` |
| Food and drink | Fruit and vegetables | `apple`, `orange`, `bananas`, `pineapple`, `watermelon`, `pumpkin`, `lettuce`, `carrots`, `fruit-crate` |
| | Bread, cakes and cheese | `loaf`, `baguettes`, `croissant`, `cupcake`, `cake`, `pie`, `doughnut`, `cheese`, `egg-box` |
| | Meals and snacks | `pizza`, `burger`, `hot-dog`, `crisps`, `ice-cream-tub`, `jar`, `sauce-bottle`, `soup-tin`, `cereal-box` |
| | Drinks and stores | `milk-carton`, `juice-bottle`, `wine-bottle`, `wine-rack`, `soda-can`, `cup-stack`, `coffee-bag`, `rice-sack`, `greens-crate` |
| | Fresh from the market | `pear`, `grapes`, `strawberries`, `avocados`, `tomatoes`, `corn`, `broccoli`, `peppers`, `mushrooms` |
| | For the cupboard and fridge | `pasta`, `flour`, `honey`, `olive-oil`, `spice-jars`, `fish-tin`, `butter`, `yogurts`, `tea-box` |
| | Sweets | `chocolate`, `sweet-jar`, `popcorn`, `pretzel`, `muffins`, `cookies`, `macarons`, `lollipops`, `ice-cream-cone` |
| | Dishes ready to eat | `sushi`, `tacos`, `noodles`, `steak`, `salad`, `pancakes`, `fries`, `roast-chicken`, `breakfast` |
| | Things to drink | `beer-glass`, `six-pack`, `champagne`, `milkshake`, `lemonade`, `water-pack`, `cocktail`, `latte`, `juice-box` |
| Shops and clothes | Clothes and bags | `trainers`, `boots`, `sandals`, `trousers`, `dress`, `coat`, `folded-shirts`, `sunglasses`, `suitcase` |
| | Racks and shelves | `clothes-rail`, `shop-dummy`, `hat-stand`, `postcard-rack`, `magazine-rack`, `book-table`, `shop-shelves`, `board-rack`, `shopping-baskets` |
| | Coolers, counters and carts | `drinks-cooler`, `freezer-chest`, `bakery-case`, `espresso-machine`, `menu-board`, `cash-machine`, `shopping-cart`, `luggage-trolley`, `flower-stand` |
| | More clothes | `high-heels`, `scarf`, `cowboy-hat`, `hoodie`, `jeans`, `skirt`, `swimsuit`, `slippers`, `socks` |
| | Jewels, ties and bags | `watch`, `necklace`, `jewellery-box`, `ties`, `duffel-bag`, `hat-boxes`, `wallet` |
| | Stands and cases | `fridge-wall`, `fish-counter`, `bread-shelves`, `jewellery-case`, `sunglasses-rack`, `shoe-stand`, `garment-tower`, `card-wall`, `till` |
| | For a cafe or restaurant | `soft-serve-machine`, `slush-machine`, `hot-dog-roller`, `pizza-oven`, `beer-taps`, `juice-press`, `meat-slicer`, `popcorn-machine`, `serving-trolley` |
| | On and by the counter | `sweet-jars`, `shop-scales`, `ice-chest` |
| Offices, clinics and halls | For an office | `filing-cabinet`, `water-cooler`, `photocopier`, `whiteboard`, `meeting-table`, `notice-board`, `lockers`, `fire-extinguisher`, `hall-flag` |
| | For a clinic or a hairdresser | `drip-stand`, `wheelchair`, `medical-trolley`, `skeleton`, `hospital-scales`, `hair-dryer`, `wash-basin`, `towel-rack` |
| | For a museum, church or school | `bust`, `sculpture`, `display-case`, `queue-rope`, `lectern`, `candle-rack`, `font`, `world-map`, `easel` |
| | More for an office or a bank | `desk-chair`, `server-rack`, `paper-shredder`, `projector-screen`, `safe`, `scanner-arch`, `snack-machine`, `coffee-station`, `office-screen` |
| | More for a clinic or a school | `stretcher`, `eye-chart`, `microscope`, `crutches`, `exam-lamp`, `defibrillator`, `book-trolley`, `trophy-case`, `lab-bench` |
| | More for a gym | `cross-trainer`, `leg-press`, `pull-up-frame`, `mat-rack` |
| | Churches, museums and hotels | `church-organ`, `hymn-board`, `statue`, `urn-on-pillar`, `key-cabinet`, `fossil` |
| Sport, games and music | To play on | `ramp`, `big-ramp`, `platform`, `goal`, `hoop`, `slide`, `swings`, `hay-bales`, `target` |
| | Balls and sport | `gridiron-ball`, `soccer-ball`, `tennis-racket`, `boxing-gloves`, `swim-fins`, `bodyboard`, `roller-skates`, `kick-scooter`, `yoga-mat` |
| | In a gym | `dumbbells`, `kettlebell`, `exercise-bike`, `weight-bench`, `punching-bag`, `rowing-machine`, `gym-balls` |
| | Toys and games | `teddy-bear`, `toy-car`, `toy-train`, `toy-robot`, `toy-bricks`, `chess-set`, `pool-table`, `arcade-machine`, `gumball-machine` |
| | Games of a fair | `fair-stall`, `bottle-shelf`, `bottle-table`, `dart-board`, `ball-lane`, `claw-case`, `gopher-garden`, `game-cabinet` |
| | Things of a fair | `milk-bottle`, `rope-ring`, `toy-balloon`, `dart`, `gopher`, `soft-mallet`, `crane-claw`, `plush-dolphin`, `plush-octopus` |
| | Music and hobbies | `guitar`, `drum-kit`, `piano`, `jukebox`, `telescope` |
| | More sport | `baseball-glove`, `golf-bag`, `hockey-sticks`, `snowboard`, `dartboard`, `bowling-set`, `tennis-table`, `football-helmet`, `skipping-rope` |
| | Camping and the beach | `cool-box`, `camp-stove`, `sleeping-bag`, `camp-chair`, `deck-chair`, `beach-parasol`, `kite`, `water-pistol`, `flying-disc` |
| | More toys and games | `doll-house`, `rocking-horse`, `jigsaw`, `toy-plane`, `toy-boat`, `plush-rabbit`, `football-table`, `air-hockey`, `playing-cards` |
| | Instruments | `ukulele`, `violin`, `trumpet`, `saxophone`, `electric-guitar`, `amplifier`, `synthesizer`, `microphone`, `bongos` |
| Streets, lights and signs | Street | `street-lamp`, `litter-bin`, `barrier`, `cone`, `bollard`, `planter`, `shelter`, `crates`, `barrel` |
| | Benches, cafes and flowers | `steel-bench`, `stone-bench`, `parasol-table`, `cafe-chair`, `round-planter`, `flower-trough` |
| | Bins and boxes | `dome-bin`, `twin-bin`, `dumpster`, `news-boxes`, `utility-box`, `book-house`, `pallet`, `oil-drum` |
| | Signs and barriers | `street-clock`, `pavement-sign`, `road-barrier`, `traffic-cone` |
| | Lights, signs and flags | `lantern`, `string-lights`, `floodlights`, `arrow`, `sign`, `arch`, `flag`, `bunting` |
| | On a pavement | `plank-bench`, `solar-bin`, `bottle-bank`, `ticket-machine`, `phone-booth`, `scooter-rack`, `repair-post`, `emergency-phone`, `dog-station` |
| | Lockers, posters and lamps | `parcel-lockers`, `poster-pillar`, `tree-seat`, `light-tower` |
| | Where roads are mended | `portable-toilet`, `cement-mixer`, `jersey-barrier`, `sawhorse`, `sandbags`, `cable-drum`, `generator`, `gravel-bag`, `brick-stack` |
| Plants, garden and tools | Plants and rocks | `tree`, `palm`, `pine`, `bush`, `hedge`, `flowers`, `rock`, `boulder`, `log` |
| | In a garden | `watering-can`, `garden-rake`, `wheelbarrow`, `hose-reel`, `garden-gnome`, `seedlings` |
| | Tools | `hammer`, `hand-saw`, `power-drill`, `screwdrivers`, `step-ladder`, `paint-roller`, `pail`, `tool-board`, `cable-reels` |
| | More tools | `pliers`, `tape-measure`, `spirit-level`, `circular-saw`, `sander`, `paint-brushes`, `nail-drawers`, `workbench`, `tool-chest` |
| | For a back garden | `garden-shovel`, `garden-shears`, `lawnmower`, `barbecue`, `bird-bath`, `bird-house`, `sun-lounger`, `fire-pit`, `garden-swing` |
| | For growing things | `flower-pots`, `cold-frame`, `compost-bin` |
| More for a home | Beds, sofas and seats | `poster-bed`, `slat-bed`, `wicker-sofa`, `button-sofa`, `recliner`, `beanbag`, `footstool`, `dining-chair`, `high-chair` |
| | Tables, cupboards and chests | `glass-table`, `bench-table`, `mirror-wardrobe`, `china-cabinet`, `sideboard`, `shoe-rack`, `bar-cart`, `dressing-table`, `toy-chest` |
| | For cooking and cleaning | `farm-kitchen`, `cooker`, `dishwasher`, `tumble-dryer`, `ironing-board`, `vacuum-cleaner`, `electric-fan`, `wood-stove`, `sewing-table` |
| | On the walls | `sun-mirror`, `surf-poster`, `tapestry`, `wall-plates`, `cuckoo-clock`, `wall-lamp`, `key-rack`, `calendar`, `three-pictures` |
| | Plants, pets and a tall clock | `grandfather-clock`, `cat-tree`, `snake-plant`, `rubber-plant`, `orchid`, `bonsai`, `succulents`, `bird-cage`, `terrarium` |
| | On the kitchen top | `stand-mixer`, `coffee-press`, `dish-rack`, `utensils`, `cutting-board`, `fruit-bowl`, `wine-glasses`, `kitchen-scales`, `wok` |
| | For the bathroom | `toothbrushes`, `toilet-rolls`, `shampoo`, `perfume`, `rubber-duck`, `blow-dryer`, `hairbrush`, `bath-scales`, `bath-set` |
| | Screens and machines | `tablet`, `game-console`, `printer`, `desktop-computer`, `projector`, `drone`, `desk-lamp`, `mobile-phone`, `robot-cleaner` |
| | Small treasures | `lava-lamp`, `snow-globe`, `music-box`, `mantel-clock`, `typewriter`, `model-ship`, `piggy-bank`, `hourglass`, `trophy` |
| Beach, sea and harbor | On the beach | `lifeguard-chair`, `rescue-can`, `life-ring`, `beach-hut`, `beach-shower`, `beach-tent`, `windbreak`, `sand-toys`, `paddleboard` |
| | Washed up by the sea | `driftwood`, `kelp-heap`, `sea-shells`, `conch`, `sea-star`, `bottle-message`, `whale-bones`, `glass-floats`, `sand-turtle` |
| | Boats and paddles | `rowing-boat`, `inflatable-dinghy`, `canoe`, `small-catamaran`, `boat-oars`, `outboard-motor`, `water-scooter`, `ship-wheel`, `diving-helmet` |
| | In a harbor | `ship-bollard`, `dock-cleat`, `harbor-buoy`, `crab-pot`, `ship-anchor`, `dock-box`, `shore-power-post`, `fish-crates`, `net-heap` |
| Rocks, plants and animals' homes | Rocks and logs | `field-stone`, `rock-group`, `mossy-rock`, `cairn`, `fallen-log`, `tree-stump`, `branch-heap`, `firewood`, `hay-bale` |
| | Wild plants | `agave`, `prickly-pear`, `barrel-cactus`, `tall-cactus`, `pampas-grass`, `reeds`, `water-lilies`, `toadstools`, `tumbleweed` |
| | Flowers in a bed | `sunflowers`, `tulips`, `lavender`, `hydrangea`, `rose-bush`, `poppies`, `daisies`, `calla-lilies`, `cabbages` |
| | Homes of animals | `bee-hives`, `bird-nest`, `dove-house`, `bird-feeder`, `dog-house`, `hen-house`, `rabbit-hutch`, `duck-house`, `ant-hill` |
| Gardens and yards | To sit outside | `lawn-chair`, `patio-set`, `hammock`, `patio-heater`, `tilted-parasol`, `rattan-egg-chair`, `garden-sofa`, `log-bench`, `stone-seat` |
| | Built in a garden | `garden-shed`, `greenhouse`, `garden-arch`, `garden-pergola`, `stone-fountain`, `wishing-well`, `sundial`, `trellis`, `log-store` |
| | Before a house | `wheeled-bins`, `flamingos`, `porch-swing`, `house-for-sale-sign`, `garden-urn`, `stone-lion`, `topiary`, `scarecrow`, `door-mat` |
| | For children outside | `basketball-hoop`, `trampoline`, `play-tower`, `paddling-pool`, `sandpit`, `tricycle`, `child-bike`, `pull-wagon`, `skate-ramp` |
| | Water, washing and fire | `hot-tub`, `clothes-line`, `rain-barrel`, `kettle-grill`, `brick-oven`, `raised-bed`, `lawn-sprinkler`, `peg-basket`, `sleeping-tent` |
| Building sites and workshops | Stacked on a building site | `pipe-stack`, `timber-stack`, `steel-beams`, `rebar-bundle`, `concrete-rings`, `cement-bags`, `plaster-boards`, `roof-tiles`, `sand-heap` |
| | Standing on a building site | `scaffold`, `shipping-container`, `site-cabin`, `waste-skip`, `arrow-board`, `delineators`, `site-sign`, `site-fence` |
| | Machines for building | `mini-digger`, `site-dumper`, `forklift`, `scissor-lift`, `road-roller`, `plate-compactor`, `jackhammer`, `air-compressor`, `column-drill` |
| | In a workshop | `tyre-stack`, `engine-hoist`, `trolley-jack`, `pressure-washer`, `leaf-blower`, `chainsaw`, `bench-vise`, `table-saw`, `water-heater` |
| Rooms, music and museums | For a bath and a kitchen | `clawfoot-tub`, `toilet`, `shower-cabin`, `vanity-unit`, `kitchen-island`, `range-hood`, `wine-fridge`, `chest-freezer` |
| | For a child's room | `changing-table`, `playpen`, `toy-kitchen`, `play-tipi`, `loft-bed`, `baby-mobile`, `reading-nook` |
| | To rest and to work | `gaming-chair`, `corner-sofa`, `nested-tables`, `room-divider`, `standing-desk`, `office-cubicle`, `flip-chart`, `phone-pod` |
| | Instruments and sound | `grand-piano`, `cello`, `harp`, `accordion`, `banjo`, `dj-decks`, `loudspeaker-tower`, `music-stand`, `gong` |
| | In a museum | `dinosaur-skull`, `suit-of-armor`, `sarcophagus`, `model-rocket`, `space-suit`, `meteorite`, `butterfly-case` |
| | At the dentist and in a gym | `dentist-chair`, `climbing-wall`, `spin-bike`, `stair-climber` |
| More to eat and drink | Feasts from the sea and the oven | `lobster`, `oysters`, `paella`, `shrimp-cocktail`, `turkey`, `glazed-ham`, `ribs`, `cheese-board`, `lasagna` |
| | From kitchens of the world | `burrito`, `kebab`, `dim-sum`, `poke-bowl`, `falafel`, `curry`, `spring-rolls`, `ramen`, `empanadas` |
| | Breakfast, sweets and drinks | `waffles`, `bagel`, `birthday-cake`, `gingerbread-house`, `sundae`, `smoothie`, `bubble-tea`, `coconut-drink`, `pastry-basket` |
| Parks, squares and street life | In a park | `spring-rider`, `stone-chess-table`, `flower-bed`, `arched-bridge`, `trail-signs`, `campfire-ring`, `bandstand`, `shelter-seat`, `park-map-stone` |
| | Carts and stalls | `hot-dog-cart`, `flower-cart`, `newspaper-kiosk`, `shoeshine-stand`, `balloon-stand`, `popcorn-cart`, `bike-share`, `car-charger` |
| | Signs, gates and towers | `advert-totem`, `gas-lamp`, `barrier-arm`, `guard-booth`, `camera-mast`, `no-parking-sign`, `finger-post`, `bike-locker`, `lifeguard-hut` |
| | On a square | `obelisk`, `horse-statue`, `hero-statue`, `plaza-fountain`, `old-cannon`, `clock-tower`, `whale-sculpture`, `sphere-sculpture`, `giant-chess` |
| Docks and harbor | Small boats | `sailing-dinghy`, `fishing-skiff`, `swan-pedal-boat`, `sea-kayak`, `racing-shell`, `kayak-rack`, `boat-on-stands`, `dinghy-trailer`, `paddle-rack` |
|  | On a dock | `dock-ladder`, `dock-steps`, `dock-cart`, `rope-mat`, `boat-fenders`, `fish-cleaning-table`, `life-ring-post` |
|  | For boats at a dock | `water-hose-post`, `fuel-dock-pump`, `bait-tank`, `fish-scale`, `gangway-gate`, `mooring-pile` |
|  | On the quay | `quay-crane`, `boat-hoist`, `lobster-trap-stack`, `buoy-heap`, `giant-propeller`, `chain-heap`, `channel-marker`, `harbor-light`, `ticket-hut` |
|  | More on the quay | `net-rack`, `sail-rack`, `tide-board`, `oyster-baskets`, `rope-barrel`, `mooring-ring-stone`, `harbor-bell`, `fish-drying-rack`, `signal-mast` |
|  | Kept from the sea | `ship-bell`, `sextant`, `compass-box`, `ship-in-a-bottle`, `mounted-fish`, `sea-chart`, `barometer`, `oil-skin-hat`, `life-jacket` |
| Beach life | To lie on at the beach | `lounger-pair`, `beach-cabana`, `straw-parasol`, `hooded-beach-chair`, `low-beach-chair`, `towel-and-bag`, `sun-shelter`, `air-bed`, `swim-ring` |
|  | Games on the sand | `sand-castle-large`, `sand-dolphins`, `bean-bag-boards`, `bounce-net`, `paddle-ball-set`, `beach-goal`, `ring-toss`, `sand-sled` |
|  | For swimmers and surfers | `surfboard-rack`, `rescue-board`, `warning-flags`, `rip-current-sign`, `foot-wash`, `changing-hut`, `sand-wheelchair`, `beach-wagon`, `wetsuit-rail` |
|  | Looked after at the beach | `beach-fire-ring`, `beach-snack-bar`, `sand-fence`, `boardwalk-mat`, `beach-tractor`, `beach-bins`, `first-aid-hut`, `beach-locker-wall` |
|  | On bars and rings | `hanging-rings`, `parallel-bars`, `high-bars`, `climbing-rope-frame`, `balance-beam`, `sit-up-bench`, `step-posts`, `outdoor-rower`, `stretch-post` |
|  | Small finds of the shore | `sand-dollar`, `sea-urchin`, `crab-shell`, `stranded-jellyfish`, `coral-branch`, `tide-pool-rock`, `dune-grass`, `ice-plant`, `sea-glass` |
| Statues and fountains | People in bronze and stone | `surfer-statue`, `fisherman-statue`, `reading-statue`, `dancer-statue`, `angel-statue`, `explorer-statue`, `musician-statue`, `runner-statue` |
|  | Animals in bronze and stone | `dolphin-statue`, `sea-lion-statue`, `pelican-statue`, `bear-statue`, `eagle-statue`, `deer-statue`, `elephant-statue`, `tortoise-statue`, `owl-post` |
|  | Shapes on a square | `sail-sculpture`, `wave-sculpture`, `arch-sculpture`, `cube-sculpture`, `spiral-sculpture`, `knot-sculpture`, `balanced-stones`, `steel-flower`, `wind-spinner` |
|  | Fountains and memorials | `dolphin-fountain`, `ground-jets`, `wall-fountain`, `ball-fountain`, `memorial-wall`, `moon-gate`, `stone-lantern`, `mosaic-bench` |
| Carts and street trade | Carts with food | `ice-cream-cart`, `fruit-cart`, `coffee-cart`, `pretzel-cart`, `juice-cart`, `corn-cart`, `cotton-candy-cart`, `taco-stand`, `lemonade-stand` |
|  | Stands that sell things | `souvenir-cart`, `hat-cart`, `book-cart`, `painters-stand`, `shirt-stand`, `plant-stall`, `delivery-robot`, `cargo-bike`, `pedicab` |
|  | Pushed along the street | `sweepers-cart`, `hand-truck`, `mobility-scooter`, `stroller`, `shopping-trolley-bag` |
| Seats, plants and signs in the street | Seats and things to do in the street | `curved-bench`, `swing-bench`, `iron-bench`, `charging-bench`, `street-deck`, `stone-ping-pong`, `street-piano`, `stone-seats`, `bike-pump` |
|  | Plants in pots for the street | `potted-palm`, `potted-olive`, `potted-orange-tree`, `clipped-box-pot`, `bougainvillea-pot`, `paradise-flower-pot`, `agave-trough`, `succulent-bowl`, `lavender-box` |
|  | Posts, bins and signs of the street | `hanging-baskets`, `banner-post`, `chained-posts`, `water-refill-post`, `sorting-bins`, `ash-post`, `mist-arch`, `corner-mirror`, `speed-display` |
|  | More posts and signs | `crossing-button`, `valet-stand`, `hosts-stand`, `menu-case`, `patio-rail`, `cab-rank-sign`, `way-pillar`, `tram-totem`, `trunk-guard` |
|  | For works in the road | `crowd-rail`, `water-barrier`, `road-plates`, `hole-guard`, `traffic-drum`, `detour-sign`, `roadworks-sign`, `road-light-trailer`, `cone-pile` |
| Road signs and signals | Signs with a rule | `speed-limit-sign`, `no-entry-sign`, `one-way-sign`, `wrong-way-sign`, `no-u-turn-sign`, `keep-right-sign`, `turn-lanes-sign`, `street-cleaning-sign`, `disabled-parking-sign` |
|  | Signs that warn | `walkers-ahead-sign`, `school-sign`, `bends-sign`, `steep-hill-sign`, `deer-sign`, `slippery-sign`, `dead-end-sign`, `bump-ahead-sign`, `lights-ahead-sign` |
|  | Signs that show the way | `street-name-sign`, `parking-place-sign`, `hospital-sign`, `highway-shield`, `bike-route-sign`, `beach-way-sign`, `welcome-to-town`, `viewpoint-sign`, `freeway-entrance-sign` |
|  | Lights and signals | `traffic-light`, `walk-signal`, `flashing-beacon`, `double-street-lamp`, `globe-street-lamp`, `path-light`, `solar-street-lamp`, `floodlight-mast` |
|  | Set into the street | `speed-hump`, `wheel-stop`, `street-drain`, `manhole-cover`, `curb-ramp`, `tree-grate`, `bus-bench`, `road-tubes`, `planter-barrier` |
|  | Wires, pipes and boxes | `power-pole`, `ground-transformer`, `telephone-cabinet`, `gas-meter`, `water-valves`, `phone-mast`, `large-dish-antenna`, `pipeline-marker` |
|  | Power yards and pumps | `substation-transformer`, `substation-gantry`, `switch-cabinets`, `pump-house` |
| Trees, bushes and flowers | Flowering bushes | `hibiscus-bush`, `oleander-bush`, `azalea-bush`, `lantana-bush`, `camellia-bush`, `rosemary-bush`, `manzanita-bush`, `sage-brush`, `butterfly-bush` |
|  | Small trees | `lemon-tree`, `fig-tree`, `banana-plant`, `joshua-tree`, `red-maple`, `white-birch`, `blossom-tree`, `staked-sapling`, `tree-fern` |
|  | Large leaves and spikes | `bamboo-clump`, `blue-fescue`, `elephant-ears`, `paradise-clump`, `spanish-yucca`, `aloe-plant`, `dragon-tree`, `sago-palm`, `century-bloom` |
|  | Beds of flowers | `iris-bed`, `african-lilies`, `golden-poppies`, `daffodils`, `marigolds`, `hollyhocks`, `geranium-bed`, `foxgloves`, `dahlias` |
|  | Hedges and climbers | `clipped-hedge`, `flowering-hedge`, `ivy-wall`, `climbing-roses`, `hedge-arch`, `spiral-topiary`, `cone-topiary`, `rabbit-topiary`, `hanging-fern` |
|  | Vegetables and fruit that grow | `tomato-plants`, `corn-rows`, `grape-vines`, `pumpkin-patch`, `lettuce-rows`, `herb-spiral`, `strawberry-tower`, `bean-poles`, `potato-sack` |
| Outside a house and on its roof | Machines by a house | `cooling-unit`, `window-cooler`, `propane-tank`, `standby-generator`, `pool-pump`, `roof-water-heater`, `home-battery`, `satellite-dish`, `roof-vent` |
|  | By the street and the door | `curb-mailbox`, `brick-mailbox`, `number-stone`, `porch-lantern-post`, `porch-bench`, `parcel-drop-box`, `milk-crate-planter`, `welcome-plank`, `wall-flag` |
|  | Parts of a house | `striped-awning`, `window-box`, `iron-balcony`, `wooden-shutters`, `brick-chimney`, `dormer-window`, `front-steps`, `porch-roof`, `bay-window` |
|  | On a roof or a shop front | `hanging-shop-sign`, `barber-pole`, `neon-open-sign`, `roof-water-tank`, `weather-vane`, `roof-aerial`, `roof-skylight`, `roof-fan-box`, `wall-clock-sign` |
|  | Large things for a yard | `garden-gazebo`, `tree-house`, `pool-slide`, `diving-board`, `potting-bench`, `koi-pond`, `outdoor-kitchen`, `outdoor-shower`, `stepping-stones` |
|  | Gates, walls and fences | `iron-gate`, `picket-gate`, `picket-fence`, `iron-railing`, `dry-stone-wall`, `gate-pillar`, `timber-steps`, `board-gate`, `wire-fence-panel` |
| Sports grounds, playgrounds and trails | Ball games | `soccer-goal`, `field-goal-posts`, `tennis-net`, `umpire-chair`, `batting-backstop`, `home-plate`, `pitching-machine`, `grandstand` |
|  | Sports, second part | `ball-scoreboard`, `team-shelter`, `putting-flag`, `ball-washer`, `archery-target`, `track-hurdle`, `high-jump`, `starting-blocks`, `sand-net` |
|  | A skate park | `quarter-pipe`, `grind-rail`, `skate-box`, `kicker-ramp`, `bike-pump-track` |
|  | A playground | `spiral-slide`, `rope-pyramid`, `spinning-roundabout`, `climbing-dome`, `crawl-tunnel`, `monkey-bars`, `hanging-tire`, `game-panel`, `sand-digger` |
|  | At a pool | `diving-stand`, `diving-plank` |
|  | Trails and camps | `trail-map-board`, `bear-proof-bin`, `trail-toilet`, `camp-grill`, `hitching-rail`, `fire-danger-board`, `wooden-stile`, `packed-tent-site`, `fallen-log-seat` |
| Ranch, farm and market | A stable | `water-trough`, `hay-rack`, `saddle-stand`, `mounting-block`, `show-jump`, `round-hay-bale`, `stall-front`, `horse-wash-post`, `manure-cart` |
|  | A farm | `farm-windmill`, `farm-tractor`, `hay-wagon`, `milk-churns`, `grain-silo`, `old-plow`, `field-gate`, `raised-hen-house`, `farm-tool-rack` |
|  | A farmers market | `fruit-stand`, `vegetable-stand`, `cut-flower-stall`, `honey-stand`, `bread-stand`, `pumpkin-pile`, `market-scale`, `market-canopy`, `egg-stand` |
| Parties and holidays | Winter holidays | `christmas-tree`, `pile-of-gifts`, `snowman`, `candy-canes`, `hanukkah-lamp`, `red-sleigh`, `wire-reindeer`, `toy-soldier` |
|  | Autumn and scary things | `carved-pumpkin`, `cloth-ghost`, `toy-gravestones`, `bubbling-cauldron`, `giant-spider`, `corn-and-pumpkins`, `remembrance-altar`, `haunted-sign` |
|  | Children's parties | `bounce-castle`, `party-marquee`, `balloon-arch`, `paper-pinata`, `birthday-table`, `photo-booth`, `party-lights`, `spun-sugar-cart` |
|  | Feasts round the world | `lion-dance-head`, `paper-lantern-string`, `fireworks-rack`, `painted-eggs`, `heart-arch`, `flag-bunting` |
|  | Big evenings | `party-stage`, `barrel-smoker`, `drinks-tub`, `glass-tower`, `ice-swan`, `velvet-rope-line`, `red-carpet`, `dance-lights` |
| Alleys and litter | Rubbish | `trash-bag-heap`, `burst-trash-bag`, `cardboard-heap`, `cardboard-bale`, `tipped-bin`, `scattered-litter`, `empty-bottles`, `yard-waste-bags`, `swept-leaves` |
|  | Behind the shops | `grease-bin`, `milk-crate-stack`, `bread-tray-stack`, `roll-cage`, `keg-stack`, `bottled-gas-cage`, `mop-bucket`, `electric-meters`, `wall-vents` |
|  | Left at the curb | `curb-sofa`, `old-mattress`, `old-television`, `old-fridge`, `free-stuff-box`, `broken-chair`, `rolled-carpet`, `moving-boxes`, `old-toilet` |
| Cars and the road | Car parks | `cart-return`, `row-of-carts`, `lot-pay-booth`, `lot-lamp`, `lot-entrance-sign`, `motorbike-stand`, `parking-island`, `ticket-barrier-post`, `bumper-rail` |
|  | Filling stations | `fuel-price-sign`, `air-and-water-post`, `window-wash-stand`, `ice-box-outside`, `car-vacuum`, `car-wash-arch`, `oil-can-shelf`, `firewood-stand` |
|  | In a driveway | `covered-car`, `covered-motorbike`, `car-on-stands`, `roof-box-and-racks`, `pedal-go-kart`, `moving-container` |
|  | Trailers and campers | `caravan`, `teardrop-camper`, `boat-on-trailer`, `utility-trailer` |
|  | Roads and freeways | `freeway-call-box`, `crash-barrels`, `message-board`, `guard-rail-end`, `reflector-posts`, `mile-post`, `shredded-tyre`, `exit-gore-sign`, `drain-grille-and-curb` |
| Film sets and stages | Cameras and lights | `film-camera`, `camera-dolly`, `camera-crane`, `film-light`, `soft-light`, `bounce-board`, `sound-cart`, `monitor-tent`, `film-generator` |
|  | About a film set | `directors-chair`, `clapperboard`, `makeup-station`, `costume-rail`, `crew-food-table`, `star-trailer`, `wind-machine`, `false-front` |
|  | On a stage | `stage-truss`, `press-microphones`, `bucket-drums`, `one-man-band`, `chalk-drawing`, `photo-light-and-backdrop`, `magicians-table`, `outdoor-film-screen`, `row-of-folding-chairs` |
| Clinics, banks and hotels | In a clinic | `body-scanner`, `x-ray-arm`, `operating-table`, `operating-lamp`, `incubator`, `bed-curtain`, `heart-monitor`, `ultrasound-machine`, `oxygen-bottles` |
|  | In a bank or office | `vault-door`, `teller-window`, `deposit-boxes`, `coin-counter`, `money-cart`, `boss-desk`, `file-shelves`, `pigeonholes` |
|  | In a hotel | `housekeeping-cart`, `breakfast-buffet`, `brochure-rack`, `folding-bed`, `luggage-rack`, `minibar`, `room-service-table` |
| Libraries, schools and churches | In a library | `card-catalogue`, `film-reader`, `book-bins`, `book-return`, `atlas-stand`, `study-booth`, `library-steps` |
|  | In a school | `science-bench`, `art-table`, `coat-cubbies`, `lunch-table`, `vaulting-box`, `planet-model`, `pottery-kiln`, `counting-frame`, `story-mat` |
|  | In a church | `pulpit`, `confessional`, `nativity-scene`, `choir-steps`, `prayer-desk`, `coloured-window` |
| Museums, gyms, salons and crews | Shown in a museum | `hanging-mobile`, `large-abstract-canvas`, `greek-vase`, `crown-case`, `old-biplane`, `mammoth`, `giant-ammonite`, `model-town`, `first-motor-car` |
|  | To train with | `battle-ropes`, `jumping-boxes`, `boxing-ring`, `sauna-cabin`, `cable-machine`, `medicine-balls`, `push-sled`, `ice-bath` |
|  | In a salon | `nail-table`, `massage-table`, `polish-rack`, `wig-heads`, `hair-wash-chair`, `towel-warmer`, `foot-bath-chair` |
|  | In a fire station | `air-bottle-rack`, `fire-pole`, `crew-bunk`, `rescue-tools`, `hose-drying-rack`, `ready-boots` |
| Restaurants and shops | Where one eats | `diner-booth`, `diner-counter`, `sushi-belt`, `salad-bar`, `drinks-fountain`, `tray-stand`, `sauce-stand`, `banquet-table`, `grill-table` |
|  | In a large kitchen | `deep-fryer`, `large-cooker`, `heat-lamp-pass`, `hanging-pots`, `dough-mixer`, `preparing-table`, `three-sinks`, `meat-spit`, `bread-oven` |
|  | Walls of goods | `trainers-wall`, `handbag-shelves`, `phone-display`, `television-wall`, `loose-goods-bins`, `wallpaper-rolls`, `colour-cards`, `guitar-wall`, `greeting-cards` |
|  | Special shops | `pharmacy-counter`, `butchers-counter`, `key-cutter`, `washer-wall`, `cleaned-clothes-rail`, `wedding-dress`, `try-on-room`, `bicycle-wall`, `door-alarm-posts` |
| Still more for a home | Living rooms and bedrooms | `day-bed`, `wall-bed`, `drinks-cabinet`, `blanket-box`, `ladder-shelf`, `cube-shelves`, `chaise-longue`, `hanging-chair` |
|  | For babies and small ones | `baby-bath`, `baby-bouncer`, `baby-play-arch`, `train-table`, `puppet-theatre`, `ball-pit` |
|  | For pets | `pet-bowls`, `hamster-cage`, `cat-litter-box`, `dog-crate` |
|  | Garages and laundries | `storage-boxes`, `laundry-sink`, `clothes-airer`, `bicycle-hook`, `sports-rack`, `wall-of-garden-tools`, `water-softener`, `shoe-bench` |
|  | Games at home | `pinball-machine`, `shuffleboard-table`, `poker-table`, `cinema-seats`, `slot-car-track`, `model-railway`, `jigsaw-table`, `racing-seat` |
| Parks and wild places | Games on the grass | `disc-basket`, `bocce-lane`, `horseshoe-stakes`, `croquet-set`, `badminton-net`, `giant-tumbling-tower`, `four-in-a-row`, `tetherball-pole`, `ladder-toss` |
|  | Where dogs play | `dog-hurdle`, `dog-tunnel`, `dog-a-frame`, `dog-weave-poles`, `dog-tyre-jump`, `dog-walk-plank`, `dog-seesaw`, `dog-drinking-post` |
|  | Small buildings of a park | `picnic-shelter`, `park-toilets`, `ranger-booth`, `picnic-blanket`, `stone-grill`, `hot-coal-bin`, `food-storage-locker`, `bird-blind` |
|  | On wild ground | `fallen-palm-fronds`, `eucalyptus-bark`, `hollow-log`, `dead-tree`, `uprooted-tree`, `mushroom-log`, `pine-cones`, `dry-creek-stones`, `thistle-patch` |
|  | Homes of wild animals | `insect-hotel`, `bat-house`, `wasp-nest`, `spider-web`, `acorn-tree`, `pack-rat-nest`, `hummingbird-feeder`, `swallow-nests` |
| Bars and nights out | Behind the bar | `back-bar`, `beer-fridge`, `tall-beer-taps`, `hanging-glasses`, `ice-well`, `cocktail-station`, `glass-washer`, `wine-wall`, `crate-of-empties` |
|  | On the bar | `cocktail-shaker`, `ice-bucket`, `shot-glasses`, `beer-mugs`, `whiskey-decanter`, `row-of-beer-bottles`, `sliced-lemons`, `bar-nuts`, `tip-jar` |
|  | In a bar | `bar-with-stools`, `high-bar-table`, `barrel-table`, `round-booth`, `karaoke-corner`, `mirror-ball`, `one-armed-bandit`, `small-stage-corner`, `photo-strip-wall` |
|  | Before the door | `door-rope-and-stand`, `flame-heater`, `standing-ashtray-barrel`, `bar-chalkboard`, `bulb-arrow-sign`, `barrel-planter-pair`, `keg-seats`, `string-light-posts` |
| Goods on their way | By the truck | `pallet-of-boxes`, `pallet-of-drinks`, `pallet-jack`, `loaded-hand-truck`, `parcel-heap`, `crates-of-flowers`, `fish-on-ice`, `stack-of-vegetable-crates`, `rack-of-warm-bread` |
|  | At a loading dock | `loading-ramp`, `stack-of-pallets`, `wrapped-pallet`, `gas-bottle-trolley`, `linen-cage`, `water-jug-rack`, `stack-of-sacks`, `roller-conveyor` |
| On flat roofs | Machines on a roof | `roof-air-unit`, `roof-duct-run`, `row-of-roof-vents`, `roof-cooling-tower`, `kitchen-exhaust-fan`, `roof-pipes`, `roof-antenna-mast`, `roof-dish-cluster`, `heat-pump-row` |
|  | Light, tanks and ladders | `pyramid-skylight`, `long-skylight`, `sun-tube-heater`, `lift-motor-house`, `smoke-vent-dome`, `roof-hatch-and-ladder`, `window-cleaners-arm`, `roof-water-drum` |
|  | Life on a roof | `roof-garden-beds`, `roof-lounge`, `roof-sun-sail`, `pigeon-loft`, `roof-yoga-deck`, `roof-bar-hut`, `roof-washing`, `roof-beehives` |
| Airport and cemetery | By the aeroplanes | `wheel-chocks`, `aircraft-stairs`, `fuel-bowser`, `loaded-baggage-cart`, `baggage-tug`, `ground-power-cart`, `tow-bar`, `aeroplane-tied-down` |
|  | On the airfield | `jet-engine-on-stand`, `propeller-on-a-stand`, `maintenance-steps`, `fire-bottle-on-wheels`, `pilots-bench` |
|  | Lights and signs for pilots | `airfield-windsock`, `wind-tee-and-circle`, `taxiway-sign`, `runway-edge-lights`, `apron-floodlights`, `airfield-radar` |
|  | Among the graves | `mausoleum`, `praying-angel-grave`, `family-grave`, `celtic-cross`, `grave-with-flowers`, `memorial-bench`, `cemetery-gateway`, `wall-of-urns`, `grave-lanterns` |
| Schools, hospitals and shop doors | In the school yard | `long-lunch-table`, `portable-classroom`, `bike-cage`, `hopscotch-squares`, `handball-wall`, `yard-school-bell`, `class-garden`, `school-marquee`, `balance-stumps` |
|  | At the hospital door | `oxygen-tank`, `emergency-sign`, `row-of-wheelchairs`, `ambulance-only-sign`, `hospital-canopy`, `red-waste-bins`, `smoke-free-sign`, `flowers-and-balloons` |
|  | Before a shop's door | `dog-water-bowl`, `sale-chalkboard`, `sale-rail`, `bargain-bin`, `plants-for-sale`, `buckets-of-bouquets`, `shop-bench-and-pots`, `feather-flag`, `basket-of-loaves` |
| More for large halls | Of old times | `samurai-armour`, `whale-skeleton`, `horned-dinosaur`, `viking-boat-prow`, `steam-engine`, `moon-lander`, `stone-tablet`, `totem-pole` |
|  | In halls of every kind | `aquarium-wall`, `tattoo-chair`, `squat-rack`, `hand-drawn-fire-pump`, `planetarium-projector`, `row-of-typewriters`, `weaving-loom`, `potters-wheel`, `row-of-lockers-and-bench` |
|  | Guests, money and care | `concierge-desk`, `hotel-fountain`, `queue-number-stand`, `stack-of-gold`, `gene-sequencer`, `dialysis-chair`, `hearing-booth` |
|  | Large things for halls | `model-of-a-mountain`, `globe-of-the-night-sky`, `chemistry-hood`, `theatre-throne`, `tall-totem-of-screens`, `iron-printing-press` |
| More for homes | On a laid table | `place-settings`, `bowl-of-salad`, `pasta-pot-and-plates`, `board-of-bread-and-cheese`, `tea-for-two`, `breakfast-tray`, `candle-and-wine`, `cards-and-chips`, `bowl-of-cereal` |
|  | On desks and sideboards | `notebook-and-mug`, `pens-in-a-pot`, `pile-of-post`, `bowl-of-keys`, `framed-family`, `reading-glasses-on-book`, `vase-of-sunflowers`, `small-sea-shells-dish`, `folded-newspaper` |
|  | Seats, shelves and lamps | `curved-sofa`, `velvet-armchair`, `window-seat`, `bench-with-baskets`, `tripod-lamp`, `paper-globe-lamp`, `branch-coat-stand`, `three-tier-plant-stand`, `tall-thin-shelf` |
|  | Corners and walls of a home | `cat-on-a-cushion`, `robot-vacuum-dock`, `yoga-corner`, `guitar-on-stand`, `home-office-printer-stand`, `toy-shelf`, `shelf-of-plants-hanging`, `gallery-of-hats`, `neon-wave` |
| On the ground and by the pool | Dropped in the street | `spilled-groceries`, `broken-glass`, `dropped-ice-cream`, `lost-shoe`, `flattened-cans`, `old-newspapers-blown`, `lost-glove-on-post`, `police-tape`, `lost-umbrella` |
|  | Left in the street | `yard-sale-table`, `yard-sale-sign`, `lost-cat-poster`, `fallen-scooters`, `bike-locked-to-post`, `white-ghost-bike`, `roadside-memorial`, `ladder-and-paint-by-wall`, `pile-of-move-out-stuff` |
|  | By the pool | `rolled-pool-towels`, `pool-net-on-hooks`, `inflatable-flamingo`, `ring-and-noodles`, `pool-rules-board`, `outdoor-daybed`, `side-table-with-drinks` |
|  | Small things for sale | `box-of-crayons`, `sunscreen-and-balm`, `paint-by-numbers-set`, `pack-of-batteries`, `phone-cases-row`, `wooden-toy-animals`, `stack-of-postcards`, `scented-candles`, `snorkel-set-in-a-box` |
|  | Food ready to eat | `wrapped-sandwiches`, `soup-in-a-cup`, `fruit-cup`, `fish-and-chips`, `bowl-of-noodle-soup`, `stack-of-doughnut-boxes`, `rotisserie-box`, `cups-of-gelato`, `tray-of-canapes` |
| In the middle of shops | Clothes on islands | `table-of-jeans`, `table-of-sweaters`, `ring-of-dresses`, `three-on-a-step`, `hats-on-a-tree`, `shoes-on-steps`, `bags-on-blocks`, `jewellery-island`, `bins-of-socks` |
|  | Food on islands | `island-of-fruit`, `island-of-vegetables`, `aisle-of-crisps`, `aisle-of-tins`, `aisle-of-cereal`, `drinks-on-a-pallet`, `island-of-cheese`, `island-freezer` |
|  | For sport, on islands | `cage-of-balls`, `racket-island`, `weights-on-a-stand`, `bicycle-on-a-step`, `surf-island`, `tent-on-show`, `trainers-on-an-island`, `mats-and-rollers` |
|  | For the house and the yard, on islands | `pyramid-of-paint`, `aisle-of-screws`, `power-tools-on-show`, `tools-for-the-garden`, `aisle-of-lamps`, `aisle-of-pipes`, `ropes-and-chains`, `grill-on-show`, `seeds-and-pots` |
|  | Everything else, on islands | `island-of-toys`, `table-of-new-books`, `phones-to-try`, `candles-and-scents`, `pots-and-pans-island`, `aisle-of-paper`, `souvenirs-on-an-island`, `plants-on-a-table`, `records-in-bins` |
|  | Bread, wine and care, on islands | `wine-in-open-crates`, `table-of-warm-bread`, `hair-and-skin-care` |
| Garages, halls and ceilings | Along the back of a garage | `bench-with-a-board`, `steel-shelves-of-boxes`, `bikes-on-a-rack`, `deep-freezer-with-things-on-top`, `row-of-house-bins`, `tower-of-tyres`, `boxes-for-the-holidays`, `mower-and-its-can`, `red-tool-cabinet` |
|  | More in a garage | `washer-dryer-and-baskets`, `half-mended-motorbike`, `camping-things-on-a-shelf`, `band-in-the-garage`, `workshop-shop-vacuum`, `old-things-under-a-sheet` |
|  | On the walls of a garage | `surfboards-on-a-wall`, `tools-for-the-yard-on-hooks`, `ladder-on-hooks`, `hose-on-a-wheel`, `helmets-and-pads-on-hooks`, `shelf-of-paint-and-oil`, `number-plates-on-a-wall`, `kayak-on-a-wall` |
|  | In the halls of flats | `wall-of-letter-boxes`, `hall-board-with-notes`, `parcels-by-the-wall`, `pram-by-the-wall`, `hall-table-and-mirror`, `umbrellas-in-a-pot`, `tall-plant-for-a-hall`, `bucket-and-floor-sign`, `fire-hose-in-a-case` |
|  | Lamps from the ceiling | `round-lamp-on-the-ceiling`, `lamp-with-three-globes`, `ceiling-fan-with-a-lamp`, `long-tube-lamp`, `two-tubes-in-a-cage`, `crystal-chandelier`, `iron-ring-of-candles`, `big-tin-shade`, `row-of-small-shades` |
|  | More from the ceiling | `wicker-lamp`, `coloured-glass-lamp`, `row-of-spotlights`, `square-of-light`, `star-of-bulbs`, `lantern-on-a-chain`, `drum-of-cloth`, `bare-bulb-on-a-cord`, `petals-of-paper` |
|  | Else on a ceiling | `round-air-pipe`, `air-outlet-in-the-ceiling`, `smoke-alarm-and-sprinkler`, `sign-on-two-wires`, `paper-stars-on-threads`, `balloons-at-the-ceiling` |
| Under the street and on tables | Down in the drains | `washed-up-rubbish`, `cart-in-the-drain`, `candles-by-a-blanket`, `roots-from-above` |
|  | Signs of life in the drains | `fish-painted-on-the-wall`, `name-on-the-wall`, `pipe-with-a-wheel`, `rats-nest-in-a-pipe`, `mushrooms-in-the-damp`, `skateboard-somebody-lost` |
|  | On desks and counters | `files-in-a-tray`, `calendar-on-a-desk`, `adding-machine`, `stapler-and-clips`, `small-fan-on-a-desk`, `coffee-to-go-and-a-bun`, `bowl-of-sweets` |
|  | More on desks | `small-plant-in-a-mug`, `tower-of-files`, `magnifier-and-stamps`, `telephone-with-a-cord`, `cash-box-and-receipts` |
|  | On tables | `salt-pepper-and-napkins`, `cake-on-a-stand`, `basket-of-rolls`, `pot-of-melted-cheese`, `sushi-on-a-board`, `pot-of-soup-with-a-ladle`, `flowers-in-a-low-bowl` |
|  | For a long evening | `half-eaten-pizza`, `house-of-cards`, `knitting-in-a-basket`, `remote-and-glasses` |
| Still more for halls | To sit on in halls | `row-of-joined-seats`, `buttoned-bench`, `chair-like-an-egg`, `chair-with-a-reading-lamp`, `high-backed-pair` |
|  | More to sit on in halls | `beanbags-in-a-ring`, `bishops-chair`, `gym-bench-with-towels`, `love-seat-in-velvet`, `chairs-under-hoods`, `crew-recliners`, `stools-at-a-tall-desk` |
|  | In clinics, schools and churches | `model-of-a-spine`, `hand-gel-stand`, `toys-for-those-who-wait`, `small-volcano`, `lost-and-found-box`, `corner-for-music`, `flowers-on-a-pillar`, `banners-by-the-altar`, `box-for-offerings` |
|  | Where people work and wait | `board-of-coloured-notes`, `corner-with-coffee`, `wall-of-screens-to-watch`, `scales-and-parcels`, `maker-of-ice`, `trolley-of-colours`, `mirror-with-bulbs`, `bars-to-climb`, `masks-and-hoses-on-a-wall` |
|  | In museums and galleries | `bicycle-with-a-great-wheel`, `first-computers`, `cat-of-bronze`, `wall-of-masks`, `floor-of-small-stones`, `wheel-for-spinning`, `player-with-a-great-horn`, `stones-that-glow`, `nest-of-great-eggs` |
|  | More for halls of every kind | `wall-of-keys-and-letters`, `tent-for-reading`, `newspapers-on-sticks`, `desk-for-forms`, `map-with-small-lamps`, `wall-of-mirrors-with-a-bar` |
|  | Large things for halls | `bells-to-ring-by-hand`, `ball-on-a-long-wire`, `wall-of-living-plants`, `combs-and-scissors-on-a-wall`, `tower-of-hotel-towels` |
| More on shelves and at home | Food for shelves | `gherkins-in-a-jar`, `baby-food-jars`, `bag-of-frozen-peas`, `tin-of-biscuits`, `peanut-butter`, `stack-of-tortillas`, `cups-of-noodles`, `box-of-chocolates`, `mushrooms-in-a-box` |
|  | More food for shelves | `half-a-melon`, `cinnamon-rolls`, `bag-of-pet-food`, `bunch-of-radishes`, `energy-drinks` |
|  | Small goods for shelves | `soap-and-sponges`, `pack-of-nappies`, `rolls-of-tape`, `padlocks-on-a-card`, `goggles-and-cap`, `water-flasks`, `balls-of-wool`, `box-for-sewing`, `stack-of-towels` |
|  | More small goods | `belts-in-rolls`, `school-backpack`, `kit-of-bricks`, `jar-of-marbles`, `two-way-radios`, `talking-speaker`, `toys-for-a-dog`, `can-to-water-with`, `pillow-in-a-bag` |
|  | In the rooms of children | `bed-like-a-car`, `house-of-blankets`, `small-desk-with-crayons`, `shelf-of-small-dolls`, `ladder-of-growing`, `basket-of-soft-toys`, `lamp-like-a-moon`, `wall-of-drawings`, `climbing-wall-for-a-room` |
|  | About the house | `chest-at-the-foot-of-a-bed`, `tall-cupboard-of-books`, `corner-for-a-record-player`, `table-for-a-puzzle`, `chair-heaped-with-clothes`, `cabinet-of-curiosities`, `folding-table-with-a-machine` |
|  | More about the house | `bath-of-plants`, `kitchen-cart`, `sofa-for-a-dog`, `ladder-with-towels`, `gallery-of-small-plates`, `painting-by-the-window`, `wine-and-glasses-on-a-wall` |
| In the hills | Roads on a slope | `cages-of-rock`, `timber-crib-wall`, `rock-fall-net`, `white-road-posts`, `falling-rocks-sign`, `sandbag-channel`, `covered-slope`, `pipe-down-a-slope`, `uphill-steps-of-logs` |
|  | Fire and water in the hills | `tank-on-a-hill`, `fire-lookout`, `siren-on-a-pole`, `way-out-in-a-fire-sign`, `box-of-fire-tools`, `tank-for-helicopters`, `heap-of-cut-brush`, `wood-chipper` |
|  | On hilltops | `radio-mast`, `hut-for-a-mast`, `weather-station`, `oil-pump`, `well-head`, `sun-following-panels`, `small-wind-turbine`, `stone-of-the-summit`, `dome-for-stars` |
|  | In the canyon | `stone-with-grinding-holes`, `water-over-rocks`, `snake-warning-sign`, `big-cat-sign`, `coyote-den`, `bleached-skull`, `burnt-tree`, `rope-swing-tree`, `fallen-oak-over-a-stream` |
|  | Wild plants of dry hills | `wild-mustard`, `blue-lupins`, `sticky-monkey-flowers`, `toyon-with-berries`, `wild-buckwheat`, `coyote-brush`, `tall-dry-grass`, `wild-cucumber-vine`, `oak-seedling-in-a-tube` |
|  | On a walk in the hills | `bridge-of-logs`, `box-with-a-visitors-book`, `looker-for-a-coin`, `steps-of-rough-stone`, `boulder-with-chalk-marks`, `jump-for-mountain-bikes`, `canyon-gate`, `resting-stones`, `map-cast-in-bronze` |
| Round the house and yard | In a courtyard | `tiled-star-fountain`, `tiled-bench`, `great-oil-jar`, `flower-pots-on-stairs`, `iron-candle-tree`, `arch-of-paper-flowers`, `well-with-a-wheel`, `long-table-under-vines`, `lemon-in-a-blue-pot` |
|  | To sit and rest outdoors | `corner-sofa-outdoors`, `table-with-a-flame`, `bench-round-a-tree`, `pair-of-rockers`, `hanging-chair-on-a-frame`, `bed-that-swings`, `cafe-pair`, `sunken-seats`, `lounge-net-in-a-frame` |
|  | Water in the yard | `wall-of-running-water`, `fountain-of-stacked-slate`, `small-cold-pool`, `water-slide-of-air`, `ground-that-sprays`, `bamboo-that-tips`, `pond-with-frogs`, `roller-for-a-pool-cover`, `ladder-and-rail-of-a-pool` |
|  | To work in the garden | `barrow-of-soil`, `barrel-that-turns-compost`, `heap-of-clay-pots`, `mower-that-mows-alone`, `rake-in-the-leaves`, `hose-in-a-heap`, `berries-under-a-net`, `sieve-and-screened-soil`, `block-and-axe` |
|  | To play in the yard | `castle-of-boards`, `wire-to-ride-on`, `strap-to-walk-on`, `kitchen-for-mud`, `green-to-putt-on`, `table-for-water-play`, `row-of-little-goals`, `tent-of-beans`, `playhouse-with-a-porch` |
|  | For a pretty garden | `chimes-on-a-hook`, `ball-of-blue-glass`, `row-of-pinwheels`, `bear-cut-with-a-saw`, `rooster-of-scrap`, `wheel-of-an-old-wagon`, `boat-full-of-flowers`, `bath-full-of-flowers`, `bicycle-with-flowers` |
|  | Still corners of a garden | `red-wooden-gate`, `bridge-like-a-bow`, `garden-of-raked-gravel`, `tower-of-stone-roofs`, `calm-stone-face`, `balls-of-moss`, `tea-house`, `seat-by-a-stone-table`, `curtain-of-willow` |
|  | Before the house | `bed-of-cactus-and-gravel`, `boulder-and-grasses`, `sign-that-says-vote`, `sign-for-a-graduate`, `sign-of-an-alarm-firm`, `roses-in-a-little-fence`, `painted-stones-in-a-row`, `goose-in-a-bonnet`, `planter-in-three-rounds` |
|  | Animals of the house | `pen-with-goats`, `run-for-a-tortoise`, `house-of-birds`, `stall-for-a-pony`, `cats-in-a-run`, `hut-on-a-duck-pond`, `box-of-worms`, `hitched-dog-cart` |
| Across the wider city | Great signs by the road | `giant-doughnut`, `giant-hot-dog`, `giant-ice-cream`, `arrow-and-bowling-pin`, `motel-sign`, `space-age-diner-sign`, `giant-boot`, `car-wash-star-sign`, `giant-surfer` |
|  | Out of the films | `star-in-the-pavement`, `hands-in-cement`, `reel-of-film-in-bronze`, `golden-winner`, `box-for-tickets`, `bills-of-coming-films` |
|  | Where films are made | `lamp-that-sweeps-the-sky`, `sign-for-a-film-crew`, `tower-of-water-for-a-studio`, `row-of-canvas-chairs` |
|  | Gates and quarters of the city | `gate-of-dragons`, `pole-of-red-lanterns`, `shop-front-with-curtains`, `bell-on-a-bent-post`, `wall-of-painted-birds`, `stall-of-paper-stars`, `lion-on-a-drum`, `newsstand-of-the-world`, `paving-with-a-sun` |
|  | By the railway | `end-of-the-line`, `signal-of-a-railway`, `lever-of-a-switch`, `cart-with-a-pump-handle`, `sleepers-in-a-stack`, `rails-in-a-stack`, `wheels-of-a-wagon`, `wagon-for-goods`, `hut-of-a-signalman` |
|  | Works and yards | `round-tank-with-stairs`, `two-tall-silos`, `rack-of-pipes`, `chimney-of-brick`, `belt-and-heap`, `heap-of-scrap`, `cars-pressed-flat`, `rolls-of-steel`, `cubes-of-liquid` |
|  | At the port | `tower-of-containers`, `container-on-wheels`, `truck-that-lifts-containers`, `hopper-for-grain`, `bundles-of-planks`, `spreader-in-its-stand`, `ropes-as-thick-as-arms`, `lamp-mast-of-a-port`, `mooring-hands-hut` |
|  | Where something is built | `pump-for-concrete`, `shutters-for-concrete`, `cage-of-steel-bars`, `wall-half-built`, `box-that-holds-a-trench`, `glass-that-measures`, `welder-and-bottles`, `doors-and-windows-waiting`, `bridge-of-planks` |
|  | Where plants are grown | `potted-trees-in-rows`, `tunnel-of-film`, `house-of-shade-cloth`, `tables-of-seedlings`, `crates-of-oranges`, `reel-of-water-hose`, `bays-of-mulch`, `cart-with-plants` |
| Play and holidays | New things to play on | `basket-swing`, `ship-to-climb`, `pipes-that-sing`, `tube-to-talk-through`, `pump-and-water-run`, `tortoise-to-climb`, `mushrooms-to-hop-on`, `rocket-to-climb`, `sails-over-the-sand` |
|  | The fair comes to town | `ring-the-bell-tower`, `cups-that-spin`, `small-carousel`, `boat-that-swings-high`, `mirror-that-bends-you`, `hut-with-striped-roof`, `ducks-to-hook`, `slide-round-a-tower`, `tent-of-a-fortune-teller` |
|  | More for the beach | `mermaid-of-sand`, `quad-of-the-lifeguards`, `boards-and-a-chalk-sign`, `finder-of-lost-coins`, `hut-of-driftwood`, `water-bike-on-its-trailer`, `kite-and-its-board`, `heap-of-seaweed` |
|  | On the golf course | `first-tee`, `sand-and-a-rake`, `mats-to-practise-on`, `net-to-drive-into`, `bag-on-its-legs`, `small-windmill-hole` |
| Loads for cars and trucks | On a roof, for a trip | `surfboards-on-a-rack`, `longboard-on-a-roof`, `roof-box`, `kayak-on-a-roof`, `canoe-on-a-roof`, `bicycles-on-a-roof`, `basket-of-luggage`, `tent-on-a-roof`, `lamps-and-a-spare-wheel` |
|  | On a roof, for work | `mattress-on-a-roof`, `carpets-on-a-roof`, `pizza-sign-on-a-roof`, `driving-school-sign`, `ladders-on-a-rack`, `pipes-on-a-rack`, `cooler-over-a-cab` |
|  | Behind a car | `bicycles-behind-a-car`, `spare-wheel-with-a-cover`, `tray-behind-a-car` |
|  | In the bed of a pickup | `mower-and-garden-tools`, `hay-in-a-bed`, `lumber-in-a-bed`, `moving-house-in-a-bed`, `tool-chest-and-cones`, `dirt-bike-in-a-bed`, `soil-in-a-bed`, `water-tank-in-a-bed`, `fruit-in-a-bed` |

### What the map has

```
without tree 34.01072 -118.49796
tree Mexican-fan-palm 34.01080 -118.49790 0 base -12.4 tall 14 wide 2.1
without building 34.01101 -118.49822
```

A mod can take away what the map has and put things like it down. Those who do not use the mod
have the map as it was. "Build a place" writes these lines when you take a house, a tree or a
bench in hand, and that is the easy way to get them.

`without KIND LATITUDE LONGITUDE` takes away what stands there, to within 15 cm. Kinds are
`building`, `tree`, `street-light`, `fence` (also for a wall or a hedge), and the things along
streets: `bench`, `litter-bin`, `hydrant`, `letter-box`, `parking-meter`, `bus-shelter`,
`stop-sign`, `give-way-sign`, `bus-stop`, `drinking-fountain`, `bicycle-stand`, `gas-pump`, `flagpole`,
`bollard`, `vending-machine`, `information-board`, `picnic-table`, `cafe-table`, `flower-box`,
`newspaper-boxes`, `utility-box`, `recycling-bins`, `street-clock`, `little-library`, `solar-bin`, `ticket-machine`, `phone-booth`, `bicycle-repair-post` and `dog-station`.

Those in yards, in parks and on building sites are `garden-table`, `trampoline`, `play-tower`,
`hot-tub`, `garden-shed`, `greenhouse`, `vegetable-bed`, `clothes-line`, `hammock`,
`garden-parasol`, `garden-sofa`, `garden-oven`, `garden-grill`, `lawn-chair`, `dog-house`,
`hen-house`, `rabbit-hutch`, `log-store`, `rain-barrel`, `sandpit`, `paddling-pool`, `pergola`,
`garden-fountain`, `garden-swing`, `scarecrow`, `wheeled-bins`, `bird-table`,
`plastic-flamingos`, `stone-urn`, `stone-lion`, `clipped-bush`, `for-sale-sign`, `sundial`,
`child's-bicycle`, `basketball-hoop`, `agave-plant`, `prickly-pear`, `rose-bush`, `scaffold`,
`builders'-cabin`, `rubble-container`, `small-digger`, `stack-of-pipes`, `stack-of-timber`,
`heap-of-sand`, `bags-of-cement`, `cement-mixer`, `stack-of-bricks`, `portable-toilet`,
`light-tower`, `building-site-sign`, `flower-bed`, `chess-table`, `signpost`, `park-map`,
`round-seat`, `statue`, `horse-statue`, `sculpture`, `large-rock`, `group-of-rocks`,
`fallen-log`, `advertising-screen` and `borrowed-bicycles`.

Those on beaches and quays, the carts, and more in parks and along streets are `quay-crane`,
`boat-hoist`, `stack-of-lobster-traps`, `heap-of-buoys`, `ship-propeller`, `heap-of-chain`,
`harbor-light`, `ticket-hut`, `rack-of-nets`, `rack-of-sails`, `tide-board`, `oyster-baskets`,
`barrel-of-rope`, `mooring-stone`, `harbor-bell`, `rack-of-drying-fish`, `signal-mast`,
`rack-of-kayaks`, `boat-on-stands`, `dinghy-on-a-trailer`, `rack-of-paddles`, `sailing-dinghy`,
`ship-anchor`, `rack-of-surfboards`, `rescue-board`, `warning-flag`, `foot-wash`,
`changing-hut`, `beach-wagon`, `rail-of-wetsuits`, `fire-ring`, `snack-bar`, `sand-fence`,
`boardwalk-mat`, `beach-tractor`, `beach-bins`, `first-aid-hut`, `beach-lockers`,
`pair-of-loungers`, `beach-cabana`, `straw-parasol`, `hooded-beach-chair`, `beach-chair`,
`towel-and-bag`, `sun-shelter`, `large-sand-castle`, `dolphins-of-sand`, `bean-bag-game`,
`bounce-net-game`, `beach-goal`, `ring-toss-game`, `hanging-rings`, `parallel-bars`,
`pull-up-bars`, `climbing-ropes`, `balance-beam`, `sit-up-bench`, `stepping-posts`,
`rowing-machine`, `stretching-post`, `dune-grass`, `ice-plant`, `dolphin-statue`,
`sea-lion-statue`, `pelican-statue`, `bear-statue`, `eagle-statue`, `deer-statue`,
`elephant-statue`, `tortoise-statue`, `carved-owl`, `surfer-statue`, `fisherman-statue`,
`statue-of-a-reader`, `dancer-statue`, `angel-statue`, `explorer-statue`, `musician-statue`,
`runner-statue`, `sculpture-of-sails`, `sculpture-of-waves`, `sculpture-of-an-arch`,
`sculpture-of-cubes`, `spiral-sculpture`, `sculpture-of-a-knot`, `balanced-stones`,
`steel-flower`, `wind-spinner`, `dolphin-fountain`, `water-jets`, `wall-fountain`,
`ball-fountain`, `memorial-wall`, `moon-gate`, `stone-lantern`, `mosaic-bench`,
`ice-cream-cart`, `fruit-cart`, `coffee-cart`, `pretzel-cart`, `juice-cart`, `corn-cart`,
`cotton-candy-cart`, `taco-stand`, `lemonade-stand`, `souvenir-cart`, `hat-cart`, `book-cart`,
`portrait-stand`, `shirt-stand`, `plant-stall`, `bike-taxi`, `cargo-bike`, `delivery-robot`,
`curved-bench`, `swing-bench`, `iron-bench`, `charging-bench`, `ping-pong-table`,
`street-piano`, `stone-seats`, `bike-pump`, `potted-palm`, `potted-olive-tree`,
`potted-orange-tree`, `clipped-box-tree`, `potted-bougainvillea`, `bird-of-paradise`,
`trough-of-agaves`, `box-of-lavender`, `flower-post`, `banner-post`, `posts-with-chains`,
`water-bottle-filler`, `sorting-bins`, `mist-arch`, `corner-mirror`, `speed-display`,
`valet-stand`, `street-map-pillar`, `cab-rank-sign`, `crowd-barrier`, `water-filled-barrier`,
`steel-road-plates`, `manhole-guard`, `traffic-drum`, `detour-sign`, `roadworks-sign`,
`portable-traffic-light` and `pile-of-cones`.

Those in gardens, on farms, at stables and sports grounds, by trails and roads and on docks are
`pedestrian-sign`, `school-sign`, `winding-road-sign`, `steep-hill-sign`, `deer-sign`,
`slippery-road-sign`, `dead-end-sign`, `speed-bump-sign`, `traffic-light-ahead-sign`,
`street-cleaning-sign`, `disabled-parking-sign`, `car-park-sign`, `hospital-sign`,
`bike-route-sign`, `keep-right-sign`, `no-u-turn-sign`, `street-name-sign`, `sign-to-the-beach`,
`viewpoint-sign`, `flashing-crossing-sign`, `lamp-with-globes`, `solar-street-lamp`,
`path-light`, `bench-with-an-advertisement`, `planter-barrier`, `telephone-cabinet`,
`transformer`, `pipeline-marker`, `water-valves`, `phone-mast`, `azalea`, `lantana`, `rosemary`,
`sagebrush`, `blue-fescue`, `aloe`, `sago-palm`, `bed-of-irises`, `African-lilies`,
`golden-poppies`, `bed-of-daffodils`, `bed-of-marigolds`, `bed-of-geraniums`, `bed-of-dahlias`,
`bed-of-foxgloves`, `hibiscus`, `oleander`, `camellia`, `manzanita`, `butterfly-bush`,
`elephant-ears`, `clump-of-birds-of-paradise`, `hollyhocks`, `bamboo`, `yucca`, `clipped-hedge`,
`flowering-hedge`, `climbing-roses`, `hedge-arch`, `spiral-topiary`, `cone-topiary`,
`rabbit-topiary`, `tomato-plants`, `grape-vines`, `bean-poles`, `pumpkin-patch`,
`rows-of-lettuce`, `herb-spiral`, `strawberry-tower`, `cooling-unit`, `propane-tank`,
`standby-generator`, `pool-pump`, `home-battery`, `mailbox-on-a-post`, `brick-mailbox`,
`number-stone`, `garden-lantern`, `porch-bench`, `parcel-box`, `flowers-in-crates`,
`welcome-board`, `gazebo`, `tree-house`, `potting-bench`, `koi-pond`, `outdoor-kitchen`,
`outdoor-shower`, `raised-hen-house`, `barrel-smoker`, `tub-of-drinks`, `party-lights`,
`birthday-table`, `bounce-castle`, `party-tent`, `balloon-arch`, `umpire-chair`, `bleachers`,
`scoreboard`, `team-shelter`, `pitching-machine`, `golf-ball-washer`, `pair-of-hurdles`,
`high-jump-mat`, `archery-target`, `grind-rail`, `jump-ramp`, `dirt-humps-for-bikes`,
`spiral-slide`, `rope-pyramid`, `roundabout-for-children`, `climbing-dome`, `crawl-tunnel`,
`monkey-bars`, `tire-swing`, `play-panel`, `sand-digger`, `trail-map`, `bear-proof-bin`,
`trail-toilet`, `camp-grill`, `hitching-rail`, `fire-danger-board`, `pitched-tent`, `log-seat`,
`water-trough`, `hay-rack`, `saddle-on-a-stand`, `mounting-block`, `show-jump`,
`round-hay-bale`, `horse-wash`, `stable-cart`, `farm-windmill`, `farm-tractor`, `hay-wagon`,
`milk-churns`, `grain-silo`, `old-plow`, `rack-of-farm-tools`, `fruit-stand`, `vegetable-stand`,
`cut-flower-stall`, `honey-stand`, `bread-stand`, `pile-of-pumpkins`, `market-scale`,
`market-tent`, `egg-stand`, `spun-sugar-cart`, `photo-booth`, `small-stage`, `rope-barrier`,
`red-carpet`, `bunting`, `dock-box`, `dock-steps`, `hose-post`, `shore-power-post`,
`life-ring-post`, `boat-fenders`, `dock-cart`, `crab-pot`, `fish-crates`, `heap-of-nets`,
`coil-of-rope`, `fish-cleaning-table`, `bait-tank` and `dock-cleat`.

Those on roofs, before shops and bars, where goods come in, at airports, schools, hospitals and
pools and in cemeteries are `rope-at-a-door`, `tall-flame-heater`, `barrel-for-ash`,
`board-of-a-bar`, `arrow-of-bulbs`, `plants-in-barrels`, `seats-made-of-kegs`,
`lights-on-two-posts`, `crates-of-empties`, `tall-table-with-stools`, `barrel-table`,
`pallet-of-boxes`, `pallet-of-drinks`, `pallet-jack`, `loaded-hand-truck`, `heap-of-parcels`,
`buckets-of-cut-flowers`, `boxes-of-fish`, `crates-of-vegetables`, `rack-of-bread`,
`loading-ramp`, `stack-of-pallets`, `wrapped-pallet`, `gas-bottles-on-a-trolley`,
`cage-of-linen`, `rack-of-water-bottles`, `stack-of-sacks`, `roller-conveyor`,
`large-air-conditioner`, `air-duct-on-a-roof`, `vents-of-a-roof`, `cooling-tower`,
`fan-of-a-kitchen`, `pipes-on-a-roof`, `mast-of-antennas`, `dishes-on-a-roof`,
`row-of-heat-pumps`, `pyramid-skylight`, `long-skylight`, `sun-tube-heater`, `lift-motor-house`,
`smoke-vent`, `roof-hatch`, `window-cleaners'-arm`, `black-water-tank`, `beds-of-a-roof-garden`,
`lounge-on-a-roof`, `sun-sail`, `pigeon-loft`, `wooden-deck`, `bar-with-a-straw-roof`,
`washing-on-a-roof`, `hives-on-a-roof`, `wheel-chocks`, `aircraft-stairs`, `small-fuel-tanker`,
`baggage-cart`, `baggage-tug`, `power-cart-of-an-airfield`, `tow-bar`, `small-aeroplane`,
`jet-engine`, `propeller`, `maintenance-steps`, `fire-bottle-on-wheels`, `pilots'-bench`,
`windsock`, `wind-tee`, `taxiway-sign`, `runway-lights`, `floodlights-on-a-trailer`,
`turning-radar`, `mausoleum`, `grave-with-an-angel`, `family-grave`, `celtic-cross`,
`grave-with-fresh-flowers`, `memorial-bench`, `gateway-of-a-cemetery`, `wall-of-urns`,
`grave-lanterns`, `long-lunch-table`, `portable-classroom`, `cage-for-bicycles`,
`painted-squares`, `handball-wall`, `bell-of-a-school`, `garden-of-a-class`, `sign-of-a-school`,
`stumps-to-walk-on`, `oxygen-tank`, `emergency-sign`, `waiting-wheelchairs`, `ambulance-sign`,
`canopy-of-a-hospital`, `red-waste-bins`, `no-smoking-sign`, `balloons-and-flowers`,
`water-for-dogs`, `board-of-offers`, `rail-of-cheap-clothes`, `bin-of-bargains`,
`plants-for-sale`, `buckets-of-bouquets`, `bench-between-pots`, `feather-flag`,
`basket-of-bread`, `spilled-groceries`, `broken-glass`, `dropped-ice-cream`, `lost-shoe`,
`flattened-cans`, `blown-newspapers`, `glove-on-a-post`, `police-tape`, `broken-umbrella`,
`table-of-old-things`, `yard-sale-sign`, `lost-cat-poster`, `fallen-scooters`, `locked-bicycle`,
`white-bicycle`, `roadside-memorial`, `ladder-and-paint`, `things-of-somebody-who-moved`,
`towels-by-a-pool`, `net-of-a-pool`, `inflatable-flamingo`, `swim-ring-and-noodles`,
`rules-of-a-pool`, `round-garden-bed` and `table-with-cold-drinks`.

Those behind shops, at the kerb, by car parks, gas stations and freeways, and in parks and wild
land are `trash-bag-heap`, `burst-trash-bag`, `heap-of-cardboard`, `bale-of-cardboard`,
`tipped-bin`, `litter`, `empty-bottles`, `bags-of-leaves`, `heap-of-leaves`, `grease-bin`,
`milk-crates`, `bread-trays`, `roll-cage`, `beer-kegs`, `cage-of-gas-bottles`, `mop-and-bucket`,
`electric-meters`, `vents-of-a-kitchen`, `abandoned-sofa`, `old-mattress`, `old-television`,
`old-fridge`, `box-of-free-things`, `broken-chair`, `rolled-carpet`, `moving-boxes`,
`old-toilet`, `cart-return`, `row-of-carts`, `pay-booth`, `car-park-lamp`, `parking-sign`,
`parked-motorbikes`, `parking-island`, `ticket-post`, `bumper-rail`, `fuel-prices`,
`air-and-water`, `window-washing-stand`, `ice-box`, `vacuum-for-cars`, `car-wash-arch`,
`shelf-of-oil-cans`, `bundles-of-firewood`, `covered-car`, `covered-motorbike`,
`car-without-wheels`, `roof-box`, `pedal-car`, `moving-container`, `caravan`, `small-camper`,
`boat-on-a-trailer`, `open-trailer`, `emergency-call-box`, `crash-barrels`, `message-board`,
`end-of-a-guard-rail`, `reflector-posts`, `mile-post`, `shredded-tyre`, `exit-sign`,
`drain-grille`, `film-camera`, `camera-dolly`, `camera-crane`, `film-lamp`, `soft-light`,
`bounce-board`, `sound-cart`, `monitor-tent`, `film-generator`, `director's-chair`,
`clapperboard`, `makeup-table`, `rail-of-costumes`, `table-of-food`, `trailer-of-a-film-star`,
`wind-machine`, `front-without-a-house`, `stage-truss`, `press-microphones`, `bucket-drums`,
`one-man-band`, `chalk-drawing`, `photo-backdrop`, `magician's-table`, `film-screen`,
`row-of-folding-chairs`, `disc-basket`, `bocce-lane`, `horseshoe-pit`, `croquet-set`,
`badminton-net`, `giant-wooden-tower`, `giant-four-in-a-row`, `tetherball-pole`, `ladder-toss`,
`dog-hurdle`, `dog-tunnel`, `ramp-for-dogs`, `weave-poles-for-dogs`, `dog-tyre-jump`,
`walkway-for-dogs`, `dog-seesaw`, `drinking-fountain-for-dogs`, `picnic-shelter`,
`park-toilets`, `ranger's-booth`, `picnic-blanket`, `stone-grill`, `bin-for-hot-coals`,
`bear-proof-food-locker`, `hide-for-watching-birds`, `fallen-palm-fronds`, `eucalyptus-bark`,
`hollow-log`, `dead-tree`, `uprooted-tree`, `mushroom-log`, `pine-cones`, `dry-creek-stones`,
`thistles`, `insect-hotel`, `bat-house`, `branch-with-a-wasp-nest`, `spider's-web`,
`acorn-tree`, `wood-rat's-nest`, `hummingbird-feeder` and `swallows'-nests`.

What is put down on a floating dock this way goes up and down with the tide, as what stands
there already does. A model of the library that is built there stays at the height it was given.

| Line | What it puts down |
| --- | --- |
| `tree SPECIES LATITUDE LONGITUDE FACING base B tall H wide W` | A tree, `H` metres high with a crown that reaches `W` metres from its trunk |
| `light LATITUDE LONGITUDE FACING base B tall H` | A street light. With `charges` at the end cars can be charged at it |
| `street KIND LATITUDE LONGITUDE FACING base B like NUMBER` | One of the things along streets. The number picks its colours |
| `building LATITUDE LONGITUDE FACING base B tall H ...` up to `end building` | A building with its corners, colours, style and shops |

Species are `tree`, `conifer`, `palm`, `Mexican-fan-palm`, `Canary-Island-date-palm`,
`queen-palm`, `Indian-laurel-fig`, `southern-magnolia`, `jacaranda`, `coral-tree`,
`lemon-bottlebrush`, `red-flowering-gum`, `blue-gum`, `sweetgum`, `camphor-tree`,
`western-sycamore`, `Canary-Island-pine`, `deodar-cedar`, `yew-pine`, `Moreton-Bay-fig`,
`purple-orchid-tree`, `olive`, `Italian-cypress`, `orange-tree` and `coast-live-oak`, with
capitals as they stand here.

`base` is how high its foot is in metres above the ellipsoid, not above the ground. A mod takes
at most 200 things away and puts 100 down. A server lets each player change 60 in a place, or
as many as its rule `session.places_take` says.

### People

```
person rosa 34.01070 -118.49790 315 looks 12 stands
says rosa Lemonade, cold as the bay!
says rosa The pier is that way.
```

`person NAME LATITUDE LONGITUDE FACING` puts somebody there. After it may come
`raised METRES`, `looks NUMBER` for another face and other clothes, and what
they do: `stands`, `sits`, `dances` or `plays`, which is the guitar. Whoever
presses E beside them hears the next of their lines, at most four of up to 100
letters. A mod has at most 24 people, and they stay where they are.

Somebody who sits needs something under them: `raised` is how high the ground
under their feet is, and a seat of 45 cm fits.

### Models, pictures and sounds from files

A mod names each file it brings before it uses it. The files lie beside the mod
file, in the same folder.

```text
file kiosk.glb
file poster.png
file hum.ogg a humming fridge

model kiosk
made-of wood
mesh kiosk.glb 0 0 0 1 turn 180
picture poster.png 0 1.4 -0.76 0.8 1.2 lit
solid box 0 1.2 0 2 2.4 1.5
end model

place kiosk kiosk 34.01080 -118.49810 135
sound kiosk hum.ogg 12
```

| Line | What it says |
| --- | --- |
| `file NAME WORDS` | A file. The name is lower-case letters, digits, `-` and `_`, and ends in `.glb`, `.vrm`, `.png`, `.jpg`, `.ktx2`, `.wav` or `.ogg`. Words are for a sound: what is to be heard, for players who cannot hear it |
| `mesh FILE X Y Z SCALE` | In a model: a model from a file, its origin there and so many times its size. `turn`, `tilt` and `lean` may follow, as after a piece |
| `picture FILE X Y Z WIDTH HEIGHT` | In a model: a picture, its middle there, seen from the front. After it `turn`, `tilt` and `lean`, and `lit` for one that shines at night |
| `solid SHAPE X Y Z WIDTH HEIGHT LENGTH` | In a model: a solid like a `piece`, and not seen, so without a colour |
| `sound PLACE FILE METRES` | A place makes a sound on and on, last heard that far off, up to 300 metres. With `every SECONDS` at the end it comes again that often, for everybody at the same time |

**What is seen is not what is solid.** The server opens no file, so a `mesh`
alone is a ghost that players walk through. Put a few `solid` lines under it:
`earth-mod check` offers one for a model that has none. They also say how it breaks.
When a solid is broken, the part of the model nearest to it goes too, so a
model with a solid for each leg, wall and roof comes apart the way it should.
Until a file has come to a player, or if theirs cannot show it, they see the
solids, plain and grey.

**Models** are binary glTF 2.0, the `.glb` that Blender and most other programs
write, with everything inside the one file. Its metres are the world's metres. A
model made to glTF's rule looks along +Z and the front here is -Z, so most want
`turn 180`. Base colour, metal and roughness, light given off, vertex colours,
holes and glass are shown. Lights in a model shine at night while there is
power. Meshes may be packed with Draco or meshopt. Normal maps and animation
are not shown, and a model with a skeleton stands in the pose it was made in.

**Pictures** are PNG, JPEG or KTX2 with Basis Universal, alone or in a model.
KTX2 takes a quarter of the memory or less where it is drawn, if it has all its
smaller copies, no holes, and sides that are multiples of four.

**Sounds** are WAV or Ogg Vorbis. Record them loud: how loud they are in the
world follows from the metres.

What there is room for:

| | At most |
| --- | --- |
| Files | 32 in a mod, 4 MiB each, 8 MiB together; 16 MiB for all mods of a world |
| A model from a file | 100,000 corners, 32 materials, 8 pictures |
| A picture, also one in a model | 1,024 dots wide and high |
| A sound | 30 seconds |
| `mesh` and `picture` lines | 16 in a model |
| `sound` lines | 16 in a mod |

Small is kind: a player gets the files as they join, at up to 480 KiB a second,
and keeps them until the game is closed.

### Somebody to play as

```text
file fox.vrm
character red-fox fox.vrm
```

`character NAME FILE` brings a figure that players can choose under "Your look",
on its third page. The file is a [VRM](https://vrm.dev/en/), version 0.x or 1.0,
which programs such as VRoid Studio write and Blender can with an add-on. It
walks, swims, climbs and drives like anybody, and it is drawn as tall as the
player is, so it changes nothing but how they look. Who cannot show it sees them
as they would be without.

A figure may have 80,000 corners, 32 materials, 16 pictures and 24 MiB of
pictures, and its file 4 MiB. Most are larger than that as they come, and
`earth-pipeline import` makes them lighter (see below). A mod has at most 8.
Faces do not move, hair and clothes do not swing, and the shading is that of the
world. **Look at its maker's terms**, which `earth-mod check` tells: the file goes to
everybody who plays with you.

[`mods/tin-robot/make.py`](../mods/tin-robot/make.py) writes one from nothing, which
shows the least that such a file needs.

### Files of other programs

The pipeline makes a mod of a model or a map that was made for something else:

```sh
earth-pipeline import house.usdz --out my-mod --at 34.01080,-118.49810,135
earth-pipeline import city.gml --out my-mod --around 52.5163,13.3777,150
earth-pipeline import fox.vrm --out my-mod
```

| Format | Files | What comes of it |
| --- | --- | --- |
| glTF | `.glb` | The model |
| VRM | `.vrm` | Somebody to play as, with lighter pictures. With `--at`, a statue |
| OpenUSD | `.usd`, `.usda`, `.usdc`, `.usdz` | Its meshes and simple solids, with preview surfaces |
| CityGML, CityJSON | `.gml`, `.xml`, `.json`, `.jsonl` | Buildings, bridges and street furniture in their finest outside form |
| 3D Tiles | `tileset.json` in a folder | The finest tiles, or coarser ones with `--detail` |
| PMTiles | `.pmtiles` | The buildings of a web map, with flat roofs |
| Point clouds | `.las`, `.laz` | The buildings, if the points are sorted; else one surface |

- `--around LATITUDE,LONGITUDE,METRES` takes a part. A mod has room for about 30
  parts of 120 m, which is a few blocks of a town.
- `--at LATITUDE,LONGITUDE,DEGREES` puts it elsewhere, its front turned that far
  from north. It is needed where the file does not say where it is, or in a
  coordinate system that is not known here. `--scale 0.3048` is for feet.
- `--made-of MATERIAL` lets it break. `--name`, `--title` and `--pictures PIXELS`
  do what they say, and `--detail METRES` says how fine points and tiles are to be.

What is solid is worked out and written as `solid` lines, which you can change.
The mod is an ordinary one: whoever plays with it needs nothing of this. See that
you may pass on what you bring in; who made it is in the `by` and `about` lines.

### Changing another mod

A mod that `needs` another can change it, and take models from it. The other
stays as it is for everybody else.

```text
mod night-plaza
title Night plaza
version 1.0
for 1
needs skate-plaza 1.0

borrow skate-plaza rail
place my-rail rail 34.01146 -118.49827 315 raised 0.35

change skate-plaza
use stand 3 borrow a board, if you dare
without place rail
model stand
piece box 0 0.5 0 2.4 1 0.7 0.1 0.1 0.15
end model
end change
```

Between `change MOD` and `end change` stand lines as the other mod has them. What
has the name of something there takes its place, and the rest is added:

| Line | What it does |
| --- | --- |
| `model NAME` ... `end model` | Another model of that name, or one more |
| `place ...`, `person ...`, `character ...` | The same for a place, somebody, or a figure to play as |
| `use PLACE METRES WORDS` | What can be done at a place of it. Its own script is still what answers |
| `sound PLACE FILE METRES` | What is heard there, in place of all it had |
| `says NAME WORDS` | What somebody says, in place of all they said |
| `without KIND NAME` | Takes away a `model`, `place`, `person`, `character`, `item` or `rule` |

`borrow MOD MODEL` gives you a model of it to `place`, with its files. Files that
changed lines name are yours: give each its `file` line outside the block. An item
or a rule of another mod is changed as one of the game is, by setting it again.

With `after MOD` instead of `needs MOD` the change is made only where the other is
there. A mod that changes something and no longer fits, because the other has a new
version, is left out with a line that says why. `earth-mod show` tells the names.

### Events

An event happens now and then while somebody is near, or when the script says so.

```text
event market
title Night market
about Everything is half the price by the stand.
every 20 minutes
chance 50
between 18 23
weather clear
lasts 5 minutes
near stand 200
end event
```

| Line | What it says |
| --- | --- |
| `title WORDS`, `about WORDS` | What players read as it begins |
| `every NUMBER UNIT` | How often it may begin, in time of play: `seconds`, `minutes` or `hours`. Without it only the script begins it |
| `chance PERCENT` | How likely it is each time. Without it, it always begins |
| `between HOUR HOUR` | The hours of the day, past midnight if the second is smaller |
| `weather WORDS` | The kind of weather it needs |
| `lasts NUMBER UNIT` | How long it goes on. Without it, it is over at once |
| `near PLACE METRES` | Who is part of it. Without it, everybody is |

What comes of it is for the script: `event_began` is called for each player who
becomes part of it, also for one who comes near later, and `event_ended` when it
is over. At most 16 events in a mod.

### Panels

A panel is a page with lines to choose from, like those of the game.

```text
panel prices
title What would you like?
text Today everything is fresh.
button small A small lemonade, $2.00
button large A large lemonade, $3.50
end panel
```

It has a `title`, up to two lines of `text` and up to eight of `button NAME WORDS`.
The script shows it with `show_panel("prices")`, and `pressed("prices", "small")` is
called when a player chooses. It is closed by then: show it again to go on. Before
it is shown, `set_words("prices", "text", "Sold out of large ones.")` puts other words
on a part for this player: `title`, `text`, `text-2` or the name of a button. A part
with `""` is not shown. Every panel has the title of the mod over it.

`show_board("3 of 5 found")` keeps a line in sight until `show_board("")`, where the
tasks of missions stand.

### Missions

A mod can bring missions, at most 24. Each stands in a block whose lines are those of a mission
file after its first line:

```text
mission lost-kite
title The lost kite
start 34.01413 -118.49999 315
cast bea 34.01420 -118.50008 135 | Bea
thing kite 34.01500 -118.50100 | the kite
step talk bea | Talk to Bea.
say My kite came down by the lifeguard tower.
answer I will fetch it.
answer Let it fly.
then leave
step take kite | Find the kite.
step talk bea | Take it to Bea.
say You have it!
answer Here it is.
then flown
end flown | It is up again before you have turned round.
do pay 500
end mission
```

[Making a mission](missions.md) tells what there is, also how one follows from another and how
people ring up. What a mission of a mod can hold is what one that a player shares can. It follows
from missions of the game or of other mods where its `after` line names one, and one with the name
of a mission that is there already stands in its place. A mission that pays, gives or takes needs
`may players`, one that changes the weather or the hour `may weather`, and one with an `event`
`may disasters`.

### The script

Between `script` and `end script` stands a script in
[Rhai](https://rhai.rs/book/), or a WebAssembly module in its text format.
These of its functions are called, where it has them:

| Function | When |
| --- | --- |
| `fn start()` | Once, when somebody is in the world |
| `fn joined()` | For each player who comes in |
| `fn tick(seconds)` | Once a second for each player, with the seconds of play so far |
| `fn used(place)` | When a player uses one of the mod's places |
| `fn used_item(item)` | When a player uses an item the mod brought |
| `fn pressed(panel, button)` | When a player chooses on one of the mod's panels |
| `fn event_began(event)` | When a player becomes part of one of the mod's events |
| `fn event_ended(event)` | When it is over, for each player who was part of it |
| `fn heard(mod, name, value)` | When a mod, this one too, has raised something for the player |
| `fn happened(what)` | When the world or the player does something |

```
script
fn used(place) {
    if money() < 350 { say("A lemonade is $3.50."); return; }
    if give("lemonade") { give_money(-350); }
}
end script
```

`happened` is called with `fire` when something has caught fire and `fire-out` when
nothing burns any more, `quake`, `flood` and `flood-over`, `power-off` and `power-on`,
`rain` and `rain-over`, `hurt` and `down` for the player's health, and `activity` when
`activity()` gives something else than before.

With `raise(name, value)` a script tells the others that something has happened, and
`heard` is called in every mod that has it. So two mods can work together, or one can
be made for others to build on.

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
| `power()` | whether the power is on where the player is |
| `quarter_has(what)` | whether the quarter the player is in has "power", "water" or "phone" |
| `keep(name, value)` | keeps a truth, a number or text for this player under a name, as long as the world runs |
| `kept(name)` | what was kept for the player under a name, or nothing |
| `name()` | what the player is called |
| `players()` | how many players are in the world |
| `tell_all(text)` | shows every player a line for a few seconds |
| `metres_to(place)` | metres over the ground from the player to one of the mod's places |
| `play_sound(file)` | has the player hear one of the mod's sounds; false if there were too many in this second |
| `play_sound_at(place, file, metres)` | the same from one of the mod's places, for everyone within that many metres |
| `random()` | a number from 0 up to 1, another each time |
| `keep_for_all(name, value)` | keeps a truth, a number or text for the mod as long as the world runs |
| `kept_for_all(name)` | what was kept for the mod under a name, or nothing |
| `begin_event(event)` | has one of the mod's events begin; false if it goes on already |
| `end_event(event)` | ends one of the mod's events; false if it does not go on |
| `going_on(event)` | whether one of the mod's events goes on |
| `raise(name, value)` | has `heard` called for the player in every mod; false after 16 in a second |
| `show_panel(panel)` | shows the player one of the mod's panels; false while they have something else open or no hand free |
| `close_panel()` | closes the mod's panel if the player has one open |
| `set_words(panel, part, words)` | puts other words on a part of a panel for the player |
| `show_board(words)` | keeps a line before the player while they have no task; `""` takes it away |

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
| `break_bridge(metres)` | brings down the nearest part of a bridge no farther than that, and 300 at most, from the first player; false if the rules allow none |
| `landslide()` | brings a steep bank by a road near the players down; false if the rules have none |
| `surge(metres)` | starts a storm surge that rises that far; false if one is under way or they are switched off |
| `waterspout(metres)` | starts a waterspout over the sea that far from a player; false if there are as many as there may be or they are switched off |
| `waterspouts()` | how many waterspouts there are |
| `tsunami(metres)` | warns of a tsunami that comes up that far; false if the sea is off its level already or the rules have none |
| `cut_power(seconds)` | cuts the power for that long; false if it is off already or cuts are switched off |
| `fail_quarter(what)` | has the "power", "water" or "phone" fail in the quarter the player is in, until it is mended; false if it is gone already or the rules have none |
| `burst_main()` | bursts a water main under the road near the player; false if the rules have none |
| `leak_gas()` | has a gas main leak under the road near by; false if none may |
| `light_gas()` | has gas that leaks catch fire; false if none does |
| `burn_car()` | has a car near the players catch fire; false if the rules have none |

A script has no files, no network and no clock. A call may take 5,000 steps
and call 256 of the functions above; lists hold 100 things and text 4,096
bytes. There are 64 calls a second, so with more players than that `tick` goes
round. A script that runs out of steps three times, or fails twenty times, is
stopped, and the world goes on without it: the server's log says why.

## Good to know

- Mods run on the server, or on your own machine when you play by yourself.
  A player's machine is sent models and places, in words, and the files. It
  reads them with the same limits, and runs nothing that is in them.
- When two mods set the same rule or item, or change the same thing of a third, the
  later has its way and the log says so, unless it says itself that it `needs` or comes
  `after` the other. `earth-mod check one.mod other.mod` tells it beforehand.
- A saved game keeps things from a mod that is not there, out of sight, until
  it is there again. What a script kept is not saved.
- A recording holds its mods and their files, and plays back without them.
- A mod is open to all who play with it, its files too. Say who made it, and
  only bring what you may give away.
