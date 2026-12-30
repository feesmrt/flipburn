# Docking: which way is left, right, up and down

**Why:** the player cannot tell in which direction a thruster key moves the ship while docking. From
outside the picture and the disc disagree (the disc has the nose on the left, the picture has it
anywhere), and the keys lie wrongly: `I`/`K` are above each other but move left and right.
Approved by the user on 2026-12-31: all three parts.

**Goal:** picture, disc and keys agree throughout docking mode. **Not a goal:** changed keys outside
docking mode or in the learning mode, changed turning keys (`W` `S` `A` `D` `Q` `E`), changed physics.

## 1. Keys like arrow keys, only in docking mode

Seen out of the hatch (view along -Y of the body frame, +Z up, nose +X on the left):

| Key | docking mode | body axis | otherwise (unchanged) |
|---|---|---|---|
| `I` / `K` | up / down | +Z / -Z | +X / -X |
| `J` / `L` | left / right | +X / -X | +Y / -Y |
| `O` / `U` | closer / back | -Y / +Y | `U` +Z / `O` -Z |

One table in a new engine-free module `mission::docking::keys` is the only source: input, the letters
on the rim of the disc, the arrows and the texts all use it. The game only reports which keys are held.
`ManualInput::translate` stays a body vector, so saves and physics do not change.

## 2. A camera that fits

In docking mode (on the way in and docked) the outside camera hangs on the **ship frame**: behind the
ship as seen from the hatch, raised and a little to the side, looking towards the dock. Nose left and
+Z up on the screen, as in disc and hatch view, whatever the attitude. Switching the mode on swings
there within 0.8 s of real time, switching it off swings back to the former view. Mouse drag and wheel
work in it as usual, on their own `OrbitCamera`; each entry into the mode starts from its default. The
former inertial orbit camera is left untouched. A loaded save that is in docking mode starts there
without a swing. An explosion looks as before.

The side angle must be large enough that the arrows "up" and "closer" do not lie on each other, and the
dock has to stay visible beside or above the hull from 200 m to 5 m.

## 3. Arrows at the ship

In the outside view, on the way in: six arrows from the centre of the ship along its axes, drawn over
the hull, about the same size on the screen at any camera distance, each with its key letter at the
tip. Dim normally; bright when the key leads towards the dock (the same rule as the rim letters; `O`
once lined up and centred, not within the last metres' warning rule); teal while the key is held. An
arrow that points almost into the picture (shorter than 14 px) is hidden with its letter. None in the
hatch view, on the map, docked, after a crash, without board power or in the learning mode.

**Switching them** (added by the user on 2026-12-31): `.` in docking mode, or the button *ARROWS* /
*PFEILE* beside *DOCK* and *HATCH*, switches the arrows and their letters off and on; camera, letters
of the disc, rings and keys stay. On by default, remembered in the settings file (a file without the
field means on). The key does nothing in the hatch view, on the map, docked, while the menu is open
and outside docking mode; in the learning mode `.` stays the key of the terminal.

## Approaches considered

- Keys relative to the screen of a free camera: the same key would then push elsewhere after every
  drag, and disc and hatch view would disagree. Rejected.
- Camera in the frame of the dock: disc and picture agree only once lined up. Rejected.
- Arrows only: correct, but the keys still have to be read one by one. Kept as one of three parts.
