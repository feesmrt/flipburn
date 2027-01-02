// belt - in an asteroid field, mining (flipburn)
//
// Paste the whole file into https://strudel.cc and press Ctrl+Enter.
// The stems are the labelled lines at the very bottom: put `_` in front of a
// label to mute it (`_$pad:`), take it away to hear it.
//
// D minor with a dark Eb, 96 beats per minute, FIVE beats to the bar, counted
// 3 + 2. One cycle is one bar (3.125 s). 48 bars (2:30), loops.
// working = pad + tones + motion, engine burn = + thrust,
// alarm = + danger (the others turned down).

setcps(96 / 60 / 5)

// ---------------------------------------------------------------- harmony
// Each chord lasts 4 bars, over a floor that mostly stays on D.
//   Dm9  Ebmaj7#11  Dm9  Bbmaj7  Gm6  Asus(b9)
//   Dm9  Ebmaj7#11  Bbmaj7#11  Gm6  Ebmaj7#11  Dm(add9)
const chords = "<[f3,a3,c4,e4] [g3,a3,bb3,d4] [f3,a3,e4] [f3,a3,bb3,d4] [g3,bb3,d4,e4] [a3,bb3,d4,e4] [f3,c4,e4] [g3,a3,d4] [a3,d4,e4] [g3,bb3,e4] [g3,a3,bb3,d4] [f3,a3,d4,e4]>/4"
const roots = "<d2 eb2 d2 bb2 g2 a2 d2 eb2 bb2 g2 eb2 d2>/4"
// semitones the working pulse (written on D) moves for each chord
const shift = "<0 1 0 8 5 7 0 1 8 5 1 0>/4"

// Sections, in bars:
//   1-8 drifting     9-24 at work     25-30 listening     31-44 deeper
//  45-48 drifting again

// ---------------------------------------------------------------- pad
// Dark and hollow: a narrow filter that slowly searches up and down.
const cave = (low, high) => note(chords)
  .s("supersaw").unison(5).detune(0.18).spread(0.95)
  .attack(2).decay(3).sustain(0.7).release(3)
  .lpf(sine.range(low, high).slow(8)).lpq(4).hpf(150)
  .gain(0.2)

const floor = note(roots).s("triangle")
  .attack(2).sustain(1).release(2)
  .lpf(300).hpf(70).gain(0.07)

// a high thread that wavers
const thread = note("<e6 ~ d6 ~ eb6 ~>/4").s("sine")
  .attack(5).sustain(1).release(4).vib(0.7).vibmod(0.25)
  .pan(sine.range(0.2, 0.8).slow(12)).gain(0.02)

const pad = arrange(
  [8, stack(cave(350, 700), floor, thread)],
  [16, stack(cave(450, 900), floor)],
  [6, stack(cave(300, 500).gain(0.11), thread)],
  [14, stack(cave(600, 1300), floor, thread)],
  [4, stack(cave(350, 700), floor)]
).room(0.7).roomsize(8).roomlp(4500).roomdim(800)
  .orbit(1)

// ---------------------------------------------------------------- tones
// The motif a4 e5 d5 turned strange: the last step is only a semitone
// (a4 e5 eb5), and it hangs. Each [..] is one bar of five beats.
const far = "<~ ~ [a4@2 e5@2 eb5] ~ ~ ~ [~ ~ ~ d5 a4] ~>"
const work = "<[a4@3 e5@2] [eb5@4 ~] ~ ~ [~ ~ ~ bb4 d5] [a4@3 ~ ~] ~ ~ [d5@3 a5@2] [g5@4 ~] ~ [~ ~ ~ f5 e5] [eb5@3 ~ ~] ~ [~ ~ ~ e5 bb4] [a4@3 ~ ~]>"
const deep = "<[d5@3 a5@2] [bb5@2 a5@2 ~] ~ [e5@3 eb5@2] [d5@3 ~ ~] ~ [a4@3 e5@2] [eb5@2 g5@2 ~] ~ [bb4@3 e5@2] [d5@3 ~ ~] ~ [a4@3 e5@2] [eb5@4 ~]>"

