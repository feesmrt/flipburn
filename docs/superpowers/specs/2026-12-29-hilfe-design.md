# Hilfe (Taste 0)

Der Nutzer am 29.12.2026: Die Hilfe ist „noch zu unübersichtlich und
prototypisch“. Heute: ein Textblock mit elf Zeilen, alle Tasten gleich wichtig.

## Wege
- **A (gewählt): eigene Seite im Stil des Pausenmenüs** mit Reitern nach dem,
  was man tun will, und gezeichneten Tasten.
- B: Textblock nur besser gliedern. Billig, bleibt aber eine Wand aus Tasten.
- C: Tasten nur als Einblendung an den Instrumenten. Gut als Ergänzung, ersetzt
  keinen Überblick.

## Aufbau
- Reiter: **Erste Schritte**, **Fliegen**, **Ausrichten**, **Karte**,
  **Flug planen**; im Lernmodus dazu **Bordterminal**. Offen ist zuerst der
  passende: in der Karte „Karte“, in Handsteuerung „Fliegen“, im Lernmodus
  „Bordterminal“, sonst „Erste Schritte“.
- „Erste Schritte“: höchstens sechs Zeilen in ganzen Sätzen für jemanden, der
  das Spiel noch nie sah (was passiert gerade, wie sehe ich mich um, wie mache
  ich schneller, wie komme ich in die Karte, wie steuere ich selbst).
- Übrige Reiter: Gruppen mit Überschrift; je Zeile die Tasten als gezeichnete
  Kappen und eine kurze Wirkung in Alltagssprache. Fachwörter (prograd, normal,
  radial) bekommen einen Halbsatz Erklärung und dasselbe Symbol wie im HUD.
- W/A/S/D/Q/E und I/J/K/L/U/O erscheinen als Tastenfeld in der Anordnung der
  Tastatur, beschriftet mit der Bewegung.
- Gesperrtes im Lernmodus ist gedämpft und nennt das fehlende System.
- Fußzeile: wie man Reiter wechselt und schließt. Der Lizenzhinweis zu den
  Planetenkarten bleibt sichtbar, klein, an passender Stelle.

## Verhalten
- 0 oder F1 öffnet und schließt, Esc schließt, Links/Rechts/Tab und Klick
  wechseln den Reiter. Auch aus dem Pausenmenü erreichbar („Hilfe“).
- Solange sie offen ist, ruht der Flug wie beim Pausenmenü, und Flugtasten
  wirken nicht. Danach läuft alles weiter wie zuvor; eine Pause bleibt Pause.
- Deutsch und Englisch; lesbar von 640×360 bis 4K, ohne abgeschnittenen Text.

## Technik
- Inhalt als Daten ohne Engine in `mission::help` (Reiter, Gruppen, Zeilen,
  Tasten, Texte), Zeichnen dünn in `game`. `hud::HELP` und der alte Textblock
  fallen weg.
- Ein Test hält die Hilfe vollständig: Jede Taste, die das Spiel auswertet,
  kommt vor, und jede genannte Taste gibt es.
