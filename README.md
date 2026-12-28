# flipburn (Arbeitstitel)

Weltraumsimulation im Sonnensystem mit realistischer Orbitalmechanik und
starken Dauerschub-Antrieben.

```sh
cargo test -p sim -p mission                 # ohne Bevy-Build
cargo run --release -p cli
cargo run --release -p cli -- --g 0.3 --date 2036-04-01 --csv bahn.csv
cargo run --release -p game                  # Karte (Bevy, Rust ab 1.95)
cargo run -p game --features dev             # schnellere Neubauten
```

| Pfad | Inhalt |
|---|---|
| `crates/sim` | Physik ohne Engine und ohne Abhängigkeiten: Ephemeriden, Gravitation, Integratoren, Antrieb, Autopilot |
| `crates/mission` | Flüge, Kartenprojektion, Bahnlinien, Anzeigetexte; ohne Engine, getestet |
| `crates/cli` | Konsolen-Demo Erde–Mars |
| `crates/game` | Karte des Sonnensystems mit Bevy, dünne Schicht über `mission` |
| `PLAN.md` | nächste Schritte |

## Karte

Die Karte zeigt die Ekliptik von Norden. Flugziele sind Mars, Venus, Merkur und
Jupiter.

| Taste | Wirkung |
|---|---|
| Leertaste | Pause |
| Hoch / Runter | Zeitraffer 1x bis 100.000x |
| Tab / Shift+Tab | Fokus wechseln |
| Mausrad | Zoom an der Mausposition |
| Links ziehen | verschieben, löst den Fokus |
| G / F | Schub in Schritten von 0,05 g (0,05 bis 1 g) |
| Rechts / Links | Startdatum um 1 Tag, mit Shift um 30 |
| Z | nächstes Ziel (Y wirkt ebenso, wegen QWERTZ und QWERTY) |
| Enter | neu planen und starten |
| R | denselben Flug neu starten |

Schub, Datum und Ziel gelten erst nach Enter. Scheitert die Planung, bleibt der
alte Flug.

## Regeln für `sim`

- Nur SI-Einheiten und `f64`, heliozentrisch, Ekliptik J2000.
- Keine Abhängigkeit zu Bevy. Die Engine liest nur Zustände aus.
- Zeit nie mit beliebigen kleinen Schritten aufsummieren. `f64`-Sekunden lösen
  heute nur 0,24 µs auf, bei 400 km/s wird daraus über Tage ein Fehler von
  Kilometern. Die Integratoren runden den Schritt passend; als Spieltakt 1/64 s
  statt 1/60 s nehmen, denn das ist exakt darstellbar.

## Bekannte Grenzen

- Planetenbahnen gelten von 1800 bis 2050, der Mond ist grob genähert.
- Der Autopilot fand bei 0,15 g und 0,3 g für alle 261 geprüften Startdaten
  (alle 3 Tage, 2035 bis 2037) eine Bahn, bei 0,1 g für 255. Darunter scheitert
  er häufiger. Oberflächen müssen den Fehlerfall anzeigen.
- Er weicht keinem Körper aus. Demo und Karte warnen bei zu geringem Abstand.
  Manche Bahnen führen bis auf 0,034 AE an die Sonne.
- Bei 0,05 g scheitert die Planung öfter und kann einige Sekunden dauern. Die
  Karte plant im Hintergrund, der alte Flug läuft so lange weiter.
