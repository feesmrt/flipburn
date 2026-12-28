# Übergabe flipburn an Claude Code

Stand: 28.12.2026, Commit `a9984f3` auf `main`. Regeln und Fallen stehen in
`CLAUDE.md`, Aufbau und Tasten in `README.md`, die Schritte in `PLAN.md`. Hier
steht, was dort fehlt: Entscheidungen, Prüfstand und der nächste Auftrag.

## Was der Nutzer will

- Ein Weltraumsimulationsspiel für macOS, Windows und Linux in Rust.
- Realistische Orbitalmechanik in unserem Sonnensystem, futuristische Schiffe
  mit starkem Dauerschub, Stimmung wie in „The Expanse“. Eigene Welt, eigene
  Namen und eigene Schiffsentwürfe, nichts aus der Vorlage nachbauen.
- Hauptansicht ist das Schiff von außen. Später eventuell eine Ego-Perspektive,
  die auf die Schiffsansicht umschaltet. Die Karte ist die zweite Ansicht.
- Der Nutzer entwickelt Embedded-Firmware und ist in Rust, C und C++ zu Hause.

## Nächster Auftrag

1. **Schiffsansicht beurteilen.** Sie baut mit Bevy 0.19.1, aber zu Aussehen und
   Bedienung gibt es noch keine Rückmeldung. `game` starten und mit dem Nutzer
   durchgehen, am besten mit Screenshots:
   - Schiff auf der Schattenseite erkennbar? (Umgebungslicht 400, `ship_view.rs`)
   - Strahl, Fenster und Sonne zu hell? (Farbwerte in `mission/src/model.rs`)
   - Überdecken sich die Marken? Ihre Breite ist nur geschätzt (`ui.rs`).
   - Sterngröße, Dreh- und Zoomgeschwindigkeit angenehm?
   - Bleibt die Anzeige beim Wechsel mit 1 und 2 sichtbar?
2. **Handsteuerung und Autopilot in der Karte ausprobieren.** Auch dazu fehlt
   eine Rückmeldung: M, A/D, B, dann P. Die Uhr muss beim Neuplanen stehen.
3. Danach mit dem Nutzer den nächsten Schritt aus `PLAN.md` wählen.

Vorschläge für danach, noch nicht mit dem Nutzer entschieden:
- Kollisionen mit Himmelskörpern (bisher fliegt man hindurch)
- Andocken an einer Station, dafür Bezugssystem relativ zum Ziel
- Crew-Belastung, Abwärme, Sensoren mit Lichtlaufzeit

## Entscheidungen und Gründe

| Entscheidung | Grund |
|---|---|
| Bevy 0.19.1 statt 0.20 | Für 0.20 war keine passende `big_space`-Version zu finden (Recherche 28.12.2026) |
| `big_space` nicht eingebunden | Die Szene ist um das Schiff zentriert, `f64` reicht. Damit wäre auch 0.20 möglich, das ist nicht entschieden |
| Planeten auf analytischen Bahnen | Vorhersagbar bei jedem Zeitraffer, kein N-Körper-Drift |
| Feste Regelschritte, 1 s im Autopilot, 1/8 s von Hand | Ergebnis unabhängig von Bildrate und Zeitraffer |
| Handsteuerung höchstens 100x | Kleine Schritte und noch steuerbar |
| Pläne mit 95 % des Schubs | Reserve für die Regelung |
| Erzeugte Netze in `mission` (`model`: Strahl, Sterne; `globe`: Kugel, Ringe) | Ohne Bevy testbar, Drehsinn der Dreiecke geprüft; das Schiff ist `kestrel.glb` |
| Hilfe auf Taste 0 | F1 ist auf dem Mac die Helligkeitstaste |

`sim` und `mission` haben bewusst keine externen Abhängigkeiten, weil die
bisherige Umgebung keine Pakete laden konnte. Lokal gilt das nicht mehr: `glam`
statt des eigenen `Vec3` wäre möglich, bringt aber wenig.

## Prüfstand

- 84 Tests bestehen, `clippy -D warnings` ist sauber (ohne `game`; `game` lief
  nur gegen nachgebaute Schnittstellen durch Clippy, also lokal nachholen).
- Autopilot Erde–Mars: bei 0,15 und 0,3 g für 261 von 261 Startdaten eine Bahn
  (alle 3 Tage ab 2035), bei 0,1 g für 255.
- Unabhängige Gegenprobe des Schiffs: 6 Stunden Handflug gegen einen zweiten
  Integrator, 4 mm Abweichung. 119 zufällige Eingriffe mit großem Tank, danach
  Neuplanung: 119-mal im richtigen Orbit. Dieses Prüfprogramm liegt nicht im
  Repo.
- Rechenzeit in Release bei 100.000x: knapp 5 ms je Bild im Autopilot, 7 ms
  antriebslos (gemessen auf einem Linux-Server, nicht auf dem Mac).

## Bevy nachschlagen

Quellcode und offizielle Beispiele der genauen Version liegen lokal unter
`~/.cargo/registry/src/index.crates.io-*/bevy-0.19.1/examples` und in den
`bevy_*`-Ordnern daneben. Vor neuen Bevy-Aufrufen dort nachsehen.

## Offen im Repo

- Alle Commits laufen auf „Claude“. Der Nutzer kann sie auf sich umschreiben.
- Es gibt kein Git-Remote. Für GitHub fehlt `.github/workflows/ci.yml`:

```yaml
name: ci
on: [push, pull_request]
jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - run: cargo clippy -p sim -p mission -p cli --all-targets -- -D warnings
      - run: cargo test -p sim -p mission -p cli
```

- `flipburn-schiffsansicht` neben dem Repo ist eine überholte Kopie und kann weg.
