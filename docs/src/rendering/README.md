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

## A Bevy error we work around

In Bevy 0.19 the graphics card repeats old work for a lamp with a shadow that has
gone out, such as the engine's at thrust 0, and can write into foreign memory on
Macs. `crates/game/src/stale_jobs.rs` empties those work lists after every frame.
Bevy fixed it in [pull request 26095](https://github.com/bevyengine/bevy/pull/26095);
when Bevy is updated, a test reminds of the file, which can go once the new version
has that fix. The lamps are also sorted on the CPU (`sort_lamps_on_cpu`), so that no
number read back from the card decides how much memory is taken.

- [Cameras and layers](cameras.md)
- [Planets, air and sky](planets-and-sky.md)
- [The looks of space](space.md)
- [Ship, station and blast](ship-station-blast.md)
