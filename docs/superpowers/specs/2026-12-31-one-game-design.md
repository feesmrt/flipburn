# One game instead of two

Step 2 of the living system. Agreed with the user on 2026-12-31: the system failure (chapters 1 to
4) is only the prologue; after it the same ship flies on freely with the player's programs. The
details marked (call) were decided by the main session during the night, to be judged by the user.

## Why
The prologue shows what programming the ship can do. The free game is where one wants more: a
better defence, power, sight. Two separate games cannot give that.

## Approaches
- **Hand over a save from the learning mode to the free flight:** simple, but two sets of saves and
  the programs stay behind.
- **Everything always free, programs only as an extra:** no reason to write any.
- **One journey with stages (chosen):** the voyage knows how far the story is; the same save, ship
  and programs go on.

## Stages (`mission::Stage`, saved with the flight)
| Stage | When | What applies |
|---|---|---|
| `Free` | started with `free` | everything works, no programs: as the free flight today |
| `Outage` | chapters 1 to 4 | as the learning mode today |
| `Open` | chapter 4 done | this design |

`Voyage::learning()` means `Outage` (and what tests set up by hand) and is false in `Open`.
`Voyage::story()` is true in `Outage` and `Open`: what depends on the player's programs asks this.

## Starting (call)
- Without an argument the game is the story. `free` starts the free flight with every ship;
  `outage` still works and means the story. `FLIPBURN_OUTAGE=0` / `1` likewise. Both keep their own
  save files, so nothing the user has is lost.

## Going over to `Open`
As soon as chapter 4 is done, in flight, without a break: position, time, propellant stay. A save
whose progress already has chapter 4 goes over when it is loaded. Harbor 1 reports, in at most two
sentences: they saw the engine flare and send an emergency autopilot; it does 0.1 g at most, and
docking is up to you. A state to return to after a crash is kept at that moment.

## What applies in `Open`
- **Flight:** stations, docking by hand, legs, map, preview, reference: all as in the free flight.
  By hand the full thrust of the ship.
- **Emergency autopilot:** at most 0.1 g for every plan, leg and replanning (`Voyage::
  autopilot_limit() -> Option<f64>`). The displays offer no more; at the limit a hint says why.
  Written so that a better autopilot (own or bought, later) lifts the limit.
- **Programs of chapters 2 to 4 go on flying the ship:** `A`/`D`/`H`/lever, the pointing aids, and
  the engine program, now on `Shift`+`,` (in `Outage` both `,` and `Shift`+`,`), as `,` switches the
  reference here.
- **Three projects in any order:** scanner, defence, solar arrays are all unlocked at once. Until
  one is solved: no scanner, no names and distances of far bodies (as today); arrays stay
  folded and the battery never falls below its reserve (as today); guns only by hand (`F`, `Tab`).
- **Solved, the program really does the job:** it steers the arrays, and it is the automatic
  defence (`Shift`+`P`) in real swarms, not only in practices. If it crashes, the guns fall back to
  by hand with a message.
- **Swarms** come by the setting, but only once the defence is solved (call: whoever cannot defend
  yet should not lose the ship).
- **Practices** of the projects stay harmless: hull and rounds afterwards are what they were before.
- **Board:** in `Open` only one line with the state of the projects, e.g. "Projekte: Scanner 0/3 ·
  Abwehr 1/3 · Solarzellen fertig · Punkt: Terminal"; the whole board while a practice or
  exercise runs, a notice is up or the terminal is open.
- **Saves, restart:** `Enter`, `R`, crash as in the free flight. "Start from scratch" in the menu
  still erases programs and begins with the prologue.
- **Help:** in `Open` the pages of flight, docking, map and the learning page.
- The ship is always the Kestrel for now, but nothing new may assume it.

## Not part of it
Buying programs and money come with trade (step 4): each program then has a source, own or bought.
Larger programs come in step 7.

## Done when
A scripted run goes from the end of chapter 4 into the free game, flies with the emergency autopilot,
docks, saves, loads and goes on; results stay independent of the frame rate; all former tests
of the free flight and of chapters 1 to 7 stay green without loosened limits.
