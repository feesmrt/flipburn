# Languages: German and English

Request from the user of 2026-12-29: implement after the pause menu.

- Switchable in the menu under settings, first line „Sprache / Language“, takes
  effect immediately, stored as `"language": "de"|"en"`. Default German.
  `FLIPBURN_SPRACHE=en` takes precedence and is not stored (also for images).
- Everything that appears in the game is translated: HUD, map, help, menu,
  performance display, messages, learning mode including templates, tasks, hints,
  lexicon, tricks, error explanations and the questions to the on-board computer.
  Not: `cli`, console, comments in the program, README.
- Numbers: German 1.234,5, English 1,234.5. Dates: German 10.09.2035, English
  10 Sep 2035. In player code always Rust notation.
- Celestial bodies are named in the selected language, also for the scanner.
- Templates: separate comments per language, same code. An unchanged template of
  one language is switched to the other when switching; own code remains as it is,
  including its comments. „Unberührt“ [“untouched”] applies to both templates.
- File names and the format of saves do not depend on the language.
- The on-board computer understands questions in the selected language. Answers
  already given remain. Errors in the code are explained again after switching.

Implementation: crate `lang` (`Text { de, en }`, `t!(de, en)`, one language per
process, per thread in tests). Discarded: language files with keys (missing texts
would only be noticed in the game) and a parameter through all functions (hundreds
of places without benefit).
