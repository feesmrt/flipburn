# Asteroid defence

Now and then a swarm of rocks crosses your way on a long flight. Guns
(point defence cannons, four on the Kestrel) on the hull shoot the ones that would hit you. Left
alone they do that by themselves; you can also aim and fire by hand.

**The swarms are invented.** Real asteroids are so far apart that you would
never meet one by chance, and the orbit data of the game holds no such objects.
They are there so that something happens on the way. If you prefer the quiet
flight, switch them off under `Esc` → Settings → **Asteroids: off**.

![A swarm: the guns firing at the chosen rock](../images/defence.jpg)

## When they come

| Setting | Swarms per leg |
|---|---|
| off | none |
| rare (default) | one |
| often | three |

A swarm comes only while the autopilot flies and far from every planet and
station. At the alarm the time warp falls to 1x and stays there until the swarm
is gone, about a minute. Press `Shift`+`B` for a **practice alarm** at any time
in free flight, more than 10 km from a station. A practice swarm is as real as
any other: it can destroy the ship.

## What you see

A panel appears below the destination: how many rocks are left and the seconds
to the next impact, the state of the hull, the rounds on board and two buttons.

| Mark | Meaning |
|---|---|
| red corners with distance and seconds | will strike the ship; the five most urgent are labelled |
| small grey corners | passes by |
| double corners | the chosen rock |
| red text with an arrow at the edge | a threat out of view (the two most urgent) |

Rocks far away are drawn at least a couple of pixels large, so that you see
what you are aiming at. Marks leave the instruments free: a rock behind an
instrument has none until it shows again.

## What you do

| Key or mouse | Effect |
|---|---|
| hold `F` (or the FIRE button) | fire |
| `Tab` / `Shift`+`Tab` | choose the next / previous rock, most urgent first |
| click on a mark | choose that rock |
| `Shift`+`P` (or the AUTO button) | automatic defence on / off |
| `Shift`+`B` | practice alarm |

The **automatic defence** starts on. It takes the rocks that will hit, the most
urgent first, and leaves the others alone.

**By hand** you only choose the rock and hold fire: the guns that can see it aim
ahead by themselves. With no rock chosen they take the most urgent one. They
open fire within 3 km; a chosen rock further away says **out of range**, and the
guns wait for it. Holding fire also works while the automatic defence is on; you
take over for as long as you hold the key.

## Rocks, hits and repair

| Size | Rounds to break | Breaks into | Damage on a hit |
|---|---|---|---|
| small | 3 | dust | 6 % |
| medium | 20 | two small ones | 18 % |
| large | 90 | three medium ones | 45 % |

The Kestrel carries 6,000 rounds ([other ships](ships.md) 3,000 to 9,000); a swarm
fought by the automatic takes about 1,200. The damage is the Kestrel's: a hit
costs the Swift more and the larger ships less. A hit shakes the view and costs hull. At 0 % the ship is destroyed, and
`R` leads back to the last dock.

[Docked](docking.md#docked) at a station, `6` repairs the hull and `7` loads
rounds. Both are free. Hull, rounds, mode and a running swarm are saved with the
flight.

## Evading

The rocks fly straight; what meets you depends on your thrust. The panel tells
both: **on course 6 · engine off 3** means that six rocks strike if you fly on
and three if you cut the engine (`N` takes over by hand, which takes the thrust away). Coasting it
says *engine on* instead. Turning the nose aside helps too, but takes time.

The rocks come in three waves from one side, and each wave meets the course you are
on by then. One evasion therefore avoids only a part, and the guns do the rest;
whoever keeps watching and switches again avoids more. Afterwards `P` lets the
autopilot plan anew. It never evades by itself.

The story has no swarms until its defence program is solved. Its [chapter 6](../learning/chapters.md#the-guns-in-chapter-6)
lets you program the guns and starts practices with `Shift`+`B`; only after that
chapter are fire, choice and automatic yours there.

How it is computed: [Asteroid defence](../physics/defence.md).
