// station - near a station, docking, docked (flipburn)
//
// Paste the whole file into https://strudel.cc and press Ctrl+Enter.
// The stems are the labelled lines at the very bottom: put `_` in front of a
// label to mute it (`_$pad:`), take it away to hear it.
//
// D minor with a warm B natural (dorian), 80 beats per minute. One cycle is
// one bar of four beats (3 s). 48 bars (2:24), loops.
// near a station = pad + tones + motion, short burns = + thrust,
// alarm = + danger (the others turned down).

setcps(80 / 60 / 4)

// ---------------------------------------------------------------- harmony
// Each chord lasts 4 bars: arriving, not travelling.
//   Fmaj9  Cadd9  Dm9  Bbmaj9  Gm9  Csus
//   Fmaj9  G6     Dm9  Bbmaj9  Csus Dsus2
const chords = "<[a3,c4,e4,g4] [g3,c4,d4,e4] [f3,a3,c4,e4] [f3,a3,c4,d4] [f3,a3,bb3,d4] [g3,c4,d4,f4] [a3,c4,e4,g4] [g3,b3,d4,e4] [f3,a3,c4,e4] [a3,c4,d4,f4] [g3,c4,d4,f4] [a3,d4,e4]>/4"
const roots = "<f2 c3 d2 bb2 g2 c3 f2 g2 d2 bb2 c3 d2>/4"

// Sections, in bars:
//   1-8 approach     9-24 the theme, changed     25-32 holding still
//  33-40 the theme home                          41-48 moored

// ---------------------------------------------------------------- pad
// Warm and close: saws with little detune, and a soft low floor.
const warm = (bright) => stack(
  note(chords).s("supersaw").unison(4).detune(0.09).spread(0.7)
    .attack(1.4).decay(3).sustain(0.75).release(2.5)
    .lpf(bright).hpf(150).gain(0.2),
  note(roots).s("triangle")
    .attack(1).sustain(1).release(1.5)
    .lpf(500).hpf(70).gain(0.07)
)

// a thin high chord, like light on a hull
const light = note(chords).transpose(12).s("triangle")
  .attack(2.5).sustain(0.8).release(2.5).gain(0.035)

const pad = arrange(
  [8, warm(sine.range(600, 900).slow(16))],
  [16, warm(950)],
  [8, warm(650).gain(0.1)],
  [8, stack(warm(1200), light)],
  [8, warm(800)]
).room(0.6).roomsize(6).roomlp(6000).roomdim(1400)
  .orbit(1)

// ---------------------------------------------------------------- tones
// The motif a4 e5 d5 again, now unhurried, and answered in F: c5 g5 f5.
// Each [..] is one bar; the number after @ is how long a note lasts.
const arriving = "<~ [a4@2 e5 d5@5] ~ ~ ~ [~ c5 g5@2] [f5@3 ~] ~>"
const theme = "<[a4@2 e5@2] [d5@3 c5] [e5@3 ~] ~ [c5@2 g5@2] [f5@3 e5] [d5@3 ~] ~ [a4@2 e5@2] [d5@2 f5 e5] [c5@3 ~] ~ [bb4@2 f5@2] [e5@2 d5 c5] [d5@4] ~>"
const home = "<[a4@2 e5 d5@5] [~ c5 d5 e5] [g5@3 f5] [e5@3 ~] [c5@2 g5 f5@5] [~ e5 d5 c5] [d5@4] ~>"
const moored = "<~ [a4@2 e5@2] [d5@4] ~ ~ ~ [~ ~ e5 d5] ~>"

// a soft, round voice: sine and triangle, a little bell at the start
const voice = (line) => stack(
  note(line).s("sine").fm(0.9).fmh(1).fmdecay(0.5).fmsustain(0.2)
    .attack(0.04).decay(1.6).sustain(0.45).release(1.6)
    .gain(0.3),
  note(line).transpose(-12).s("triangle")
    .attack(0.15).decay(1.5).sustain(0.5).release(1.4)
    .gain(0.08)
)

const tones = arrange(
  [8, voice(arriving)],
  [16, voice(theme)],
  [8, voice("<~ ~ [a4@2 e5@2] ~ ~ ~ ~ ~>")],
  [8, voice(home)],
  [8, voice(moored)]
).delay(0.25).delaytime(0.75).delayfeedback(0.35)
  .room(0.6).roomsize(6).roomlp(6000).roomdim(1400)
  .orbit(2)

// ---------------------------------------------------------------- motion
// A light pulse like careful handwork: a few plucked chord tones per bar,
// always in the same places, and a low note that marks the bar.
const steps = "<[0 ~ 1 ~ 2 ~ 1 ~] [0 ~ 1 ~ 3 ~ ~ ~]>"

