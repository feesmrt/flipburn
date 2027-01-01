# Mining

Small rocks drift in four **fields**, one near each of the large asteroids Ceres,
Vesta, Pallas and Hygiea, about 2,000 km from the body on an orbit around it.
You break the rocks with the guns and haul the pieces in with the **tractor beam**
at the airlock. No market and no money are needed to start.

## Getting there

`Z` goes through the destinations; the fields are called *Field at Ceres*, *Field
at Vesta* and so on. The autopilot brings the ship to the middle of the field and
holds it there. From Harbor Ceres or Vesta Post it is about an hour. Within a
field time runs at most **10x**.

A field has 40 rocks of 5 to 30 m within 3 km. They drift slowly (under 1 m/s)
and turn. Every save sees the same rocks in the same 60-day period; what you
break stays broken until the period is over, then the field is full again.

| Field | Ice | Iron and nickel | Platinum |
|---|---|---|---|
| Ceres, Hygiea | mostly | some | rare |
| Vesta | | mostly | rare, most here |
| Pallas | | mostly | very rare |

The scanner names what a rock is made of: in the free flight always, in the story
once your scanner program is solved or bought.

## Breaking rocks

The [guns](defence.md) work as against a swarm: hold `F` to fire, `Tab` chooses
the next rock, a click on a rock chooses it (which also makes it your
[target](#coming-alongside)). Without a choice the nearest is
shot. A large rock breaks into three fragments, a small one into 2 to 6 pieces of
0.2 to 2 t. Your defence program, if on (`Shift`+`P`), aims by itself. In the
story you fire by hand until the defence is solved or bought.

A rock that the ship runs into costs hull, and enough of it the ship.

## Coming alongside

In a field the [speed on the left, prograde and retrograde](aiming.md#orbit-or-station)
no longer mean the orbit around the asteroid but the **field**: its middle, which
the rocks drift about. To get up to one rock:

1. Press `Tab` (or click the rock). It is now your target: the readout top right
   shows its name, distance and relative speed, and the left speed says *relative
   to the rock*.
2. Press `7`. The nose turns to it.
3. Give a little thrust with `V`, take it back with `C` or `X`, and coast.
4. Press `6`. The nose turns against your movement relative to the rock; give
   thrust with `V` again to brake. The engine only fires while the nose points the
   right way, and never more than it takes. Below 3 m/s it stays off: the
   attitude thrusters take out the rest with the nose still, the lever goes back
   to zero and the game says *At rest relative to the rock*. While `6` stays on
   they hold you beside it.
5. Press `G` for [fine control](flying.md#fine-control). The thrusters now hold
   you at rest relative to the rock by themselves. Turn the hatch to it, look out
   of it with `1`, and close in with `O`: the beam brings the pieces to the hatch.

Under 3 m/s you need no thrust at all: `6` brakes with the thrusters alone. From
5 m/s with a lever worth 0.5 m/s² it takes about 10 s and 25 m, plus the turn.

Click the chosen rock or piece again to let go of it; then the middle of the field
is the reference.

A **piece** can be the target too: click its mark. The guns pay no attention to
that, they stay on their rock. While the beam draws the chosen piece in, the
speed refers to the field again (matching the piece would flee from it); `7` and
the readout still mean the piece. `Tab` goes through the rocks only.

Without a choice, `6` brings you to rest relative to the field and `7` points to
its middle. When the chosen rock breaks, or the piece is loaded or lost, the
reference is the field again and `6` goes on holding; `5` and `7` are switched off
and the lever goes to zero, so that nothing burns on towards something else. A
swarm does the same, and leaving the field switches all three off. `,` switches to
the orbit and back.

## The tractor beam

The beam has a range of 400 m and holds one piece at a time. It pushes and pulls
with at most 5 kN, and the ship is pushed back with the same force. A piece that
reaches the hatch slower than **3 m/s** is loaded; a faster one bounces off and
scrapes the hull. Pieces that drift more than 5 km away are lost, and so are all
of them when you leave the field.

You see the beam as a thin bright thread from the hatch with faint strands round
it, and a shimmer that grips the piece. Its waves run **towards the hatch while it
pulls** and away from it while it brakes the piece; the harder it works, the
brighter and faster they are.

The beam is **on from the start** and works by itself: break a rock, come within
400 m of the pieces and nearly stop beside them (under 3 m/s), and it hauls them in
one after the other. `Shift`+`T` switches it off and on again. While it holds
nothing, the panel says why: no pieces, too far, too fast or no room.

With a nearly full hold the built-in beam leaves the ice and takes only ore and
platinum: with less than 10 t free, in the Swift with less than a sixth of its hold.

The beam needs a program:

- in the free flight the built-in one is on;
- in the story you write it in [chapter 8](../learning/chapters.md#the-beam-in-chapter-8),
  or [buy it](trade.md#programs) for 25,000 Cr.

Without a program nothing is pulled.

## The hold

Whole tonnes of a kind are goods of the market: **ice**, **ore** (iron and nickel)
and **platinum**. What does not make a tonne yet stays loose in the hold and
counts towards its mass and room; the panel shows it. Sell at the stations as any
[goods](trade.md).

The panel in the field shows rocks, pieces, the middle of the field, your target, the beam, the hold, hull and rounds. The pieces carry small marks with
mass and distance, and the [map](map.md) has the close-range display with rocks
and pieces.

A scripted pilot fills a Kestrel at Vesta with 58 t of ore in about 29 minutes of
flight time (about 7,300 Cr), at Ceres with ice and ore in about 32 minutes
(about 4,000 Cr).

## What is left out

Within a field the rocks, pieces and ship move as if the asteroid pulled on all
of them equally. The difference it would really make across a field is at most
about 0.00005 m/s² (3 km from the middle, 2,000 km from Ceres): too little to
notice while shooting and hauling, though over an hour it would add up to some
hundred metres.
