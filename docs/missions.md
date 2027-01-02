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
- **Several things at once** is a scene that lists things to do in any order.
  Friends in one group share them out: each sees the nearest one that nobody
  else is at, and can choose another under "Jobs" on the phone.
- **Comes after**, on the sheet "Name, start and sharing", says which of your other
  missions has to be over first, and how it has to have gone. Whoever has the same
  name in both is the same person. What a line, an answer or another way on is there
  for can be "An earlier mission went so", or that it did not.
- **On the phone** makes a talk a call: the phone rings wherever the player is. A
  mission whose first scene is a call is offered by ringing up. Somebody can also
  write to the player, as something that happens.
- **Two teams** play against each other. Points are given for what is done, and
  the last scene asks who is ahead.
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

One with things to do side by side, something to mend, something to take a
picture of, and two teams:

```text
scenario the-square
title The square
start 34.01413 -118.49999 315
cast ann 34.01420 -118.50008 135 | Ann
sight arch 34.01500 -118.50100 9 6 | the old arch
object pump pool-pump 34.01450 -118.50050 90 broken needs wrench | the pump
team red | Red
team blue | Blue
step talk ann | Talk to Ann.
say The pump is broken, and nobody has a picture of the arch.
answer We will see to both.
do give wrench 1
answer Not today.
then leave
step tasks | See to the square.
task photo arch | Take a picture of the arch.
do score 1
task repair pump | Mend the pump.
do score 2
task direct 34.01480 -118.50120 8 | Direct the traffic.
do score 2
way late wait 600
step leads red | Ann counts.
then red-won
way blue-won leads blue
way level wait 3
end red-won | Red wins.
end blue-won | Blue wins.
end level | Nobody wins.
fail late | The square is as it was.
```

## A story of several missions

A mission can come after another, and go by how that went. Ours is the story of the
Petrel: six missions, of which a player sees five, as
[`who-cut-the-rope`](../missions/who-cut-the-rope.scenario) leads on in two ways.
This one follows from the parcel above:

```text
scenario the-tower
title What was in the parcel
start 34.01413 -118.49999 315
story the-parcel
after the-parcel
cast ann 34.01500 -118.50100 135 later | Ann
step call ann | Answer your phone.
say It is Ann.
say I have opened the parcel.
need done the-parcel/returned
say I know that you have my parcel.
need done the-parcel/kept
answer I am coming.
do come ann
do message ann I am by the lifeguard tower.
answer I cannot hear you.
then leave
step talk ann | Go to Ann by the lifeguard tower.
say Well?
answer What was in it?
need done the-parcel/returned
then told
answer Here it is, after all.
need done the-parcel/kept
then late
answer Never mind.
then leave
end told | It was a cake. There is one piece left, and it is yours.
end late | It was a cake. It has been a while.
```

| Line | What it is |
| --- | --- |
| `story NAME` | The story it belongs to. Whoever has the same `cast` name in two missions of a story is the same person: they look the same and think of the player as they did. The name of the first mission will do, where that has no `story` line |
| `after FACT...` | It is offered once one of these holds. Of several such lines, each has to |
| `supposing FACT...` | Facts taken to hold while it is tried alone |
| `step call WHO \| Text` | A talk on the phone. Who rings is not met, and need not be anywhere near. As the first step it is how the mission is offered: some time after the last one is over, the phone rings |
| `do message WHO TEXT` | They write to the player's phone |
| `need done FACT`, `need not-done FACT` | After a `say` or an `answer`, in a `way` or a `when`: only where that holds, or does not. Every talk needs one `say` and one `answer` without a `need` |

A fact is the name of a mission, which has been done; or that and `/` and the name of an
ending or of something noted with `do mark`, such as `the-parcel/kept`. What counts is how the
mission went the last time. At most 12 facts stand in the `after` and `supposing` lines of one.

Whoever lets it ring is rung up again later, and can ring back under "People I know" on the
phone. "What came of the others", under "Jobs", tells how each mission ended. Friends on a mission
together go by what whoever took it on did before.

**What is in it**

| Line | What it is |
| --- | --- |
| `cast NAME LATITUDE LONGITUDE HEADING [on HEIGHT] [later] \| Name` | Somebody. `later` is not there until `do come` |
| `thing NAME LATITUDE LONGITUDE [on HEIGHT] [like ITEM] \| the name` | Something to find. Like an item, it is that item in the hand |
| `sight NAME LATITUDE LONGITUDE UP SIZE \| the name` | Something of the map to take a picture of: how high its middle is above the ground, and how large it is, in metres |
| `object NAME MODEL LATITUDE LONGITUDE HEADING [broken] [needs ITEM] [on HEIGHT] \| the name` | A model of the library that can be mended, broken or kept whole. It may take a tool to mend |
| `team NAME \| Name` | A side that scores. Players are shared out among the teams, and can go over to another |
| `place VEHICLE LATITUDE LONGITUDE HEADING` | A vehicle that stands ready |
| `stage NAME` | Names the step after it, and is a place to go on from when it goes wrong |
| `end NAME \| Text`, `fail NAME \| Text` | How it ends, and how it goes wrong |

**What there is to do**, in `step GOAL | Text`, `way NEXT GOAL` and `when GOAL`

