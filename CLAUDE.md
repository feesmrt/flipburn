# flipburn

Weltraumsimulation im Sonnensystem: realistische Orbitalmechanik, Schiffe mit
starkem Dauerschub. Sprache mit dem Nutzer, Kommentare und Oberfläche: Deutsch.
Programmcode (alle Namen, auch im Spielercode): Englisch.
Das Spiel selbst gibt es auf Deutsch und Englisch: neue Texte immer in beiden.
Aufbau und Tasten stehen in `README.md`, die nächsten Schritte in `PLAN.md`.

## Befehle

- `cargo test -p lang -p sim -p mission -p cli -p bord` (etwa 1 Minute, ohne Bevy;
  `bord` braucht `rustup target add wasm32-unknown-unknown`)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt`
- `cargo run --release -p game`, Lernmodus mit `-- systemausfall`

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

- `lang`: gewählte Sprache und zweisprachige Texte (`t!`, `Text`), ohne
  Abhängigkeiten. `lang::set` ruft nur `menu::options::speak`.
- `sim`: Physik, nur SI und `f64`, heliozentrisch, Ekliptik J2000, keine
  Abhängigkeiten. `mission`: Logik und die 3D-Karte (`map`: Kamera, Linien,
  Namen, Felder) ohne Engine, getestet.
  `bord`: Bordcomputer des Lernmodus ohne Engine (Spielercode mit rustc nach
  WebAssembly, Editor, Kapitel und Aufgaben).
  `game`: dünne Bevy-Schicht (0.19.1), nur Eingabe und Zeichnen.
- Neue Logik gehört nach `sim`, `mission` oder `bord`, damit sie ohne Bevy testbar ist.
- Bis zur Grafik alles in `f64`; erst die fertigen Werte werden `f32`.

## Fallen, die schon Zeit gekostet haben

- Text erst beim Anzeigen erzeugen: Wer ihn aufhebt (Zustand, Spielstand),
  behält die alte Sprache. Aufheben als Art oder `lang::Text`.
- `lang::with` gilt nur je Thread (Tests), Bevy-Systeme laufen auch auf anderen.
- `lang::Text` heißt wie Bevys `Text`: dort unter anderem Namen einbinden.
- Zeit nie mit beliebigen kleinen Schritten aufsummieren: `f64`-Sekunden seit
  J2000 lösen nur 0,24 µs auf. Uhr und Schiff zählen ganze Takte von 1/64 s.
- Das Ergebnis darf nie von Bildrate oder Zeitraffer abhängen
  (`crates/sim/tests/playback.rs`, `vessel.rs`).
- Während einer Neuplanung steht die Uhr, sonst ist der Plan schon veraltet.
- `Target::state(t)` hat einen festen Versatz und ist nach der Ankunft keine
  Bahn. Das Schiff hält danach eine eigene Zielbahn.
- UI ohne `UiTargetCamera` hängt an der Kamera mit der höchsten `order`, auch
  wenn sie inaktiv ist. Beim Ansichtswechsel wird sie deshalb neu gesetzt.
- Bevys eingebaute Schrift kennt keine Umlaute; `main.rs` ersetzt sie durch
  Fira Mono aus `crates/game/fonts`.
- Karte: 3D-Kamera (Himmel, Planeten) und darüber eine 2D-Kamera (Linien,
  Anzeigen) mit eigenem, vormultipliziert eingeblendetem Bild.
- Renderschichten: 1 gehört der Explosionswolke (`blast`), 2 und 3 der Karte.
  Eine doppelt belegte Schicht zeigte die Explosion in der Karte.
- Planeten haben ein eigenes Material (`game/src/planet.wgsl`) mit einer
  Sonnenrichtung je Körper, eine gemeinsame Lampe gäbe falsche Phasen.
- `ContactShadows` braucht TAA: Mit MSAA entsteht ein Punktraster.
- Schatten von Punktlichtern kosten sechs Durchläufe: drei Lampen mit
  Schatten waren +8 ms je Bild, drei Scheinwerfer +1,5 ms.
- Bildvergleiche nur mit `FLIPBURN_SCHUB` (sonst dreht der Autopilot das
  Schiff zwischen den Läufen).
- `REFLECTANCE` im Schiffsmaterial ist sehr klein: Lack glänzt nur über den
  Teil-Metallanteil in der ORM-Karte (`tools/ship/surface.py`).
- Düsenorte stehen zweimal: `tools/ship/duesen.py` und `mission::thrusters`.
  Nur gemeinsam ändern, `kestrel_glb.rs` prüft sie am Modell.
- `RenderDiagnosticsPlugin` lässt das Spiel auf Metal abstürzen,
  `SystemInformationDiagnosticsPlugin` meldet auf dem Mac nur Nullen.
- Der Boden der Planeten wird in `planet.wgsl` analytisch geschnitten, das Netz
  ist nur die Hülle. Die Facetten lagen sonst über 1 km unter dem Radius, dicht
  über dem Boden klaffte ein Streifen.
- Anzeige und Regelung der Ausrichthilfen nehmen beide `sim::Aim::direction`.
- Die Explosionswolke wird in einem kleineren Bild gerechnet
  (`blast_show.wgsl` setzt es ein), sonst kostet sie nah bis 39 ms.
- Nicht dasselbe `target` für mehrere Arbeitskopien: Danach baute das
  Hauptverzeichnis mit veralteten Teilen.
- Das Schiffsmodell liegt in Git LFS: Auch `git push --dry-run` lädt über den
  Hook echte Dateien hoch.
- Spielercode wird je Regelschritt gefragt, nie je Bild, und jeder Aufruf
  beginnt mit demselben Speicher. Sonst hängt der Flug an der Bildrate.
- Das offene Terminal leert `ButtonInput` nach dem Lesen. Neue Tasten müssen
  über `ButtonInput` gehen, sonst lösen sie beim Tippen aus.
- `scene::apparent` holt ferne Körper heran und gilt nur für das aktuelle Auge.
- Wer bei gleichem `GlobalZIndex` über wem liegt, hängt an der zufälligen
  Entity- und Archetyp-Reihenfolge: Schon eine neue Ressource dreht es um.
  Überlappendes braucht eine ausdrückliche Ebene (`ui::BELOW_HUD`).
- Cmd+Q läuft auf dem Mac ohne ein weiteres Bild: Kein System sieht das Ende.
  `menu::LastState` schreibt deshalb beim Abräumen der Welt.
- Bei offenem Menü ruhen Systeme über `run_if(menu::closed)`; neue Systeme, die
  fliegen oder auf Eingaben hören, gehören dazu.
- Ohne Vorzeigen im Fenster bremst nichts die CPU: Der Messmodus braucht
  `screenshot::PacePlugin`, sonst 6 GB Speicher und falsche Bildzeiten.
- Bevy filtert die Spiegelumgebung sonst in jedem Bild neu.
  `environment::FilterPlugin` lässt es nur zu, wenn `Surroundings::revision`
  steigt: Wer die Umgebung ändert, zählt sie hoch.
- Wolken und Wasser liegen als R8, Normalen als RG8 auf der Karte: Liest
  `planet.wgsl` mehr Kanäle, muss `planets::narrow` mit.
- Auch Screenshot-Läufe laden den automatischen Spielstand: Für vergleichbare
  Bilder und Messungen `FLIPBURN_SPIELSTAENDE` jedes Mal leeren.
- `footprint` zählt nach dem Laden 20 bis 30 s lang freigegebene Puffer mit.

## Stand

- Steuerbares Schiff mit Autopilot: fertig, Tests grün.
- 3D-Karte (Entwurf `docs/superpowers/specs/2026-12-29-karte-design.md`):
  Tests grün, an Screenshots geprüft, Bildzeit nicht über der Schiffsansicht.
  Dreh-, Zoom- und Klickgefühl mit echter Maus sind noch zu beurteilen.
- 3D-Schiffsansicht: auf dem Mac an Screenshots geprüft, Marken weichen
  einander aus. Dreh- und Zoomgefühl mit der Maus ist noch zu beurteilen.
- Himmel: Milchstraße und vier Farbnebel aus `mission::sky`, beim Start als
  Würfelkarte gerechnet (Release knapp 2 s), an Screenshots geprüft.
- Planetenoberflächen, Drehlage, Atmosphäre und Saturnringe: an Screenshots
  geprüft, IAU-Zahlen in `sim::rotation` mit NAIF `pck00011.tpc` verglichen.
- Atmosphäre: Einfachstreuung, `mission::air` ist die Referenz zu
  `planet.wgsl`; beide nur gemeinsam ändern. An Standbildern geprüft, in
  Bewegung noch zu beurteilen.
- Beleuchtung: fast kein Fülllicht, Planetenschein und Triebwerkslicht aus
  `mission::light`, an Screenshots geprüft. SSAO (ohne sichtbare Wirkung) und
  Bevys `ContactShadows` (Punktraster) sind geprüft und bewusst nicht drin.
- Startkamera auf der Sonnenseite (`OrbitCamera::sunlit`), Lack mit
  Gebrauchsspuren aus `tools/ship/surface.py`: an Screenshots geprüft.
- Orbit und Absturz (Aufschlag in `sim::impact`, Taste 4, Explosion) und HUD mit
  Kurslinse: gegen Kepler nachgerechnet, vom Nutzer am Mac erfolgreich getestet.
- Lernmodus „Systemausfall“ (Branch `rust-prototyp`): Bordterminal und Kapitel
  1 bis 4 (Notstrom, Handsteuerung, Lageregelung, Triebwerk), Tests grün, an
  Screenshots geprüft. Echte Tastatur, Maus und Verständlichkeit der Aufgaben
  sind noch zu beurteilen. Entwurf für alle sechs Kapitel:
  `docs/superpowers/specs/2026-12-29-kaltstart-design.md`.
- Bordcomputer zum Fragen (`bord::conversation`, `lexicon`, `rules`): festes Lexikon
  ohne LLM, Tests grün, an Screenshots geprüft, Tastatur und Maus noch zu
  beurteilen. Ein LLM soll später an `answer` ansetzen.
- Fehlersuchen (Kapitel 3 `shortest_way`, Kapitel 4 `mean`) und Kapitel
  5 Scanner (Listen): Tests grün, an Screenshots geprüft. Tastatur, Maus und
  Verständlichkeit sind noch zu beurteilen. `frame/attitude.rs` und
  `board.rs` rechnen den Kompass gleich, nur gemeinsam ändern.
- Pausenmenü (Esc) mit Spielständen (`bord::saves`, `mission::save`),
  Einstellungen und komplettem Neustart: Tests grün, Seiten an Screenshots
  geprüft, Cmd+Q am Mac geprüft. Echte Tastatur, Maus, Vollbild und Fenster
  schließen sind noch zu beurteilen. Menütexte stehen in `mission::menu::text`.
- Sprachen Deutsch / Englisch: Tests grün, englisch an Screenshots geprüft.
  Umschalten mit echter Maus und Tastatur und die englischen Texte sind noch zu
  beurteilen. Bei 640×360 stoßen die Knöpfe der Ausrichthilfen an ihre Ziffer.
- Hilfe (0 / F1) als eigene Seite mit Reitern (`mission::help`): Tests grün,
  deutsch und englisch von 640×360 bis 4K an Bildern geprüft. Echte Tastatur
  und Maus sowie die Verständlichkeit für Einsteiger sind noch zu beurteilen.
  Neue Tasten gehören in die Hilfe, sonst schlägt ein Test fehl.
- `bord::migration` stellt Spielerdateien mit den früheren deutschen Namen beim
  Start um (Alt bleibt als `.vorher`).
- Hafen 1 (`sim::station`, `mission::station`, `game/src/station.rs`): in
  Schiffsansicht und Karte, an Screenshots geprüft, Tests grün. Ringdrehung,
  Vorbeiflug in Bewegung und Anklicken mit echter Maus sind noch zu beurteilen.
  Kein Andocken, kein Zusammenstoß. Die Station hängt am Flugstart
  (`voyage.origin`), Andockplätze prüft `hafen1_glb.rs` am Modell.
- Später: Ego-Perspektive im Cockpit, die in die Schiffsansicht umschaltet
  (`CameraMode::Cockpit` ist vorbereitet).
- Bekannte Lücken: kein Luftwiderstand, kein Landen, der Autopilot weicht der
  Sonne nicht aus, die Neuplanung prüft den Treibstoff nicht, Bahndaten nur bis
  2050.
