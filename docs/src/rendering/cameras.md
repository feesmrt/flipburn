# Cameras and layers

| Camera | Order | Layer | Shows |
|---|---|---|---|
| ship view (3D) | 0 | 0 | ship, station, planets, stars, sky |
| map scene (3D) | 0 | 2 | sky and planets in the map |
| map overlay (2D) | 1 | 3 | lines, markers, labels |
| explosion cloud (3D) | −1 | 1 | the cloud, into a smaller image |

Only one view is active at a time. Bevy would give UI to the camera with the
highest order even when it is inactive, so `ui::cameras` sets `UiTargetCamera`
on every UI root when the view changes.

Which overlapping UI node is on top must be explicit (`ui::BELOW_HUD`); with the
same `GlobalZIndex` the order is effectively random.

## The ship view

The ship is at the origin of the scene. `mission::scene` moves far bodies closer
without changing how large they look (angle-preserving), and keeps them at least
about one pixel in size. `scene::apparent` holds only for the current camera
position.

The camera circles the ship in the inertial frame between 60 m (for the Kestrel;
each ship has its own closest distance) and 20 km.
`CameraMode::Cockpit` is prepared for a later first-person view.

While docking, `scene::DockCamera` replaces the free camera by one that circles
the ship in the frame of the ship (`scene::ship_orbit_pose`): behind it as seen
from the hatch, so that the nose is on the left and the top up. It swings there
and back within 0.8 s of real time (`scene::blend` turns around the ship, so it
never passes through it) and jumps after loading, a crash or a restart. Drag and
wheel then move its own `OrbitCamera`; the free one stays as it was.

## Arrows while docking

`mission::docking::keys` holds what the six thruster keys do, which of them lead
to the dock and where their arrows are drawn. `game/src/arrows.rs` draws them as
gizmo lines in front of everything (`depth_bias`), with a dark edge in a second
gizmo group; `ui::markers` places the letters.

## The map

`mission::map` computes camera, projection, lines and labels in `f64`
relative to the camera, so nothing jitters over astronomical distances.
`game/src/map.rs` only draws.
