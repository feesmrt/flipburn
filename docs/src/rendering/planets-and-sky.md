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

The four large asteroids have no map: `planet.wgsl` computes a grey ball with
craters of six sizes from noise, the same every time, with slopes that catch the
light. Their real shapes are left for later.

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
