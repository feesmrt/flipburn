# Asteroid belt and large asteroids

Step 3 of the living system. The user wants the belt, large asteroids that travel through the solar
system, stations on them where one can dock and later buy ore, and an autopilot that flies around
large asteroids. Details marked (call) were decided by the main session during the night.

## Approaches
- **Invented asteroids in handy places:** easy, but the game is about the real solar system.
- **Thousands of simulated bodies:** nothing gained; the belt is so empty that one never sees two.
- **A few real large ones as full bodies, the belt as a picture on the map (chosen).**

## Bodies (`sim`)
- Ceres, Vesta, Pallas and Hygiea become bodies with real orbital elements (JPL Small-Body Database),
  radius, gravity and rotation. Their orbits are two-body ellipses from the epoch of the elements;
  the disturbance by Jupiter is left out, and the book states how large the error becomes.
- They attract the ship, one can orbit and hit them. Flying far away must not get slower by more
  than 10 % (measure): a small body may be left out where its pull is below what the
  integrator resolves, if that rule depends on the state alone and not on frames.

## Stations and destinations (`mission`)
- A station at Ceres ("Ceres-Hafen" / "Ceres Port") and one at Vesta ("Vesta-Kontor" / "Vesta
  Post") in orbit around them (call: the model of Depot 2 for both, a model of their own later).
- All four are destinations, with parking orbits that the autopilot reaches; measured over launch
  dates at 0.3 g and at 0.1 g (the later emergency autopilot).

## Looks
- Ship view: a grey, cratered ball with a surface computed from noise, no downloaded picture (call).
  Real shapes later. Map: orbit, name and disc like planets, thinner and paler.
- The belt on the map: about 2,000 faint points spread like the real belt (2.1 to 3.3 AU, Kirkwood
  gaps, inclination), always the same, turning with time by Kepler. Only a picture; the map says so
  in the help. No noticeable cost in frame time, and none in the saving map at rest.

## Flying around (call)
The planner already refuses paths through a body (`Refusal::Through`). Now it first tries to go
around: if a planned path passes closer to any body than its safe distance, it searches a path with a
sideways offset. This covers planets and large asteroids; the Sun stays a refusal. Comets come with
the mining step.

## Done when
Positions agree with JPL Horizons at several dates, checked independently; flights to all four arrive
over many dates; old saves load; tests green; pictures checked.
