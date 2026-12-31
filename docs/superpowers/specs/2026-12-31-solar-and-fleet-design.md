# Folding solar arrays and a fleet of four ships

Approved by the user on 2026-12-31.

## Intent
The three swept radiator blades of the Kestrel look like wings, which the user
does not like. Solar arrays that unfold like a concertina replace them, and
turning them to the Sun becomes a programming task. Besides the Kestrel there
will be a small agile ship (later a fighter), a large freighter with several main
engines and a research ship. **Every ship must be able to dock.**

Own designs throughout: no shapes, names or markings from films or games.

## Stages
1. **Kestrel:** arrays and short radiators in the model, then power and controls.
2. **Several ships:** everything that is fixed for one ship today becomes a
   description of a ship. Old saves mean the Kestrel. No visible change.
3. **Models** of Swift, Albatross and Heron. **The user sees the pictures before
   they go into the game.**
4. **In the game:** choice of ship for a fresh journey, one place in the menu.
5. **Learning mode:** chapter 7 "Solar arrays"; the orbit becomes chapter 8.

## Kestrel
- Three flat boxes on the spine at the azimuths of the old blades (90, 210, 330
  degrees). From each a lattice mast grows outwards and pulls a blanket of
  hinged panels out of its box, folded in zigzag. In use the folds stay slightly
  visible, so it reads as a concertina and never as a wing.
- About 230 m² per array, 700 m² in all. Each turns about its mast.
- Folded away nothing stands out further than the tanks (10.8 m from the axis).
- Heat radiators stay, because the drive needs them: short flat ribs close to
  the axis, just ahead of the drive and its shield, glowing faintly under thrust.
  They must not look like wings or fins.
- Nodes for the game: `Array1` to `Array3` (turn about the mast), below them the
  parts of the mast and one node per panel pair, so that the game folds them by
  code. No baked animation.
- Guns, hatch and thrusters keep their places. Gun coverage is measured again
  with the arrays folded.

## Power
- Reactor and drive belong together: with the engine on, the reactor supplies the
  ship. With it off, arrays and battery do.
- Output: `1361 W/m² · 0.30 · area · cos(angle to the Sun) / r²` (r in AU), zero
  in the shadow of a planet. About 290 kW at the Earth, 125 at Mars, 11 at Jupiter.
- The arrays fold by themselves in docking mode and while docked, above 0.05 g
  and during an asteroid alarm; folding takes 12 s. Otherwise `Shift`+`T` folds and
  unfolds. They track the Sun by turning about their masts; the rest is a matter
  of the ship's attitude.
- On most of a flight the engine is on, so the arrays are seen when coasting, in
  orbit and beside a station. That is intended.
- In free flight an empty battery only shows a warning; nothing is switched off.
- Unfolded arrays are not hit by rocks and do not collide. Damage is for later.

## The fleet

| | Kestrel | Swift | Albatross | Heron |
|---|---|---|---|---|
| Role | all-rounder | small and agile, later a fighter | freighter | research |
| Length | 100 m | about 30 m | about 180 m | about 120 m |
| Main engines | 1 | 2 small | 4 | 1 |
| Agility | medium | very high | sluggish | calm |
| Range | large | short, refuels often | medium, less when loaded | largest |
| Guns | 4 | 2, forward | 6 | 2 |
| Arrays | 3 | 1 small pair | 4 large | 2 huge |

- One family: same paints (anthracite, broken white, ochre), same thruster blocks,
  same hatch, same guns; clearly different silhouettes even as a small outline.
- All have the same hatch ring, at their own place. The Albatross must be checked
  against all docks of Harbor 1 and Depot 2; if it does not fit, the stations get
  an outer dock for large ships.
- The freighter shows containers. Cargo and trade are not part of this.

## A description of a ship
Mass, tank, exhaust velocity, largest thrust, turning, hatch, thrusters, engine
nozzles, guns, hull shapes, arrays, camera distances and model file. `sim` keeps
the numbers the physics needs, `mission` the rest. A test checks each description
against its model.

## Chapter 7
Three tasks, varied in kind, one idea of Rust each that chapters 1 to 6 did not
teach:

1. `may_open(s: Situation) -> bool`: `match` on an `enum` with data. Folded above
   0.05 g, while docking and at an alarm.
2. `Array::power(&self, sun) -> f64`: a method with `self`; cosine of the angle,
   square of the distance, shadow.
3. `steer(arrays: &mut [Array])`: a loop that changes values, the short way with
   a speed limit (`MOTOR_MAX` 15 degrees per second; free flight keeps 3).

Then a check in flight, started with `Shift`+`T`: 75 s of rolling, shadow and a
pretended burn; passed with 97 % of the possible power and folded arrays in the
burn. From this chapter on the reactor only charges with the drive running; the
battery starts at 36 kWh and never drops below 4.5 kWh.

## Approaches
- **Blender scripts sharing one kit (chosen).** `tools/ship/geo.py`, `surface.py` and
  `atlas.py` already serve ship and gun; each ship gets a script of its own.
- One generator with parameters for all ships: less code, but all look alike.
- Bought or free models: licences, no family resemblance.

## Left to the builder
Exact shapes, number of panels, texture sizes, names of modules.
