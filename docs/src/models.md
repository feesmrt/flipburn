# Models and textures

The ship and the station are built by Python scripts that run in Blender 5.3.
The finished `.glb` files are committed with **Git LFS** (see
`.gitattributes`), so you only need Blender to change a model. The planet maps
are ordinary files. They are not embedded in the program.

| File in `crates/game/assets` | Built by |
|---|---|
| `kestrel.glb` | `tools/ship` |
| `hafen1.glb`, `depot2.glb` | `tools/station` |
| `pdc.glb` | `tools/pdc` |
| `planets/*` | downloaded, see [`LIZENZ.md`](https://github.com/feesmrt/flipburn/blob/main/crates/game/assets/planets/LIZENZ.md) |

Note that `git push`, even with `--dry-run`, uploads LFS files through the hook.

## Licences of bundled material

- **Planet maps:** [Solar System Scope](https://www.solarsystemscope.com/textures/)
  (INOVE), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), edited
  (renamed, some downscaled or converted). The maps are based on NASA data,
  slightly oversaturated, and gaps without data are invented. The attribution
  must stay visible in the game (it is on the help page).
- **Font:** Fira Mono in `crates/game/fonts`, SIL Open Font License 1.1
  (`OFL.txt`).

## Ship: the Kestrel

The ship has its nose at +X, in metres.

```sh
blender -b --factory-startup -P tools/ship/export.py        # build, bake, export
blender -b --factory-startup -P tools/ship/check.py -- --glb crates/game/assets/kestrel.glb
blender -b --factory-startup -P tools/ship/render.py -- --out pictures --glb crates/game/assets/kestrel.glb
cargo test -p mission --test kestrel_glb                    # sizes fit the game
```

| Script | Job |
|---|---|
| `kestrel.py` | builds the ship from the parts (`drive.py`, `nose.py`, `hull.py`, `spine.py`, `thrusters.py`, `geo.py`) |
| `atlas.py` | UV atlases |
| `surface.py` | paint and wear |
| `export.py` | `--size` (texture size, default 4096), `--out`, `--work` |
| `check.py` | checks fixed requirements; `--empty` must fail |
| `render.py` | Cycles pictures; `--views`, `--size`, `--samples`, `--prefix`; `--game` uses the game's light and tones (needs `--glb`) |

Thruster positions exist twice, in `tools/ship/thrusters.py` and in
`mission::thrusters`. Change them together.

The paint glints only through the partial metalness in the texture's ORM map,
because the material's reflectance is very small.

## Stations: Harbor 1 and Depot 2

Three stations come from one kit: `parts.py` (parts with standard connectors) and
`stations.py` (part lists; a new station is a new entry). Harbor 1 and Depot 2
are in the game; Yard 3 exists only in Blender.

```sh
blender -b --factory-startup -P tools/station/export.py              # hafen1.glb
blender -b --factory-startup -P tools/station/export.py -- --station depot   # depot2.glb
blender -b --factory-startup -P tools/station/check.py               # a few minutes
blender -b --factory-startup -P tools/station/check.py -- --selftest # must find planted errors
blender -b --factory-startup -P tools/station/shots.py -- --out pictures   # pictures of the .glb
blender -b --factory-startup -P tools/station/build.py -- --save stations.blend
blender -b --factory-startup -P tools/station/render.py -- --out pictures  # all stations
```

`check.py` checks connectors, intersections, triangle counts, the Sun, docking
with the real `kestrel.glb`, the turning ring and the finished `hafen1.glb` and
`depot2.glb`.

`export.py` writes the `.glb` itself (`glb.py`), so the same sources give the
same bytes. It also takes `--draft` (no textures, no ambient occlusion) and
`--docks file.json`.

| Item | Value |
|---|---|
| origin | centre of mass, assuming uniform area density |
| nodes, Harbor 1 | `hub` (root), `hub.ring` (turns about X), `hub.dock_1` to `hub.dock_4` (+X approach axis, +Y direction of the ship's nose) |
| nodes, Depot 2 | `depot` (root), `depot.dock_1`, `depot.dock_2`; no ring |
| surfaces | three tiling texture sets (`textures.py`, `surfaces.py`) with cube projection; ambient occlusion in vertex colours |

If the geometry changes, centre of mass, docks, ring and hull radius move: update
`mission::station` as well (`--docks` prints the numbers).

## Point defence gun

Our own design: six rotating barrels in an armoured yoke, an ammunition drum on
the starboard side that feeds through the hollow trunnion, and a sensor head
that rises with the barrels. It uses the shells of `tools/ship/geo.py`, the
paints of `tools/ship/surface.py` and the unwrapping of `tools/ship/atlas.py`,
so it needs `kestrel`'s scripts next to it.

```sh
blender -b --factory-startup -P tools/pdc/export.py          # pdc.glb, under a minute
blender -b --factory-startup -P tools/pdc/check.py           # fixed requirements
blender -b --factory-startup -P tools/pdc/check.py -- --selftest   # must find a planted fault
blender -b --factory-startup -P tools/pdc/mounts.py          # writes tools/pdc/mounts.json
blender -b --factory-startup -P tools/pdc/pictures.py -- --out pictures
cargo test -p mission --test pdc_glb                        # node tree fits the game
```

| Script | Job |
|---|---|
| `model.py` | geometry and pivots |
| `export.py` | bakes one atlas and writes the `.glb`; `--size` (1024 or 2048, default), `--out`, `--work` |
| `check.py` | node tree, budgets, closed shells, no part runs through another at any elevation |
| `mounts.py` | places the four guns on `kestrel.glb` and computes their field of fire; `--search` tries all spots, `--check` compares with the file |
| `pictures.py` | Cycles pictures of the gun and of the ship with guns; `--views`, `--size`, `--samples` |

### Nodes

| Node | Position under its parent in the file (m) | Moves |
|---|---|---|
| `Base` | origin, on the mounting surface | fixed |
| `Turret` | 0, 0.38, 0 | turns about its Y axis (yaw) |
| `Cradle` | 0, 1.37, 0 | raises about its Z axis; a positive angle lifts the barrels |
| `Barrels` | 1.5, 0, 0 | spins about its X axis |
| `Muzzle` | 4.3, 0, 0 (child of `Cradle`) | empty at the muzzle |

At rest the barrels point to +X (yaw 0, elevation 0). Elevation runs from -10 to
85 degrees. The trunnion lies 1.75 m above the mounting surface. A plug reaches
0.65 m below that surface: it is hidden on flat ground and closes the gap under
the flange on curved armour.

The atlas is baked with the gun twice as large, because the paint patterns are
computed from positions in metres: plates and scratches come out half as big as
on the ship. The normal map is a JPEG, a PNG alone would be 4 MB.

### Mounting places

`mounts.json` holds position, up axis and trunnion position of each gun in the
body frame of the ship (nose +X, up +Z, starboard -Y), measured on the mesh of
`kestrel.glb`. If the ship changes, run `mounts.py` again.

| Gun | Position of the base (m) | Up axis, about |
|---|---|---|
| port | 21.0, 9.8, 0.0 (side nacelle) | +Y |
| starboard | 19.0, -7.4, 0.0 | -Y |
| dorsal | -24.0, 0.0, 10.6 (armour of the upper tank) | +Z |
| ventral | 21.0, 0.0, -5.9 | -Z |

With an elevation of -10 to 85 degrees above its mounting plane, at least one gun
sees every direction and at least two see 99 % of the sphere. This counts rays
from the trunnions against the ship without the guns themselves.
