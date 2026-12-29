# Abwechslung im Lernmodus: Fehlersuche und Scanner

Vom Nutzer am 29.12.2026 freigegeben. Anlass: Alle zwölf Aufgaben sind „Zahlen
hinein, eine Zahl heraus“, die Hälfte davon if/else.

## Ansätze

1. **Je eine Aufgabe in Kapitel 3 und 4 durch eine Fehlersuche ersetzen, dazu
   Kapitel 5 mit Listen (gewählt).** Neue Tätigkeiten, wenig Umbau.
2. Alle Kapitel neu schneiden. Größer, und Erprobtes ginge verloren.
3. Zusatzaufgaben daneben. Ändert am Eindruck der Hauptaufgaben nichts.

## Fehlersuche

Der Code ist da, aber der Eindringling hat ihn verändert. Man liest, vergleicht mit
den Werten auf der Tafel und berichtigt. Beide Funktionen wirken wirklich: Der
Rahmen schickt die Messwerte durch sie, bevor der Code des Spielers sie sieht.

**Kapitel 3, Aufgabe 2 „Sabotage im Kompass“** (statt „Richtung“)

    pub fn kuerzester_weg(grad: f64) -> f64 {
        if grad > 90.0 {
            grad + 360.0
        } else {
            grad
        }
    }

Der Kompass meldet 0 bis 360 Grad, gebraucht wird der kürzeste Weg, -180 bis 180.
Zwei Fehler: 90.0 statt 180.0, + statt -. Rahmen:
`s.winkel = kuerzester_weg(rohwinkel)`, Rohwinkel = Winkel modulo 360.

**Kapitel 4, Aufgabe 2 „Sabotage im Fühler“** (statt „Abschalten“)

    pub fn mittelwert(a: f64, b: f64, c: f64) -> f64 {
        a + b + a / 3.0
    }

Drei Temperaturfühler, gebraucht wird ihr Mittelwert. Zwei Fehler: a statt c, die
Klammer fehlt. Rahmen: `t.temperatur = mittelwert(T - 6, T + 2, T + 4)`.
Aufgabe 3 „Nicht überhitzen“ verlangt nun auch das Abschalten am Ziel; Auftrag und
Tipps sagen das.

Beide werden sofort an festen Werten geprüft, ohne Flug.

**Ältere Spielerdateien** kennen die Funktionen nicht. Beim Start wird eine fehlende
Funktion samt Kommentar aus der Vorlage unten angehängt; der vorige Stand bleibt als
`<Datei>.vorher` daneben, der Rest des Texts bleibt Zeichen für Zeichen gleich. Nur
für diese beiden Funktionen, sonst bleibt „Die Funktion … fehlt“.

## Kapitel 5: Scanner (`scanner.rs`)

    pub struct Objekt { pub name: String, pub abstand: f64 }  // Mio. km

Die Objekte sind die echten Himmelskörper, Abstand zur Oberfläche.

1. **Wie viele?** `anzahl(objekte: &[Objekt]) -> usize`: `objekte.len()`.
2. **In der Nähe** `nahe(objekte: &[Objekt]) -> usize`: alle unter 1.0 Mio. km zählen,
   mit `for` und Zähler.
3. **Das nächste** `naechstes(objekte: &[Objekt]) -> Option<&Objekt>`: `None` bei
   leerer Liste.

Geprüft an festen Listen (leer, eine, mehrere, nächstes vorn, hinten, in der Mitte).
Die Tafel zeigt danach laufend das Ergebnis am echten Himmel. Bezeichnung in der
Story: Kapitel heißt „Scanner“; frei nach dem Triebwerk.

## Übergabe von Listen

Der Rahmen bekommt einen festen Puffer im wasm-Speicher. Das Spiel schreibt die
Objekte hinein, der Rahmen macht daraus `Vec<Objekt>`. Antworten bleiben eine Zahl
(Option: Nummer oder -1). Der Speicher wird wie bisher nach jedem Aufruf
zurückgesetzt. Der Typ auf der Spielseite ist ein gewöhnlicher Rust-Typ, damit ein
späterer Autopilot und eine externe Schnittstelle dieselben Daten nutzen können;
mehr wird dafür jetzt nicht gebaut.

## Bordcomputer

Neue Themen: Liste, Schleife (`for`), Option (vielleicht nichts), Fehler finden.
Die feste Antwort „Hier brauchst du keine Schleife“ und die gleichlautende
Fehlermeldung gelten nicht im Scanner. Zu jeder neuen Aufgabe Bausteine, Ansatz,
drei Tipps und ein Kniff (`rem_euclid`; `[a, b, c].iter().sum()`; `len` statt
Zähler; `iter().filter().count()`; `min_by`).
