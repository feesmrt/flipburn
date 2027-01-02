# Solar arrays and battery

The Kestrel carries three solar arrays on the spine; the [other ships](ships.md)
have their own number and size, and the figures on this page are the Kestrel's.
Each unfolds like a concertina from its box and then turns about its mast towards
the Sun. They supply the ship and charge its battery while the main engine is off.

## Opening and folding

`T` opens or folds them. They are open by default. Unfolding takes 12 s;
once they are fully out they turn after the Sun by up to 3° a second.

They fold by themselves where they would be in the way, and go back to what you
chose afterwards:

- in [docking mode](docking.md) and while docked,
- when the main engine gives more than 0.05 g,
- during an [asteroid alarm](defence.md).

When the engine starts while they are open, they fold during the first 12 s of
the burn. Nothing waits for them: the arrays never delay or change the flight.

## Power

The ship uses 30 kW. With the main engine on, the reactor of the drive supplies
it and charges the battery with 200 kW; docked, the station does the same.
Otherwise the arrays and the battery have to do it. A full battery holds
120 kWh, enough for four hours without any light.

| Where | All three arrays facing the Sun |
|---|---|
| Earth | 285 kW |
| Mars | 123 kW |
| Jupiter | 11 kW |

An array can only turn about its mast, so what it gets depends on how the ship
lies. All three reach full output only when the Sun is dead ahead or astern.
With the Sun abeam of the ship you may get two thirds. In the shadow of a planet
there is nothing.

An empty battery shows a warning. Nothing is switched off.

## Display

One line at the top left, below the next flight, shows the output of the arrays
in kW, in brackets the balance, and the charge of the battery:

```text
Solar 190 kW (+160) · battery 100%
```

It appears while the arrays are out or moving, while the battery is below 25 %,
and for a few seconds after a change. If something keeps them folded, it says so
(`Solar folded: thrust`).

## Not yet

Unfolded arrays are not hit by rocks and do not collide with anything. In the
[story](../learning/chapters.md#the-arrays-in-chapter-7) they stay folded
until you solve chapter 7 or buy its program, which then runs them.
