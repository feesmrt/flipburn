# Sprachen: Deutsch und Englisch

Auftrag des Nutzers vom 29.12.2026: nach dem Pausenmenü umsetzen.

- Umschaltbar im Menü unter Einstellungen, erste Zeile „Sprache / Language“, sofort
  wirksam, gespeichert als `"language": "de"|"en"`. Vorgabe Deutsch.
  `FLIPBURN_SPRACHE=en` geht vor und wird nicht gespeichert (auch für Bilder).
- Übersetzt wird alles, was im Spiel steht: HUD, Karte, Hilfe, Menü, Leistungsanzeige,
  Meldungen, Lernmodus samt Vorlagen, Aufgaben, Tipps, Lexikon, Kniffen,
  Fehlererklärungen und den Fragen an den Bordcomputer. Nicht: `cli`, Konsole,
  Kommentare im Programm, README.
- Zahlen: Deutsch 1.234,5, Englisch 1,234.5. Datum Deutsch 10.09.2035, Englisch
  10 Sep 2035. Im Spielercode immer Rust-Schreibweise.
- Himmelskörper heißen in der gewählten Sprache, auch für den Scanner.
- Vorlagen: je Sprache eigene Kommentare, derselbe Code. Eine unveränderte Vorlage der
  einen Sprache wird beim Umschalten zur anderen; eigener Code bleibt, wie er ist, auch
  seine Kommentare. „Unberührt“ gilt für beide Vorlagen.
- Dateinamen und Format der Spielstände hängen nicht von der Sprache ab.
- Fragen an den Bordcomputer versteht er in der gewählten Sprache. Schon gegebene
  Antworten bleiben stehen. Fehler im Code werden nach dem Umschalten neu erklärt.

Umsetzung: Crate `lang` (`Text { de, en }`, `t!(de, en)`, eine Sprache je Prozess, in
Tests je Thread). Verworfen: Sprachdateien mit Schlüsseln (fehlende Texte fielen erst
im Spiel auf) und ein Parameter durch alle Funktionen (hunderte Stellen ohne Nutzen).
