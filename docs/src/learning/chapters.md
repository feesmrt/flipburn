# Story and chapters

```sh
rustup target add wasm32-unknown-unknown     # once
cargo run --release -p game
```

The game is one story. The ship's systems have failed, and you are drifting near
Earth. The board computer still runs on battery. You bring the systems back by
writing small Rust functions: chapters 1 to 4 are the prologue, one after the
other; chapters 5 to 8 are [projects of the free game](#after-the-prologue) that
follows. (`free` starts a [free flight](../quick-start.md#free-flight) without
any of this.) You do not need to know Rust: every chapter
starts with a template that explains what you need, and the
[board computer](board-computer.md) answers questions.

Each chapter has three tasks, and every task has three hints.

| # | Chapter | File in `programme/` | You learn about | Solving it brings back |
|---|---|---|---|---|
| 1 | Emergency Power | `emergency_power.rs` | functions, `true` / `false`, arithmetic, comparisons | lights, displays, battery |
| 2 | Manual Control | `manual_control.rs` | `if` / `else`, limits, signs | `A` `D`, then `W` `S` `Q` `E`, thrusters and `H`, then `V` `C` `B` |
| 3 | Attitude Control | `attitude.rs` | struct fields, `let`, finding a bug | pointing aids `5` to `9` |
| 4 | Engine | `engine.rs` | conditions, a second bug hunt | `,` runs your engine program |
| 5 | Scanner | `scanner.rs` | lists, `for` loops, `Option` | celestial bodies on the board |
| 6 | Defence | `defence.rs` | `match`, places in a list, values bundled in a `struct` | the four guns, in practices and by hand |
| 7 | Solar Arrays | `solar.rs` | your own `enum` with `match`, a method, changing values through `&mut` | the three arrays, the battery of the ship |
| 8 | Tractor Beam | `tractor.rs` | going through candidates, a method on a `struct`, keeping a value through `&mut` | the beam that hauls in the pieces of [mining](../guide/mining.md) |

The tasks, by name:

| Chapter | Task 1 | Task 2 | Task 3 |
|---|---|---|---|
| Emergency Power | Main switch | Time left | Warning |
| Manual Control | Turning | Stop with H | Thrust lever |
| Attitude Control | Signs of life | Sabotaged compass | Holding still |
| Engine | Ignition | Sabotaged sensor | Do not overheat |
| Scanner | How many? | Close by | The nearest one |
| Defence | On course? | Sabotaged targeting | Aim ahead |
| Solar Arrays | Open or fold? | How much power? | Turn to the Sun |
| Tractor Beam | The nearest piece | Brake in time | Is it worth it? |

The functions you write:

| Chapter | Functions |
|---|---|
| 1 | `main_switch`, `time_left`, `warning` |
| 2 | `turn`, `hold`, `throttle` |
| 3 | `align`, `shortest_way` |
| 4 | `thrust`, `mean` |
| 5 | `count`, `nearby`, `nearest` |
| 6 | `on_course`, `most_urgent`, `aim` (`fire` is given) |
| 7 | `may_open`, `Array::power`, `steer` (`shortest` is given) |
| 8 | `choose`, `pull`, `worth_it` (`Piece::value` is given) |

In chapters 3 and 4 the second task is a bug hunt: the template already contains
`shortest_way` or `mean` with two mistakes. The ship computes `s.angle` and
`e.temperature` with these functions. The scanner looks again about once a
second and gives distances to the surface in million kilometres.

## After the prologue

With the last task of chapter 4 the same ship flies on, without a break:
position, time and propellant stay. A save that already has chapter 4 solved goes
on this way when loaded. Harbor 1 has seen your engine flare and sends an
**emergency autopilot**. From here on there is [money, trade and
programs to buy](../guide/trade.md), and a story that goes on in short messages.
A project introduces itself when you first open its tab in the terminal.
A line in the ship view says how far the projects are; it goes after twelve seconds
and comes back when you solve a task. The terminal (`.`) always shows it.

- Docking by hand, further legs, the map, the flight preview and the speed
  reference work as in the free flight. By hand you have the full thrust of the
  ship.
- The emergency autopilot accelerates at most **0.1 g**, in every plan and on
  every leg (`Shift`+`V` stops there and says why).
- Your programs still fly: `A` `D`, the thrust lever, the pointing aids, and the
  engine program, now on `Shift`+`,` (`,` switches the speed reference).
- Scanner, defence, solar arrays and tractor beam are all open, in any order; each can also be
  [bought](../guide/trade.md#programs) and solved later. The board shrinks
  to one line that says how far they are; it is shown in full during a trial or
  exercise, while there is a notice and in the terminal (`.`).
- Until a project is solved, its system is as before: no distances from the
  scanner, arrays folded with the battery never below 4.5 kWh, no guns and no
  swarms.
- A solved project does its job: your solar program steers the arrays, your
  defence program is the automatic defence (`Shift`+`P`) in real swarms. If it
  crashes, the guns are yours (`F`, `Tab`). Practices cost nothing: hull, rounds
  and the automatic are afterwards as before.
- Stations charge for propellant, repair and rounds.
- `Enter`, `R` and a crash work as in the free flight. *Start from scratch* in
  the menu erases the programs and begins with the prologue.

## The guns in chapter 6

Your program is the fire control of the four [guns](../guide/defence.md). The
first task opens a box (`match` on `Option`), the second is a bug hunt in the
choice of the target, the third aims ahead: the rock is at `position +
velocity * t` when the round arrives, with `t = distance / speed`. For a rock
3,000 m away the round needs 2 s; flying 100 m/s sideways, the rock is 200 m
further on by then. That simple rule is enough; working `t` out again with the
distance to the new point is better.

The third task also needs a **trial**: press `Shift`+`B` (or the **Trial**
button). About nine rocks cross your way, the guns do exactly what your code
says, and you watch. The trial is passed with at least 76 % hull. The magazine
holds 1,900 rounds, so rounds fired past a rock or at rocks that miss the ship
are missed at the end. If it goes wrong, the board says why (no lead, wrong
rock, wrong order, no fire, ...) and ten seconds later the next trial starts;
opening the terminal or pressing `Shift`+`B` stops that. The ship is never lost,
and nothing is used up. The rocks come the same way for the same trial number at
any frame rate, and time runs at 1x.

The board computer asks your program eight times per second of flight time. A
program that never finishes is stopped with a message, and the game goes on.

After the chapter your program also takes the real swarms, `F` fires by hand,
`Tab` chooses a rock and `Shift`+`P` switches your program off and on;
`Shift`+`B` still starts trials. Real [swarms](../guide/defence.md) only come once
the chapter is solved.

## The arrays in chapter 7

With the end of the prologue the ship gets its power in another way. The reactor now only
charges while the main engine burns (or while docked). Otherwise the ship lives
on its battery and on the three [solar arrays](../guide/solar.md), and these no
longer fold or turn by themselves: they do what your program says.

| Function | Asked | Answer |
|---|---|---|
| `may_open(s: Situation) -> bool` | what is the ship doing? | `true`: arrays out |
| `Array::power(&self, sun: &Sun) -> f64` | for the display | watts of one array |
| `steer(arrays: &mut [Array])` | every control step | sets `array.motor` for each array |

`Situation` is an `enum` with the cases `Cruise`, `Thrust(g)`, `Docking` and
`Alarm`; the arrays have to be folded above 0.05 g, while docking and while
rocks are around. `Array` has `area` (m²), `angle` (degrees between the cells
and the Sun), `turn` and `sun` (where the array stands and where it should, in
degrees about its mast) and `motor` (degrees per second, at most
`MOTOR_MAX` = 15). `Sun` has `distance` (AU) and `shadow` (0 to 1). The power is

```text
408.3 W/m² * area * cos(angle), not below 0, / distance² * (1 - shadow)
```

The third task needs an **exercise**: press `T` (or the **Exercise**
button). For 75 seconds the ship rolls slowly, passes through a practice shadow
and pretends to burn with 0.3 g; only the drive is pretended, the arrays do
exactly what your code says. It is passed with at least 97 % of the possible
power while the arrays should face the Sun, and with the arrays folded during the
burn. Otherwise the board says why (not out, out during the burn, not turned,
turned away, too slow). Nothing can break, and `T` starts again. It does
not run while docking or burning, while the autopilot flies or during a swarm.

The battery starts with the 36 kWh of chapter 1. In this mode it never drops
below 4.5 kWh: a wrong program leaves the ship dim, not dead.

## The beam in chapter 8

Your program runs the [tractor beam](../guide/mining.md#the-tractor-beam).

| Function | Asked | Answer |
|---|---|---|
| `choose(pieces: &[Piece]) -> Option<usize>` | when the beam is free | which piece to take |
| `pull(p: &Piece, memory: &mut Memory) -> f64` | eight times a second | how hard: 1.0 pulls, -1.0 pushes |
| `worth_it(p: &Piece, hold: &Hold) -> bool` | before `choose` | only pieces that pass are offered |

A `Piece` has `distance` (m from the hatch), `speed` (m/s seen from the ship),
`mass` (t) and `price` (Cr per t). Every call starts from the same memory, as in
all chapters: what `pull` wants to remember it writes into `memory`, which the
ship keeps for the piece and hands back (and saves). The second task is a
**trial** with six practice pieces around the ship (`Shift`+`B` on the tab):
nothing is used up and nothing gained; it is passed when all are aboard and none
bounced. The third task is a bug hunt.

## How progress works

- In the prologue the next chapter opens when all three tasks of the previous
  one are done. After chapter 4 the other four open together.
- Some tasks are checked with fixed test values as soon as your program is
  saved. Others also have to work in flight.
- A solved task stays solved. If you later break the code, the board tells you.
- A key belonging to an open task is already unlocked so you can try it.
- Your own code really flies the ship. In chapters 3 and 4 one function
  computes a value the ship reads, so a bug there has effects in flight.
- `X` (thrust off) always works. In the prologue there is no autopilot and no
  orbit autopilot (`4`), and `N` switches between flying by hand and coasting.

## The engine in chapter 4

Press `,` (or the **Ignite** button) to start your program, and `,` or `X` to
abort (after the prologue `Shift`+`,`); `V`, `C` and `B` take over by hand. The ship asks your program eight
times per second of flight time. The engine heats up: from cold, full thrust
lasts just under 25 s, then the safety system shuts it down at 1,000 °C. It can
be restarted below 600 °C. Thrust by hand does not heat it.

The nose stays where it is (a pointing aid may keep running). `e.speed` is the
speed gained from your thrust since ignition. The program ends when the goal is
reached and it has returned `0.0` for 3 seconds. At a dock no program runs.

## Starting over and looking ahead

```sh
cargo run --release -p game -- new
```

The extra argument `new` (the older `neu` still works) moves your programs and progress
into `programme/alt-<time>` and starts again. Nothing is deleted.

To look at a later chapter without touching your saved progress, start with
`FLIPBURN_CHAPTER=3` (old files from earlier versions are still converted).

## Your files

Your programs stay in `programme/`, progress in `programme/fortschritt.json`.
Text you have typed but not saved is kept as `<file>.sicherung` and returns at
the next start. You can also edit the files with any editor; the game notices.

If you have files from an earlier version with German names, the game creates
the English file once at start, keeps the old one as `<old name>.vorher`, and
renames only the ship's own names. Your own variables stay.
