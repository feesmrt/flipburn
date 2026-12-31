# Cold start: story and systems

Draft of the main session of 2026-12-29. For the night the user said „entwickel
soweit weiter wie es nach deiner Meinung Sinn macht“ [“develop it further as far
as you think makes sense”]; the decisions below are proposals and not yet checked by the user.

## What it is about
The ship wakes up dark. Something has erased all on-board programs. The hardware
is intact, but every system needs code again. The player writes it in Rust, one
system after another, and then really flies with it.

- For people who have never programmed.
- It is a game, not a course: each task visibly changes the ship.
- No time pressure, no losing through wrong code; R resets.
- Whether it was a hack or a fault remains open for now. The on-board computer
  tells the story in short messages, at most two sentences, always dismissable by click.

## Chapters
| | System | File | Teaches | Visible effect |
|---|---|---|---|---|
| 1 | Emergency power | `notstrom.rs` | storing values, `bool`, arithmetic, `if` | Lights and HUD come on |
| 2 | Manual control | `handsteuerung.rs` | `if`/`else if`/`else`, sign | Keys work again |
| 3 | Attitude control | `lageregelung.rs` | arithmetic with measured values, `let` | Nose turns to the target |
| 4 | Engine | `triebwerk.rs` | several conditions, own function | Ship accelerates |
| 5 | Sensors | `sensoren.rs` | lists, `for`, `Option`, `match` | Names, map, distances |
| 6 | Defence | `defence.rs` | `match`, bug hunt, `struct` | fire control of the guns (see the defence design) |
| 7 | Solar arrays | `solar.rs` | `enum` with `match`, method, `&mut` (see the solar and fleet design) | arrays and battery |
| 8 | Orbit | `orbit.rs` | states | own orbit autopilot |

After that: asteroids and PDCs, station and docking.

### 1 Emergency power
The first success should not take longer than two minutes.
1. **Main switch:** `pub fn hauptschalter() -> bool { false }`. From `false` it
   becomes `true`: light in the ship and the HUD come on.
2. **Time left:** `pub fn restzeit(ladung: f64, verbrauch: f64) -> f64`. How many
   hours does the battery last? Checked at several values; the correct value
   appears in the HUD.
3. **Warning:** `pub fn warnung(stunden: f64) -> bool`. Below 2 hours `true`.
Then the reactor starts up, and the ship has power again.

### 2 Manual control
The keys are there, but nobody tells the thrusters what they mean.
1. **Turn:** `pub fn drehen(links: bool, rechts: bool) -> f64`. Left 1.0, right
   -1.0, otherwise 0.0. From now on A and D work through your own code. Once that
   is done, W S Q E and I J K L U O also work again, without further code.
2. **Braking (hold):** `pub fn halten(drehrate: f64) -> f64` for key H: steer
   against the rotation until it stops. Prepares attitude control.
3. **Throttle lever:** `pub fn schubhebel(hebel: f64) -> f64`. The lever sticks
   and also delivers values below 0.0 and above 1.0; the code limits them. Then V,
   C and B work again.

### 4 Engine
`pub fn schub(t: &Triebwerk) -> f64` with `t.tempo` (speed gained from the thrust
since ignition, m/s), `t.ziel` (target, m/s) and `t.temperatur` (temperature, °C).
Return 0.0 to 1.0; no valid number means thrust 0. The comma or the button
„Zünden“ [“Ignite”] starts and aborts (T is already the view switch, and all the
letters are taken); X always aborts; V/C/B take over by hand. The program ends
when the target is reached and it has returned 0.0 for 3 s.
1. **Ignition:** give thrust; done from 5 m/s.
2. **Shut down:** at most 2 m/s above the target; the program ends by itself.
3. **Don't overheat:** the target is now far away; full thrust switches off earlier.

The target is set at ignition in seconds of full acceleration: 15 s for tasks 1
and 2 (at 0.3 g 44 m/s, at most 750 °C), 50 s from task 3 (147 m/s).
Temperature: dT/dt = (20 + 1380 · Schub - T) / 20 s (Schub = thrust), exact per step.
From 1000 °C a protective shutdown (at full thrust after 24.8 s); re-ignition only
below 600 °C. About 0.71 thrust could be sustained indefinitely. The model solution
needs about 70 s and stays below 910 °C. The model lies in `mission::burn`; the
flight physics in `sim` remain untouched.

## Manual control only after chapter 2
Requirement of the user (2026-12-29): in survival mode one may not simply override
manually. Manual control is unlocked again before attitude control, with a simple task.
- Locked until then, including via buttons: turn, hold, attitude thrusters, thrust.
  A note names the failed system.
- Unlocked per task, see chapter 2.
- Autopilot (P) and orbit (4) remain locked until chapter 8.
- X (thrust off) is always allowed as an emergency stop.

## Technical
- `bord` knows several systems: file, frame, template, tasks and checks per system.
  Shared remain compiling, running, editor and board.
- A system is unlocked when the previous one is done. Completed systems keep
  running; each has its own file and can be changed at any time.
- Progress is stored in `programme/fortschritt.json`. If the file is missing or
  disturbs the game, the game starts over; the code is always kept.
- Checks per control step, independent of frame rate and time warp.
- Start as before with `systemausfall`; the normal game does not change.

## Order
First the on-board terminal, then several systems with chapters 1 and 2 before the
existing attitude control, then chapter 4. After that the user should play before
chapters 5 to 7 are made.