// a cold, thin voice: a sine, slightly out of tune with itself
const cold = (line) => stack(
  note(line).s("sine").fm(0.7).fmh(3.01).fmdecay(1.2).fmsustain(0.1)
    .attack(0.07).decay(2).sustain(0.4).release(2)
    .vib(3.5).vibmod(0.1).gain(0.3),
  note(line).transpose(-12).s("sawtooth")
    .attack(0.4).sustain(0.5).release(1.5)
    .lpf(700).gain(0.07)
)

const tones = arrange(
  [8, cold(far)],
  [16, cold(work)],
  [6, cold("<~ ~ [eb5@3 ~ ~] ~ ~ ~>")],
  [14, cold(deep)],
  [4, cold("<~ [a4@2 e5@2 eb5] ~ ~>")]
).delay(0.35).delaytime(0.9375).delayfeedback(0.45)
  .room(0.7).roomsize(8).roomlp(5000).roomdim(900)
  .orbit(2)

// ---------------------------------------------------------------- motion
// A patient working pulse: ten eighths to the bar, grouped 3 + 3 + 4, and
// now and then a tool striking metal, far off.
const dig = "<[d2 ~ ~ d2 ~ ~ d2 ~ a2 ~] [d2 ~ ~ d2 ~ ~ d2 d2 ~ ~]>"
const digMore = "<[d2 ~ a2 d2 ~ ~ d2 ~ a2 ~] [d2 ~ ~ d2 ~ eb2 d2 ~ ~ d2] [d2 ~ a2 d2 ~ ~ d2 ~ bb2 a2] [d2 ~ ~ d2 ~ ~ d2 d2 ~ ~]>"

const pulse = (line, bright) => note(line).transpose(shift)
  .s("sawtooth")
  .attack(0.015).decay(0.3).sustain(0.15).release(0.2)
  .lpf(bright).lpenv(1.5).lpdecay(0.2).lpsustain(0.1).lpq(3)
  .hpf(130)
  .velocity("1 0.6 0.6 0.85 0.6 0.6 0.75 0.5 0.6 0.5")
  .gain(0.34)

// a dry high tick, like a ratchet
const ratchet = s("white").struct("<[~ ~ x ~ ~ ~ ~ x ~ x] [~ ~ ~ ~ x ~ ~ ~ x ~]>")
  .bpf(2600).bpq(6).decay(0.05).sustain(0).gain(0.22).pan(0.75)

// metal on rock: a sine bent out of tune by FM
const clang = (beats, pitch) => note(pitch).struct(beats)
  .s("sine").fm(3.5).fmh(1.41).fmdecay(1).fmsustain(0.15)
  .attack(0.004).decay(1.8).sustain(0).release(0.6)
  .hpf(300).lpf(3800).gain(0.09)

const near = clang("<~ [~ ~ ~ x ~] ~ ~>", "a3").pan(0.3)
const distant = clang("<~ ~ ~ ~ ~ [x ~ ~ ~ ~] ~>", "eb4").pan(0.8)

const motion = arrange(
  [8, stack(pulse(dig, 450), distant)],
  [16, stack(pulse(dig, 700), ratchet, near, distant)],
  [6, stack(near, distant)],
  [14, stack(pulse(digMore, sine.range(500, 1200).slow(14)), ratchet, near, distant)],
  [4, stack(pulse(dig, 450), distant)]
).delay(0.22).delaytime(0.9375).delayfeedback(0.35)
  .room(0.45).roomsize(5)
  .orbit(3)

// ---------------------------------------------------------------- drum kit
const drum = (beats, pitch, ring, skin) => stack(
  note(pitch).struct(beats).s("sine").penv(9).pdecay(0.07)
    .attack(0.004).decay(ring).sustain(0).release(0.2),
  s("pink").struct(beats).hpf(90).lpf(skin)
    .attack(0.002).decay(0.16).sustain(0).gain(0.9)
).velocity("1 0.72 0.88 0.64 0.93")
  .late("<0 0.003 0.001 0.004 0.002>")

