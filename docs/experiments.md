# Experiments on the town

An experiment lives through the same stretch of the town many times, with nothing drawn, and
changes one rule or condition from one time to the next. What it counted comes out as tables that a
spreadsheet or another program can read.

```
cargo run --release -p earth-server -- --list-experiments
cargo run --release -p earth-server -- --experiment closed-street
```

The tables are then in `results/closed-street/`:

| File | What is in it |
| --- | --- |
| `summary.csv` | Each measurement in each setting: the mean of the runs, how far they lie apart, the 95 % interval, the difference from the first setting with its own interval, and the drift |
| `rows.csv` | Every stretch of time of every run, as it was counted |
| `columns.csv` | What each column is, its unit, and how a run's rows come to one number |
| `about.txt` | What was run: build, physics, steps a second, seeds, rules |

`--cores N` says how many runs go on at once (all cores otherwise; the tables do not depend on it),
`--runs N` how often each setting is lived through, `--seed N` which seeds, `--steps 60` how many
steps a second the world goes (20 otherwise, and the game 60), `--physics avian` the other physics library, and `--rule NAME=VALUE`
a rule for every run.

## The examples

Santa Monica, downtown and on the pier. What came out is from four cores on a cloud machine with other
work going on, so a run may take less time where yours is quiet.

| Name | What is changed | What came out | Minutes |
| --- | --- | --- | --- |
| `closed-street` | Santa Monica Boulevard shut between 4th and 5th Street, or not | The boulevard beside the closed block carries about half (203 to 98 and 207 to 115 vehicles an hour). The streets beside it do not fill up measurably | 14 |
| `rush-hour` | From half to three times the usual traffic | The boulevard fills up to about 330 vehicles an hour one way and then no further, while the mean speed falls from 6.0 to 3.7 m/s | 17 |
| `dark-signals` | The signals out, or not | A fifth to a quarter fewer vehicles get along, and past 4th Street takes 23 s longer (14 to 33) | 10 |
| `rain-on-the-promenade` | Clear, drizzle, rain, storm | 82 people about in fair weather, 79 in drizzle, 33 in rain, 13 in a storm. Vehicles are as fast as before within what chance makes of it | 9 |
| `pier-crowd` | From the usual number of people to 200 times as many | @PIER@ | @PIERMIN@ |
| `earthquake-damage` | No earthquake, and magnitude 5.5 to 7.5 | @QUAKE@ | @QUAKEMIN@ |

## How far the numbers can be trusted

**The same each time.** The same experiment with the same seeds gives the same tables to the last
digit, on any number of cores. That is tested. It holds for one build on one kind of machine: a later
build plays the town a little differently, as with replays.

**Good for comparing settings, not for predicting Santa Monica.** Nothing here was fitted to counts
made in the real town. How far each example goes:

| Name | Compare its settings | Take its numbers for real ones | Why |
| --- | --- | --- | --- |
| `pier-crowd` | Yes | The speed, roughly | How people slow down in a crowd follows a published curve (Weidmann, 1993: 1.34 m/s alone, at most 1.2 people a second and metre of width). How many are out is a rule, not a count |
| `dark-signals` | Yes | No | Drivers take turns as at a stop in all directions, which is what the law asks. The times hang on how few a junction lets through, see below |
| `closed-street` | On the boulevard, yes | No | Drivers have no journey to make. They find the street shut at the junction before it and turn off at random, so nobody takes another way in good time and the streets beside it get less than they really would |
| `rush-hour` | Up to twice the usual traffic | No | A junction lets through about 165 vehicles an hour and lane. With real drivers it is about 1,900 for each hour of green, so 700 to 900 by these signals: this town's junctions jam about five times too early |
| `rain-on-the-promenade` | Only as a check | No | How many stay in is a rule of the game, so the table shows that rule and not a finding. That traffic keeps its speed in rain is a result, but real drivers slow down by a few percent, and five runs cannot tell so little |
| `earthquake-damage` | Yes, by order | No | Strength falls off with distance by a formula of the usual form, and what a wall bears is one curve for each kind of wall. Real damage hangs on soil and on how each building was made, which the map does not know |

