// open flight - music for the ship under way (flipburn)
//
// Paste the whole file into https://strudel.cc and press Ctrl+Enter.
// The stems are the labelled lines at the very bottom: put `_` in front of a
// label to mute it (`_$pad:`), take it away to hear it.
//
// D minor, 100 beats per minute. One cycle is one bar of four beats (2.4 s).
// 64 bars (2:34), loops.  normal flight = pad + tones + motion,
// engine burn = + thrust,  alarm = + danger (the others turned down).

setcps(100 / 60 / 4)

// ---------------------------------------------------------------- harmony
// Two turns of four chords, every chord 2 bars.
//   A: Dm9  Bbmaj7  Fmaj7  Cadd9      B: Gm9  Bbmaj7  Dm9  Am7
const padA = "<[f3,a3,c4,e4] [f3,a3,bb3,d4] [e3,a3,c4,f4] [e3,g3,c4,d4]>/2"
const padB = "<[f3,a3,bb3,d4] [a3,bb3,d4,f4] [a3,c4,e4,f4] [g3,a3,c4,e4]>/2"
// how many semitones the ostinato (written on D) moves for each chord
const rootA = "<0 8 3 10>/2"
const rootB = "<5 8 0 7>/2"

// Sections, in bars:
//   1-8  awakening      9-16 theme        17-32 theme grows to a first height
//  33-40 quiet         41-56 second height          57-64 ebbing, leading back

// ---------------------------------------------------------------- pad
// Wide, slow chords. `bright` is the filter: higher means more open.
const chord = (chords, bright) => note(chords)
  .s("supersaw").unison(5).detune(0.14).spread(0.85)
  .attack(0.9).decay(2).sustain(0.7).release(2.2)
  .lpf(bright).hpf(160)
  .gain(0.2)

// the same chord once more, an octave up, like high strings
const air = (chords) => chord(chords, 2000).transpose(12).attack(1.8).gain(0.06)

const pad = arrange(
  [8, chord(padA, sine.range(450, 800).slow(16))],
  [8, chord(padA, 850)],
  [8, chord(padB, 950)],
  [8, stack(chord(padA, 1200), air(padA))],
  [8, chord(padB, 550).gain(0.09)],                  // quiet
  [8, stack(chord(padA, 1300), air(padA))],
  [8, stack(chord(padB, 1800).gain(0.25), air(padB).gain(0.08))],
  [8, chord(padB, sine.range(500, 900).slow(16))]
).room(0.6).roomsize(6).roomlp(6000).roomdim(1200)
  .orbit(1)

// ---------------------------------------------------------------- tones
// The theme grows out of the motif "up a fifth, down a step": a4 e5 d5.
// Each [..] is one bar; the number after @ is how long a note lasts.
const themeA = "<[a4@3 e5@3 d5@2] [~ ~ c5 d5 a4@4] [bb4@3 f5@3 d5@2] [~ ~ c5 bb4 a4@4] [c5@3 g5@3 e5@2] [~ ~ f5 e5 c5@4] [d5@3 e5@3 g5@2] [e5@4 ~ c5 d5 e5]>"
const themeB = "<[d5@3 a5@3 g5@2] [~ f5 g5 f5 d5@4] [f5@3 d5@3 bb4@2] [~ a4 bb4 c5 d5@4] [a4@3 e5@3 d5@2] [~ ~ f5 e5 d5@4] [e5@3 g5@3 e5@2] [a4@6 ~ ~]>"
const hint = "<~ ~ ~ ~ [a4@3 e5@3 d5@2] ~ [~ ~ e5 d5 a4@4] ~>"
const alone = "<~ [a4@3 e5@3 d5@2] ~ ~ ~ [c5@3 e5@3 a4@2] ~ ~>"

// a warm voice: soft attack, a little vibrato, a dark filter
const sing = (theme) => stack(
  note(theme).s("supersaw").unison(3).detune(0.07).spread(0.4)
    .attack(0.09).decay(0.8).sustain(0.75).release(0.9)
    .lpf(1700).hpf(220).vib(4.5).vibmod(0.12)
    .gain(0.3),
  note(theme).transpose(-12).s("triangle")
    .attack(0.12).decay(1).sustain(0.7).release(0.9)
    .gain(0.1)
)

// the theme once more, an octave up and far away, for the highest point
const halo = (theme) => note(theme).transpose(12)
  .s("triangle").attack(0.2).decay(1).sustain(0.7).release(1.2)
  .pan(0.65).gain(0.09)

// a second voice far behind, moving slowly
const counterA = "<[f4 e4] [d4 c4] [d4 f4] [g4 f4] [a4 g4] [f4 e4] [g4 e4] [c4 d4]>"
const counterB = "<[bb3 d4] [f4 g4] [a4 f4] [d4 f4] [f4 e4] [d4 c4] [c4 e4] [e4 c4]>"
const second = (line) => note(line)
  .s("sawtooth").attack(0.4).decay(1).sustain(0.7).release(0.8)
  .lpf(900).hpf(200).pan(0.3)
  .gain(0.09)

