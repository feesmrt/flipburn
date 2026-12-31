# Rendering

`crates/game` draws; the numbers behind the picture (meshes, placements, colours,
layouts, line geometry) come from `crates/mission`, computed in `f64` and tested
without graphics.

| Shader | Draws |
|---|---|
| `planet.wgsl` | planet surfaces, atmosphere, Saturn's rings |
| `instruments.wgsl` | the HUD |
| `plume.wgsl` | the jets of the main engines |
| `space.wgsl` | lens flare, nebula haze and cool tint |
| `blast.wgsl`, `blast_show.wgsl` | the explosion |
| `warp/lens.wgsl` | the black hole of the [warp gates](../physics/warp.md), only with the feature `warp` |

Text uses Fira Mono from `crates/game/fonts`, because Bevy's built-in font has
no German umlauts.

- [Cameras and layers](cameras.md)
- [Planets, air and sky](planets-and-sky.md)
- [The looks of space](space.md)
- [Ship, station and blast](ship-station-blast.md)
