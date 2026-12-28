# Beleuchtung des Schiffs

Weg 1 mit Erdschein und Triebwerkslicht, vom Nutzer am 28.12.2026 gewählt.

## Ziel
Das Schiff soll nach Metall und Lack im harten Sonnenlicht aussehen, nicht
nach Plastik.

## Teile
- **Kontrast:** Sonne deutlich stärker als das Fülllicht, Schattenseite fast
  schwarz. Umriss, Fenster und Glühen bleiben erkennbar.
- **Fugen:** Umgebungsverdeckung und feine Schatten zwischen den Bauteilen.
- **Material:** klarer Unterschied zwischen mattem Lack und blankem Metall.
- **Planetenschein:** Nahe Körper beleuchten das Schiff in ihrer Farbe, nach
  Größe, Abstand, Rückstrahlung und Phase aus den wahren Positionen.
- **Triebwerkslicht:** Bei Schub beleuchtet der Strahl Düse, Schild und Tanks.

## Wege
1. Licht neu abstimmen, ohne Raytracing: läuft überall. **Gewählt.**
2. Dazu eigenes Raytracing für das Schiff: mehr Arbeit, Rauschgefahr. Wird
   nach den Vergleichsbildern entschieden.
3. Bevy Solari: braucht zum Entrauschen praktisch DLSS, auf dem Mac nicht da.

## Grenzen
Kein Raytracing, keine neuen Crates. Karte, Physik, Steuerung und Himmel
unverändert. Anzeige bleibt lesbar.

## Nachtrag: Lack und Startkamera
Vom Nutzer am 28.12.2026 freigegeben. Der weiße Lack wirkt von Nahem noch
gleichmäßig.
- **Lack:** leicht unterschiedliche Platten, feine Kratzer, Abrieb an Kanten,
  Schmutz an Fugen, Ruß am Heck. Gebraucht und gepflegt, nicht verrostet.
- **Startkamera:** blickt beim Start auf die Sonnenseite des Schiffs.
