# Trade, buying programs, and the story after the prologue

Step 4 of the living system, with the story that ties steps 2 to 7 together. From the user: goods
with profit, large asteroids sell ore, programs can be bought but dear, ships can be bought
later. Details marked (call) were decided by the main session during the night, to be judged by
the user.

## Approaches
- **Fixed prices:** simple, but after two flights there is one best route for ever.
- **A simulated economy with producers and other ships:** alive, but hard to balance and to
  understand.
- **Prices that swing around the nature of each station and give way to the player (chosen):**
  understandable (Mars lacks food, asteroids have ore), never quite the same, computable at any
  time from seed and date.

## Money and cargo
- Money in credits ("Cr"), whole numbers. Start of the open game: 2,000 Cr (call).
- Cargo has mass and belongs to the ship's mass: a full hold means less Δv, and the autopilot, the
  preview and the displays reckon with it. The hold is part of the ship's description
  (`sim::fleet`): Swift 5 t, Kestrel 60 t, Heron 250 t, Albatross 1,500 t (call).
- Money, hold and programs belong to the journey and its save. Built so that a player can own
  several ships later: the hold hangs on the ship, the money on the player.
- The free flight has no money: there everything works and costs nothing, as today.

## Goods (call)
| Good | About Cr/t | Cheap at | Dear at |
|---|---|---|---|
| Water ice | 40 | Ceres | Mars, Vesta |
| Food | 180 | Earth | Mars, Ceres, Vesta |
| Iron and nickel ore | 90 | Vesta, Ceres | Earth, Mars |
| Platinum metals | 2,400 | Vesta | Earth |
| Machine parts | 650 | Earth | Ceres, Vesta, Mars |
| Medicine | 3,000 | Earth | Mars, Ceres |

- Price = usual price x nature of the station x swing. The swing is smooth, about ±15 % over 20 to 60
  days, a function of seed, station, good and date.
- Own trade moves the price: buying makes it dearer, selling cheaper; half of that is gone after 15
  days. Every station has a limited stock and demand that recovers likewise. Dear goods come in
  small lots, so ore and food fill the hold and medicine is the extra.
- Buying and selling at once at one station always loses a little (spread 4 %).

## Costs
Propellant 12 Cr/t, repair 60 Cr per percent, rounds 1 Cr per 10 (call). Nobody gets stuck: without
money the station fills the tank up to what the way to the nearest station needs, and writes it
down as debt, paid from the next sale.

## Balance to aim for, measured with a scripted trader
A sensible round trip in the Kestrel earns 4,000 to 8,000 Cr after costs at the start.

## Buying programs
| Program | Cr | Does |
|---|---|---|
| Scanner | 15,000 | as chapter 5 solved |
| Solar arrays | 20,000 | as chapter 7 solved |
| Defence | 30,000 | as chapter 6 solved, the built-in fire control |
| Autopilot up to 0.3 g | 45,000 | lifts the limit of the emergency autopilot |

- "Dear: several good trading flights" (user). Writing is free. A bought program sits beside the
  player's own; the terminal switches between "own" and "bought" per system, and the player's
  file is never touched. A bought one cannot be read (call: otherwise it would be the solution).
- The tractor beam program comes with mining (step 5).

## Where
Docked, the panel gets a further row "Trade", which opens a page over the ship view: goods with price
here, on board, buy and sell in steps of 1 / 10 / all; what the same good cost at the stations seen
last, with the date (the board computer remembers); second tab programs. By mouse and keyboard,
German and English, readable at 640x360. The clock stands still while the page is open.

## The story (call: all of it is a proposal)
The board computer and the stations tell it in short messages, at most two sentences, always
dismissable, each only once; the log in the terminal keeps them.

What happened: the programs were not lost by accident. The traces in the prologue (two "sabotaged"
functions) are of the same hand. Someone lets ships go dark on the route to the belt, and the cargo
of drifting ships disappears.

| Moment | Who | Message (sense) |
|---|---|---|
| Chapter 4 done | Harbor 1 | We saw your engine flare; here is an emergency autopilot, 0.1 g. Docking is up to you |
| First docking at Harbor 1 | Harbor 1 | You are the third ship this month without programs. The other two did not come back |
| First sale | board computer | We can pay for things again. I would like my own programs better, though |
| First docking at Mars | Depot 2 | Your ship's number was reported as wreck three days before your failure |
| Scanner solved | board computer | I looked through my old recordings: somebody was beside us that night |
| Defence solved | board computer | The mistake in the targeting was no accident. It has the same handwriting as the one in the compass |
| First docking at Ceres | Ceres Port | Cheap ore? Ask at Vesta. But nobody there asks where it comes from |
| First docking at Vesta | Vesta Post | A container with your ship's number stands here. "Bought in good faith" |
| All three projects solved | board computer | Whoever wrote that knows our systems from inside. I have a key now, but no name yet |

It ends open: names, other ships and fights come with later steps.

## Done when
Buying, flying, selling works in a scripted run in the ship and on the map; the same save gives the same
prices at every frame rate; the scripted trader reaches the balance; nobody gets stuck without
money; pictures checked in both languages; all tests green.
