# flipburn

Weltraumsimulation im Sonnensystem: realistische Orbitalmechanik, Schiffe mit
starkem Dauerschub. Sprache mit dem Nutzer, Kommentare und Oberfläche: Deutsch.
Aufbau und Tasten stehen in `README.md`, die nächsten Schritte in `PLAN.md`.

## Befehle

- `cargo test -p sim -p mission -p cli` (etwa 1 Minute, ohne Bevy)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt`
- `cargo run --release -p game`

## Arbeitsweise

- Die Hauptsession (Opus) verwaltet, gibt Schnittstellen vor und prüft alles.
- Subagent mit Haiku: einfache, unkritische Aufgaben (Doku, Umbenennungen,
  Recherche).
- Subagent mit Sonnet: normale und kritischere Aufgaben (Physik, Bevy, Logik).
- Physik und Numerik nach dem Review zusätzlich unabhängig nachrechnen.
- Änderungen von wenigen Zeilen direkt machen, ohne Subagent.
- Commits erst, wenn der Nutzer es sagt. Eigene Commits je Thema.
- Testgrenzen nie lockern, um einen Test zu bestehen. Erst die Ursache finden.

## Architektur

- `sim`: Physik, nur SI und `f64`, heliozentrisch, Ekliptik J2000, keine
  Abhängigkeiten. `mission`: Logik und Kartenmathematik ohne Engine, getestet.
  `game`: dünne Bevy-Schicht (0.19.1), nur Eingabe und Zeichnen.
- Neue Logik gehört nach `sim` oder `mission`, damit sie ohne Bevy testbar ist.
- Bis zur Grafik alles in `f64`; erst die fertigen Werte werden `f32`.

## Fallen, die schon Zeit gekostet haben

- Zeit nie mit beliebigen kleinen Schritten aufsummieren: `f64`-Sekunden seit
  J2000 lösen nur 0,24 µs auf. Uhr und Schiff zählen ganze Takte von 1/64 s.
- Das Ergebnis darf nie von Bildrate oder Zeitraffer abhängen
  (`crates/sim/tests/playback.rs`, `vessel.rs`).
- Während einer Neuplanung steht die Uhr, sonst ist der Plan schon veraltet.
- `Target::state(t)` hat einen festen Versatz und ist nach der Ankunft keine
  Bahn. Das Schiff hält danach eine eigene Zielbahn.
- UI ohne `UiTargetCamera` hängt an der Kamera mit der höchsten `order`, auch
  wenn sie inaktiv ist. Beim Ansichtswechsel wird sie deshalb neu gesetzt.
- 2D-Gizmos und `Text2d` erschienen auch in der 3D-Kamera: nur in der Karte
  zeichnen.
- Planeten tragen ihr Licht als Eckenfarben (`mission::model`), eine gemeinsame
  Lampe gäbe falsche Phasen.
- `scene::apparent` holt ferne Körper heran und gilt nur für das aktuelle Auge.

## Stand

- Karte, steuerbares Schiff mit Autopilot: fertig, Tests grün.
- 3D-Schiffsansicht: baut mit Bevy 0.19.1 auf dem Mac. Helligkeit, Bloom,
  Sterngröße und überlappende Marken hat noch niemand beurteilt.
- Später: Ego-Perspektive im Cockpit, die in die Schiffsansicht umschaltet
  (`CameraMode::Cockpit` ist vorbereitet).
- Bekannte Lücken: keine Kollisionen, der Autopilot weicht der Sonne nicht aus,
  die Neuplanung prüft den Treibstoff nicht, Bahndaten nur bis 2050.
