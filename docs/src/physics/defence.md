# Asteroid defence

Swarms of rock, the guns (PDCs) on the hull and the damage they are to
prevent. The numbers are the Kestrel's; places of the guns, rounds and toughness
of the other ships are in `mission::fleet`. Real asteroid fields are almost empty: **these swarms are invented**.
The orbit data of the game has no such objects.

What the player sees and does is in [Asteroid defence](../guide/defence.md), how
it is drawn in [Ship, station and blast](../rendering/ship-station-blast.md).

| Where | What |
|---|---|
| `sim::debris` | rocks and rounds, hits, breaking |
| `sim::hull` | the ship as convex shapes |
| `mission::defence` | guns, fire control, swarms, hull, schedule, save, display data |
| `mission::defence::{shapes, effects}` | rock meshes, tracers, sparks, dust (looks only) |
| `game/src/{guns, rocks, defence_hud}.rs` | drawing, marks, keys |

## Rocks and rounds

Rocks and rounds are kept **relative to the ship** in ecliptic axes and move
once per tick of 1/64 s. Seen from the ship, its own thrust shifts all of them
alike: by `-a·dt²/2` in place and `-a·dt` in speed. The thrust is the one the
ship's control step really gives (`Vessel::thrust_ahead`), not a difference of
heliocentric positions, which would be far too coarse. So a rock that was aimed
at the ship misses once the engine is cut. Differences of gravity are left out:
a swarm lasts about a minute. Hits never move the ship, and the guns have no
recoil.

Hits are swept, so a round cannot tunnel through a rock although it moves 23 m
per tick. A rock strikes if its path in the body frame touches the shapes of the
hull. The shapes are a row of octagonal slices; a test checks that they enclose
the whole mesh of `kestrel.glb` with the solar arrays folded. Unfolded arrays are
not part of them: rocks pass and guns fire through.

| Size | Radius | Rounds to break | Breaks into | Damage |
|---|---|---|---|---|
| small | 0.6 m | 3 | dust | 6 % |
| medium | 2 m | 20 | 2 small | 18 % |
| large | 5 m | 90 | 3 medium | 45 % |

Chance comes from a small generator with a seed, used only in the order of the
events. So the outcome does not depend on frame rate or time warp.

## The guns

Four mounts from `tools/pdc/mounts.json`. A gun turns and raises at 120°/s
within an elevation of -10° to 85° and never fires while the ship is in the way.
Together they reach more than 99 % of all directions, two of them more than
90 %. Idle, they rest along the hull, pointing aft.

Rounds leave at 1,500 m/s, 40 per second and gun, with a scatter of 1.2 mrad,
and the guns open fire within 3 km. There are 6,000 rounds on board.

**Aiming ahead.** The ship's thrust shifts round and rock alike, so it drops out.
With the rock at `p` (relative to the trunnion), its velocity `v`, the round's
speed `S` and the barrel length `L` from the trunnion, the flight time is the
positive root of

```text
|p + v t| = S t + L
```

a quadratic equation. The gun points at `p + v t`.

**Automatic defence** (on by default) takes the rocks that are on their way to
the ship, the most urgent first. A large rock gets three guns, a medium one two,
a small one one; guns left over help. A gun stops while the rounds already in
the air should be enough, which gives bursts.

**By hand** the player chooses a rock and holds the fire key; all guns that can
see it aim ahead by themselves. A program (`Gunner`, for the story) can
take the guns instead: it chooses a rock, names the point to fire at and says
whether a gun may fire. It is asked eight times per second of simulated time and
only while the automatic defence is on and the fire key is not held. Besides
place, speed and size it learns how close each rock will pass the ship's centre
(`miss`, none if it never gets closer than now) and when (`time`), both within
90 s and with the ship's thrust. A program's shot is only fired within 3 km.

## Swarms

A swarm is a stream of 9 to 12 rocks from one side, at 150 to 300 m/s. It comes
in three waves, at the alarm and 9 and 18 s later, each 6 to 10 km away. In each
wave about 45 % meet the ship as it accelerates at that moment, about 25 % meet it
if it switches its engine off (or, coasting, on with 3 m/s²), the others pass by.
So evading helps against the rocks in sight, not against the whole stream.

The setting is none, rare (one swarm per leg, the default) or often (three). A
leg's swarms are due at whole ticks within boost and brake, drawn from a seed of
journey and leg. A swarm only comes while the autopilot flies, more than
100,000 km from any planet (and so from any station); at a bad moment it is put
off by a minute. A **practice alarm** can be called at any time in free flight,
more than 10 km from every station.

At the alarm the clock stops exactly at the due tick, the time warp falls to 1x
and stays there until the swarm is gone.

## Damage

The hull has 100 %. At 0 the ship is destroyed, and `R` leads back as after any
crash. Docked, a station repairs 2 % per second and loads 256 rounds per
second, both free.

A save holds hull, rounds, mode, the schedule and a running swarm with its
rounds. A save from before has a whole hull, a full magazine and automatic
defence.

In the story there are no guns and no swarms until the defence program is solved, except in a practice of
chapter 6 (see below). The ship never explodes there.

## The practice of the story

A practice has six rocks aimed within 4 m of the ship's centre (three medium,
three small), arriving 20 s after the alarm and then every 7 s in shuffled
order, and three medium ones that pass more than 200 m away but get there
sooner or in between. The aimed ones fly at 90 to 130 m/s.

A rock on a collision course with a ship that does not accelerate keeps the same
bearing, so shooting at where it is would hit it anyway, and aiming ahead would
teach nothing. A practice therefore **pretends an acceleration of 2 m/s²** in a
random direction: rocks and rounds are shifted as if the ship burned, so the
rocks cross the view. The ship itself is not moved. The lead of a round stays
exactly `p + v t`, because the acceleration shifts both alike.

The magazine holds 1,900 rounds. A practice is passed with at least 76 % hull;
otherwise the report names the most frequent mistake seen (no target, passing
rock, wrong order, no lead, wrong lead, never fired, too many hits).

200 practices each, run by `defence_balance.rs` with programs written in Rust
(`crates/bord/tests/defence.rs` runs the real player code):

| Program | Passed |
|---|---|
| the tasks as asked (simple lead) | 99.5 % |
| better lead (time worked out again) | 100 % |
| no lead | 4 % |
| takes the rock that arrives last | 16 % |
| takes the smallest time, coming or not | 29 % |
| takes the first one on course in the list | 72 % |

## Balance

200 seeded swarms each (`crates/mission/tests/defence_balance.rs`, run it with
`--nocapture`):

| Defence | Thrust | Survived | Hull lost | Hits | Rounds, mean (most) | Seconds, 5 % / median / 95 % |
|---|---|---|---|---|---|---|
| automatic | 0.3 g | 100 % | 0.2 % | 0.01 | 1180 (1913) | 55 / 68 / 87 |
| automatic | none | 100 % | 0.3 % | 0.02 | 1202 (2294) | 56 / 69 / 85 |
| nothing | 0.3 g | 67.5 % | 80.0 % | 6.03 | 0 | 48 / 64 / 80 |
| nothing | none | 67.5 % | 80.0 % | 6.03 | 0 | 48 / 64 / 81 |

The durations of "nothing" include swarms cut short by the end of the ship.

Evading in the Kestrel at 0.3 g, three seconds after the alarm:

| Pilot | Hull lost without guns | Rounds with the automatic |
|---|---|---|
| flies on | 80 % | 1180 |
| cuts the engine once | 57 % | 846 |
| turns the nose aside, engine on | 27 % | 439 |
| switches the engine whenever fewer rocks would strike | 0 % | 0 |
