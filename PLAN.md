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
- [x] Handsteuerung, Autopilot und Neuplanung in der Karte: in `mission`
      getestet, Darstellung auf dem Mac geprüft
- [x] Wendig mit 2 °/s² und 10 °/s (180° in 23 s), Handschub der Düsen 0,5 m/s²
- [x] Steuerdüsen sichtbar: acht Blöcke am Modell, Verteilung in
      `mission::thrusters`; Wirkung in Bewegung noch zu beurteilen
- [ ] Bezugssystem wechseln: in Zielnähe relativ zu Planet oder Station rechnen

Fertig, wenn: Ein gestörter Flug trotzdem im Zielorbit ankommt.

- [x] 3D-Karte mit Raster, Route, Umlaufbahn und Anklicken (`mission::map`);
      Bediengefühl mit der Maus noch zu beurteilen. Asteroiden fehlen darin
      noch.

## 4. 3D-Ansicht
Die Außenansicht des Schiffs ist die Hauptansicht, die Karte ist zweitrangig.
`big_space` ist derzeit unnötig: Die Szene ist um das Schiff zentriert, ferne
Körper werden winkeltreu herangeholt (`mission::scene`).
- [ ] Außenansicht mit Schiff, Planeten, Sternen und Marken: in `mission`
      getestet, Darstellung geprüft; Dreh- und Zoomgefühl noch zu beurteilen
- [x] Triebwerksstrahl (in obigem Stand)
- [x] Planetentexturen, Atmosphäre mit Einfachstreuung, Saturnringe
- [x] Himmel mit Milchstraße und Farbnebeln, auch als Spiegelung
      (`mission::sky`); Wirkung in Bewegung noch zu beurteilen
- [x] Beleuchtung: hartes Sonnenlicht, Planetenschein, Triebwerkslicht
      (`mission::light`); Wirkung in Bewegung noch zu beurteilen
- [ ] Offen nach dem Sichtvergleich: eigenes Raytracing für das Schiff
      (Weg 2 der Beleuchtungs-Spec); Planeten in der Spiegelumgebung, damit
      auch blankes Metall ihren Schein zeigt
- [ ] Später: Ansicht aus dem Cockpit (`CameraMode::Cockpit`), dann
      First-Person mit Wechsel zur Außenansicht

## Orbit und Absturz
Umlaufbahnen folgen schon aus der Schwerkraft.
- [x] Aufschlag zerstört das Schiff, Warnung mit Restzeit und gebremstem
      Zeitraffer, tiefster und höchster Bahnpunkt in der Anzeige
- [x] Autopilot „In den Orbit einschwenken“ (Taste 4)
- [x] Explosion beim Aufschlag (`mission::blast`)
- [x] HUD mit Kurslinse und Ausrichthilfen (Tasten 5 bis 9, Maus)
- [ ] Luftwiderstand und Hitze, damit zu tiefe Bahnen absinken

## Menü und Spielstände
- [x] Pausenmenü (Esc), Spielstände samt Programmcode, Einstellungen, kompletter
      Neustart; Tastatur, Maus und Vollbild noch selbst zu beurteilen
- [x] Oberfläche umschaltbar Deutsch / Englisch; englische Texte noch selbst zu
      beurteilen

## Hilfe
- [x] Eigene Seite mit Reitern und gezeichneten Tasten statt Textblock; selbst
      zu beurteilen, ob Einsteiger damit zurechtkommen

## Lernmodus „Systemausfall“
Das Spiel bringt Rust bei: Ausgefallene Schiffssysteme werden mit eigenem Code
neu gestartet.
- [x] Bordcomputer (`bord`): Spielercode übersetzen und sicher ausführen
- [x] Bordterminal im Spiel
- [x] Kapitel 1 bis 4: Notstrom, Handsteuerung, Lageregelung, Triebwerk
- [ ] Selbst durchspielen, danach Texte, Tipps und Schwierigkeit nachziehen
- [x] Bordcomputer zum Fragen, Kniffe nach jeder Aufgabe
- [x] Mehr Abwechslung: zwei Fehlersuchen (Kapitel 3 und 4), Kapitel 5 Scanner mit
      Listen
- [ ] Danach Funkspruch (Text) und Kapitel 6 Ablauf und Orbit (`enum`)
- [x] Programmcode auf Englisch: Namen im Spielercode (Funktionen, Felder, Dateien)
      und in `bord`; vorhandene Spielerdateien mit Sicherungskopie umstellen
- [ ] Bordcomputer mit LLM: erst lokal (z. B. Gemma), dann auch DeepInfra oder
      OpenRouter

## 5. Spielbarer Kern
- [x] Hafen 1 in der Erdumlaufbahn, in Schiffsansicht und Karte
      (`sim::station`, `mission::station`); Aussehen in Bewegung noch zu beurteilen
- [ ] Andocken an einer Station und Zusammenstoß mit ihr
- [ ] Belastung der Crew durch hohen Schub, Abwärme und Radiatoren
- [ ] Sensoren mit Lichtlaufzeit

Danach entscheiden: Handel, Kampf oder Missionen als Schwerpunkt.

## Backlog (Ideen des Nutzers, für später)
- **Eigener Autopilot ohne Grenzen:** Man schreibt ein vollständiges Programm
  beliebiger Komplexität, das zum Beispiel allein zum Mars fliegt, an einer Station
  andockt, Waren einlädt, zur Erde zurückfliegt, andockt und auslädt. Braucht
  Stationen, Andocken, Waren und Programme, die sich etwas merken.
- **Externe Schnittstelle:** Das Schiff von außen steuern, über ROS 2 oder eine
  allgemeine Schnittstelle. Die Grafik kann dann in eine Art Standby gehen.
- **Mehrere Sprachen:** Deutsch und Englisch sind erledigt (Crate `lang`),
  weitere Sprachen offen.

## Offene Entscheidungen
- **Epoche:** Soll das Spiel nach 2050 spielen, braucht es andere Bahndaten,
  z. B. JPL-Ephemeriden über das Crate `anise`.
- **Antrieb:** `exhaust_velocity` in `Ship` ist der wichtigste Balancing-Wert.
- **Ausweichen:** Autopilot mit Zwischenpunkt, wenn die Sonne im Weg steht.