const pluck = (bright, which) => note(chords).arp(which)
  .s("triangle")
  .attack(0.012).decay(0.4).sustain(0.05).release(0.35)
  .lpf(bright).hpf(180)
  .velocity("1 0.6 0.8 0.55")
  .gain(0.3)

const step = note(roots).struct("x ~ ~ ~ ~ x ~ ~")
  .s("sine")
  .attack(0.02).decay(0.7).sustain(0.1).release(0.3)
  .velocity("1 1 1 1 1 0.55 1 1")
  .gain(0.22)

const motion = arrange(
  [8, stack(pluck(1300, steps), step)],
  [16, stack(pluck(1800, steps), step)],
  [8, pluck(1000, "0 ~ ~ ~ 2 ~ ~ ~")],
  [8, stack(pluck(2200, steps), step)],
  [8, stack(pluck(1300, "<[0 ~ 1 ~ 2 ~ ~ ~] [0 ~ ~ ~ 2 ~ ~ ~]>"), step)]
).delay(0.2).delaytime(0.5625).delayfeedback(0.3)
  .room(0.35).roomsize(4)
  .orbit(3)

// ---------------------------------------------------------------- thrust
// Only short burns here: strings that rise gently, one soft drum now and then.
const strings = note(chords)
  .s("supersaw").unison(4).detune(0.1).spread(0.6)
  .attack(1.5).decay(2).sustain(0.8).release(1.8)
  .lpf(700).lpenv(1.6).lpattack(2.2).lpsustain(0.5).hpf(220)
  .gain(0.2)

const under = note(roots).s("sawtooth")
  .attack(1.2).sustain(1).release(1.2)
  .lpf(380).hpf(90).gain(0.09)

const softDrum = note("g2").struct("<x ~ ~ ~ [~ ~ x ~] ~ ~ ~>")
  .s("sine").penv(7).pdecay(0.08)
  .attack(0.008).decay(1.2).sustain(0).release(0.3)
  .gain(0.25)

const thrust = stack(strings, under, softDrum)
  .room(0.5).roomsize(5).roomlp(5000).roomdim(900)
  .orbit(4)

// ---------------------------------------------------------------- danger
// The same drum family as in open flight: large deep drums, a pressing low
// figure, high tones a semitone apart, the alarm now and then. 12 bars.
const drum = (beats, pitch, ring, skin) => stack(
  note(pitch).struct(beats).s("sine").penv(9).pdecay(0.07)
    .attack(0.004).decay(ring).sustain(0).release(0.2),
  s("pink").struct(beats).hpf(90).lpf(skin)
    .attack(0.002).decay(0.16).sustain(0).gain(0.9)
).velocity("1 0.72 0.88 0.64 0.93")
  .late("<0 0.003 0.001 0.004 0.002>")

const dangerDrums = stack(
  drum("<[x ~ x x ~ x x ~ x x ~ x ~ x x x] [x x ~ x ~ x x x ~ x x ~ x x ~ x]>", "d3", 0.5, 1000).gain(0.21),
  drum("<[~ ~ ~ x ~ ~ ~ ~ ~ ~ x ~ ~ ~ x x] [~ ~ x ~ ~ ~ ~ x ~ ~ ~ ~ x x x x]>", "a3", 0.3, 1800).gain(0.19).pan(0.68),
  drum("<[x ~ ~ ~ ~ x ~ ~] [x ~ ~ x ~ ~ ~ ~] [x ~ ~ ~ ~ x ~ ~] [x ~ x ~ ~ x ~ x]>", "g2", 1.1, 600).gain(0.28)
)

const press = note("<[d2 d2 d2 eb2 d2 d2 f2 eb2] [d2 d2 d2 eb2 d2 a2 bb2 a2]>")
  .s("sawtooth").attack(0.008).decay(0.26).sustain(0.75).release(0.08)
  .lpf(saw.range(800, 2400).slow(4)).lpq(1).hpf(105)
  .gain("1 0.6 0.7 0.9 0.6 0.75 0.9 0.65".mul(0.46))

const dread = note("<[a4,bb4] [d5,eb5] [a5,bb5]>/4")
  .s("sawtooth").attack(8).sustain(1).release(1.5)
  .tremolosync(24).tremolodepth(0.6)
  .lpf(2600).hpf(400).gain(0.2)

const alarm = note("<~ ~ ~ [a5 bb5 a5 bb5 ~ ~ ~ ~]>")
  .s("square").attack(0.02).sustain(1).release(0.15)
  .lpf(2200).hpf(500).gain(0.13)

const danger = stack(dangerDrums, press, dread, alarm)
  .room(0.3).roomsize(3)
  .orbit(5)

// ---------------------------------------------------------------- stems
// `postgain` is the loudness of a whole stem.
$pad: pad.postgain(0.83)
$tones: tones.postgain(0.76)
$motion: motion.postgain(1.46)
$thrust: thrust.postgain(0.83)
_$danger: danger.postgain(1.44)
