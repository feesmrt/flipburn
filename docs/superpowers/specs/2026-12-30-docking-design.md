# Docking at Harbor 1: design

**Status: steps 1 and 2 of the order below are built
(`docs/superpowers/plans/2026-12-30-docking-step-1.md` and `-step-2.md`). Of step 4 the
hatch camera and the corridor of rings are built, together with marks that refer to the
dock (`docs/superpowers/plans/2026-12-30-docking-view.md`); the floodlights are not.
Step 3 is not started.**

## Goal
Fly the last kilometre to Harbor 1 by hand and dock, with the attitude thrusters
only. A beginner should manage it on the second try, and it should still feel
like flying a 750 t ship.

Not part of this: cargo, a docking autopilot, docking as a chapter of the learning
mode, other stations. The design leaves room for them.

## What exists already
- 32 thrusters that push along and turn about all three axes (`WASDQE`, `IKJLUO`).
- Four docks with position, approach axis and nose direction
  (`mission::station::DOCKS`), at least 15 m of clearance for the straight way in.
- The hatch of the ship on its -Y side, 27 m ahead of the centre of mass. The hub of
  the station does not turn, only the ring does.

## Approaches
1. **Assisted flying by hand (chosen).** Thrusters are dosed finely and the ship
   brakes relative to the dock when no key is held. The player does everything, the
   assistance only takes away the drifting.
2. Pure physics without assistance, as in most space simulators. It is honest, but
   frustrating for newcomers. It stays available: the assistance can be switched off.
3. Autopilot docks alone. That is not a game; it would suit the player's own Rust
   program later.

## Docking mode
`Shift`+`4` switches it on and off, within 5 km of the station (all letters are
taken; `4` is the orbit autopilot and thus a relative). In this mode:

| Item | Behaviour |
|---|---|
| main engine | locked, so that a wrong key does not end in the station |
| thrusters | fine: 0.05 m/s² instead of 0.5 m/s²; hold `Shift` for full force |
| turning | slower near the port: 1°/s within 5 m, the ship's 10°/s from 50 m (was 1°/s everywhere, far too slow) |
| braking | without a thruster key the speed relative to the dock goes to zero; `H` switches this together with the rotation damping |
| nose | with aid `7` the ship lines itself up with the dock; target is the dock, not Mars |
| dock | the nearest free one; `Tab` chooses another |
| time warp | at most 10x |

The braking distance at 0.05 m/s² is 10 m from 1 m/s and 40 m from 2 m/s.

## Display
The course lens becomes a docking display (same place, same style):
- a cross for the sideways offset of the hatch from the approach axis, a ring for the
  angle error, both green when they are good enough;
- distance and closing speed, large; the speed turns amber when braking with fine
  thrusters would no longer be enough, and red before a collision;
- in the 3D view a corridor of rings along the approach axis.

A second camera at the hatch looks along the approach axis (key `1` again).

## Contact
All values refer to hatch and dock, not to the centre of mass.

| Contact | Condition | Result |
|---|---|---|
| docked | closing at most 0.3 m/s, sideways at most 0.5 m and 0.1 m/s, angle at most 5° | clamps close, the ship is pulled in and moves with the station |
| bump | anything else up to 2 m/s | the ship bounces off, message says what was wrong |
| crash | faster | the explosion that already exists |

The limits are generous on purpose and can be tightened later. `Shift`+`4` undocks:
clamps open and the ship is pushed off with 0.2 m/s.

The station gets a simple collision body of boxes, cylinders and a turning ring,
checked against the model. Contact is computed in fixed control steps, so it does not
depend on the frame rate; the relative path within a step is tested, not only its end.

## Where it goes
- `sim`: `docking` (relative state of hatch and dock, contact, bounce, docked state),
  braking relative to a moving point, collision body.
- `mission`: mode, display values, texts, help page, saves (docked at port n).
- `game`: key, display, corridor, hatch camera.

## Checks
- Braking and drift recomputed independently; same result at every frame rate.
- Every dock can be reached with fine thrusters; planted errors (too fast, tilted,
  sideways) give exactly their result.
- No fast ship passes through the collision body.
- Saving and loading while docked is exact to the bit.
- Played through as a scripted run, then by the user with keyboard and mouse.

## Order
1. Mode, braking, display (can be flown at once, still without contact)
2. Contact, docking, undocking, saves, station actions (refuelling first)
3. Collision with the rest of the station
4. Hatch camera, corridor, floodlights that light the station

## Decided
1. Bumps: the ship only bounces off, with a message. No damage for now.
2. After docking the player chooses from a list of actions at the station. There will be
   several over time; the first and for now only one is refuelling. Step 2 therefore builds
   the list so that an action can be added without touching the docking itself.
3. Later the player can write a docking program in Rust, as a completely optional task for
   those who no longer want to dock by hand. Docking by hand always stays possible, and no
   chapter or progress depends on the program. For this the program gets the same values as
   the display (`sim::docking::Relative`) and answers with the same inputs as the keys
   (thrusters and rotation), so that nothing has to be rebuilt for it. Not part of steps 1 to 4.
