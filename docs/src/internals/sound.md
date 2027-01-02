# Sound

Three layers, each knowing less of the next:

| Where | Does |
|---|---|
| `crates/sound` | makes the effects from numbers and mixes the music: no engine, no dependencies |
| `mission::sound` | reads the voyage once per frame and tells what is to be heard |
| `game/src/sound.rs` | hands that to `bevy_audio` |
| `game/src/music.rs` | decodes the music files on a thread of its own |

The crate takes a `Scene` (the steady state: jet, nozzle levels, beam,
arrays, fuel, power, volume) and `Cue`s (single events: round, strike, latch,
alarm, ...). A `Synth` renders stereo samples at 48 kHz. Everything but the
cabin, the alarms and the clicks passes through the hull filter, which is what
makes it dull. The same calls at the same sample positions give the same
samples, and rendering neither allocates nor locks.

## Listening

`mission::sound::Listener` only reads. It never takes events away from the
drawing or the saves, and nothing of it is saved. Events are found by comparing
with the frame before: less ammunition is a shot, less hull a strike, a ship
that is docked now and was not before closes the latches. A new journey, a
loaded save or a restart makes it forget, so that an old state rings no bells.

A test flies the same flight with and without a listener and compares the saves
bit for bit.

## The sound thread

The game has one audio source, which owns the synthesizer (inside a
`mission::sound::Deck`, which also fades out over a reset) and runs as long as
the game. The main thread sends `Command`s through a bounded channel with
`try_send`; the source takes them with `try_recv` every 128 samples. Neither side
waits. If the channel is full, a scene is dropped, since the next frame brings a
newer one; a reset is kept and sent again. The conversion to the device's sample
rate is rodio's.

Runs without a window leave out Bevy's `AudioPlugin`, so the sound device is
never opened. With `FLIPBURN_SOUND_FILE=<file.wav>` such a run renders the same
listener and synthesizer in game time into a file instead.

## Music

The files are `crates/game/assets/music/<piece>_<stem>.ogg` (Ogg Vorbis, 48 kHz,
in Git LFS). Pieces are `open_flight`, `station`, `belt` and `map`; stems are
`pad`, `tones`, `motion`, `thrust` and `danger`. Any file may be missing; a piece
without files plays the open flight. The stems of a piece are equally long.
`danger` may be a whole fraction of that and loops in between.

- `mission::sound::music` chooses the piece and a gain per stem, in real time.
  All levels are in one table there, in dB. The music as a whole is 6 dB down,
  so that the limiter seldom has work.
- `sound::music::Loops` reads the stems of a piece in step. The first main stem
  sets the length; at its end all start again.
- The `Feeder` on the decoding thread fills blocks of 2048 samples that hold all
  stems, about half a second ahead. The `Player` on the sound thread mixes them
  with a gain per stem, in two voices for the fade between pieces, and adds the
  result in front of the limiter. Blocks go round through bounded channels that
  are only polled, so the sound thread never waits or allocates. Since a block
  holds all stems, they cannot drift apart; if none is ready the music fades out.
- A loop has no gap because Vorbis keeps the exact number of samples and a file
  is opened anew at its end (a test in `game/src/music.rs` holds this).
- Recordings with `FLIPBURN_SOUND_FILE` decode on the main thread, so the file
  does not depend on the speed of the machine.

For a new piece add a variant of `Piece` with its file name, bar length and trim,
and say in `Situation::of` when it fits.

## Add a sound

1. Build it in `crates/sound`. A single event is a `Recipe` of bursts of noise,
   thumps and ringing tones (`docking.rs` is a short example). A steady sound is
   a small struct with `set` and `add_to` (`machines.rs`).
2. For an event add a variant of `Cue` and play it on a pool in `Synth::cue`. A
   steady sound gets a field in `Scene` and its calls in `Synth::set` and
   `Synth::next_sample`. Add it to `structure` if it comes through the hull, to
   `cabin` if it is made in the cabin.
3. Decide in `mission::sound` when it is heard, with a test in
   `mission/src/sound/tests.rs`.
4. Listen to it: add a part to `crates/sound/examples/listen.rs` and run
   `cargo run --release -p sound --example listen -- <folder>`. Then run
   `cargo test -p sound`, which holds limits on loudness, clicks and how dull the
   hull sounds.
