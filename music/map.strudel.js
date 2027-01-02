// map - calm ambience for the map (flipburn)
//
// Paste the whole file into https://strudel.cc and press Ctrl+Enter.
// The four stems are the labelled lines at the very bottom: put `_` in front
// of a label to mute it (`_$pad:`), take it away to hear it.
//
// D minor, 60 beats per minute. One cycle is one bar of four beats (4 s).
// The piece is 36 bars (2:24) and loops. Each chord lasts 4 bars.

setcps(0.25)

// ---------------------------------------------------------------- harmony
//  bars   1-4 Dm9      5-8 Bbmaj7#11   9-12 Gm9
//        13-16 Fmaj7  17-20 Cadd9     21-24 Am11
//        25-28 Bbmaj7 29-32 Gm11      33-36 Dsus2 (no third, leads back)

// upper voices of the pad; neighbouring chords keep notes in common
const chords = "<[a3,c4,e4,f4] [a3,d4,e4,f4] [bb3,d4,f4,a4] [a3,c4,e4] [g3,d4,e4,g4] [g3,c4,d4,e4] [f3,a3,d4,f4] [f3,bb3,c4,d4] [a3,d4,e4]>/4"

// one low note under each chord
const roots = "<d2 bb2 g2 f2 c3 a2 bb2 g2 d2>/4"

// ---------------------------------------------------------------- pad
// Soft detuned saws, dark filter that slowly opens and closes again.
// The filter numbers are one per chord: brightest at Cadd9, then darker.
// `clip` lets each chord go before the next one: the pad breathes.
const padVoices = note(chords)
  .s("supersaw").unison(5).detune(0.16).spread(0.8)
  .clip(0.75).attack(5).decay(6).sustain(0.75).release(7)
  .lpf("<430 470 520 580 700 620 540 470 420>/4").lpenv(1.6).lpattack(7).lpdecay(8).lpsustain(0.2).lprelease(6)
  .hpf(140)
  .gain(0.23)

// the floor: a plain sine, quiet, so the engine rumble keeps its room
const padFloor = note(roots)
  .s("sine")
  .clip(0.75).attack(4).release(6)
  .gain(0.062)

// a thin, high shimmer that appears late in some chords
const padAir = note("<~ e5 ~ ~ d5 ~ ~ ~ e5>/4")
  .s("triangle")
  .clip(0.8).attack(7).release(7)
  .pan(sine.range(0.25, 0.75).slow(12))
  .gain(0.034)

const pad = stack(padVoices, padFloor, padAir)
  .room(0.7).roomsize(8).roomlp(5000).roomdim(900)
  .orbit(1)

// ---------------------------------------------------------------- tones
// Single distant notes. Most of the time: nothing.
// The motif is "up a fifth, down a step" (a4 e5 d5); it returns changed.
// Each line is 4 bars, each [..] one bar of four beats, ~ is a rest.
const melody = arrange(
  [4, "<~ [~ a4 ~ ~] [e5 ~ ~ ~] [~ ~ d5 ~]>"],      // Dm9: the motif
  [4, "<~ ~ [~ ~ a4 ~] ~>"],                         // Bbmaj7#11
  [4, "<[~ d5 ~ ~] [a5 ~ ~ ~] [~ ~ f5 ~] ~>"],      // Gm9: motif, higher
  [4, "<~ [~ ~ ~ e5] ~ ~>"],                         // Fmaj7
  [4, "<~ [g4 ~ ~ ~] [~ d5 ~ ~] [e5 ~ ~ ~]>"],      // Cadd9: it climbs
  [4, "<~ [~ ~ g5 ~] [e5 ~ ~ ~] ~>"],               // Am11: answer
  [4, "<~ [~ a4 ~ ~] [f5 ~ ~ ~] [~ ~ d5 ~]>"],      // Bbmaj7: motif, wider
  [4, "<~ ~ [~ c5 ~ ~] ~>"],                         // Gm11
  [4, "<~ [~ ~ e5 ~] ~ ~>"]                          // Dsus2: one last note
)

