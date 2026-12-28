# Sichtbare Atmosphäre der Planeten

Vom Nutzer am 28.12.2026 gewünscht. Beginnt nach der Schiffsbeleuchtung.

## Ausgangslage
Der Dunst ist eine Farbmischung nach Blickwinkel plus dünner additiver Saum.
Die Luft hat keine Tiefe, die Oberfläche bleibt bis zum Rand gleich klar.

## Ziel
Die Lufthülle ist auf den ersten Blick zu sehen und nimmt den Kugeln das
Aussehen von Plastik.

## Weg
Lichtstreuung entlang des Sehstrahls im Shader rechnen (Rayleigh und Dunst,
einfache Streuung, wenige Schritte), für Scheibe und Saum dieselbe Rechnung:
- Oberfläche verliert zum Rand hin Kontrast und nimmt Luftfarbe an.
- Leuchtender Saum, der weich ins Schwarze ausläuft.
- Abendrot an der Tag-Nacht-Grenze entsteht aus dem langen Lichtweg.
- Gegen die Sonne gesehen ein heller Ring.

Verworfen: nur die heutigen Werte erhöhen (wirkt wie ein Leuchtrand); Bevys
eigene Atmosphäre (auf eine Kamera nahe am Boden eines Planeten ausgelegt,
passt nicht zu mehreren herangeholten Körpern).

## Je Körper
Erde blau und deutlich; Venus dicht und cremeweiß; Mars dünn, staubig, mit
bläulichem Dämmerungssaum; Gasriesen weicher, dunkler Rand. Merkur und Mond
ohne Luft, mit hartem Rand. Höhe leicht überhöht, damit sie zu sehen ist.

## Grenzen
Keine Kante zwischen Scheibe und Saum, keine Farbstufen, Bildzeit bei
formatfüllender Erde höchstens rund 1 ms mehr. Oberfläche bleibt erkennbar.