const tones = arrange(
  [8, sing(hint)],
  [8, sing(themeA)],
  [8, sing(themeB)],
  [8, stack(sing(themeA), second(counterA))],
  [8, sing(alone)],
  [8, stack(sing(themeA), second(counterA))],
  [8, stack(sing(themeB), second(counterB), halo(themeB))],
  [8, sing(hint)]
).delay(0.25).delaytime(0.9).delayfeedback(0.35)
  .room(0.6).roomsize(6).roomlp(6000).roomdim(1200)
  .orbit(2)

// ---------------------------------------------------------------- drum kit
// Large, deep drums: a sine that drops a little in pitch (the body) and soft
// noise (the skin). `late` puts them a hair behind the clock, differently in
// each bar, and `velocity` makes no two strokes equally strong.
const drum = (steps, pitch, ring, skin) => stack(
  note(pitch).struct(steps).s("sine").penv(9).pdecay(0.07)
    .attack(0.004).decay(ring).sustain(0).release(0.2),
  s("pink").struct(steps).hpf(90).lpf(skin)
    .attack(0.002).decay(0.16).sustain(0).gain(0.9)
).velocity("1 0.72 0.88 0.64 0.93")
  .late("<0 0.004 0.001 0.006 0.002>")

const greatDrum = (steps) => drum(steps, "g2", 1.1, 600).gain(0.5)
const midDrum = (steps) => drum(steps, "d3", 0.6, 1000).gain(0.38).pan(0.35)
const smallDrum = (steps) => drum(steps, "a3", 0.3, 1800).gain(0.28).pan(0.68)
// a low strike on metal: a sine bent out of tune by FM
const metal = (steps) => note("a3").struct(steps)
  .s("sine").fm(4).fmh(1.41).fmdecay(0.9).fmsustain(0.2)
  .attack(0.003).decay(2).sustain(0).release(0.5)
  .hpf(300).lpf(3500).gain(0.1).pan(0.6)

// ---------------------------------------------------------------- motion
// An ostinato that pulses like breathing: soft eighths with gaps and a few
// strong ones. Written on D, moved to each chord. No drums, apart from
// one far-off stroke now and then.
const pulseA = "<[d2 d2 ~ d2 d2 ~ a2 ~] [d2 d2 d2 d2 ~ d3 ~ d2]>"
const pulseB = "<[d2 d2 ~ d2 d2 ~ a2 ~] [d2 d2 d2 d2 ~ d2 d2 ~] [d2 d2 ~ d3 d2 ~ a2 d2] [d2 ~ a2 d2 d2 d3 ~ a2]>"

// one bar counted 3 + 5, the next 5 + 3: it pulses without marking the beat
const accents = "<[1 0.25 0.3 0.9 0.25 0.3 0.3 0.25] [1 0.25 0.3 0.3 0.25 0.9 0.3 0.25]>"

const ostinato = (line, root, bright) => note(line).transpose(root)
  .s("sawtooth")
  .attack(0.018).decay(0.32).sustain(0.16).release(0.22)
  .lpf(bright).lpenv(1.2).lpattack(0.05).lpdecay(0.3).lpsustain(0.2)
  .hpf(95)
  .velocity(accents)
  .gain(0.34)

// the same figure higher up, like bowed strings
const strings = (line, root) => note(line).transpose(root).transpose(24)
  .s("sawtooth").attack(0.025).decay(0.22).sustain(0.12).release(0.25)
  .velocity(accents)
  .lpf(1800).hpf(300).pan(0.7)
  .gain(0.07)

const distant = drum("<~ ~ ~ x ~ ~ ~ ~>", "g2", 1, 400).gain(0.14).room(1)

const motion = arrange(
  [2, silence],
  [6, ostinato(pulseA, rootA, 450)],
  [8, stack(ostinato(pulseA, rootA, 600), distant)],
  [8, ostinato(pulseB, rootB, 700)],
  [8, stack(ostinato(pulseB, rootA, 900), strings(pulseB, rootA), distant)],
  [8, silence],                                       // quiet
  [8, stack(ostinato(pulseA, rootA, sine.range(350, 1100).slow(16)), distant)],
  [8, stack(ostinato(pulseB, rootB, 1100), strings(pulseB, rootB), distant)],
  [4, ostinato(pulseA, rootB, 600)],
  [4, ostinato("<[d2 d2 ~ d2 ~ ~ ~ ~] ~>", rootB, 400)]
).room(0.35).roomsize(4)
  .orbit(3)

// ---------------------------------------------------------------- thrust
// For the engine burn: brass and strings that swell and rise, and the big
// drums, far apart. The feeling of being pushed, not of a beat.
const brass = (chords, open) => note(chords)
  .s("supersaw").unison(5).detune(0.11).spread(0.6)
  .attack(1.6).decay(2).sustain(0.75).release(1.6)
  .lpf(open).lpenv(2.5).lpattack(2.8).lpdecay(2).lpsustain(0.3).lpq(3)
  .hpf(130)
  .gain(0.2)