| Goal | Done when the player |
| --- | --- |
| `talk WHO` | has talked to somebody (steps alone) |
| `reach LATITUDE LONGITUDE METRES` (`stand` on foot alone), `arrive WHO LATITUDE LONGITUDE METRES` | or somebody who is with them comes there |
| `near WHO METRES SECONDS`, `far WHO METRES` | keeps near somebody, or is so far away |
| `escort WHO LATITUDE LONGITUDE METRES`, `disheartened WHO` | brings somebody there who follows, and who loses heart when they are frightened, hurt or driven hard; or they have none left and go no farther |
| `take THING`, `have ITEM COUNT` | picks it up, or has so many |
| `seen WHO SECONDS` | has been in somebody's sight for so long. They see ahead of them, less far in the dark and past somebody who crouches, and look round now and then |
| `photo WHAT` | takes a picture with the phone that shows a sight, an object or somebody, near and free enough to be known |
| `repair OBJECT` | mends it by staying at it with Use |
| `defend OBJECT SECONDS`, `ruined OBJECT` | has it whole for so long; or it is broken |
| `direct LATITUDE LONGITUDE CARS` | stands in the middle of a junction until so many cars went by |
| `tasks [COUNT]` | has done all the `task GOAL \| Text` lines after the step, or so many of them |
| `score POINTS`, `leads TEAM` | has so many points in their team; or that team is ahead of all others |
| `harm WHO` | hurts somebody |
| `wait SECONDS` | has let so much time go by: in a `when`, since the mission was taken on |
| `stunt KIND SIZE` | does one: `wheelie`, `stoppie`, `jump`, `drift`, `base-jump` or `skim` for so many metres, or so many `flips` |
| `enter`, `exit`, `travel METRES`, `sprint SECONDS`, `jump COUNT`, `swim METRES`, `drive METRES`, `speed KM_PER_HOUR` | does so |
| `ride VEHICLE METRES`, `try ITEM` | goes so far in that kind of vehicle; uses that item in the hand |

**What it does**, in `do` lines after a step, an answer, a `way`, a `when` or an `end`

| Line | What happens |
| --- | --- |
| `pay CENTS`, `give ITEM COUNT`, `take ITEM COUNT` | Less than nothing is paid by the player |
| `follow`, `stay`, `come`, `go`, `dance` with `WHO`; `send WHO LATITUDE LONGITUDE` | Somebody does so |
| `thank WHO`, `wrong WHO` | They think better or worse of the player |
| `raid WHO OBJECT` | Somebody goes to break it, until they are knocked down |
| `menace WHO WHOM` | Somebody goes after another who is brought along, until they are knocked down. One who was `later` needs `do come` first |
| `break OBJECT` | It breaks |
| `score POINTS` | The player's team gets so many |
| `mark WORD` | It is noted. `need mark WORD`, `need no WORD`, `need money CENTS` and `need item ITEM COUNT` ask for it |
| `tell TEXT` | The player reads it |
| `message WHO TEXT` | Somebody writes it to the player's phone |
| `weather KIND`, `weather any` | The weather, in the words the game has for it: `a storm`, `fog`, `partly cloudy`. `any` lets go of it |
| `hour HOUR` | The hour of the day, 0 to 24 |
| `event KIND [SIZE]` | One of the events below, near the player |

| Event | How strong |
| --- | --- |
| `quake` | Magnitude 4 to 8 |
| `surge`, `tsunami` | 0.5 to 5 and 1 to 10 metres |
| `power-cut` | 10 to 600 seconds |
| `landslide`, `water-main`, `gas-leak`, `sinkhole`, `wrong-way`, `bees`, `lost-hiker`, `landing`, `ditching`, `waterspout` | |

## A place to practise in

A scenario that is no mission and has a `practice` line is a place where nothing counts. Ours is
`scenarios/try-it-out.scenario`, at the airport. The menu leads there, under Things to do, and
back again.

| Line | What it is |
| --- | --- |
| `practice METRES` | How far from its start a player may go. Nobody who practises is harmed |
| `lend ITEM [COUNT]` | What they carry there. Their own things wait for them |
| `place VEHICLE LATITUDE LONGITUDE HEADING` | A vehicle that stands there. It never runs dry, and is put out again when it is wrecked or left far off |
| `step tasks \| Text`, then `task GOAL \| Text` | What there is to try, in any order |

To try another of your own: `earth-client --scenario-file FILE`. Players cannot pass one on, since
it could lend them anything.

## On a server

What players share is kept with `--challenges FILE`. A mission from a player has
at most 12 people, 12 things, 12 sights, 12 objects,
4 teams, 6 vehicles, 12 tasks to a scene, 40 scenes, 24 `when` lines and 6
endings, and no script or rules of its own. A mod can bring missions too: see
[modding](modding.md).

| Rule | |
| --- | --- |
| `missions.made_events` | Whose missions may change the weather, the hour and the ground: 0 nobody's, 1 those of moderators and of whoever hosts (to begin with), 2 everybody's |
| `missions.rings_after_s`, `missions.rings_for_s` | How long after the last mission somebody rings up about the next, 45 seconds, and for how long it rings, 25 |
| `missions.rings_again_s`, `missions.rings_back_s` | How long until they try again where nobody answered: 240 seconds about a new mission, 12 in the middle of one |
| `missions.made_pays` | 1 lets them pay and hand things over for good; 0 to begin with |

What a mission hands a player on the way is lent, and goes back when it is over.
