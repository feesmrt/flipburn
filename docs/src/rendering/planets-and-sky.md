# Planets, air and sky

## Planets

![Saturn and its rings](../images/saturn.jpg)

The surface maps are in `crates/game/assets/planets`. A map loads only when its
body has more than 8 pixels radius; until then, and if the file is missing, the
body is a plain colour with the correct phase.

Each planet has its own material with its own direction to the Sun; one shared
lamp would give wrong phases. The ground is intersected analytically in
`planet.wgsl`, and the mesh is only a slightly larger hull: the mesh facets lay
more than a kilometre below the true radius and left a gap close to the ground.

## Asteroids

The four large asteroids have no map and their own shader variant (`ROCK`), so
the planets' code is not touched by them. The hull mesh encloses the highest
ground. Per pixel the view ray marches, inside an enclosing ellipsoid, to the ground of
[their shape](../physics/shapes.md) in steps that cannot pass through it, then
bisects; a ray that misses by less than a pixel covers part of it, which
alpha-to-coverage smooths. The depth is written from the hit. A second, shorter
march towards the Sun casts the shadows of the large forms.

The numbers come from `mission::rock` (uniform block `Rock`): shape, colour,
crater statistics and bright or dark marks. `mission::rock::height` repeats the
shader's height formula and is tested against `sim::shape`; a second test checks
that the shader still has those lines.

On top, computed from noise and the same every time: craters of seven sizes,
worn ones shallow with filled floors, young ones sharp with bright rims and
streaks, later and smaller ones covering older ones; mottling and patches; on
Vesta troughs round the basin and ridges inside it.

## Atmosphere

Single scattering (Rayleigh and haze) along the view ray, with an ozone layer for
Earth, shared between disc and rim. `mission::air` is the reference for the math
in `planet.wgsl`; change both together. Values per body are in
`mission::globe`. Scale heights are exaggerated so they can be seen, and multiple
scattering is only roughly replaced.

## Light

The Sun is practically the only lamp; the night side is almost black. Nearby
bodies light the ship in their colour (from size, distance, albedo and phase),
and the exhaust lights the nozzle and the back of the shield while thrusting
(`mission::light`). These lamps touch only the ship. There is no ray tracing.

SSAO and Bevy's `ContactShadows` were tried and left out on purpose.

## Sky

The Milky Way is in its true place (galactic pole J2000), brighter towards
Sagittarius, with dust clouds, plus four small coloured nebulae and stars that
get denser towards the band. Stars, dust and nebulae are invented. The sky is
computed in the background at start-up (a couple of seconds on an Apple M5 Pro;
black until then), shown with Bevy's `Skybox` and reflected in the ship.

Clouds that one can fly through are something else, see
[the looks of space](space.md).

Bevy would refilter the reflection environment every frame; `environment.rs`
allows it only when `Surroundings::revision` increases.
