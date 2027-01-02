# Sound and music

Status: approved by the user on 2027-01-01, changed on 2027-01-02 (see the end). Branch `sound`.

## Why
The game is silent. The user wants relatively realistic sounds: what comes from the own ship is
heard muffled, through the hull; everything else is silent, because space carries no sound. The
music is to be made with Strudel.

## Decided by the user
- Sounds of the own ship muffled, otherwise silence in vacuum.
- Music composed in Strudel, exported, and shipped as finished audio files (approach A).
- The list of sounds and the calm, dark direction of the music below.

## Approaches for the music
- **A, compose in Strudel, ship audio files (chosen):** same result on every system, little load, no
  Strudel code in the game. Changes need a new export.
- **B, run Strudel inside the game:** endless variation, programmable by the player. Needs a browser
  engine, and Strudel's AGPL would reach into the game's own licence.
- **C, music from a Rust synthesizer (FunDSP):** reacts to everything, but composing is laborious.
  Stays possible later.

## What the player hears
| Sound | When | Character |
|---|---|---|
| Engine | follows the jet, not the lever | deep rumble, own pitch per ship, felt more than heard |
| Thrusters | per thruster, follows its level | short dull hiss with a knock at opening |
| Own guns | each round fired | fast dull rattle |
| Hit on the hull | `Strike`, by size | bang and ringing metal |
| Docking | contact, bump, undocking | clunk of the latches, hiss of pressure |
| Solar arrays | while folding | quiet motor |
| Tractor beam | while holding a piece | low electric hum, rises with the pull |
| Refuelling | while it runs | flow in the pipes |
| Cabin | as long as there is power | quiet hum and air |
| Alarms, keys, messages | rocks, impact, low battery; buttons | clear, they come from the cabin |
| Own explosion | crash | one short blow, then silence |

- Silent: other ships, stations flown past, breaking rocks, everything else outside.
- The outside camera sounds the same as the inside.
- In the story the cabin starts silent (power failure). The hum returns with the emergency power.
- On the map the same sounds play, quieter.
- Above 1x time warp, only steady sounds (engine, cabin, beam) and alarms remain. In pause and menu
  the ship fades out; music goes on quietly.
- No alarm repeats without end: it sounds at the start, then at most every 10 s.

## Music
- Calm, dark, slow pads with much silence; a driving pulse only in danger. Own compositions.
- Four pieces: open flight, near a station and docking, asteroid field, map and menu. Each has three
  stems of equal length and tempo. A fourth stem, danger, fits all four (same key and tempo).
- The game fades stems over several seconds by situation. A piece plays two to four minutes, then
  one to three minutes of silence follow. Danger always starts at once.
- No music in the prologue until the emergency power is back.
- Sources as Strudel code in `music/*.strudel.js`, playable on strudel.cc. Only built-in synthesizers,
  no sample packs: those have licences of their own.
- Files: Ogg Vorbis, 48 kHz, in Git LFS, together at most 30 MB.

## Settings
Total, effects and music, 0 to 100 % in steps of 10, in the pause menu. `In background`: on / alarms
only / off; default alarms only, so long flights on the side do not disturb.

## Construction
- New crate `sound`: no engine, no dependencies, documented. Plain numbers in (`Scene`: jet, thruster
  levels, beam, power, volumes; `Cue`: round, strike, latch, alarm), stereo samples out. Own small
  parts (noise, oscillator, filter, envelope) that a beginner can read, and the mixer for the stems.
- `mission::sound`: turns the state of the voyage into `Scene` and `Cue`, and chooses the music.
  Only reads, never changes the flight.
- `game/src/sound.rs`: thin. One audio source through `bevy_audio`; fills `Scene` once per frame.
- The sound thread never waits for a lock and never allocates.
- Runs without a window (`FLIPBURN_SCREENSHOT`, `FLIPBURN_MEASURE`, `FLIPBURN_PLAY`) never open the sound
  device. No sound device: the game starts all the same, silent, with one line in the log.

## Checks
- Tests: no sample above full scale or NaN with everything at once; no jump (click) at start, stop or
  fade; silence for silent things; muffled means little energy above about 800 Hz; same input gives
  same samples; stems stay in step for an hour; saves and flights identical with and without sound.
- Cost: under 3 % of one core, no measurable frame time.
- A tool writes sounds to WAV files without the game.
- Claude can measure sound but not hear it. Whether it sounds good, the user decides.

## Order
1. Crate `sound` with the ship's sounds, and one piece of music. **The user listens to them as files
   before anything is built into the game.**
2. Connect to the game, settings, help and book.
3. Remaining pieces and stems, mixing by situation.
4. Balance after the user has played.

## Not part of it
Speech, radio voices, music programmable in the board terminal, sounds of combat with other ships.

## Changed by the user after listening (2027-01-02)
- The music became more energetic, but not like a club: no steady beat; a soft pulse, a theme, and
  deep drums as in film music. The first, calm piece became the one for the map.
- Every piece has its own stems in one tempo: `pad`, `tones`, `motion`, `thrust` (engine burn) and
  `danger`. So there is no shared danger stem.
- The rocks alarm repeats only while a rock is on course.
- Station and belt have pieces of their own; the belt counts five beats to the bar.
