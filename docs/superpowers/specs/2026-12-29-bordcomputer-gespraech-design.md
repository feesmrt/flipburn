# On-board computer for questions

Approved by the user on 2026-12-29, initially without an LLM.

## Purpose

Beginners lack the information on *what* a task is solved with. The on-board
computer says which building blocks it needs (if/else, variable, ...), explains
them with examples and answers questions. It never gives away the solution; the
three hints remain for that.

Not included: LLM, network, new chapters, new dependencies.

## Approaches

1. **Fixed lexicon with keyword search (chosen).** Offline, instant, never wrong,
   checkable. It understands only what is written in it, and says so honestly.
2. An LLM right away. More open, but it needs a model or key and can say wrong
   things or the solution. It comes later, on this basis.

## Part A: `crates/bord` (without Bevy)

`lexikon.rs` (lexicon)
- `enum Thema` (topic), and per topic `Eintrag { titel, woerter, text, beispiel }`
  (entry: title, words, text, example). Topics: Funktion (function), Antwort
  (answer; last line), Semikolon (semicolon), Kommazahl (decimal number),
  WahrFalsch (true/false), Rechnen (arithmetic), Vorzeichen (sign), Variable,
  Mut (`mut`), Vergleich (comparison), IfElse, ElseIf, UndOder (and/or: `&&`,
  `||`, `!`), Felder (fields: `t.tempo`), EigeneFunktion (own function),
  Klammern (brackets), Melde (report), Kommentar (comment).
- `text`: at most three short sentences, without any technical term that is not explained.
- `beispiel` (example): fully runnable inside a function, with everyday life
  instead of the task (tea, door, rain). Never the solution to a task.

`aufgaben.rs` (tasks): `Aufgabe` (task) gets `braucht: &[Thema]` (needs) and
`ansatz` (approach): one or two sentences, or a counter-question that prompts
thinking, without code.

`fehler.rs` (errors): `Fehler` (error) gets `thema: Option<Thema>`; the messages
listed below are explained.

`gespraech.rs` (conversation)
- `Kontext { system, aufgabe: Option<usize>, fehler: Option<&Fehler> }` (context)
- `antworte(frage: &str, kontext: &Kontext) -> Antwort`, a pure function. This is
  where the LLM will later step in, with this answer as its stand-in.
- `Antwort { absaetze: Vec<Absatz>, themen: Vec<Thema> }` (answer). `Absatz`
  (paragraph) is text or code; `themen` are clickable suggestions.
- `Gespraech` (conversation): history per system (at most 50 entries), input
  line with cursor (at most 200 characters), `frage` (question), `erklaere(Thema)`
  (explain), `was_brauche_ich` (what do I need), `erklaere_fehler` (explain
  error), `tipp` (hint). Line wrapping at a fixed character width, like the board;
  code lines keep their indentation.
- Search: case-insensitive, ä/ae and ß/ss treated the same; characters such as
  `==`, `&&`, `;` count as words; one typo is allowed from 5 letters, two from 8.
  The more specific match wins („else if“ before „if“). Nothing found: say so
  honestly and suggest the topics of the task. Asked for the solution: refer to the hints.

### Error messages

All cases from playing through get an accurate explanation:
- so far without an explanation: `:` or `÷` instead of `/`, `name = ...` as an
  answer, `then`, `if` without `{ }`, `=<`, `and`/`or`/`not`/`und`/`oder`, `&`
  instead of `&&`, `0.0 < x < 1.0`, `wahr - wahr`.
- so far misleading: `2,0`, `elif`, `println`/`melde` without `!`, `if a = b`,
  `let h = ...;` without a last line, empty function, two values one below the
  other, `12 / 3` (the advice gave `12 / 3.0`), assignment to a parameter, two `if`
  in a row with values, `min(...)`.

## Part B: `crates/game`

- Second field on the right while the terminal is open: below the target, above
  the measured values, to the right of the course lens. Layout in `mission::layout`,
  tested. If the window is too small for that, the conversation lies over the code
  and is switched with a button.
- At the top „Du brauchst:“ [“You need:”] with the building blocks as buttons;
  below it the history (scrollable), then the buttons „Was brauche ich?“ [“What do
  I need?”], „Erklär den Fehler“ [“Explain the error”] (only on an error) and
  „Tipp“ [“Hint”]; at the bottom the input line.
- Keyboard: click or Cmd+E/Ctrl+E switches between code and question. Enter asks,
  Esc goes back to the code. It is always visible where you are typing.
- Screenshot helper like the other `FLIPBURN_*` variables.

## Checks
- Every example compiles with the real `rustc`; none solves a task.
- Every task names its topics, and the solution in the last hint works with them.
- Questions in everyday language, with typos, empty, nonsensical, very long, with emoji.
- All 55 beginner errors: an accurate title, no „kann ich noch nicht erklären“
  [“I can't explain that yet”]; the advice really fixes the error.
- Typing in the question never changes the code and never triggers ship keys.

## Addendum: tricks

At the user's request, after each solved task the on-board computer unasked shows
a shorter or clearer version along with the longer one (`kniffe.rs`), never
beforehand. The button „Geht es kürzer?“ [“Is there a shorter way?”] pages
through the tricks for tasks already completed. Both versions solve the task,
checked with the real `rustc` and in flight.
