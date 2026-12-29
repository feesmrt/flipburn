# English program code

Rule of the user: program code is English, including the variables. Interface,
task texts, explanations and comments stay German. Older drafts still describe
the German names.

## Player code

| File | Names |
|---|---|
| `emergency_power.rs` | `main_switch`, `time_left(charge, consumption)`, `warning(hours)` |
| `manual_control.rs` | `turn(left, right)`, `hold(turn_rate)`, `throttle(lever)` |
| `attitude.rs` | `align(s: &Sensors)`, `shortest_way(degrees)`; `s.angle`, `s.turn_rate`, `FULL_FORCE`, `MAX_TURN_RATE` |
| `engine.rs` | `thrust(e: &Engine)`, `mean(a, b, c)`; `e.speed`, `e.goal`, `e.temperature` |
| `scanner.rs` | `count`, `nearby`, `nearest(objects: &[Object])`; `name`, `distance` |

`melde!` is called `report!`. Each name a task needs is explained in German at its
first occurrence. The on-board computer understands the English names and the
German words. Whoever types an earlier name is told the current one (`bord::names`).

Unchanged: the folder `programme/`, `fortschritt.json`, the start word
`systemausfall`, the `FLIPBURN_*` names.

## Existing files (`bord::migration`)

Once at start, before the first read:

- If the new file is missing and the old one exists, the new one is created from
  the converted text. The old one stays byte for byte as `<old name>.vorher`.
  Unsaved text (`.sicherung`) is converted too.
- Renaming works at the level of Rust tokens: fields after a dot, functions,
  types, constants, `melde!`; in comments the known spellings. String literals and
  the player's own variables stay. The parameter `t` becomes `e` only if `e` does
  not yet occur.
- If a new name collides with one of the player's own, the file is taken over
  unchanged and this is reported.
- If `shortest_way` or `mean` is missing, the sabotaged function is appended and
  task 2 of this system is open again. Progress is saved first, then the files are
  created; an interruption loses nothing, and the next start carries on.
- Old progress keys are still read. `neu` moves old and new names.

With `FLIPBURN_KAPITEL`, the files are converted as well (otherwise the old ones
would stay beside the new templates). Then only the reopened task is saved, never
the state of the chosen chapter.

## Terminal

When opening, when switching tabs and for a new task, `bord::Jump` brings the
function of the open task into view and places the cursor in its body. A new task
never takes the cursor from anyone who has unsaved text or a selection.
