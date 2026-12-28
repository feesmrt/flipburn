# flipburn (Arbeitstitel)

Weltraumsimulation im Sonnensystem mit realistischer Orbitalmechanik und
starken Dauerschub-Antrieben.

```sh
cargo test -p sim -p mission                 # ohne Bevy-Build
cargo run --release -p cli
cargo run --release -p cli -- --g 0.3 --date 2036-04-01 --csv bahn.csv
cargo run --release -p game                  # Spiel (Bevy, Rust ab 1.95)
cargo run -p game --features dev             # schnellere Neubauten
```

| Pfad | Inhalt |
|---|---|
| `crates/sim` | Physik ohne Engine und ohne Abhängigkeiten: Ephemeriden, Gravitation, Integratoren, Antrieb, Autopilot |
| `crates/mission` | Flüge, Kartenprojektion, Bahnlinien, Anzeigetexte; ohne Engine, getestet |
| `crates/cli` | Konsolen-Demo Erde–Mars |
| `crates/game` | Schiffsansicht und Karte mit Bevy, dünne Schicht über `mission` |
| `PLAN.md` | nächste Schritte |

## Ansichten

Hauptansicht ist die **Außenansicht des Schiffs**: Das Schiff steht in der
Mitte, die Kamera umkreist es im Inertialsystem (Norden der Ekliptik oben). Eine
Ansicht aus dem Cockpit ist für später vorgesehen. Marken zeigen prograd und
retrograd (relativ zum Körper, in dessen Einflusssphäre das Schiff ist) und das
Ziel; außerhalb des Bildes stehen sie am Rand auf der Seite, zu der man drehen
muss. Ferne Körper werden herangeholt, ohne dass sich ihr Bild ändert, und haben
mindestens 1 Pixel Radius. Der Sternhimmel ist erfunden.

Die **Karte** ist die zweite Ansicht und zeigt die Ekliptik von Norden.
Flugziele sind Mars, Venus, Merkur und Jupiter. Die Flugtasten wirken in beiden
Ansichten gleich.

| Taste | Wirkung |
|---|---|
| Leertaste | Pause |
| Hoch / Runter | Zeitraffer 1x bis 100.000x |
| 1 / 2 / T | Schiffsansicht / Karte / wechseln |
| 0 (oder F1) | Hilfe an / aus |
| Mausrad | Zoom (Karte: an der Mausposition) |
| Links ziehen | Schiffsansicht: Kamera drehen; Karte: verschieben, löst den Fokus |
| Tab / Shift+Tab | Fokus der Karte wechseln |
| G / F | Schub in Schritten von 0,05 g (0,05 bis 1 g) |
| Rechts / Links | Startdatum um 1 Tag, mit Shift um 30 |
| Z | nächstes Ziel (Y wirkt ebenso, wegen QWERTZ und QWERTY) |
| Enter | neu planen und starten |
| R | denselben Flug von vorn, mit vollem Tank und Autopilot |
| M | Handsteuerung an / aus (aus: antriebslos) |
| P | Autopilot; passt der Plan nicht mehr, wird neu geplant |
| N | antriebslos |
| A / D | Gieren links / rechts |
| W / S | Nase runter / hoch |
| Q / E | Rollen links / rechts |
| H | Drehung abbremsen an / aus (Vorgabe an) |
| V / C | Schub mehr / weniger (ganzer Weg in 2 s) |
| B / X | voller Schub / Schub aus |
| I / K | Steuerdüsen vor / zurück |
| J / L | Steuerdüsen links / rechts |
| U / O | Steuerdüsen hoch / runter |

Die Tasten meinen die Position auf einer US-Tastatur. Drehen und Schieben
beziehen sich auf das Schiff: Liegt es in der Ekliptik mit der Oberseite nach
Norden, dreht A auf der Karte gegen den Uhrzeiger.

Schub, Datum und Ziel des nächsten Flugs gelten erst nach Enter. Scheitert die
Planung, bleibt der alte Flug. Während einer Neuplanung mit P steht die Zeit,
bei einem neuen Flug läuft der alte weiter. Von Hand ist der Zeitraffer auf 100x
begrenzt. Nach der Ankunft hält das Schiff die Zielbahn; die Uhr läuft bis 2050.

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
  Karte plant im Hintergrund, das Bild bleibt dabei nicht stehen.
