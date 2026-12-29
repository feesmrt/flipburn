# Prototype: programming on-board systems in Rust

Branch `rust-prototyp`. Question it is meant to answer: is it fun to rewrite a
failed ship system in Rust yourself? The user is trying it out and wants to show
it to newcomers who have never written Rust.

## Flow
The game starts with `FLIPBURN_SYSTEMAUSFALL=1` or the argument `systemausfall`.
The ship drifts without propulsion in Earth orbit; attitude control has failed.
The player opens `programme/lageregelung.rs` in their editor, saves, the game
compiles immediately and reloads. Keys 5 to 9 align the ship with their program.
Without the mode nothing in the game changes.

## What the player writes
    use crate::*;

    pub fn ausrichten(s: &Sensoren) -> f64 {
        0.0
    }

`Sensoren { winkel, drehrate }` in degrees and degrees/s. `winkel` (angle) has a
sign: positive means the target still lies in the positive direction of rotation;
if the nose has gone past it, it becomes negative. `drehrate` (turn rate) positive
means in the positive direction.
Return -1.0 to 1.0: force of the attitude thrusters, 1.0 = full force in the
positive direction (2 °/s², constant `VOLLE_KRAFT`). Maximum rate 10 °/s. Plus
`melde!("...", ..)` for own output into the HUD.

Whoever returns 0.0 keeps turning as before. Nothing brakes by itself: that is the
learning effect.

## Tasks
1. **Sign of life (Lebenszeichen):** the nose moves (turn rate at least 1 °/s
   toward the target). Teaches: return value, decimal number.
2. **Direction (Richtung):** turn in the right direction, whichever side the target
   lies on. Done when the target has been turned toward at least once from both
   sides (angle > 0 and < 0). Teaches: `if`/`else`, comparisons.
3. **Stop (Anhalten):** 5 s in a row at most 2° off and at most 0.5 °/s. Teaches:
   arithmetic with `let`; braking: steer against the turn rate.

Each task has a title, a brief and three hints, which the player reveals one by
one; the last one nearly shows the solution. Completed tasks stay completed for the session.

## Technology
- Crate `crates/bord`, without Bevy, depends on `sim`. Compiles with `rustc`
  directly to `wasm32-unknown-unknown` (no cargo, no system linker needed, also on
  Windows), runs with `wasmi`.
- The frame (`rahmen.rs`, via `include_str!`) includes the player's file as a
  module with `#[forbid(unsafe_code)]`, so that line numbers match.
- Limit per call with fuel from wasmi; an endless loop, `panic!`, NaN and too much
  memory only cripple the program, never the game.
- The result must not depend on frame rate or time warp: the calculation also
  calls the program for discarded trial steps. That is why every call starts from
  the same memory state.
- Compiler errors are translated into German: our own explanation for the most
  common errors, otherwise the compiler's message. Always only the first error,
  large, with the line and the code line.
- If `rustc` or the target is missing, the game says exactly which command helps.

## Not included
Story, further systems, editor in the game, save states.

## Extension: on-board terminal
Requested by the user on 2026-12-29: the code is written directly in the game. The
external editor remains possible.

- Period (.) opens the terminal, Esc closes it. It lies on the left; ship, course
  lens and alignment buttons stay visible and clickable: change, save, click
  PROGRAD, watch.
- While it is open, all keys go to the text and none to the ship.
- Cmd+S or Ctrl+S, or the button „Speichern und starten“ [“Save and start”], writes
  the file; the rest is done by the on-board computer as before.
- Coloured code, line numbers, highlighted error line with its explanation.
- Task and hints remain visible while writing.
- Nothing is lost: closing keeps unsaved changes. If the file was changed externally
  at the same time, the player decides which state applies.
- „Vorlage wiederherstellen“ [“Restore template”], with a confirmation, undoable.
- Text logic (buffer, cursor, selection, undo, colours, scrolling) in `crates/bord`,
  tested; Bevy only draws.
