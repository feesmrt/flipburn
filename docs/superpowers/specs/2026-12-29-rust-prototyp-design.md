# Prototyp: Bordsysteme in Rust programmieren

Branch `rust-prototyp`. Frage, die er beantworten soll: Macht es Spaß, ein
ausgefallenes Schiffssystem selbst in Rust neu zu schreiben? Der Nutzer probiert
es aus und möchte es Einsteigern zeigen, die noch nie Rust geschrieben haben.

## Ablauf
Das Spiel startet mit `FLIPBURN_SYSTEMAUSFALL=1` oder dem Argument
`systemausfall`. Das Schiff treibt antriebslos im Erdorbit, die Lageregelung ist
ausgefallen. Der Spieler öffnet `programme/lageregelung.rs` in seinem Editor,
speichert, das Spiel übersetzt sofort und lädt neu. Die Tasten 5 bis 9 richten
mit seinem Programm aus. Ohne den Modus ändert sich am Spiel nichts.

## Was der Spieler schreibt
    use crate::*;

    pub fn ausrichten(s: &Sensoren) -> f64 {
        0.0
    }

`Sensoren { winkel, drehrate }` in Grad und Grad/s. `winkel` hat ein Vorzeichen:
positiv heißt, das Ziel liegt noch in positiver Drehrichtung; ist die Nase
darüber hinaus, wird er negativ. `drehrate` positiv = in positiver Richtung.
Rückgabe -1.0 bis 1.0: Kraft der Steuerdüsen, 1.0 = volle Kraft in positiver
Richtung (2 °/s² , Konstante `VOLLE_KRAFT`). Höchstrate 10 °/s. Dazu
`melde!("...", ..)` für eigene Ausgaben ins HUD.

Wer 0.0 liefert, dreht sich weiter wie zuvor. Nichts bremst von selbst: Das ist
der Lerneffekt.

## Aufgaben
1. **Lebenszeichen:** Die Nase bewegt sich (Drehrate mindestens 1 °/s zum Ziel).
   Lernt: Rückgabewert, Kommazahl.
2. **Richtung:** In die richtige Richtung drehen, egal auf welcher Seite das Ziel
   liegt. Geschafft, wenn von beiden Seiten aus (Winkel > 0 und < 0) einmal auf
   das Ziel zugedreht wurde. Lernt: `if`/`else`, Vergleiche.
3. **Anhalten:** 5 s am Stück höchstens 2° daneben und höchstens 0,5 °/s. Lernt:
   rechnen mit `let`, Bremsen: gegen die Drehrate steuern.
Jede Aufgabe hat Titel, Auftrag und drei Tipps, die der Spieler einzeln
aufdeckt; der letzte zeigt fast die Lösung. Geschaffte Aufgaben bleiben für die
Sitzung geschafft.

## Technik
- Crate `crates/bord`, ohne Bevy, hängt von `sim` ab. Übersetzt mit `rustc`
  direkt nach `wasm32-unknown-unknown` (kein Cargo, kein Linker des Systems
  nötig, auch unter Windows), führt mit `wasmi` aus.
- Rahmen (`rahmen.rs`, per `include_str!`) bindet die Spielerdatei als Modul mit
  `#[forbid(unsafe_code)]` ein, damit Zeilennummern stimmen.
- Begrenzung je Aufruf mit Treibstoff von wasmi; Endlosschleife, `panic!`, NaN
  und zu viel Speicher legen nur das Programm lahm, nie das Spiel.
- Das Ergebnis darf nicht von Bildrate oder Zeitraffer abhängen: Die Rechnung
  ruft das Programm auch für verworfene Probeschritte auf. Darum startet jeder
  Aufruf vom selben Speicherzustand.
- Compilerfehler werden ins Deutsche übertragen: eigene Erklärung für die
  häufigsten Fehler, sonst die Meldung des Compilers. Immer nur der erste
  Fehler groß, mit Zeile und der Codezeile.
- Fehlt `rustc` oder das Ziel, sagt das Spiel genau, welcher Befehl hilft.

## Nicht dabei
Story, weitere Systeme, Editor im Spiel, Speicherstände.

## Ausbau: Bordterminal
Vom Nutzer am 29.12.2026 gewünscht: Der Code wird direkt im Spiel geschrieben.
Der externe Editor bleibt möglich.

- Punkt öffnet das Terminal, Esc schließt es. Es liegt links, Schiff, Kurslinse
  und Ausrichtknöpfe bleiben sichtbar und anklickbar: ändern, speichern,
  PROGRAD anklicken, zusehen.
- Solange es offen ist, gehen alle Tasten an den Text und keine ans Schiff.
- Cmd+S bzw. Strg+S oder der Knopf „Speichern und starten“ schreibt die Datei;
  den Rest macht der Bordcomputer wie bisher.
- Farbiger Code, Zeilennummern, markierte Fehlerzeile mit der Erklärung.
- Aufgabe und Tipps bleiben beim Schreiben sichtbar.
- Nichts geht verloren: Schließen behält Ungespeichertes. Wurde die Datei
  zugleich außen geändert, entscheidet der Spieler, welcher Stand gilt.
- „Vorlage wiederherstellen“ mit Rückfrage, rückgängig machbar.
- Textlogik (Puffer, Cursor, Auswahl, Rückgängig, Farben, Rollen) in
  `crates/bord`, getestet; Bevy zeichnet nur.
