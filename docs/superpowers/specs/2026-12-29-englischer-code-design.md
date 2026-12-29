# Englischer Programmcode

Regel des Nutzers: Programmcode ist englisch, auch die Variablen. Oberfläche,
Aufgabentexte, Erklärungen und Kommentare bleiben deutsch. Ältere Entwürfe
beschreiben noch die deutschen Namen.

## Spielercode

| Datei | Namen |
|---|---|
| `emergency_power.rs` | `main_switch`, `time_left(charge, consumption)`, `warning(hours)` |
| `manual_control.rs` | `turn(left, right)`, `hold(turn_rate)`, `throttle(lever)` |
| `attitude.rs` | `align(s: &Sensors)`, `shortest_way(degrees)`; `s.angle`, `s.turn_rate`, `FULL_FORCE`, `MAX_TURN_RATE` |
| `engine.rs` | `thrust(e: &Engine)`, `mean(a, b, c)`; `e.speed`, `e.goal`, `e.temperature` |
| `scanner.rs` | `count`, `nearby`, `nearest(objects: &[Object])`; `name`, `distance` |

`melde!` heißt `report!`. Jeder Name, den eine Aufgabe braucht, wird beim ersten
Auftreten auf Deutsch erklärt. Der Bordcomputer versteht die englischen Namen und
die deutschen Wörter. Wer einen früheren Namen tippt, bekommt den heutigen
genannt (`bord::names`).

Unverändert: Ordner `programme/`, `fortschritt.json`, das Startwort
`systemausfall`, die `FLIPBURN_*`-Namen.

## Vorhandene Dateien (`bord::migration`)

Einmalig beim Start, vor dem ersten Lesen:

- Fehlt die neue Datei und gibt es die alte, entsteht die neue aus dem
  umgestellten Text. Die alte bleibt byteweise als `<alter Name>.vorher`.
  Ungespeicherter Text (`.sicherung`) wird mit umgestellt.
- Umbenannt wird auf Ebene der Rust-Zeichen: Felder nach einem Punkt,
  Funktionen, Typen, Konstanten, `melde!`; in Kommentaren die bekannten
  Schreibweisen. Zeichenketten und eigene Variablen bleiben. Der Parameter `t`
  wird nur zu `e`, wenn `e` noch nicht vorkommt.
- Kollidiert ein neuer Name mit einem eigenen, wird die Datei unverändert
  übernommen und das gemeldet.
- Fehlt `shortest_way` oder `mean`, wird die sabotierte Funktion angehängt und
  Aufgabe 2 dieses Systems ist wieder offen. Gespeichert wird zuerst der
  Fortschritt, dann entstehen die Dateien; ein Abbruch verliert nichts, der
  nächste Start macht weiter.
- Alte Fortschrittsschlüssel werden weiter gelesen. `neu` verschiebt alte und
  neue Namen.

Mit `FLIPBURN_KAPITEL` werden die Dateien ebenfalls umgestellt (sonst blieben die
alten neben neuen Vorlagen liegen). Gespeichert wird dabei nur die wieder offene
Aufgabe, nie der Stand des gewählten Kapitels.

## Terminal

Beim Öffnen, beim Wechsel des Reiters und bei einer neuen Aufgabe holt
`bord::Jump` die Funktion der offenen Aufgabe ins Bild und setzt den Cursor in
ihren Rumpf. Eine neue Aufgabe nimmt niemandem den Cursor, der ungespeicherten
Text oder eine Auswahl hat.
