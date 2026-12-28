# Plan

## 1. Simulationskern (erledigt)
- [x] Sonne, acht Planeten, Mond auf analytischen Bahnen
- [x] Leapfrog und adaptives Dormand-Prince-Verfahren
- [x] Raketengleichung und Treibstoff
- [x] Autopilot „Flip and burn“ unter voller Gravitation
- [x] Konsolen-Demo mit CSV-Ausgabe

## 2. Karte in Bevy
Ziel: Flug Erde–Mars auf einer Karte ansehen, mit Zeitraffer.
- [x] `SimClock` mit festem Takt von 1/64 s und Zeitraffer 1x bis 100.000x;
      die Karte fliegt das Schiff aus `sim::Vessel`
- [x] Crate `crates/mission`: Flüge, Projektion, Bahnlinien, Anzeigetexte
- [x] Crate `crates/game` mit Bevy 0.19.1, auf dem Mac gebaut
      (`big_space` kommt erst mit der 3D-Ansicht)
- [x] Planetenbahnen und Schiffsbahn als Gizmos, Zoom und Fokus
- [x] Ziel, Startdatum und Schub per Tastatur wählen
- [x] Warnung, wenn eine Bahn zu nah an die Sonne führt
- [x] Planung im Hintergrund, damit das Bild nicht stehen bleibt

Fertig, wenn: Die Ankunft bei jedem Zeitraffer am selben Ort liegt. Belegt durch
`crates/sim/tests/playback.rs`.

## 3. Steuerbares Schiff
- [x] Lage und Drehrate (Quaternion), RCS, Haupttriebwerk mit fester Achse
- [x] Wende wirklich fliegen, statt sie als Pause zu rechnen
- [x] Regelung, die Abweichungen vom Plan während des Flugs korrigiert
- [ ] Handsteuerung, Autopilot und Neuplanung in der Karte: geschrieben und in
      `mission` getestet, die Darstellung ist auf dem Mac noch ungeprüft
- [ ] Bezugssystem wechseln: in Zielnähe relativ zu Planet oder Station rechnen

Fertig, wenn: Ein gestörter Flug trotzdem im Zielorbit ankommt.

## 4. 3D-Ansicht
Die Außenansicht des Schiffs ist die Hauptansicht, die Karte ist zweitrangig.
`big_space` ist derzeit unnötig: Die Szene ist um das Schiff zentriert, ferne
Körper werden winkeltreu herangeholt (`mission::scene`).
- [ ] Außenansicht mit Schiff, Planeten, Sternen und Marken: geschrieben und in
      `mission` getestet, baut mit Bevy, Darstellung noch zu beurteilen
- [x] Triebwerksstrahl (in obigem Stand)
- [ ] Planetentexturen, einfache Atmosphäre, Saturnringe
- [ ] Später: Ansicht aus dem Cockpit (`CameraMode::Cockpit`), dann
      First-Person mit Wechsel zur Außenansicht

## 5. Spielbarer Kern
- [ ] Andocken an einer Station
- [ ] Belastung der Crew durch hohen Schub, Abwärme und Radiatoren
- [ ] Sensoren mit Lichtlaufzeit

Danach entscheiden: Handel, Kampf oder Missionen als Schwerpunkt.

## Offene Entscheidungen
- **Epoche:** Soll das Spiel nach 2050 spielen, braucht es andere Bahndaten,
  z. B. JPL-Ephemeriden über das Crate `anise`.
- **Antrieb:** `exhaust_velocity` in `Ship` ist der wichtigste Balancing-Wert.
- **Ausweichen:** Autopilot mit Zwischenpunkt, wenn die Sonne im Weg steht.