// a soft bell: a sine with a little FM that fades quickly
const tones = note(melody)
  .s("sine").fm(1.4).fmh(2).fmdecay(0.6).fmsustain(0)
  .attack(0.03).decay(3).sustain(0).release(3.5)
  .pan("<0.35 0.65 0.45 0.7 0.3>")
  .gain(0.44)
  .delay(0.45).delaytime(1.5).delayfeedback(0.45)
  .room(0.9).roomsize(9).roomlp(6000).roomdim(1200)
  .orbit(2)

// ---------------------------------------------------------------- motion
// A slow arpeggio in eighths, for engine burns. One figure per chord;
// the fifth note <..> changes from bar to bar.
const figure = arrange(
  [4, "d3 a3 e4 a3 <f4 f4 c5 a4> a3 e4 a3"],
  [4, "bb2 f3 d4 f3 <a4 a4 e5 d5> f3 d4 f3"],
  [4, "g2 d3 bb3 d3 <a4 f4 d5 a4> d3 bb3 d3"],
  [4, "f3 c4 e4 c4 <a4 a4 e5 c5> c4 e4 c4"],
  [4, "c3 g3 d4 g3 <e4 g4 d5 g4> g3 d4 g3"],
  [4, "a2 e3 c4 e3 <d4 g4 e5 g4> e3 c4 e3"],
  [4, "bb2 f3 d4 f3 <a4 c5 d5 a4> f3 d4 f3"],
  [4, "g2 d3 f3 d3 <c4 d4 bb4 a4> d3 f3 d3"],
  [4, "d3 a3 e4 a3 <d4 e4 a4 ~> a3 e4 a3"]
)

const motion = note(figure)
  .s("triangle")
  .attack(0.02).decay(0.45).sustain(0.12).release(0.6)
  .gain("0.9 0.5 0.6 0.5 0.75 0.5 0.6 0.45".mul(0.68))   // gentle accents
  .lpf(sine.range(700, 1800).slow(12))                    // slow brighter/darker
  .hpf(170)
  .pan(sine.range(0.3, 0.7).slow(3))
  .delay(0.35).delaytime(0.75).delayfeedback(0.4)
  .room(0.5).roomsize(5).roomlp(5000).roomdim(900)
  .orbit(3)

// ---------------------------------------------------------------- danger
// Fits over every piece in D minor: it only uses D and A, plus noise.
// 12 bars long (a third of the piece), in three steps of 4 bars.

// driving eighths, grouped 3+3+2; the filter opens over each 4 bars
const dangerPulse = note("d3*8")
  .s("sawtooth")
  .attack(0.005).decay(0.35).sustain(0.4).release(0.12)
  .lpf(saw.range(600, 2400).slow(4)).lpq(6)
  .hpf(190)
  .gain("1 0.5 0.5 0.85 0.5 0.5 0.85 0.55".mul(0.9))

// a held fifth under the pulse, shaking
const dangerHum = note("[d3,a3]/4")
  .s("sawtooth")
  .attack(1).sustain(1).release(1)
  .tremolosync(16).tremolodepth(0.5)
  .lpf(900).hpf(160)
  .gain(0.16)

// a dull heartbeat: a sine that drops in pitch
const dangerHeart = note("d2 ~ [~ d2] ~")
  .s("sine").penv(14).pdecay(0.09)
  .attack(0.003).decay(0.45).sustain(0).release(0.1)
  .gain(0.28)

// high held notes that swell, one more each step
const dangerStrain = note("<a4 [a4,d5] [d5,a5]>/4")
  .s("sawtooth")
  .attack(9).sustain(1).release(3)
  .tremolosync(24).tremolodepth(0.7)
  .lpf(1600).hpf(400)
  .gain(0.085)

// ticking, like a warning lamp
const dangerTick = s("white*8")
  .decay(0.04).sustain(0)
  .hpf(2500).lpf(6000)
  .gain("0.25 0.6".fast(4).mul(0.22))

// a rush of noise leading into the next step
const dangerRise = s("<~ ~ ~ pink>")
  .attack(3.6).sustain(1).release(0.3)
  .lpf(2500).hpf(500)
  .gain(0.25)

const danger = stack(dangerPulse, dangerHum, dangerHeart, dangerStrain, dangerTick, dangerRise)
  .room(0.25).roomsize(3)
  .orbit(4)

// ---------------------------------------------------------------- stems
$pad: pad
$tones: tones
$motion: motion
_$danger: danger
