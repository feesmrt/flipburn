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
- Prograde, normal and radial are relative to the body in whose sphere of
  influence you were when you switched the aid on: they describe your orbit, also
  beside a station, where the speeds on the display are
  [relative to the station](docking.md#speeds-near-a-station).
- Within 100,000 km of the station at your flight's destination, *Target* and
  *Antitarget* mean the station instead of the planet.
- A direction can be undefined, for example prograde when you hardly move
  relative to that body. Then the ship just stops turning.
