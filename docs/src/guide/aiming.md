# Pointing the ship

The pointing aids turn the nose into a direction and keep it there, even while
the direction moves. Press the same key again, or turn by hand, to switch the aid
off. You can also click the buttons below the course lens.

| Key | Name | The nose points |
|---|---|---|
| `5` | Prograde | along your path: thrust speeds you up |
| `6` | Retrograde | against your path: thrust slows you down |
| `7` | Target | straight at your destination |
| `Shift`+`7` | Antitarget | away from your destination |
| `8` | Normal | across your orbital plane: thrust tilts your orbit |
| `Shift`+`8` | Antinormal | the opposite of normal |
| `9` | Radial | away from the body you circle |
| `Shift`+`9` | Radial in | towards that body |

Notes:

- Thrust and thrusters stay in your hands.
- In [docking mode](docking.md) key `7` is labelled *DOCK*: it turns the ship to
  fit the chosen dock, with or without `Shift`.
- While [docked](docking.md#docked) the aids do nothing; the digits are the
  station's actions there.
- If you are drifting, pressing an aid switches to manual control with zero
  thrust. The autopilot and the orbit autopilot are never left by accident.
- Normal and radial are relative to the body in whose sphere of influence you
  were when you switched the aid on: they describe your orbit, also beside a
  station.
- Prograde and retrograde always belong to the speed shown on the left, see
  [orbit or station](#orbit-or-station).
- Outside every planet's sphere of influence, while you head for your destination
  (within about 25°), the speed on the left, prograde and retrograde refer to the
  destination's planet instead of the Sun, so that `6` brakes for it. See
  [braking by hand](flying.md#braking-by-hand).
- Within 100,000 km of the station at your flight's destination, *Target* and
  *Antitarget* mean the station instead of the planet.
- A direction can be undefined, for example prograde when you hardly move
  relative to that body. Then the ship just stops turning.

## Orbit or station

In a [mining field](mining.md#coming-alongside) the field, or the rock or piece
chosen in it, takes the place of the station in everything below.

*Prograde* and *retrograde* mean the movement that the big speed on the left
shows: your **orbit** around the body (*relative to the Earth*) or your movement
against a **station** (*relative to Harbor 1*). This holds for the aids `5` and
`6`, for the marks in the picture and for the course lens.

- At first the game chooses: the station within 5 km of it, and within 100 km if
  it is your destination or the one chosen with `Z`; otherwise the orbit. The
  planet itself as destination does not count for its station.
- `,` (or a click on the words under the left speed) switches. The words end in
  `[,]` when there is something to switch. An aid that is on follows at once.
- The station of your flight's destination can be chosen from up to 100,000 km.
- Your choice holds until no station is in range; then the game chooses again.
  A new journey starts that way too.
- [Docking mode](docking.md) always means the station.
- In a mining field *Target* and *Antitarget* mean the chosen rock or piece, or
  the middle of the field.
- Near a station the marks say what they mean, for example *retrograde · Harbor 1*
  or *retrograde · Earth*.

The prologue of the story always means the orbit; there `,` runs your engine
program. Afterwards `,` switches the reference and `Shift`+`,` runs the program.

### Stopping beside a station

With the station as the reference, `6` can bring you to a full stop:

1. Press `6`. The nose turns against your movement relative to the station.
2. Give thrust with `V` or `B`. The engine only fires while the nose points the
   right way, and never more than it takes to stop.
3. Below 0.5 m/s the main engine stays off and the attitude thrusters take out
   the rest. The lever goes back to zero and the game says *At rest relative to
   Harbor 1*.
4. While `6` stays on, the thrusters hold you there. A thruster key moves you
   along its axis as usual.

Braking takes distance: from 200 m/s you need about 7 km at 0.3 g and 400 m at the
full 5 g of the Kestrel, plus the time to turn. Nothing keeps you from flying into the station, so start early.
