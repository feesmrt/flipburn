# Docking view Implementation Plan

**Goal:** In docking mode everything the pilot sees refers to the chosen dock: target mark,
prograde and retrograde, a camera at the hatch, and rings along the approach axis.

**Architecture:** All geometry and texts in `mission` (tested without Bevy); `game` only draws and
reads input. One source for the direction marks of the 3D view, one for those of the disc.

**Spec:** `docs/superpowers/specs/2026-12-30-docking-design.md` (Display, step 4) plus the user's
approval of the four points below on 2026-12-30.

## Global Constraints

- Project English; every game text in German and English (`t!`). Every public item documented.
- `f64` up to the graphics. Results never depend on the frame rate.
- Never loosen a test limit to pass. New keys belong in the help. No commits, no pushes.
- `instruments.rs` `Params` and `instruments.wgsl` change together. Overlapping UI needs an
  explicit layer. Render layers 1 to 3 are taken.
- "Docking" below means docking mode on, not docked, no crash. Outside it nothing changes.
- Learning mode has no docking mode and stays as it is.

## Decisions

### 1. The dock as target
- The target mark (corner brackets, coral) sits on the chosen port: "Dock 2 · 28 m". It replaces
  both the mark of the planet and the present `+ Dock 2`. Off screen: arrow at the edge as now.
- Top right shows the dock instead of the destination: "ZIEL DOCK 2" / "TARGET DOCK 2", distance
  hatch to port, speed relative to it.
- The other ports of this station get small dim marks with their number. A click on any port mark
  chooses it, like `Tab`: a press without dragging (same rule as clicks in the map), outside UI,
  within 14 logical px of the mark. Only ports not hidden by the ship's HUD areas.
- Buttons and keys: only `7` (DOCK) aims while docking. The buttons 5, 6, 8, 9 are hidden and their
  keys give the hint "Im Andockmodus richtet nur 7 aus" / "In docking mode only 7 lines up".
  A pointing aid that is on when the mode starts is switched off. Docked, `5` stays refuelling.

### 2. Prograde and retrograde relative to the dock
- `v` = velocity of the ship's centre relative to the station (no swing of the hatch from turning).
  Below 0.02 m/s both marks are hidden.
- 3D view: the mark is a *point*, not a direction: `hatch + v̂ · d` (retrograde `hatch - v̂ · d`),
  `d` = distance hatch to port. So prograde lies on the dock mark exactly when the straight path
  meets the port, from every camera. No normal and radial marks (there are none in 3D now).
- Disc: in the scale of the cross. The mark is where the hatch passes the plane of the port,
  seen from the hatch: sideways velocity · along / closing, through the same map as `cross`. On the
  cross means: meets the port. Closing > 0: prograde symbol; moving away: retrograde symbol
  (path backwards); no closing: prograde at the rim in the direction of the drift. Same 0.02 m/s.
- Lens symbols of the orbit (prograde, normal, radial, target) stay out of the disc, as now.

### 3. Hatch camera
- `CameraMode::Hatch`: eye 0.5 m outside `HATCH.position` along `HATCH.axis`, looking along it, nose
  to the left, body +Z up, as in the disc.
- Key `1` in the ship view while docking toggles outside / hatch; from the map `1` only returns to
  the ship view. A button beside DOCK shows "LUKE" / "HATCH" with the digit 1, highlighted while on.
- Back to the outside view by itself: docked, crash, mode left, voyage replaced (load, restart).
- Drag and scroll do nothing in the hatch view and do not change the orbit camera.
- Saved in `look` as "hatch"; a save whose voyage is not docking opens outside.
- The ship's own hull must not block the view; shadows, station model and exhaust still right.

### 4. Rings
- Rings on the port axis at 5, 10, 20, 40, 80, 160, 320 m, radius 3 m + 5 % of the distance.
  Glowing, unlit, thin, but never thinner than about 1.5 px. Not affected by the station's shadow.
- Only the rings between the hatch and the port are shown (ring distance < hatch `along`), none if
  behind the port. Teal when the hatch is inside the funnel at its present distance
  (offset <= 3 m + 5 % of `along`), otherwise ice; brightness falls with the distance from the port
  so that seven rings do not hide the station.
- Not in the map, not when docked.

### 5. Speeds near a station (added by the user, 2026-12-30)
Free flight only; the learning mode stays as it is.
- Left speed: relative to the station within `docking::RANGE` (5 km), or within
  `station::ARROW_RANGE` (100 km) if its planet is the destination of the flight or the chosen
  next one. Label "relativ zu Hafen 1" / "relative to Harbor 1". Altitude and orbit stay
  relative to the planet.
- Top right: within `station::MARK_RANGE` of the station at the flight's destination, its name,
  distance and speed. While docking the dock wins.
- The 3D and lens target marks mean the same place; the station's name mark is not drawn twice.
  Aid 7 aims at the station too (`sim::Assist::station`, saved only when set).
- Prograde and retrograde outside docking mode stay relative to the orbit.

## Files
- `crates/mission/src/docking.rs`: `marks` (3D points), `heading` (disc), `rings`, port picking,
  target texts; if it grows past about 600 lines, a submodule `docking/view.rs`.
- `crates/mission/src/{scene,look,hud,help,voyage,layout}.rs`; `crates/game/src/{ui,input,
  instruments,ship_view,screenshot}.rs`, `instruments.wgsl`, new `crates/game/src/corridor.rs`.
- Book (`guide/docking.md`, `guide/keys.md`, screenshots page), help tab docking, README, PLAN,
  design status, CLAUDE.md state; new pictures.

## Tests (mission)
- Straight path to the port: 3D prograde point = port within 1 mm, and disc mark = cross, for
  several offsets and all ports of both sites; path that misses by 1 m: apart, on the right side.
- Independent of the code: propagate the hatch in a straight line with `v` and compare where it
  crosses the plane of the port with the disc mark.
- Below 0.02 m/s no marks; pure turning on the spot gives none; moving away gives retrograde.
- Hatch pose: the hatch axis projects to the middle, the nose to the left, +Z up; with the ship
  docked in attitude, the port is in the middle. Offsets of the port to the side of key K appear on
  the side of K.
- Leaving the mode, docking, crash, load: camera outside. Look round trip with "hatch"; old saves
  load as before.
- Rings: counts and places at 500 m, 30 m, 3 m, behind the port; colour at the funnel's edge.
- Picking: nearest port within 14 px, none outside; a drag chooses nothing.
- Keys 5, 6, 8, 9 while docking: no assist, hint; docked: 5 refuels.

## Review Focus
- Mark positions jumping between frames when the speed is near 0.02 m/s.
- Two marks on the same spot (dock and prograde, the good case!): symbols must both stay on their
  true places; only the labels may move aside.
- 640x360 and 4K, German and English; the hatch view close to the port (near plane, black screen).
- Time warp 10x, pause, menu open; key `1` pressed in the terminal.
- Frame time with the rings.
