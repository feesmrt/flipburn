# Asteroid defence: guns (PDCs), swarms and a chapter to program them

Asked for by the user on 2026-12-31: weapon design, guns on the ship, asteroids to fend off, defence by hand, then
as a programming task. The user sleeps and wants all five steps without questions; every choice below is ours and
stays open to change. Own design throughout, nothing copied from an existing work.

**Goals:** a threat that gives flights tension; a visible, satisfying gun; code of the player that aims it.
**Not goals now:** torpedoes, enemies, damage to single systems, collision with real minor planets, any change to
flight paths by hits or recoil. Real asteroid fields are almost empty: swarms are invented, and the book says so.

## 1. The gun
`tools/pdc/` builds `crates/game/assets/pdc.glb` (Git LFS) with the tools and materials of the ship. Nodes:
`Base` (fixed) > `Turret` (turns about its up axis) > `Cradle` (raises) > `Barrels` (spins); empty `Muzzle`. Six
barrels, angular armoured housing, ammunition feed, small sensor eye. About 4 m across, barrels about 3.5 m long.

## 2. On the ship
The ship model stays as it is. Four hardpoints in a table in `mission::defence::mounts` (position, up axis), placed
on the hull so that together they see nearly every direction. A gun never fires through the own ship: elevation limits
plus a line test against simple shapes of the hull, checked against `kestrel.glb` by a test. Traverse 120 degrees/s.

## 3. Swarms
- Module `sim::debris`: rocks and rounds as `f64` positions and velocities **relative to the ship** in ecliptic axes,
  moved once per control step (1/64 s). The ship's own thrust shifts them, so cutting the engine or thrusting sideways
  makes rocks miss. Gravity differences are left out (minutes, kilometres).
- 5 to 14 rocks, three sizes (radius 0.6, 2, 5 m), from 6 to 10 km away, 120 to 300 m/s relative; about 60 % are aimed
  at the ship as it accelerates now, the others pass by. Large ones break into three, medium into two, small to dust.
- Seeded from the leg, scheduled in whole ticks: the result never depends on frame rate or time warp. One swarm per
  leg ("rare"), three ("often") or none; setting in the pause menu, default rare. Only during boost and brake of an
  autopilot leg, more than 100,000 km from any planet or station; never while docking or docked. The time
  warp falls to 1x at the alarm. Practice alarm at any time in free flight away from stations.
- Hull 100 %: a hit costs 6, 18 or 45 %. At 0 the ship explodes (existing crash and `R`). Docked, a new
  station service repairs, another reloads, both free, like refuelling.
- A bare `Voyage` has no swarms unless told so: existing tests and flights stay bit for bit the same.

## 4. By hand
- Rounds 1,500 m/s, 40 per second and gun, small seeded spread, used within 3 km. 6,000 rounds on board.
- Automatic defence is on by default in free flight, so nobody has to program or shoot; it can be switched off.
- By hand: `Tab` or a click on its mark chooses the rock, holding a key or button fires; the guns aim ahead
  by themselves. Out of letters: `Ctrl` held fires, `Shift`+`Tab` back, `Shift`+`P` automatic on/off,
  `Shift`+`B` practice alarm. Change if one is taken, and keep the learning mode's keys.
- Display: alarm with count and time to the first hit, hull, rounds; brackets on rocks, red if on a collision course,
  the chosen one emphasised. Tracers, muzzle flash, sparks, breaking rocks, spinning barrels. Hidden in the map.

## 5. Chapter 6 "Defence" of the learning mode (the planned orbit chapter moves back, today to 8)
File `defence.rs`, opens after the scanner. Practice swarms, gentler than in free flight; being hit
costs hull but in the learning mode the ship never explodes: at 0 the drill starts again.
1. **Will it hit?** `on_course(r: &Rock) -> bool`: comes closer and passes nearer than the ship is long.
2. **Which one first?** `most_urgent(rocks: &[Rock]) -> Option<usize>`: least time to the hit among those on course.
3. **Aim ahead** `aim(r: &Rock) -> Vector`: position plus velocity times flight time of the round.
4. If the framework allows a fourth task: `fire(r: &Rock, error: f64) -> bool` saves ammunition; otherwise it
   is part of task 3 as a given function.
The guns do exactly what the code says. Each task has a template, three hints, fixed checks, one check in flight, a
shorter way of writing it afterwards, answers of the board computer, German and English.

As built (stage D): three tasks, `fire` is given in the template; one check in flight, for task 3 (the whole program
takes the guns). The second task is a bug hunt. A practice pretends an acceleration of the ship, because otherwise a
rock on a collision course stays on one bearing and needs no lead. It is failed below 76 % hull (not only at 0), with
1,900 rounds, and starts again after ten seconds.

## Order of the work
A gun model; B `sim`/`mission` logic with tests; C drawing, input, sounds none; D chapter; each checked and committed
on its own. Frame time during a swarm at most 1 ms above that without.
