# A station at Mars: design

**Status: built on 2026-12-30 (plan `../plans/2026-12-30-mars-station.md`). Added while building:
the autopilot holds its place 3 km behind the station after the arrival, and the time warp falls
to 1x just before it.**

## Goal
A second station in orbit around Mars that looks different from Harbor 1, where the autopilot
arrives and the player can dock and refuel.

## Approaches
1. **Depot 2 from the existing kit (chosen).** `tools/station/stations.py` already describes a fuel
   depot: long truss, tanks, two docks, no ring. It looks clearly different and fits refuelling.
2. Shipyard 3 from the same kit. Also ready, but it suits a later repair or upgrade action better.
3. Harbor 1 a second time. Cheapest, but two equal stations would be dull.

## Behaviour
- Circular orbit at the parking radius of Mars flights (`flight::parking_radius`). For a flight to
  Mars the station is about 3 km from the arrival point at the moment of arrival, so that docking
  mode (5 km) works at once.
- The orbit is fixed for the whole journey. After replanning the arrival time differs, so the
  autopilot aims at the place where the station will be then; the station never jumps.
- Docking, bumps, refuelling and saves work as at Harbor 1, with two docks instead of four.
- Ship view and map show both stations; in the map `Tab` and a click reach both.
- Old saves load; Harbor 1 stays exactly where it is.

## Where it goes
- `sim::Station` gets the body it orbits instead of the fixed Earth.
- `mission::station` becomes a list of stations: name, file, radius, ports, with or without ring.
  Docking mode picks the nearest station, saves store which one it is.
- `game` loads a model per station and draws only what is in range.
- `tools/station/export.py` exports the depot; the model goes into Git LFS.

## Checks
- Every start date in a sample arrives within 5 km of the station, also after replanning.
- The test pilot docks at both docks of the depot; model and dock positions agree.
- Memory and frame time against today; pictures of ship view and map in both languages.

## Not part of this
Flights onward from Mars: see `2026-12-30-endless-flights-design.md`.
