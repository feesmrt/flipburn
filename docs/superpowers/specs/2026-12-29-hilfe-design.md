# Help (key 0)

The user on 2026-12-29: the help is „noch zu unübersichtlich und prototypisch“
[“still too cluttered and prototypical”]. Today: a text block with eleven lines,
all keys equally important.

## Approaches
- **A (chosen): own page in the style of the pause menu**, with tabs by what you
  want to do, and drawn keys.
- B: just better structure for the text block. Cheap, but it stays a wall of keys.
- C: keys only as overlays on the instruments. Good as a supplement, but it does
  not replace an overview.

## Structure
- Tabs: **Erste Schritte** [First steps], **Fliegen** [Flying], **Ausrichten**
  [Aligning], **Karte** [Map], **Flug planen** [Plan a flight]; in the learning
  mode also **Bordterminal** [On-board terminal]. The page opens on the matching
  one first: on the map „Karte“, in manual control „Fliegen“, in the learning mode
  „Bordterminal“, otherwise „Erste Schritte“.
- „Erste Schritte“: at most six lines in complete sentences for someone who has
  never seen the game (what is happening now, how I look around, how I speed up,
  how I get to the map, how I steer myself).
- Other tabs: groups with headings; per line the keys as drawn keycaps and a short
  effect in everyday language. Technical terms (prograde, normal, radial) get a
  half-sentence explanation and the same symbol as in the HUD.
- W/A/S/D/Q/E and I/J/K/L/U/O appear as a keypad in the layout of the keyboard,
  labelled with the movement.
- Locked items in the learning mode are dimmed and name the missing system.
- Footer: how to switch tabs and how to close. The licence note on the planet
  maps stays visible, small, in a suitable place.

## Behaviour
- 0 or F1 opens and closes, Esc closes, Left/Right/Tab and click switch the tab.
  Also reachable from the pause menu („Hilfe“ [“Help”]).
- While it is open, flight rests as in the pause menu, and flight keys have no
  effect. Afterwards everything continues as before; a pause stays a pause.
- German and English; readable from 640×360 to 4K, without cut-off text.

## Technique
- Content as data, without engine, in `mission::help` (tabs, groups, lines, keys,
  texts); drawing stays thin in `game`. `hud::HELP` and the old text block are removed.
- A test keeps the help complete: every key the game evaluates appears, and every
  key named exists.
