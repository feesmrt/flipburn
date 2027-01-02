# Menu, saves and settings

`Esc` (or a click on **Esc: Menu** at the top left) opens the pause menu.
Everything stands still while it is open. Its entries are **Resume, Save, Load,
Settings, Help, Full Restart, Quit**.

Use the mouse, or the arrow keys, `Enter`, `Esc` (back) and `Del` (delete a
save).

## The in-game help

`0` or `F1` opens the help with tabs: *First steps*, *Flying*, *Pointing*, *Docking*,
*Defence*, *Map*, *Plan a flight* and, in the story, *Terminal*. It opens on the tab that
fits your situation. Switch tabs with `←` / `→`, `Tab` or a click. Locked keys
are dimmed in the story and name the missing system.

On a Mac, `F1` changes the screen brightness, so use `0`.

![The help page about flying](../images/help-flying.jpg)

## Saving

Each mode (free flight and story, the free game after the prologue included) has five slots and an **Autosave**.
Saves are JSON files in `spielstaende/`.

A save holds the flight bit for bit and your view. In the story it also
holds your progress, the battery and all your programs, including unsaved text.
A flight that is being planned or a departure from a dock carries on after
loading, and a loaded save is a state `R` can return to after a crash.

The autosave is written before every load and when you quit (menu, closing the
window, `Cmd`+`Q`). In free flight it is written only after at least a minute of
flight or a change, and an untouched story never overwrites it.

After a crash no flight is saved; loading such a save starts the flight again.
After the prologue the save holds what `R` would lead to instead, the last dock
or else a new start, with money, programs and story.

After the prologue a save also holds money, debt, cargo, bought programs, the
price lists you have seen and the story told (`"trade"` and `"story"`). A save
from before has 2,000 Cr, an empty hold and the first message read.

A save names the ship only if it is not the Kestrel (`"ship"` in the part
`vessel`); without the name it is the Kestrel. A save of a ship this version does
not know is refused with a message.

**Full Restart** starts over. In free flight **Start over** first shows the
[choice of ship](ships.md). In the story it deletes your programs and
progress for good, so save first. Saved games are kept.

Loading a save of another ship swaps the ship at once; its model may take a
moment to appear.

## Settings

Settings apply at once and are stored in `einstellungen.json`.

| Setting | Values |
|---|---|
| Sprache / Language | Deutsch, English |
| Fullscreen | on / off |
| VSync | on / off |
| Shadows | on / off |
| Antialiasing | off, 2×, 4× |
| Effects | off, low, high (default): lens flare, drifting dust, nebulae, stronger glow and a cool tint in the ship view; see [the looks of space](../rendering/space.md) |
| HUD size | 80 % to 140 % |
| Terminal font size | 80 % to 160 % |
| Mouse sensitivity | 50 % to 200 % |
| Performance display | on / off |
| Saving map | on (default) / off: [the map saves processor and memory](map.md#it-saves-your-computer) |
| Asteroids | off, rare (default), often: [swarms](defence.md) on the way; in the story only once the defence program is solved |
| Sound … | the button beside **Back**: total volume, sound effects, music and what is heard [in the background](sound.md#settings) |

In a small window, the HUD grows only as far as everything still fits.

## Performance display

`F3` (in free flight also `3`) shows frames per second, the average of the
slowest 1 % over 8 s, the pixel count and the graphics card. With VSync on, the
screen caps the frame rate; `Shift`+`3` or `Shift`+`F3` (while the display is
open) turns VSync off and on. GPU time, CPU load and memory are not shown,
because Bevy does not measure them on the Mac.