**What holds for all of them**

- **How sure a number is** stands beside it: the 95 % interval of `summary.csv` covers chance, who is
  out and who turns where. It does not cover what the model leaves out.
- **Differences are surer than numbers**, because run 3 of one setting has the seed of run 3 of every
  other.
- **Steps a second hardly matter.** Four runs of downtown traffic with 20 and with 60 steps a second
  had 5.4 and 5.1 m/s of mean speed and 1,421 and 1,428 crossings of junctions, well within the
  intervals.@SIXTY@
- **The town is there only near who looks.** Vehicles are put out within about 230 m of the watched
  places and taken away at 300 m, and people within 150 m. A jam cannot grow longer than that, and as
  soon as one vehicle leaves, another comes.
- **It is the same number of vehicles throughout.** There is no morning wave that builds up and runs
  off, and nobody stays at home because the roads are full.

## Writing one

An experiment is a text file, and `--experiment FILE` runs it. This is the closed street, shortened:

```
experiment closed-street
title Traffic after Santa Monica Boulevard is closed for a block
start 34.01665 -118.49462 225
watch 34.018145 -118.496265
hour 17.5
rule traffic.density 1.5
settles 120
lasts 480
every 60
runs 8
do closing shut 34.01681 -118.49469 12 from -120
vary do closing off on
line closed_block vehicles 34.016752 -118.494622 34.016868 -118.494758
area around vehicles 34.01681 -118.49469 200
tally junctions_crossed
```

| Line | What it says |
| --- | --- |
| `experiment ID`, `title TEXT`, `about TEXT` | What it is called and what it asks. `about` may be there more than once |
| `start LATITUDE LONGITUDE HEADING [on HEIGHT]` | Where somebody stands and looks on. `on` is metres above the ellipsoid, for a pier or a bridge |
| `watch LATITUDE LONGITUDE` | Another place round which the town goes about its day |
| `date YEAR MONTH DAY`, `hour HOUR` | When it begins, by the sun |
| `rule NAME VALUE` | A rule for every run. A name that does not exist is refused |
| `settles SECONDS` | How long the town is let go before counting begins. Moments are told from then, so what was so from the start is `from` minus that |
| `lasts SECONDS`, `every SECONDS` | How long is counted, and how long each row is |
| `runs NUMBER`, `seed NUMBER` | How many runs each setting gets, and the first one's seed |
| `do NAME shut LATITUDE LONGITUDE METRES from SECOND [until SECOND]` | Shuts the streets that come that near to a place |
| `do NAME EVENT [SIZE] from SECOND` | Anything that can happen in a mission: see [missions.md](missions.md) |
| `vary rule NAME VALUES` | One setting for each value. `rain=6` gives a value a name for the tables |
| `vary hour VALUES`, `vary do NAME off on`, `vary do NAME off 5 6 7` | The same for the hour, for whether something happens, and for how strong it is |
| `line NAME WHAT FROM TO [on HEIGHT]` | Counts `vehicles`, `bicycles` or `people` that cross from one side to the other, each way |
| `area NAME WHAT LATITUDE LONGITUDE METRES [on HEIGHT]` | How many are there, how fast they go, how many stand |
| `trip NAME LINE LINE` | How long it takes from one line to another |
| `tally WHAT` | What the world counts itself: `junctions_crossed`, `roads_crossed`, `windows_broken`, `trees_down` and others |

Several `vary` lines are combined, each value of one with each of the others.

Three things go wrong easily:

- **Counting where nobody is.** Vehicles exist only within about 230 m of `start` and the `watch`
  places, and people within 150 m. Put a `watch` beside every line that lies farther off.
- **Too few runs.** If the interval of a difference holds 0, the runs do not show that there is one.
  Four times the runs make the interval half as wide.
- **Too short a time to settle.** A `drift` far from 0 says that the second half of the time had more
  or less than the first.
