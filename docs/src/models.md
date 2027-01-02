# Models and textures

The ships and the stations are built by Python scripts that run in Blender 5.3.
The finished `.glb` files are committed with **Git LFS** (see
`.gitattributes`), so you only need Blender to change a model. The planet maps
are ordinary files. They are not embedded in the program.

| File in `crates/game/assets` | Built by |
|---|---|
| `kestrel.glb` | `tools/ship` |
| `swift.glb`, `albatross.glb`, `heron.glb`, `dock_adapter.glb` | `tools/fleet` (measures in `tools/fleet/<ship>.json`, copied into `mission::fleet` and compared by `mission/tests/fleet_models.rs`) |
| `hafen1.glb`, `depot2.glb`, `ceres.glb`, `vesta.glb` | `tools/station` |
| `pdc.glb` | `tools/pdc` |
| `planets/*` | downloaded, see [`LIZENZ.md`](https://github.com/feesmrt/flipburn/blob/main/crates/game/assets/planets/LIZENZ.md) |

Note that `git push`, even with `--dry-run`, uploads LFS files through the hook.

## Licences of bundled material

- **Planet maps:** [Solar System Scope](https://www.solarsystemscope.com/textures/)
  (INOVE), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), edited
  (renamed, some downscaled or converted). The maps are based on NASA data,
  slightly oversaturated, and gaps without data are invented. The attribution
  must stay visible in the game (it is on the help page).
- **Music:** own compositions, written in [Strudel](https://strudel.cc) with its
  built-in synthesizers only. The sources are in `music/`, with a README on how to
  change and export them; Strudel itself (AGPL-3.0) is not part of the repository.
- **Font:** Fira Mono in `crates/game/fonts`, SIL Open Font License 1.1
  (`OFL.txt`).

## Ship: the Kestrel

The ship has its nose at +X, in metres. What the game knows about a model (nozzles,
guns, arrays, sizes) is its description, see [Add a ship](internals/add-a-ship.md);
`tests/kestrel_glb.rs` checks the two against each other.

```sh
blender -b --factory-startup -P tools/ship/export.py        # build, bake, export
blender -b --factory-startup -P tools/ship/check.py -- --glb crates/game/assets/kestrel.glb
blender -b --factory-startup -P tools/ship/render.py -- --out pictures --glb crates/game/assets/kestrel.glb
cargo test -p mission --test kestrel_glb                    # sizes fit the game
```

| Script | Job |
|---|---|
| `kestrel.py` | builds the ship from the parts (`drive.py`, `nose.py`, `hull.py`, `spine.py`, `thrusters.py`, `geo.py`) and leaves out shells that are hidden from every side |
| `arrays.py` | the moving parts of the solar arrays and their mounts on the spine |
| `fold.py` | measures of the arrays and every node's transform; writes `arrays.json` |
| `array_bake.py` | the third atlas, for the arrays |
| `atlas.py` | UV atlases |
| `surface.py` | paint and wear |
| `export.py` | `--size` (texture size, default 4096), `--out`, `--work` |
| `check.py` | checks fixed requirements; `--empty` must fail |
| `render.py` | Cycles pictures; `--views`, `--size`, `--samples`, `--prefix`; `--fold`, `--turn` pose the arrays; `--game` uses the game's light and tones (needs `--glb`) |

Thruster positions exist twice, in `tools/ship/thrusters.py` and in
`mission::thrusters`. Change them together.

The paint glints only through the partial metalness in the texture's ORM map,
because the material's reflectance is very small.

The ship has at most 200,000 triangles, counting every use of a shared mesh, and
is close to that limit.

### Solar arrays and radiators

Three solar arrays stand on turntables on the spine, at azimuths 90, 210 and 330
degrees (from port towards up). Each is a stowage box with two lids, a lattice
mast, two guide wires, an ochre end bar and 16 pairs of panels hinged like a
concertina.

| Measure | Value |
|---|---|
| box | 9.4 × 2.4 × 2.0 m, underside 5.15 m from the axis |
| folded | 8.5 m from the axis at most |
| panel | 4.0 × 1.9 m, two side by side with the mast between them |
| blanket, out | 233 m² per array, about 700 m² in all; folds stay at 16° to the mast |
| tip, out | 36 m from the axis |

The heat radiators are six short packs of finned plates between the tanks, just
ahead of the shield, within 8.8 m of the axis.

#### Nodes of the arrays

The file holds the arrays folded. The game folds them by setting node
transforms; there is no baked animation. `Array1` to `Array3` are roots of their
own (azimuth 90, 210, 330), each with the children `DoorA`, `DoorB`, `Mast`,
`Bar` and `Panel01` to `Panel16` (named `Array1DoorA` and so on). All panel
nodes share one mesh.

All transforms are glTF node coordinates. In the frame of `Array{n}`, +X runs
along the ship, +Y along the mast and +Z is the side with the cells. With a fold
share `s` (0 stowed, 1 out) and a turn `t` about the mast:

```text
door = clamp(s / 0.15)              u = clamp((s - 0.15) / 0.85)
fold = acos(u · cos 16°)            rise = 1.9 · u · cos 16°        p = rise + 0.09
a    = 90°, 210°, 330°              Y0 = 0.23                      k = 1 … 16

Array{n}         T = (1, 5.15·sin a, -5.15·cos a)   R = Qx(a - 90°) · Qy(t)
DoorA / DoorB    T = (0, 1.96, ±1.19)               R = Qx(±110° · door)
Mast             T = (0, Y0, 0)                     S = (1, p / p(u = 1), 1)
Bar              T = (0, Y0 + 16p, 0)
Panel k          T = (0, Y0 + (k-1)·p + rise/2, 0)  R = Qx(+fold) for odd k, Qx(-fold) for even k
```

`tools/ship/fold.py` is the source of these numbers; `tools/ship/arrays.json`
holds the constants and sample poses, and `kestrel_glb.rs` compares the file with
them. `check.py` poses the arrays at ten fold shares and seven turns and looks for
parts that run through each other or through the ship.

## Stations

Five stations come from one kit: `parts.py` and `parts_belt.py` (parts with
standard connectors) and `stations.py` (part lists; a new station is a new
entry). Four are in the game; Yard 3 exists only in Blender. Each is told apart
by silhouette, colour and lettering:

| Station | Silhouette | Colour |
|---|---|---|
| Harbor 1 | rotating ring, four docks, large wings | orange |
| Depot 2 | long truss with tanks, two docks | red brown |
| Ceres Port | broad quay, a wall of six spherical water tanks, control tower, three radiators below, cargo at both ends | teal |
| Vesta Post | small and lopsided: patched modules, a leaning cabin, a crane, a tall mast, an unfinished frame | ochre yellow |

```sh
blender -b --factory-startup -P tools/station/export.py              # hafen1.glb
blender -b --factory-startup -P tools/station/export.py -- --station depot   # depot2.glb
blender -b --factory-startup -P tools/station/export.py -- --station ceres   # ceres.glb
blender -b --factory-startup -P tools/station/export.py -- --station vesta   # vesta.glb
blender -b --factory-startup -P tools/station/check.py               # a few minutes
blender -b --factory-startup -P tools/station/check.py -- --selftest # must find planted errors
blender -b --factory-startup -P tools/station/shots.py -- --out pictures   # pictures of the .glb
blender -b --factory-startup -P tools/station/build.py -- --save stations.blend
blender -b --factory-startup -P tools/station/render.py -- --out pictures  # all stations
```

`check.py` checks connectors, intersections, triangle counts, the Sun, docking
with the real `kestrel.glb`, the turning ring and the finished `.glb` files. The
larger ships are checked against those with
`tools/fleet/dock.py -- --ship <ship>`. At the two docks of Depot 2, Ceres Port
and Vesta Post two large ships do not fit beside each other; the timetable of
other ships knows that (`mission::traffic`).

`export.py` writes the `.glb` itself (`glb.py`), so the same sources give the
same bytes. It also takes `--draft` (no textures, no ambient occlusion) and
`--docks file.json`.

| Item | Value |
|---|---|
| origin | centre of mass, assuming uniform area density |
| nodes, Harbor 1 | `hub` (root), `hub.ring` (turns about X), `hub.dock_1` to `hub.dock_4` (+X approach axis, +Y direction of the ship's nose) |
| nodes, Depot 2, Ceres Port, Vesta Post | `depot`, `ceres` or `vesta` (root) with `.dock_1` and `.dock_2`; no ring |
| surfaces | three tiling texture sets (`textures.py`, `surfaces.py`) with cube projection; ambient occlusion in vertex colours |

If the geometry changes, centre of mass, docks, ring and hull radius move: update
`mission::station` as well (`--docks` prints the numbers). If a dock moves,
a save made with a ship docked there no longer matches: name the old place in
`Site::former_ports`, and it is moved on loading.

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
sees every direction and at least two see 99.9 % of the sphere. This counts rays
from the trunnions against the ship without the guns themselves, the solar arrays
folded.
