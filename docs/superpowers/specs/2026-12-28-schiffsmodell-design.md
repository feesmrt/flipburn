# Schiffsmodell „Kestrel“ (Arbeitsname)

Freigegeben vom Nutzer am 28.12.2026.

## Absicht
Die Schiffsansicht ist die Hauptansicht und soll hochwertig und belebt wirken.
Das Schiff trägt die Stimmung harter, funktionaler Raumfahrt, ist aber ein
eigener Entwurf: keine Formen, Namen, Zeichen oder Farbschemata aus Vorlagen.

## Reihenfolge
1. Schiff (dieses Dokument)
2. Planeten: Texturen, Licht von der Drehung getrennt, Saturnringe, Atmosphäre
3. Himmel: kräftigere Milchstraße mit Staub, wenige schwache Farbnebel

2 und 3 bekommen eigene Entwürfe.

## Form
Von hinten nach vorn: Glockendüse, Schattenschild, Ring aus sechs Tanks um ein
offenes Gittergerüst, drei schräg gestellte Radiatoren, kantiger und
asymmetrischer Rumpf mit seitlichem Andockmodul, Bug.
Details: Plattenfugen, Leitungen, Antennen, Steuerdüsen, abgeplatzter Lack,
Hitzespuren an der Düse. Anthrazit, gebrochenes Weiß, Ocker als Kennfarbe.

## Änderung vom 28.12.2026: futuristischer
Wunsch des Nutzers nach den ersten Bildern. Reihenfolge, Farben, Name und
Vorgaben bleiben, die Formensprache ändert sich:
- gestreckter Rumpf aus überlappenden, facettierten Schalen, Bug als Keil
- Gerüst größtenteils verkleidet, Tanks in Halbschalen eingefasst
- Radiatoren als gepfeilte Klingen mit schwach glühenden Kanälen
- Fusionsantrieb mit Magnetdüse und Spulenringen
- flache Sensorfelder statt Schüsseln, schmale Fensterbänder, wenige
  Leuchtlinien

## Vorgaben
- Nase auf +X, x von -50 bis +50 m, Mitte im Ursprung, Decks quer zum Schub.
- Düsenmund bei x = -50, Radius 7,5 m; der Strahl beginnt bei x = -49.
- Alles innerhalb von `scene::MIN_DISTANCE`, sonst stößt die Kamera an.
- 100.000 bis 200.000 Dreiecke, PBR-Texturen bis 4K, Export als `.glb`.
- Keine fremden Modelle oder Texturen.

## Wege
- **A (gewählt): Blender-Skript im Repo.** Wiederholbar und nachvollziehbar.
  Der MCP-Server dient zum Ansehen und Nachjustieren; jede Änderung daraus
  kommt zurück ins Skript.
- B: live in Blender bauen. Anschaulich, aber schlecht wiederholbar.
- C: fertige Bauteile. Schnell, aber Lizenzfragen und wenig eigener Charakter.

## Ablauf
Zuerst Renderbilder zur Abnahme durch den Nutzer, erst danach Einbau in `game`.

## Dem Bauenden überlassen
Aufteilung des Skripts, genaue Maße der Baugruppen, Backverfahren der Texturen.