const greatDrum = (beats) => drum(beats, "g2", 1.2, 600).gain(0.45)
const midDrum = (beats) => drum(beats, "d3", 0.6, 1000).gain(0.36).pan(0.35)
const smallDrum = (beats) => drum(beats, "a3", 0.3, 1800).gain(0.28).pan(0.68)

// ---------------------------------------------------------------- thrust
// For the engine burn: heavy low brass that swells, strings above, and big
// drums, sparse, in 3 + 2.
const brass = note(chords)
  .s("supersaw").unison(5).detune(0.13).spread(0.6)
  .attack(1.8).decay(2).sustain(0.75).release(2)
  .lpf(550).lpenv(2.4).lpattack(3).lpsustain(0.35).lpq(3).hpf(130)
  .gain(0.2)

const low = note(roots).s("sawtooth")
  .attack(1.5).sustain(1).release(1.5)
  .lpf(420).hpf(100).gain(0.12)

const high = note("<d5 eb5 e5 f5 g5 a5 bb5 d6>")
  .s("supersaw").unison(3).detune(0.1)
  .attack(1.4).sustain(0.8).release(1.5)
  .lpf(2200).hpf(500).gain(0.06)

const thrust = stack(
  brass, low, high,
  greatDrum("<[x ~ ~ ~ ~ ~ x ~ ~ ~] ~ [x ~ ~ ~ ~ ~ ~ ~ ~ ~] [~ ~ ~ ~ ~ ~ x ~ x ~]>"),
  midDrum("<~ [~ ~ ~ x ~ ~ x ~ ~ ~] ~ [x ~ ~ x ~ ~ ~ ~ ~ ~]>")
).room(0.55).roomsize(6).roomlp(5000).roomdim(800)
  .orbit(4)

// ---------------------------------------------------------------- danger
// The same drum family as in open flight, limping in five. 12 bars.
const dangerDrums = stack(
  midDrum("<[x ~ x x ~ x x ~ x x ~ x ~ x x ~ x x x x] [x x ~ x ~ x x x ~ x x ~ x x ~ x x ~ x ~]>").gain(0.22),
  smallDrum("<[~ ~ ~ x ~ ~ ~ ~ ~ x ~ ~ ~ ~ x ~ ~ ~ x x] [~ ~ x ~ ~ ~ ~ x ~ ~ ~ ~ ~ ~ ~ ~ x x x x]>").gain(0.17),
  greatDrum("<[x ~ ~ ~ ~ ~ x ~ ~ ~] [x ~ ~ x ~ ~ ~ ~ ~ ~] [x ~ ~ ~ ~ ~ x ~ ~ ~] [x ~ x ~ ~ ~ x ~ x ~]>").gain(0.28)
)

const press = note("<[d2 d2 d2 eb2 d2 d2 f2 eb2 d2 eb2] [d2 d2 d2 eb2 d2 d2 a2 bb2 a2 eb2]>")
  .s("sawtooth").attack(0.008).decay(0.24).sustain(0.75).release(0.08)
  .lpf(saw.range(800, 2400).slow(4)).lpq(1).hpf(105)
  .gain("1 0.6 0.7 0.9 0.6 0.75 0.9 0.65 0.8 0.65".mul(0.44))

const dread = note("<[a4,bb4] [d5,eb5] [a5,bb5]>/4")
  .s("sawtooth").attack(8).sustain(1).release(1.5)
  .tremolosync(25).tremolodepth(0.6)
  .lpf(2600).hpf(400).gain(0.18)

const alarm = note("<~ ~ ~ [a5 bb5 a5 bb5 ~ ~ ~ ~ ~ ~]>")
  .s("square").attack(0.02).sustain(1).release(0.15)
  .lpf(2200).hpf(500).gain(0.12)

const danger = stack(dangerDrums, press, dread, alarm)
  .room(0.3).roomsize(3)
  .orbit(5)

// ---------------------------------------------------------------- stems
// `postgain` is the loudness of a whole stem.
$pad: pad.postgain(0.67)
$tones: tones.postgain(0.61)
$motion: motion.postgain(2.31)
$thrust: thrust.postgain(0.99)
_$danger: danger.postgain(1.52)
