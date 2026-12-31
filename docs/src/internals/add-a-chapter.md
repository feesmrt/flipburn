# Add a task or a chapter

All paths are under `crates/bord/src` unless said otherwise.

## Change or replace a task

Every chapter has **exactly three tasks**. The number 3 is part of the types
(`[Task; 3]`, `[bool; 3]`, `[Trick; 3]`), and the board says “Task n of 3”.
Adding a fourth task means changing all of those; replacing one does not.

1. In `tasks.rs`, edit the entry in the chapter's array (`EMERGENCY_POWER`,
   `MANUAL_CONTROL`, `ATTITUDE`, `ENGINE`, `SCANNER`, ...):
   - `function`: the function the player edits,
   - `title`, `instruction`, `approach_hint`: in German **and** English,
   - `tips`: three, the last one nearly the solution. Put the code after
     `durch: ` (German) / `with: ` (English), or make the whole tip code. The
     tests take the solution from there.
   - `cases`: fixed test values (`case`, `case3`, `list_case`). An empty list
     means only the flight counts.
   - `needs_flight`: `true` if it must also work in flight; then the code that
     judges the flight has to exist (`Check` and `BrakeCheck` in `tasks.rs`,
     the `record_*` methods and `on_burn` in `board.rs`),
   - `needs`: the lexicon topics the solution uses.
2. A new function also needs an entry in the chapter's `functions` (in
   `systems.rs`), an export in `frame/<file>` and a stub in both templates.
3. Add the matching trick in `tricks.rs`.
4. Run the tests (below).

## Add a chapter

The order of the `System` variants is the order of the chapters.

1. **`systems.rs`**: add the variant to `System`; increase `System::COUNT`; add
   it to `System::ALL`; add a `Chapter` to `CHAPTERS` in the same position:
   `name`, `file`, `template!("x.rs")`, `frame!("x.rs")`, `functions` (name,
   signature, parameter kinds, return kind), `tasks`, `intro`, `outro`,
   `done_text`. Also update the `done_text` of the previous chapter, which now
   has a successor (the last one's says that more chapters will come later).
2. **`tasks.rs`**: a `const X: [Task; 3]`.
3. **`template/x.rs` and `template/en/x.rs`**: identical code, only comments
   differ; English lines at most 70 characters.
4. **`frame/x.rs`**: any types the player sees, then

   ```rust
   #[path = "x.rs"]
   #[forbid(unsafe_code)]
   mod program;

   #[unsafe(export_name = "my_function")]
   pub extern "C" fn e_my_function(a: f64, _: f64, _: f64) -> f64 {
       let f: fn(f64) -> f64 = program::my_function;
       f(a)
   }
   ```

   The export name must equal the `name` in `functions`. `frame.rs` is prepended
   automatically.
5. **Tables that the compiler will point you to:** `tricks.rs` (`TRICKS`),
   `problem.rs` (`PLAYER_FILES`), `names.rs` (`functions`; an empty list for a
   new chapter), `migration.rs` (`old_file`: `None`).
6. **`program.rs`**: a typed method to call your functions. A new parameter or
   return kind also needs a `Kind` variant in `systems.rs` and its formatting in
   `call_text` / `value`.
7. **`board.rs`**: whatever should appear on the board (values, answers) and the
   checks that need the flight. Test cases and unlocking work without changes.
8. **Board computer:** new building blocks need a `Topic` in `lexicon.rs` with an
   example that compiles in both languages and does not give away a solution.
9. **If the chapter unlocks keys or affects the flight:** add a field to
   `mission::Systems` (`voyage.rs`, and its save and load in `save.rs`), set it
   in `systems()` in `crates/game/src/outage.rs`, pass the program to the voyage
   in `connect` there, and update the help texts in `mission::help`.
10. **Tests:** add the chapter to the solution tables in `tests/english.rs`
    (`steps`) and the progress arrays in `tests/chapters.rs` and `tests/engine.rs`,
    and the walk through all chapters in `crates/game/src/outage/tests.rs`. Old saves
    without the new chapter still load.

## Test

```sh
cargo test -p bord          # compiles real player code, needs the wasm target
cargo test -p mission
cargo test -p game
cargo clippy --workspace --all-targets -- -D warnings
```

The tests check, among other things, that every task is solved by its last hint,
that the fresh templates compile and solve nothing, that no text gives away a
solution, and that English texts contain no German.
