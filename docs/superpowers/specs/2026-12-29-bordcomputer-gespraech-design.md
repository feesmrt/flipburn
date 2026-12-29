# Bordcomputer zum Fragen

Vom Nutzer am 29.12.2026 freigegeben, zunächst ohne LLM.

## Wozu

Unerfahrenen fehlt die Information, *womit* man eine Aufgabe löst. Der
Bordcomputer sagt, welche Bausteine sie braucht (if/else, Variable, ...),
erklärt sie an Beispielen und beantwortet Fragen. Er verrät nie die Lösung;
dafür bleiben die drei Tipps.

Nicht dabei: LLM, Netzwerk, neue Kapitel, neue Abhängigkeiten.

## Ansätze

1. **Festes Lexikon mit Stichwortsuche (gewählt).** Offline, sofort, nie falsch,
   prüfbar. Versteht nur, was drinsteht, und sagt das ehrlich.
2. Gleich ein LLM. Freier, aber braucht Modell oder Schlüssel und kann
   Falsches oder die Lösung sagen. Kommt später auf dieser Grundlage.

## Teil A: `crates/bord` (ohne Bevy)

`lexikon.rs`
- `enum Thema` und je Thema `Eintrag { titel, woerter, text, beispiel }`.
  Themen: Funktion, Antwort (letzte Zeile), Semikolon, Kommazahl, WahrFalsch,
  Rechnen, Vorzeichen, Variable, Mut, Vergleich, IfElse, ElseIf, UndOder
  (`&&`, `||`, `!`), Felder (`t.tempo`), EigeneFunktion, Klammern, Melde,
  Kommentar.
- `text`: höchstens drei kurze Sätze, ohne Fachwort, das nicht erklärt wird.
- `beispiel`: vollständig lauffähig in einer Funktion, mit Alltag statt
  Aufgabe (Tee, Tür, Regen). Nie die Lösung einer Aufgabe.

`aufgaben.rs`: `Aufgabe` bekommt `braucht: &[Thema]` und `ansatz`, ein bis zwei
Sätze oder eine Gegenfrage, die zum Denken anstößt, ohne Code.

`fehler.rs`: `Fehler` bekommt `thema: Option<Thema>`; die unten genannten
Meldungen werden erklärt.

`gespraech.rs`
- `Kontext { system, aufgabe: Option<usize>, fehler: Option<&Fehler> }`
- `antworte(frage: &str, kontext: &Kontext) -> Antwort`, eine reine Funktion;
  hier setzt später das LLM an, mit dieser Antwort als Ersatz.
- `Antwort { absaetze: Vec<Absatz>, themen: Vec<Thema> }`, `Absatz` ist Text oder
  Code; `themen` sind anklickbare Vorschläge.
- `Gespraech`: Verlauf je System (höchstens 50 Beiträge), Eingabezeile mit
  Cursor (höchstens 200 Zeichen), `frage`, `erklaere(Thema)`, `was_brauche_ich`,
  `erklaere_fehler`, `tipp`. Umbruch zu Zeilen in fester Zeichenbreite wie die
  Tafel, Codezeilen behalten ihre Einrückung.
- Suche: klein, ä/ae und ß/ss gleich, Zeichen wie `==`, `&&`, `;` zählen als
  Wörter, ein Tippfehler ab 5 Buchstaben, zwei ab 8. Genaueres gewinnt
  („else if“ vor „if“). Nichts gefunden: ehrlich sagen und die Themen der
  Aufgabe vorschlagen. Nach der Lösung gefragt: auf die Tipps verweisen.

### Fehlermeldungen

Alle Fälle aus dem Durchspielen bekommen eine zutreffende Erklärung:
- bisher ohne: `:` oder `÷` statt `/`, `name = ...` als Antwort, `then`, `if`
  ohne `{ }`, `=<`, `and`/`or`/`not`/`und`/`oder`, `&` statt `&&`,
  `0.0 < x < 1.0`, `wahr - wahr`.
- bisher irreführend: `2,0`, `elif`, `println`/`melde` ohne `!`, `if a = b`,
  `let h = ...;` ohne letzte Zeile, leere Funktion, zwei Werte untereinander,
  `12 / 3` (Rat ergab `12 / 3.0`), Zuweisung an einen Parameter, zwei `if`
  hintereinander mit Werten, `min(...)`.

## Teil B: `crates/game`

- Zweites Feld rechts, solange das Terminal offen ist: unter dem Ziel, über
  den Messwerten, rechts der Kurslinse. Aufteilung in `mission::layout`, getestet.
  Ist das Fenster dafür zu klein, liegt das Gespräch über dem Code und wird mit
  einem Knopf umgeschaltet.
- Oben „Du brauchst:“ mit den Bausteinen als Knöpfe, darunter der Verlauf
  (rollbar), dann die Knöpfe „Was brauche ich?“, „Erklär den Fehler“ (nur bei
  Fehler) und „Tipp“, unten die Eingabezeile.
- Tastatur: Klick oder Cmd+E/Strg+E wechselt zwischen Code und Frage. Enter
  fragt, Esc geht zurück zum Code. Es ist immer sichtbar, wohin man tippt.
- Bildhilfe für Screenshots wie die übrigen `FLIPBURN_*`.

## Prüfungen

- Jedes Beispiel übersetzt mit echtem `rustc`; keines löst eine Aufgabe.
- Jede Aufgabe nennt Themen, und die Lösung im letzten Tipp kommt mit ihnen aus.
- Fragen in Alltagssprache, mit Tippfehlern, leer, unsinnig, sehr lang, mit Emoji.
- Alle 55 Anfängerfehler: zutreffender Titel, kein „kann ich noch nicht
  erklären“; der Rat behebt den Fehler wirklich.
- Tippen in die Frage ändert nie den Code und löst nie Schiffstasten aus.

## Nachtrag: Kniffe

Auf Wunsch des Nutzers zeigt der Bordcomputer nach jeder gelösten Aufgabe
ungefragt eine kürzere oder klarere Fassung samt der längeren (`kniffe.rs`), nie
vorher. Der Knopf „Geht es kürzer?“ blättert durch die Kniffe zu Geschafftem.
Beide Fassungen lösen die Aufgabe, geprüft mit echtem `rustc` und im Flug.
