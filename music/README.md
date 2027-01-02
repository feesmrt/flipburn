# Music

The game's music, written in [Strudel](https://strudel.cc) (JavaScript live coding). Only our own
compositions are stored here; Strudel itself (AGPL-3.0) is not part of the repository.

**Rule: built-in synthesizers and noise only** (`sine`, `triangle`, `sawtooth`, `supersaw`, `fm`,
`white`, `pink`, ...). No samples, sample packs, soundfonts or downloaded wavetables: they have
licences of their own.

| File | Key | Tempo | Loop length (48 kHz) | Stems |
|---|---|---|---|---|
| `open-flight.strudel.js` | D minor | 100 bpm, bar = 2.4 s | 64 bars, 153.6 s, 7,372,800 samples | `pad`, `tones`, `motion`, `thrust`; `danger` (16 bars, 38.4 s, 1,843,200 samples) |
| `station.strudel.js` (near a station, docking, docked) | D dorian (D minor with B natural) | 80 bpm, bar = 3 s | 48 bars, 144 s, 6,912,000 samples | `pad`, `tones`, `motion`, `thrust`; `danger` (12 bars, 36 s, 1,728,000 samples) |
| `belt.strudel.js` (asteroid field, mining) | D minor with Eb | 96 bpm, five beats (3 + 2), bar = 3.125 s | 48 bars, 150 s, 7,200,000 samples | `pad`, `tones`, `motion`, `thrust`; `danger` (12 bars, 37.5 s, 1,800,000 samples) |
| `map.strudel.js` | D minor | 60 bpm, bar = 4 s | 36 bars, 144 s, 6,912,000 samples | `pad`, `tones`, `motion`; `danger` (12 bars, 48 s, 2,304,000 samples) |

Exported files are named after the piece and the stem: `open_flight_pad.ogg`, `map_tones.ogg`.

- `pad`: chords. `tones`: the theme. `motion`: the pulse (in `open-flight` an ostinato, almost no
  drums). `thrust`: swelling chords and large, sparse drums for an engine burn. `danger`: drum
  figures, a pressing low figure, clashing high tones and a two-note alarm.
- Drums are synthesized: a sine that drops a little in pitch, and filtered noise.
- The loudness of a whole stem is its `.postgain(..)` at the end of the file.

## How the game mixes `open-flight`, `station` and `belt`

All stems run in step; the game only changes their level. Gains in dB on top of the files as they
are, a dash means silent:

| Situation | `pad` | `tones` | `motion` | `thrust` | `danger` |
|---|---|---|---|---|---|
| normal flight | 0 | 0 | 0 | - | - |
| engine burn | 0 | 0 | 0 | 0 | - |
| quiet passage | 0 | 0 | - | - | - |
| danger | -6 | -9 | -9 | - | 0 |
| danger during a burn | -6 | -9 | -9 | -9 | 0 |

`danger` comes in within 0.25 s; every other change takes one bar of the piece (2.4 s, 3 s,
3.125 s). Danger is then about 3 to 3.5 dB louder than normal flight. The normal mixes of the three
pieces are equally loud (about -21 LUFS).

## Listen and change

Open <https://strudel.cc>, replace the editor's content with the whole file and press Ctrl+Enter
(Ctrl+. stops). The stems are the labelled lines at the end: `$pad:` plays, `_$pad:` is muted.
`danger` starts muted. Press Ctrl+Enter again after a change.

## Export the stems

1. Leave exactly one stem unmuted.
2. In the Export tab of strudel.cc, set 48000 Hz and render two passes: from cycle 0 to twice the
   number of bars in the table (`danger` to twice its own bars).
3. Keep only the second pass in an audio editor. It already carries the reverb and echo
   tails of the first pass, so it loops without a seam.
4. Do not normalise: the balance between the stems is set in the file, and the stems simply add up.

Encode each WAV as Ogg Vorbis:

    oggenc -q 3 -o open_flight_pad.ogg open_flight_pad.wav

At quality 3 the stems of one piece stay under 8 MB; quality 5 takes about 40 % more for no
measurable gain in the bands that carry the music.

The supersaw starts at random phases, so two exports are not identical sample for sample.
