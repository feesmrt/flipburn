# Variety in the learning mode: bug hunts and scanner

Approved by the user on 2026-12-29. Reason: all twelve tasks are „Zahlen
hinein, eine Zahl heraus“ [“numbers in, one number out”], half of them if/else.

## Approaches

1. **Replace one task each in chapters 3 and 4 with a bug hunt, and add chapter 5
   with lists (chosen).** New kinds of activity, little rework.
2. Re-cut all chapters. Bigger, and what has been proven would be lost.
3. Extra tasks alongside. Changes nothing about the impression of the main tasks.

## Bug hunt

The code is there, but the intruder has changed it. You read it, compare it with
the values on the board and correct it. Both functions really work: the frame
sends the measured values through them before the player's code sees them.

**Chapter 3, task 2 „Sabotage im Kompass“** [“Sabotage in the compass”] (instead
of „Richtung“ [“Heading”])

    pub fn kuerzester_weg(grad: f64) -> f64 {
        if grad > 90.0 {
            grad + 360.0
        } else {
            grad
        }
    }

The compass reports 0 to 360 degrees; what is needed is the shortest way, from
-180 to 180. Two errors: 90.0 instead of 180.0, + instead of -. Frame:
`s.winkel = kuerzester_weg(rohwinkel)`, where rohwinkel = the angle modulo 360.

**Chapter 4, task 2 „Sabotage im Fühler“** [“Sabotage in the sensor”] (instead of
„Abschalten“ [“Shut down”])

    pub fn mittelwert(a: f64, b: f64, c: f64) -> f64 {
        a + b + a / 3.0
    }

Three temperature sensors; what is needed is their mean. Two errors: a instead of
c, and the bracket is missing. Frame: `t.temperatur = mittelwert(T - 6, T + 2, T + 4)`.
Task 3 „Nicht überhitzen“ [“Don't overheat”] now also demands switching off at
the target; the brief and the hints say so.

Both are checked at once against fixed values, without a flight.

**Older player files** do not know the functions. At start, a missing function
together with its comment is appended from the template below; the previous state
stays next to it as `<file>.vorher`, and the rest of the text stays identical,
character for character. This applies only to these two functions; otherwise
„Die Funktion … fehlt“ [“The function … is missing”] stays.

## Chapter 5: scanner (`scanner.rs`)

    pub struct Objekt { pub name: String, pub abstand: f64 }  // Mio. km

The objects are the real celestial bodies, with their distance to the surface.

1. **How many?** `anzahl(objekte: &[Objekt]) -> usize`: `objekte.len()`.
2. **Nearby:** `nahe(objekte: &[Objekt]) -> usize`: count all under 1.0 million km,
   with `for` and a counter.
3. **The nearest:** `naechstes(objekte: &[Objekt]) -> Option<&Objekt>`: `None` for
   an empty list.

Checked on fixed lists (empty, one, several; nearest at the front, at the back, in
the middle). The board then continuously shows the result for the real sky. The
name in the story: the chapter is called „Scanner“ [“Scanner”], freely after the
engine.

## Passing lists

The frame gets a fixed buffer in wasm memory. The game writes the objects into it;
the frame turns them into a `Vec<Objekt>`. Answers remain a number (option: number
or -1). The memory is reset after each call, as before. The type on the game side
is an ordinary Rust type, so that a later autopilot and an external interface can
use the same data; nothing more is built for that now.

## On-board computer

New topics: list, loop (`for`), option (maybe nothing), finding errors. The fixed
answer „Hier brauchst du keine Schleife“ [“You don't need a loop here”] and the
error message with the same wording do not apply in the scanner. For each new
task: building blocks, approach, three hints and one trick (`rem_euclid`;
`[a, b, c].iter().sum()`; `len` instead of a counter; `iter().filter().count()`;
`min_by`).
