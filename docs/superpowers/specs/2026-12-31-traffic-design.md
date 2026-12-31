# Other ships

Step 6 of the living system. From the user: other ships shall travel through the solar system on real
routes. Fights come later. Details marked (call) were decided by the main session during the night.

## Approaches
- **Full ships with autopilot:** honest, but every plan takes a second and every ship costs as much
  as the player's.
- **Only lights on the map:** no life beside the ship.
- **Timetable flights (chosen):** each ship follows a planned flip-and-burn path as a function of time
  alone; near the player it gets its model, plume and lights.

## What there is
- About 12 ships at a time (call) between the stations, of the four types, with name, home, cargo and
  destination. A flight is a function of seed and departure slot: leave a station, accelerate at 0.05
  to 0.3 g, turn, brake, dock for some days, next one. The path is the same flip-and-burn in
  straight line with the moving ends as the estimate of `leg` uses, computed once and cheap to ask.
- On the map: a small arrow per ship, thin line to its destination when chosen, info panel with name,
  type, cargo, arrival. A filter key hides them.
- In the ship view: beyond 50 km a moving light with a plume, closer the model. At stations ships
  lie docked at free ports and depart; the player's port is never taken away: a taken port says so
  and offers the next.
- Never on a collision course with the player: they pass at more than 2 km (call).
- Radio: near a ship (100 km) a short greeting, each at most once a day; some carry hints of the story.
- Trade: arriving ships shift stock and price a little, so the market has visible reasons.

## Done when
Positions are functions of time alone (jumping forwards and back gives the same); old saves load; frame
time grows by less than 0.5 ms, none in the saving map at rest; tests green; pictures checked.
