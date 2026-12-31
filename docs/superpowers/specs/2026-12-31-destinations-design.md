# Planet and station as separate destinations

Asked for by the user on 2026-12-31: "I want to be able to head for Mars and Earth independently of the depot."

- A destination is a planet **or** a station. Order of `Z`: Harbor 1, Earth, Depot 2, Mars, Venus, Mercury, Jupiter.
- Station: as today, the flight ends 3 km beside it. Planet: the flight ends in a parking orbit of its own, clearly
  lower than the station so that the planet is large in view. Which radius the planner finds reliably is measured
  over many dates (same scan as for the other planets), not guessed.
- Map: the card of a planet flies to the planet, the card of a station to the station.
- Line of the next leg, docked panel, hints, target readout, target mark, aid 7 and the reference of the speed name
  and mean exactly what was chosen. Heading for the planet, its station counts only within its near range (5 km).
- Short legs work: Harbor 1 -> Earth, Earth -> Harbor 1, Depot 2 -> Mars, Mars -> Depot 2.
- Saves: a saved destination Mars or Earth from before means the station, so running flights arrive as planned.
- The default first flight stays Depot 2 (as today) and the learning mode stays unchanged. A fresh journey starts at
  Harbor 1: it may go anywhere but Harbor 1 and, as today, Earth.
