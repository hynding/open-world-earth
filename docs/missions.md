# Making a mission

A mission has people, things to find, scenes that lead to one another in more
ways than one, weather and events, and several endings. It can be made in the
game without a file or a coordinate, or written by hand. Both are the same
thing: what is made in the game is a text file that can be gone on with by hand.

## In the game

Open "Challenges and missions" with U, or from the menu, and choose "Make a
mission from here". The mission begins where you stand.

| Sheet | What is on it |
| --- | --- |
| Scenes | What there is to do, one after the other. A talk is a scene of its own |
| People, things and vehicles | Who is in it, what lies about, and what stands ready to drive |
| Weather and events | What goes on beside the scenes, by the clock or by what the player does |
| How it ends | Its endings, and the ways to go wrong |
| Name, start and sharing | What it is called, where it begins, and with whom you share it |

- **Go where it is to be.** Whoever or whatever you add stands before you, and a
  place to reach is where you are. Open the list again once you are there.
- **A talk** has up to eight lines and answers, and each answer leads somewhere: to the
  next scene, to another, to an ending, or away from it all.
- **Something else happens** as a scene is over, or an answer given: they are
  paid, somebody comes along, the weather changes, or it is noted for later.
  What was noted can be asked for by later answers and events.
- **Other ways on** lead out of a scene without doing what it asks: coming too
  near to somebody, losing them, or taking too long.
- **Try it**, from the beginning or from any scene. Once you have come to one of
  its endings you can share it, with everybody on a server or as a file.

"Make a mission of what you do from now on" makes one of free play. Go on
playing, then open the list again and choose "Make a mission of what you did".
Each place you stayed at, each ride and each talk is a scene, and weather,
earthquakes, power cuts and the sea rising are events at the time they came. What people say
is for you to write.

## By hand

The files in [`missions/`](../missions) show how it reads. `--scenario-file FILE`
starts beside one, and `--challenges FOLDER` is where the game takes files in
from. A mistake is told with its line.

```text
scenario the-parcel
title The parcel
start 34.01413 -118.49999 315
cast ann 34.01420 -118.50008 135 | Ann
thing parcel 34.01500 -118.50100 like parcel | the parcel
when wait 45
do weather rain
when wait 120
do event power-cut 60
do tell The lights are out.
step talk ann | Talk to Ann.
say Would you fetch my parcel? It is by the lifeguard tower.
answer I will.
answer Not today.
then leave
stage search
step take parcel | Find the parcel.
way late wait 600
step talk ann | Take it to Ann.
say There you are!
answer Here it is.
do thank ann
then returned
answer I could not find it.
then kept
end returned | Ann has her parcel.
do pay 2000
end kept | You kept it.
fail late | Somebody else took it.
```

**What is in it**

| Line | What it is |
| --- | --- |
| `cast NAME LATITUDE LONGITUDE HEADING [on HEIGHT] [later] \| Name` | Somebody. `later` is not there until `do come` |
| `thing NAME LATITUDE LONGITUDE [on HEIGHT] [like ITEM] \| the name` | Something to find. Like an item, it is that item in the hand |
| `place VEHICLE LATITUDE LONGITUDE HEADING` | A vehicle that stands ready |
| `stage NAME` | Names the step after it, and is a place to go on from when it goes wrong |
| `end NAME \| Text`, `fail NAME \| Text` | How it ends, and how it goes wrong |

**What there is to do**, in `step GOAL | Text`, `way NEXT GOAL` and `when GOAL`

| Goal | Done when the player |
| --- | --- |
| `talk WHO` | has talked to somebody (steps alone) |
| `reach LATITUDE LONGITUDE METRES` (`stand` on foot alone), `arrive WHO LATITUDE LONGITUDE METRES` | or somebody who is with them comes there |
| `near WHO METRES SECONDS`, `far WHO METRES` | keeps near somebody, or is so far away |
| `take THING`, `have ITEM COUNT` | picks it up, or has so many |
| `harm WHO` | hurts somebody |
| `wait SECONDS` | has let so much time go by: in a `when`, since the mission was taken on |
| `stunt KIND SIZE` | does one: `wheelie`, `stoppie`, `jump`, `drift`, `base-jump` or `skim` for so many metres, or so many `flips` |
| `enter`, `exit`, `travel METRES`, `sprint SECONDS`, `jump COUNT`, `swim METRES`, `drive METRES`, `speed KM_PER_HOUR` | does so |

**What it does**, in `do` lines after a step, an answer, a `way`, a `when` or an `end`

| Line | What happens |
| --- | --- |
| `pay CENTS`, `give ITEM COUNT`, `take ITEM COUNT` | Less than nothing is paid by the player |
| `follow`, `stay`, `come`, `go`, `dance` with `WHO`; `send WHO LATITUDE LONGITUDE` | Somebody does so |
| `thank WHO`, `wrong WHO` | They think better or worse of the player |
| `mark WORD` | It is noted. `need mark WORD`, `need no WORD`, `need money CENTS` and `need item ITEM COUNT` ask for it |
| `tell TEXT` | The player reads it |
| `weather KIND`, `weather any` | The weather, in the words the game has for it: `a storm`, `fog`, `partly cloudy`. `any` lets go of it |
| `hour HOUR` | The hour of the day, 0 to 24 |
| `event KIND [SIZE]` | One of the events below, near the player |

| Event | How strong |
| --- | --- |
| `quake` | Magnitude 4 to 8 |
| `surge`, `tsunami` | 0.5 to 5 and 1 to 10 metres |
| `power-cut` | 10 to 600 seconds |
| `landslide`, `water-main`, `gas-leak`, `sinkhole`, `wrong-way`, `bees`, `lost-hiker`, `landing`, `ditching`, `waterspout` | |

## On a server

What players share is kept with `--challenges FILE`. A mission from a player has
at most 12 people, 12 things, 6 vehicles, 40 scenes, 24 `when` lines and 6
endings, and no script or rules of its own.

| Rule | |
| --- | --- |
| `missions.made_events` | Whose missions may change the weather, the hour and the ground: 0 nobody's, 1 those of moderators and of whoever hosts (to begin with), 2 everybody's |
| `missions.made_pays` | 1 lets them pay and hand things over for good; 0 to begin with |

What a mission hands a player on the way is lent, and goes back when it is over.
