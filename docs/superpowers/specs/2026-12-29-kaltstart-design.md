# Kaltstart: Story und Systeme

Entwurf der Hauptsession vom 29.12.2026. Der Nutzer hat für die Nacht
„entwickel soweit weiter wie es nach deiner Meinung Sinn macht“ gesagt; die
Festlegungen unten sind Vorschläge und vom Nutzer noch nicht geprüft.

## Worum es geht
Das Schiff wacht dunkel auf. Etwas hat alle Bordprogramme gelöscht. Die Hardware
ist heil, aber jedes System braucht wieder Code. Wer spielt, schreibt ihn in
Rust, ein System nach dem anderen, und fliegt danach wirklich damit.

- Für Menschen, die noch nie programmiert haben.
- Es ist ein Spiel, kein Kurs: Jede Aufgabe verändert sichtbar das Schiff.
- Kein Zeitdruck, kein Verlieren durch falschen Code; R setzt zurück.
- Ob es ein Hack oder ein Fehler war, bleibt zunächst offen. Der Bordcomputer
  erzählt in kurzen Meldungen, höchstens zwei Sätze, immer wegklickbar.

## Kapitel
| | System | Datei | Lernt | Sichtbare Wirkung |
|---|---|---|---|---|
| 1 | Notstrom | `notstrom.rs` | speichern, `bool`, rechnen, `if` | Licht und HUD gehen an |
| 2 | Handsteuerung | `handsteuerung.rs` | `if`/`else if`/`else`, Vorzeichen | Tasten wirken wieder |
| 3 | Lageregelung | `lageregelung.rs` | rechnen mit Messwerten, `let` | Nase dreht zum Ziel |
| 4 | Triebwerk | `triebwerk.rs` | mehrere Bedingungen, eigene Funktion | Schiff beschleunigt |
| 5 | Sensoren | `sensoren.rs` | Listen, `for`, `Option`, `match` | Namen, Karte, Abstände |
| 6 | Orbit | `orbit.rs` | `enum`, Zustände | eigener Orbit-Autopilot |

Danach: Asteroiden und PDCs, Station und Andocken.

### 1 Notstrom
Der erste Erfolg soll keine zwei Minuten dauern.
1. **Hauptschalter:** `pub fn hauptschalter() -> bool { false }`. Aus `false`
   wird `true`: Licht im Schiff und HUD gehen an.
2. **Restzeit:** `pub fn restzeit(ladung: f64, verbrauch: f64) -> f64`. Wie viele
   Stunden reicht die Batterie? Geprüft an mehreren Werten, der richtige Wert
   erscheint im HUD.
3. **Warnung:** `pub fn warnung(stunden: f64) -> bool`. Unter 2 Stunden `true`.
Danach läuft der Reaktor an, das Schiff hat wieder Strom.

### 2 Handsteuerung
Die Tasten sind da, aber niemand sagt den Düsen, was sie bedeuten.
1. **Drehen:** `pub fn drehen(links: bool, rechts: bool) -> f64`. Links 1.0,
   rechts -1.0, sonst 0.0. Ab jetzt wirken A und D über den eigenen Code. Ist das
   geschafft, gelten auch W S Q E und I J K L U O wieder, ohne weiteren Code.
2. **Bremsen (Halten):** `pub fn halten(drehrate: f64) -> f64` für die Taste H:
   gegen die Drehung steuern, bis sie steht. Bereitet die Lageregelung vor.
3. **Schubhebel:** `pub fn schubhebel(hebel: f64) -> f64`. Der Hebel klemmt und
   liefert auch Werte unter 0.0 und über 1.0, der Code begrenzt sie. Danach
   wirken V, C und B wieder.

### 4 Triebwerk
`pub fn schub(t: &Triebwerk) -> f64` mit `t.tempo` (seit der Zündung aus dem
Schub gewonnen, m/s), `t.ziel` (m/s) und `t.temperatur` (°C). Rückgabe 0.0 bis
1.0, keine gültige Zahl ist Schub 0. Komma oder der Knopf „Zünden“ startet und
bricht ab (T ist schon der Ansichtswechsel, die Buchstaben sind alle belegt), X
bricht immer ab, V/C/B übernehmen von Hand. Das Programm endet, wenn das Ziel
erreicht ist und es 3 s lang 0.0 liefert.
1. **Zündung:** Schub geben, ab 5 m/s geschafft.
2. **Abschalten:** höchstens 2 m/s über dem Ziel, Programm endet von selbst.
3. **Nicht überhitzen:** Das Ziel ist jetzt weit, Vollschub schaltet vorher ab.

Das Ziel wird bei der Zündung in Sekunden voller Beschleunigung gesetzt: 15 s
für Aufgabe 1 und 2 (bei 0,3 g 44 m/s, höchstens 750 °C), 50 s ab Aufgabe 3
(147 m/s). Temperatur: dT/dt = (20 + 1380 · Schub - T) / 20 s, je Schritt exakt.
Ab 1000 °C Schutzabschaltung (bei Vollschub nach 24,8 s), erneut zünden erst
unter 600 °C. Etwa 0,71 Schub ginge dauerhaft. Die Musterlösung braucht rund
70 s und bleibt unter 910 °C. Das Modell liegt in `mission::burn`, die
Flugphysik in `sim` bleibt unberührt.

## Handsteuerung erst nach Kapitel 2
Vorgabe des Nutzers (29.12.2026): Im Überlebensmodus darf man nicht einfach
manuell übersteuern. Die Handsteuerung wird vor der Lageregelung mit einer
einfachen Aufgabe wieder freigeschaltet.
- Bis dahin gesperrt, auch über Knöpfe: Drehen, Halten, Steuerdüsen, Schub. Ein
  Hinweis nennt das ausgefallene System.
- Freigeschaltet wird je Aufgabe, siehe Kapitel 2.
- Autopilot (P) und Orbit (4) bleiben bis Kapitel 6 gesperrt.
- X (Schub aus) ist als Notaus immer erlaubt.

## Technik
- `bord` kennt mehrere Systeme: Datei, Rahmen, Vorlage, Aufgaben und Prüfung je
  System. Gemeinsam bleiben Übersetzen, Ausführen, Editor, Tafel.
- Ein System wird frei, wenn das vorige geschafft ist. Geschaffte Systeme laufen
  weiter; jedes hat eine eigene Datei und kann jederzeit geändert werden.
- Fortschritt liegt in `programme/fortschritt.json`. Fehlt oder stört die Datei,
  beginnt das Spiel von vorn, der Code bleibt immer erhalten.
- Prüfungen je Regelschritt, unabhängig von Bildrate und Zeitraffer.
- Start wie bisher mit `systemausfall`; das normale Spiel ändert sich nicht.

## Reihenfolge
Erst Bordterminal, dann mehrere Systeme mit den Kapiteln 1 und 2 vor der
vorhandenen Lageregelung, dann Kapitel 4. Danach sollte der Nutzer spielen, bevor
Kapitel 5 und 6 entstehen.
