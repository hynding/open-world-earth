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
| `closed-street` | Santa Monica Boulevard shut between 4th and 5th Street, or not | Of 259 vehicles an hour that used the closed block, about 50 go by the two streets beside it instead (Arizona Avenue 140 to 168, Broadway 143 to 166), which eight runs cannot quite tell from chance. The rest go round farther off or never come near, and a tenth fewer get over the junctions around | 12 |
| `rush-hour` | From half to three times the usual traffic | The boulevard carries about 550 vehicles an hour both ways at twice the usual traffic and hardly more at three times (595), while the mean speed falls from 7.6 to 4.7 m/s | 11 |
| `dark-signals` | The signals out, or not | Little: one way along the boulevard 9 in a hundred fewer vehicles get past (174 to 158 an hour, 2 to 30 fewer), the other way as many, and all the junctions around pass as many as before within the error. Drivers who take turns get through about as fast as by the signals at this much traffic | 9 |
| `left-turn-lanes` | Lanes for turning left and lights in step, each or both, at the two largest junctions downtown | With both, traffic goes at 6.3 m/s instead of 6.0, which could still be chance (0 to 0.7 more), and as many get over the junctions, 289 in five minutes, because there is room for all who come. On the boulevard at three times the usual traffic the lanes get 2 in a hundred more over (1,290 instead of 1,261 in five minutes) | 9 |
| `rain-on-the-promenade` | Clear, drizzle, rain, storm | 82 people about in fair weather, 77 in drizzle, 33 in rain, 13 in a storm. Only a storm slows vehicles down measurably, by 0.6 m/s (0.1 to 1.1) | 8 |
| `pier-crowd` | From the usual number of people to 200 times as many | Up to 120 times as many, people walk at 1.3 m/s and the number that gets past the middle grows with the number there, to 7,300 an hour. At 200 times it is 11,300 an hour, the speed falls to 0.9 m/s and more than a quarter of them stand | 14 |
| `earthquake-damage` | No earthquake, and magnitude 5.5 to 7.5 | Nothing below 6. Then 2, 60, 281 and 424 windows at 6, 6.5, 7 and 7.5, and 20 buildings that fall at 7 and 214 at 7.5 | 11 |

## How far the numbers can be trusted

**The same each time.** The same experiment with the same seeds gives the same tables to the last
digit, on any number of cores. That is tested. It holds for one build on one kind of machine: a later
build plays the town a little differently, as with replays.

**Good for comparing settings, not for predicting Santa Monica.** Nothing here was fitted to counts
made in the real town. How far each example goes:

| Name | Compare its settings | Take its numbers for real ones | Why |
| --- | --- | --- | --- |
| `pier-crowd` | Yes | The speed, roughly | How people slow down in a crowd follows a published curve (Weidmann, 1993: 1.34 m/s alone, at most 1.2 people a second and metre of width). How many are out is a rule, not a count. The paths are 2 m wide as on the map, and not the whole deck, so the crowd jams sooner than it really would, and it piles up in places |
| `dark-signals` | Yes | No | Drivers take turns as at a stop in all directions, which is what the law asks. How long each takes to look and set off is a guess |
| `closed-street` | Yes | No | Drivers go somewhere and take the way that takes the least time, and they know at once that the street is shut. Where they go is made up: real journeys through downtown were not counted |
| `rush-hour` | Up to twice the usual traffic | No | A lane lets through about 1,060 to 1,160 vehicles for each hour of green. By the usual reductions of the Highway Capacity Manual a real one of this kind, with short lines and left turns from the same lane, passes some 1,000 to 1,400. Where streets have lanes for turning left follows from their width only, and the signals have three plans for the whole town, where real ones are timed junction by junction and by who is there |
| `left-turn-lanes` | Yes | No | Which streets have a lane for turning left follows from how wide they are, as the map does not say, and when an arrow comes is made up |
| `rain-on-the-promenade` | Only as a check | No | How many stay in is a rule of the game, so the table shows that rule and not a finding. How vehicles slow down is a result, but six runs cannot tell less than about 0.3 m/s |
| `earthquake-damage` | Yes, by order | No | Strength falls off with distance by a formula of the usual form, and what a wall bears is one curve for each kind of wall. Real damage hangs on soil and on how each building was made, which the map does not know |

**What holds for all of them**

- **How sure a number is** stands beside it: the 95 % interval of `summary.csv` covers chance, who is
  out and where they go. It does not cover what the model leaves out.
- **Differences are surer than numbers**, because run 3 of one setting has the seed of run 3 of every
  other.
- **Steps a second hardly matter.** Four runs of downtown traffic with 20 and with 60 steps a second
  had 5.4 and 5.1 m/s of mean speed and 1,421 and 1,428 crossings of junctions, well within the
  intervals.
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
| `tally WHAT` | What the world counts itself: `junctions_crossed`, `arrived`, `turned_back`, `roads_crossed`, `windows_broken`, `trees_down` and others |

Several `vary` lines are combined, each value of one with each of the others.

Three things go wrong easily:

- **Counting where nobody is.** Vehicles exist only within about 230 m of `start` and the `watch`
  places, and people within 150 m. Put a `watch` beside every line that lies farther off.
- **Too few runs.** If the interval of a difference holds 0, the runs do not show that there is one.
  Four times the runs make the interval half as wide.
- **Too short a time to settle.** A `drift` far from 0 says that the second half of the time had more
  or less than the first.
