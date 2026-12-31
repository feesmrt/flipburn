# The looks of space

Lens flare, dust, nebulae, bloom and a cool tint make the ship view more
beautiful. They are only looks: they never touch the flight, and the map does
not have them. The setting **Effects** (off, low, high) chooses their strength;
off leaves the picture as it is without them. The numbers are in
`mission::space`, `game/src/space.rs` draws them.

## One pass after the scene

`space.wgsl` runs over the finished ship view, before bloom and tonemapping, and
does three things in this order:

1. the **haze** of the nebulae, only where nothing but the sky was drawn
2. the **tint**: dark parts of the picture turn blue, bright ones hardly; it only
   multiplies, so black stays black
3. the **flares** of the Sun and the engines, added on top

The HUD is drawn later, so a flare never covers text.

## Lens flare

`mission::space::flare` says where the Sun is in the picture, how much of it the
planets and moons cover (computed from their discs), and how the flare fades when
the Sun leaves the picture. What the ship, a station or a rock covers, the shader
finds in the depth buffer: it looks at 24 places of a small disc around the Sun,
and everything nearer than 25 km counts (planets are drawn farther away and are
computed instead). The engines flare the same way when one looks into the nozzle,
and only up to 2 km away.

## Dust

`mission::space::dust` keeps 2400 particles in a box of 440 m around the camera
that repeats itself. They drift against the speed of the ship relative to what
the displays measure against (the body or the station), with the logarithm of
that speed: nearly still points beside a station, short streaks at speed. Only a
fifth of them show in empty space, all of them inside a nebula. They run in real
time, stand while the game is paused, fade at 100x time warp and are gone from
1000x on, where they would only flicker.

## Nebulae

The seven clouds of `mission::space::nebula` are **invented**; there is nothing
of the kind between the planets. Each is a flattened ball of gas at a fixed place
relative to the Sun, 0.08 to 0.45 AU in radius, so that a ship is inside one for
hours of flight time. One lies on the way of the flight the game starts with. The
way of the Earth stays clear. The density is a pure function of the position.

The haze is what one sees of them from the ship: the glow and the dark dust
lanes summed along each direction, computed in threads into a small cube map
when the ship has moved a little, and faded over from the old one. Seen from
within, near gas counts more than far gas, so that there is structure and it
changes while one flies. The shader adds fine threads that are tied to the
direction. Far clouds are small soft patches in the sky.

## Bloom

With effects on the bloom starts at a lower brightness and is stronger than
without, so that the Sun, the jets, the hot nozzle, lamps and the explosion glow.
