# Models and textures

The ship and the station are built by Python scripts that run in Blender 5.3.
The finished `.glb` files are committed with **Git LFS** (see
`.gitattributes`), so you only need Blender to change a model. The planet maps
are ordinary files. They are not embedded in the program.

| File in `crates/game/assets` | Built by |
|---|---|
| `kestrel.glb` | `tools/ship` |
| `hafen1.glb`, `depot2.glb` | `tools/station` |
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