const low = (root) => note("[d2,a2]/2").transpose(root)
  .s("sawtooth").attack(1.4).sustain(1).release(1.2)
  .lpf(420).hpf(100)
  .gain(0.13)

// a high line that climbs over 8 bars, then starts again
const climb = note("<d5 e5 f5 g5 a5 bb5 c6 d6>")
  .s("supersaw").unison(3).detune(0.1)
  .attack(1.2).sustain(0.8).release(1.5)
  .lpf(2600).hpf(500)
  .gain(0.07)

const swell = (chords, root, open) => stack(brass(chords, open), low(root))

// 4 bars per phrase: 5 + 3, 3 + 3 + 2, and much space
const slowDrums = stack(
  greatDrum("<[x ~ ~ ~ ~ x ~ ~] ~ [x ~ ~ ~ ~ ~ ~ ~] [~ ~ ~ ~ ~ ~ x ~]>"),
  midDrum("<~ [~ ~ ~ x ~ ~ x ~] ~ [x ~ ~ x ~ ~ ~ ~]>")
)
const wideDrums = stack(
  greatDrum("<[x ~ ~ ~ ~ x ~ ~] [~ ~ ~ ~ ~ ~ x ~] [x ~ ~ x ~ ~ ~ ~] ~>"),
  midDrum("<~ [x ~ ~ x ~ ~ ~ ~] [~ ~ ~ ~ ~ x ~ ~] [x ~ ~ ~ ~ x ~ x]>"),
  smallDrum("<~ ~ [~ ~ ~ ~ ~ ~ x x] [~ ~ x ~ ~ ~ x ~]>"),
  metal("<~ ~ ~ ~ ~ ~ ~ [~ ~ ~ ~ x ~ ~ ~]>")
)

const thrust = arrange(
  [8, stack(swell(padA, rootA, 500), slowDrums)],
  [8, stack(swell(padA, rootA, 600), slowDrums)],
  [8, stack(swell(padB, rootB, 700), slowDrums, climb)],
  [8, stack(swell(padA, rootA, 850), wideDrums, climb)],
  [8, stack(swell(padB, rootB, 420), greatDrum("<[x ~ ~ ~ ~ ~ ~ ~] ~ ~ ~>"))],
  [8, stack(swell(padA, rootA, 750), wideDrums, climb)],
  [8, stack(swell(padB, rootB, 950), wideDrums, climb)],
  [8, stack(swell(padB, rootB, 550), slowDrums)]
).room(0.55).roomsize(6).roomlp(5000).roomdim(800)
  .orbit(4)

// ---------------------------------------------------------------- danger
// Fast dark drums with shifting accents, a pressing low figure, high tones a
// semitone apart that swell, and the alarm now and then. 16 bars.
const run = "<[x ~ x x ~ x x ~ x x ~ x ~ x x x] [x x ~ x ~ x x x ~ x x ~ x x ~ x]>"
const dangerDrums = stack(
  midDrum(run).velocity("1 0.4 0.55 0.9 0.4 0.75 0.45"),
  smallDrum("<[~ ~ ~ x ~ ~ ~ ~ ~ ~ x ~ ~ ~ x x] [~ ~ x ~ ~ ~ ~ x ~ ~ ~ ~ x x x x]>"),
  greatDrum("<[x ~ ~ ~ ~ x ~ ~] [x ~ ~ x ~ ~ ~ ~] [x ~ ~ ~ ~ x ~ ~] [x ~ x ~ ~ x ~ x]>"),
  metal("<~ ~ ~ [~ ~ ~ x]>")
)

const press = note("<[d2 d2 d2 eb2 d2 d2 f2 eb2] [d2 d2 d2 eb2 d2 a2 bb2 a2]>")
  .s("sawtooth")
  .attack(0.008).decay(0.22).sustain(0.35).release(0.08)
  .lpf(saw.range(800, 2400).slow(4)).lpq(5).hpf(120)
  .gain("1 0.6 0.7 0.9 0.6 0.75 0.9 0.65".mul(0.62))

const dread = note("<[a4,bb4] [d5,eb5] [e5,f5] [a5,bb5]>/4")
  .s("sawtooth").attack(7).sustain(1).release(1.5)
  .tremolosync(20).tremolodepth(0.6)
  .lpf(2600).hpf(400)
  .gain(0.13)

// two notes, only in every fourth bar
const alarm = note("<~ ~ ~ [a5 bb5 a5 bb5 ~ ~ ~ ~]>")
  .s("square").attack(0.02).sustain(1).release(0.15)
  .lpf(2200).hpf(500)
  .gain(0.1)

const danger = stack(dangerDrums, press, dread, alarm)
  .room(0.3).roomsize(3)
  .orbit(5)

// ---------------------------------------------------------------- stems
// `postgain` is the loudness of a whole stem.
$pad: pad.postgain(0.8)
$tones: tones.postgain(0.8)
$motion: motion.postgain(2.0)
$thrust: thrust.postgain(0.85)
_$danger: danger.postgain(1.41)
