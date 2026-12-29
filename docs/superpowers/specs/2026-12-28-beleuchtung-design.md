# Lighting of the ship

Approach 1 with Earthshine and engine light, chosen by the user on 2026-12-28.

## Goal
The ship should look like metal and paint in hard sunlight, not like plastic.

## Parts
- **Contrast:** the Sun much stronger than the fill light; the shadow side almost
  black. Outline, windows and glow remain recognisable.
- **Seams:** ambient occlusion and fine shadows between the components.
- **Material:** a clear difference between matt paint and bare metal.
- **Planetshine:** nearby bodies light the ship in their colour, according to size,
  distance, reflectivity and phase, from the true positions.
- **Engine light:** under thrust, the beam lights the nozzle, shield and tanks.

## Approaches
1. Retune the light without ray tracing: runs everywhere. **Chosen.**
2. Plus its own ray tracing for the ship: more work, risk of noise. To be decided
   after the comparison images.
3. Bevy Solari: to denoise it practically needs DLSS, which is not available on the Mac.

## Limits
No ray tracing, no new crates. Map, physics, control and sky unchanged. The display
remains legible.

## Addendum: paint and start camera
Approved by the user on 2026-12-28. The white paint still looks uniform up close.
- **Paint:** slightly varying panels, fine scratches, wear at the edges, dirt in
  the seams, soot at the stern. Used and maintained, not rusted.
- **Start camera:** at the start it looks at the sunlit side of the ship.
