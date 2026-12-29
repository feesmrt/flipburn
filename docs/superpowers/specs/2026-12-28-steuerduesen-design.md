# Attitude thrusters and agility

**Why:** The ship turns too sluggishly (180° in 100 s), and no thruster is
visibly firing. Chosen by the user: medium agility, about 23 s.

## Behaviour
- Turning: 2 °/s², at most 10 °/s. 180° from rest to rest: 23 s.
- Thrust of the thrusters by hand: 0.5 m/s²; in autopilot, 0.05 m/s².
- Exactly those thrusters fire whose force or moment matches the requested
  motion, by hand and in autopilot. When braking, the opposing ones.
- Turning still costs no propellant (separate topic).

## Structure
- `sim`: new limits; `Vessel::activity()` reports the main engine, thruster
  acceleration and angular acceleration (body frame) of the next control step.
  Replaces reading it off the propellant in `mission::voyage`.
- `mission::thrusters`: table of the thrusters (position, thrust direction in the
  body frame) and distribution over strengths 0 to 1, smoothed in real time.
- `game`: one short, bluish-white beam per thruster, additive.
- Model: four protruding blocks at the bow, four at the stern. The table must
  match the model, checked in `kestrel_glb.rs`.

## Alternatives
40 s (heavy ship) and 12 s (over 1 g at bow and stern); both discarded.
