# Unlimited flights between planets and stations: design

**Status: wanted by the user on 2026-12-30 and built (`2026-12-30-endless-flights.md`); still to be
judged by the user: real mouse and keyboard and how understandable it is.**

## Goal
One continuous journey: Harbor 1 - Mars - Depot 2 - back to Harbor 1 - Venus and so on, as often as
the player likes, with one ship, one clock and one tank.

## Today
`Enter` starts a fresh journey: always at Earth, on the chosen date, with a full tank. Only `P`
plans from where the ship is, and only to the destination of the running flight.

## Approaches
1. **Plan the next leg from the current state (chosen).** `sim::autopilot::replan` already does this
   for the running destination; it gets any destination. Everything stays one physical flight.
2. A fresh journey that starts at the last destination. Simple, but clock, tank and stations would
   jump, and a save would forget the journey.

## Behaviour
- Destinations: Harbor 1, Depot 2, Mars, Venus, Mercury, Jupiter, Earth. `Z` goes through them.
- `Enter` plans from here and now, with the propellant on board. While docked the ship undocks first
  and gains distance before the main engine fires.
- A station as destination: arrival about 3 km beside it at rest relative to it, so that docking mode
  works at once. The autopilot aims at the place where the station is at arrival.
- Before departure the display shows flight time and propellant needed. If the tank is too small,
  the game says so and suggests a lower thrust; it does not start the flight by itself.
- A fresh journey from Earth with a chosen date stays available, clearly separated from `Enter`.
- Stations keep their orbits for the whole journey, whatever is flown.

## Limits
- One full tank gives about 1,800 km/s. A flight to Mars at 0.3 g takes a large part of it, so
  refuelling matters. Venus, Mercury and Jupiter have no station yet.
- Orbit data ends in 2050; a journey ends there for now.

## Checks
- A scripted journey of at least ten legs with docking and refuelling in between, over several years;
  energy and propellant recomputed independently.
- Every pair of destinations over a sample of dates: converges, does not pass through a planet.
- Same result at every frame rate and time warp; save and load on every leg, old saves load.
- Memory and time per frame do not grow with the number of legs.
