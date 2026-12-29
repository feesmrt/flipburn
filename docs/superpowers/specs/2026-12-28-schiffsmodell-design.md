# Ship model “Kestrel” (working name)

Approved by the user on 2026-12-28.

## Intent
The ship view is the main view and should look high-quality and alive. The ship
carries the mood of hard, functional spaceflight, but is its own design: no
shapes, names, markings or colour schemes from templates.

## Order
1. Ship (this document)
2. Planets: textures, light separated from rotation, Saturn's rings, atmosphere
3. Sky: stronger Milky Way with dust, a few faint nebulae

2 and 3 get their own drafts.

## Form
From rear to front: bell nozzle, shadow shield, ring of six tanks around an open
lattice frame, three obliquely set radiators, angular and asymmetric hull with a
side docking module, bow.
Details: panel seams, lines, antennas, attitude thrusters, flaking paint, heat
marks on the nozzle. Anthracite, broken white, ochre as the identifying colour.

## Change of 2026-12-28: more futuristic
Request from the user after the first images. Order, colours, name and
requirements stay; the design language changes:
- elongated hull made of overlapping, faceted shells, bow as a wedge
- frame mostly clad, tanks set in half-shells
- radiators as swept blades with faintly glowing channels
- fusion drive with a magnetic nozzle and coil rings
- flat sensor panels instead of dishes, narrow window strips, a few light lines

## Requirements
- Nose on +X, x from -50 to +50 m, centre at the origin, decks across the thrust direction.
- Nozzle mouth at x = -50, radius 7.5 m; the beam starts at x = -49.
- Everything within `scene::MIN_DISTANCE`, otherwise the camera hits it.
- 100,000 to 200,000 triangles, PBR textures up to 4K, export as `.glb`.
- No foreign models or textures.

## Approaches
- **A (chosen): Blender script in the repo.** Repeatable and traceable. The MCP
  server is used for looking and fine-tuning; every change from it goes back
  into the script.
- B: build live in Blender. Vivid, but hard to repeat.
- C: ready-made components. Fast, but licence questions and little character of its own.

## Process
First render images for the user's approval; only after that build it into `game`.

## Left to the builder
Split of the script, exact dimensions of the subassemblies, baking method of the textures.
