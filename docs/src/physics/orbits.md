# Orbits and impact

## Which body?

Displays and pointing aids use the body whose sphere of influence the ship is
in. `mission::orbit` computes the momentary Kepler orbit around it: altitude,
lowest and highest point, period. Over an asteroid the altitude is that over the
[ground below](shapes.md#altitude).

## Impact

`sim::impact` detects the first contact with a body's **mean radius**, for the
four large asteroids with their [uneven ground](shapes.md). It works
relative to the body and treats the path between two states as a parabola, so a
fast or grazing ship cannot tunnel through. After contact the ship rests on the
body and all engines are off. There is no atmosphere drag and no landing.

For predictions (`find_impact`) the path is checked roughly first and only
refined near a body. If an impact is coming, `mission::voyage` lowers the time
warp so that at least 10 s of real time remain.

The explosion itself is drawn from `mission::blast`; see
[Ship, station and blast](../rendering/ship-station-blast.md).
