# Solar arrays and power

Code: `sim::solar` (light), `mission::power` (arrays and battery),
`mission::arrays` (node transforms).

## Output

One array of area \\(A = 233\\,\mathrm{m^2}\\) gives

\\[ P = 1361\,\tfrac{\mathrm W}{\mathrm{m^2}} \cdot 0.30 \cdot A \cdot
\max(0, \cos\theta) \cdot \frac{1}{r_{AU}^2} \cdot (1 - c) \\]

with \\(\theta\\) between the cells' normal and the Sun, \\(r\\) the distance to the
Sun and \\(c\\) the covered share of the Sun. While unfolding, the area grows from
zero once the box door is open (15 % of the travel).

## Turning

The masts stand at azimuths 90°, 210° and 330° (from body \\(+Y\\) towards
\\(+Z\\)). Array \\(k\\) with mast azimuth \\(a\\), turned by \\(t\\) about its mast, has
the normal

\\[ n(t) = (\sin t,\; -\sin a \cos t,\; \cos a \cos t) \\]

in the body frame. The best turn for the Sun direction \\(s\\) is
\\(t^* = \operatorname{atan2}(s_x,\; s \cdot n(0))\\), and the cosine then is
\\(|m \times s|\\) with the mast \\(m\\). Hence the output depends on the attitude: full
for all three only with the Sun along the ship's axis; with the Sun along one
mast that array gets nothing.

## Shadow

`covered` takes the discs of the Sun and of every body as flat circles and
returns the share of the Sun's disc they overlap: 1 in the umbra, between 0 and
1 in the penumbra, and also right for a planet too small to cover the whole
Sun. A test compares it with 40,000 rays. In a circular orbit of radius \\(r\\)
around a body of radius \\(R\\), with the Sun in its plane, the shadow takes the share
\\(\arcsin(R/r)/\pi\\) of the orbit: 39 % at 400 km above the Earth, 4.8 % (69
minutes) at Harbor 1.

## Time

Arrays and battery advance with the control steps of the ship (8 or 64 ticks
of 1/64 s), never per frame, so the result depends neither on frame rate nor on
time warp. What is drawn between two steps is computed by the same functions.

- Folding: 768 ticks (12 s).
- Tracking the Sun: 3°/s. Turning home while folding: 18°/s, so the arrays are
  at turn 0 before the panels reach their box. The collision shapes and the
  fields of fire of the guns assume that.
- Forced shut: docked, docking mode, more than 0.05 g of the main engine (the
  thrusters do not count), asteroid alarm.
- Battery: 120 kWh; 30 kW load; 200 kW charging with the engine on or docked.
