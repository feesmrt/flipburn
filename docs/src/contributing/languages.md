# Languages

The game is German and English. Code is English.

```rust
use lang::{Text, t};

let now = t!("Weiter", "Resume");                       // the chosen language
const LATER: Text = Text::new("Zurück", "Back");        // both, chosen on .get()
```

- Every new text comes in both languages. Menu texts live in
  `mission::menu::text`.
- Create a text only when it is shown. Whoever stores one (state, saved game)
  would keep the old language: store the kind, or a `lang::Text`.
- `lang::set` is called only by `menu::options::speak`.
- `lang::with` sets the language for one thread only, for tests. Bevy systems run
  on other threads.
- `lang::Text` has the same name as Bevy's `Text`; import it under another name
  there.
- Some names stay German because players' files depend on them: `programme/`,
  `spielstaende/`, `einstellungen.json`, `fortschritt.json`, and the keys and
  values inside saves.

Tests check that the English texts contain no German and that English templates
have the same code as the German ones.
