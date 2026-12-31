# Mining with the tractor beam

Step 5 of the living system. From the user: small asteroids can be shot to pieces and the raw
materials collected with a tractor beam; the beam is part of the ship, its program is missing and
can be written or bought. Details marked (call) were decided by the main session during the night.

## Approaches
- **Every rock of a swarm can be collected:** simple, but a swarm rushes past at 200 m/s; nobody
  catches anything.
- **Landing and drilling:** a game of its own; landing does not exist yet.
- **Fields of slow rocks at known places (chosen):** one flies there, shoots, collects.

## Fields (call)
- Four fields travel with the belt near Ceres, Vesta, Pallas and Hygiea, about 2,000 km from the
  body on its orbit; they are destinations like stations ("Field at Vesta"). Rocks: 40 per field,
  5 to 30 m, within 3 km, drifting at under 1 m/s, slowly turning. Always the same for one save and
  date period; a mined field fills up again after 60 days.
- Kinds: ice (Ceres, Hygiea), iron/nickel (all), platinum metals (rare, mostly Vesta). The scanner,
  if solved or bought, names the kind of a rock before one shoots.

## Shooting and collecting
- The guns of the defence, by hand (`F`, `Tab`) or by the own program; a rock breaks in the known way
  (`sim::debris`), the last stage leaves 2 to 6 pieces of 0.2 to 2 t instead of dust, slow
  enough to be caught.
- Tractor beam: range 400 m, one piece at a time, pulls with up to 5 kN and pushes the ship back
  accordingly (Newton). A piece that comes in slower than 3 m/s within 5 m of the hatch is loaded;
  faster it bounces off and costs a little hull.
- Pieces drift away and are lost beyond 5 km, or when the ship leaves.

## The program (chapter 8, a project; the orbit chapter moves behind it)
File `tractor.rs`. Teaches a loop over candidates with a condition, a struct with a method, and
keeping a value between two calls (first use of `&mut` state, a bridge to step 7).
1. **Which one?** `choose(pieces: &[Piece]) -> Option<usize>`: nearest piece that is slow enough.
2. **Pull and brake:** `pull(p: &Piece) -> f64`: -1.0 to 1.0. Full force all the way crashes it into
   the hull; brake in time (as in the attitude chapter, but in one line of motion).
3. **Bug hunt:** `worth_it` chooses worthless pieces when the hold is nearly full: two mistakes.
Without program nothing is pulled. Bought: 25,000 Cr.

## Money
A full Kestrel hold of mixed ore takes 20 to 30 minutes of play and brings about as much as a good
trading flight without needing money first (call). So mining is the way out of debt.

## Displays
In a field the defence panel names rocks and their kind; pieces have small marks with mass and
distance; the beam is a faint cone of light between ship and piece; the hold shows in the panel. On
the map the close-range display shows rocks and pieces.

## Done when
Scripted run: fly to a field, shoot, collect, sell. Momentum is conserved; same result at every frame
rate; saves in the middle of it go on identically; the tasks are solvable with the model solution
and wrong ones say why; tests green; pictures checked.
