# Screenshots and scripted runs

The game has developer switches as environment variables.

## One picture, then exit

```sh
FLIPBURN_SCREENSHOT=$PWD/picture.png FLIPBURN_DISTANCE=150 FLIPBURN_THROTTLE=1 \
  cargo run --release -p game
```

The camera draws into an image, and no window opens: nothing takes the focus from
whoever works at the computer, and it also works with the screen locked. This
holds for pictures, measurements and scripted runs; `FLIPBURN_SHOW=1` opens the
window all the same. In picture mode settings are not written and nothing is autosaved.
The picture is taken once models, maps, sky and programs are loaded.

A picture near a planet, without ship and text:

```sh
FLIPBURN_SCREENSHOT=$PWD/saturn.png FLIPBURN_PLACE=saturn FLIPBURN_RADII=6 \
  FLIPBURN_WITHOUT=ship,text cargo run --release -p game
```

### View and place

| Variable | Meaning |
|---|---|
| `FLIPBURN_SCREENSHOT=<file.png>` | switches picture mode on |
| `FLIPBURN_AZIMUTH`, `FLIPBURN_ELEVATION` | view of the ship in degrees (azimuth 0 = from starboard, 90 = from ahead) |
| `FLIPBURN_LIGHTING=sun\|shadow\|default` | view from the Sun side, shadow side, or the start camera |
| `FLIPBURN_DISTANCE` | camera distance in m |
| `FLIPBURN_ZOOM=<m>` | zoom in afterwards, also during the explosion |
| `FLIPBURN_DATE=YYYY-MM-DD`, `FLIPBURN_HOUR` | time of the picture |
| `FLIPBURN_PLACE=<body>` | stand near a body and look at it (English name, for example `earth`) |
| `FLIPBURN_RADII`, `FLIPBURN_PHASE`, `FLIPBURN_LATITUDE` | distance in radii (4), Sun-body-viewer angle (30°), latitude (0°) |
| `FLIPBURN_LOOK_SIDE`, `FLIPBURN_LOOK_UP` | look aside by degrees |
| `FLIPBURN_HARBOR=x,y,z` | ship at this place near Harbor 1, metres in the station frame (x ring axis, z towards the Sun) |
| `FLIPBURN_DEPOT=x,y,z` | the same near Depot 2 (x along the truss, the docks face −y). It stands at Mars, so add `FLIPBURN_ADVANCE` up to the arrival (about 284100 s for the start flight) and leave `FLIPBURN_THROTTLE` away |
| `FLIPBURN_CERES=x,y,z`, `FLIPBURN_VESTA=x,y,z` | the same near Ceres Port and Vesta Post |
| `FLIPBURN_SKY=center\|anticenter\|nebula1`…`nebula4\|sun` | look at the sky in that direction, or towards the Sun |
| `FLIPBURN_NEBULA=<1…7>[,share]` | the ship inside that invented cloud (`mission::space::nebula`), this share of its radius (0.3) off the middle |
| `FLIPBURN_EFFECTS=off\|low\|high` | the setting Effects for this picture |
| `FLIPBURN_WITHOUT=ship,guns,jets,station,text,rings` | hide ship, only its guns, plumes and puffs, stations, text and/or the docking rings |
| `FLIPBURN_SHIP=swift\|kestrel\|heron\|albatross` | fly this ship (also without picture mode); an unknown name is an error |
| `FLIPBURN_ARRAYS=<0…1>`, `FLIPBURN_ARRAY_TURN=<deg>` | draw the solar arrays at this fold share whatever the flight says (turned to the Sun once fully out, or by the given degrees) |
| `FLIPBURN_WINDOW=WxH` | window size (also for scripted runs) |
| `FLIPBURN_LOAD=0`…`5` | start from the save in that place (also for scripted runs); its view, such as the hatch camera, replaces the camera variables |

### Map, menu, help, flight state

| Variable | Meaning |
|---|---|
| `FLIPBURN_VIEW=map` | the map |
| `FLIPBURN_MAP_FOCUS`, `FLIPBURN_MAP_SELECT` | focused / clicked object: a body name, `ship`, `harbor`, `depot` or `traffic0`…`traffic11` (another ship) |
| `FLIPBURN_MAP_DISTANCE` (m), `FLIPBURN_MAP_PITCH`, `FLIPBURN_MAP_YAW` (degrees) | map camera |
| `FLIPBURN_SWARM=<s>` | a practice alarm after `FLIPBURN_ADVANCE` (give that: not beside a station), flown this many seconds and then paused |
| `FLIPBURN_SWARM_HAND=1` | automatic defence off, most urgent rock chosen, fire held |
| `FLIPBURN_SWARM_RUN=1` | do not pause afterwards, so that a measurement runs with the swarm moving |
| `FLIPBURN_SWARM_QUIET=1` / `_HIT=<s>` / `_WRECK=1` | nothing fires / stop that long after the first hit / new alarms until the ship is destroyed |
| `FLIPBURN_SWARM_VIEW=<deg>` | camera looks past the ship at the chosen or most urgent rock, turned aside this much |
| `FLIPBURN_HELP=1`…`7` | help open on that tab (4 is Docking, 5 Defence outside the learning mode) |
| `FLIPBURN_MENU=main\|save\|load\|settings\|restart\|ships` | pause menu open (`ships`: the choice of ship) |
| `FLIPBURN_PERF=1` | performance display |
| `FLIPBURN_THROTTLE=0`…`1` | manual thrust (otherwise the autopilot flies) |
| `FLIPBURN_JET=<s>` | moment in the flow of the engine jets and the tractor beam (0), for a film from many pictures |
| `FLIPBURN_THRUSTERS=x,y,z,rx,ry,rz` | thrusters for push and turn, −1 to 1 each |
| `FLIPBURN_AIM=5`…`9` | switch on a pointing aid |
| `FLIPBURN_ORBIT=1` | orbit autopilot |
| `FLIPBURN_ADVANCE=<s>`, `FLIPBURN_CUTOFF=<s>` | fly this long before the picture; cut thrust after this long |
| `FLIPBURN_EXPLOSION=<s>` | the explosion this many seconds after contact |
| `FLIPBURN_MEASURE=<frames>` | also measure frame times without VSync, then exit |
| `FLIPBURN_WARP=<s>` and more | the warp mode (feature and argument `warp`), see [Warp gates](../physics/warp.md) |

A save in docking mode shows the camera that hangs on the ship;
`FLIPBURN_AZIMUTH`, `FLIPBURN_ELEVATION` and `FLIPBURN_DISTANCE` only move the
free camera.

For pictures of the ship, always set `FLIPBURN_THROTTLE`; otherwise the autopilot
turns the ship between runs and pictures cannot be compared.

### The pictures of the ships

The choice of ship shows `crates/game/assets/portraits/<ship>.png`, 640×360,
taken like this and halved (the distance is 37, 92, 112 and 165 m for Swift,
Kestrel, Heron and Albatross):

```sh
FLIPBURN_SCREENSHOT=$PWD/swift.png FLIPBURN_SHIP=swift FLIPBURN_ADVANCE=3000 \
  FLIPBURN_DISTANCE=37 FLIPBURN_WINDOW=1280x720 FLIPBURN_ARRAYS=1 \
  FLIPBURN_WITHOUT=text,jets,station FLIPBURN_AZIMUTH=-35 FLIPBURN_ELEVATION=22 \
  FLIPBURN_EFFECTS=off \
  cargo run --release -p game
sips -z 360 640 swift.png --out crates/game/assets/portraits/swift.png
```

### Learning mode

| Variable | Meaning |
|---|---|
| `FLIPBURN_OUTAGE=1` / `0` | the story (like the argument `outage`) / free flight (like `free`). Without either, picture and measuring runs are free and scripted runs play the story |
| `FLIPBURN_PROGRAMS=<folder>` | program folder |
| `FLIPBURN_CHAPTER=<n>` | unlock chapter n without saving that |
| `FLIPBURN_SEQUENCE=A:2,H:6,5:6` | key and seconds of flight, one after another (pictures only); `drill:20` starts a practice of chapter 6, `exercise:80` the exercise of chapter 7 |
| `FLIPBURN_HINTS=<n>` | reveal hints |
| `FLIPBURN_TERMINAL=1\|selection\|conflict\|template` | terminal open (with its own `FLIPBURN_PROGRAMS`) |
| `FLIPBURN_QUESTION="text"` | ask the board computer; `need`, `error`, `trick` press buttons, `type:text` leaves text in the line |

### Folders and language (also outside picture mode)

| Variable | Meaning |
|---|---|
| `FLIPBURN_SAVES=<folder>` | saved games |
| `FLIPBURN_SETTINGS=<file>` | settings file |
| `FLIPBURN_LANGUAGE=de\|en` | language at start; saved only if you change it yourself |

### Tests

| Variable | Meaning |
|---|---|
| `FLIPBURN_OLD_PROGRAMS=<folder>` | also try the conversion of old player files on a copy of this folder (`bord`, `tests/migration.rs`) |
| `FLIPBURN_SCAN=quick\|low`, `FLIPBURN_SCAN_RADII=<km,…>` | shorten the ignored test `parking_orbit_scan` (`mission::leg`) or choose its radii |

## Scripted runs

`FLIPBURN_PLAY` plays input into the running game, with the real clock and
all systems, and takes pictures. Without a window (see above) only the pictures
are drawn, not what lies between them:

```sh
mkdir -p tmp/pictures
FLIPBURN_PLAY="Escape;picture:menu;ArrowDown;Enter;wait:2;quit" \
FLIPBURN_PLAY_PICTURES=tmp/pictures \
FLIPBURN_PROGRAMS=tmp/programs FLIPBURN_SAVES=tmp/saves \
FLIPBURN_SETTINGS=tmp/settings.json \
  cargo run --release -p game
```

Saved games are not loaded by themselves. To start from a state, save once in a
run, replace `flight` in the file with one made by `Voyage::to_json`, and load it
with `FLIPBURN_LOAD`.

Always point the three folder variables somewhere else, so that a run never
touches your own files.

Such a run never opens the sound device. `FLIPBURN_SOUND_FILE=<file.wav>`
writes what would have been heard into a file, as long as the run took.

Steps are separated by `;`:

| Step | Effect |
|---|---|
| `Escape`, `Enter`, `ArrowDown`, `KeyA`, `Period`, … | press a key (Bevy `KeyCode` name); `KeyA:1.5` holds it, `Super+KeyS` adds Cmd |
| `text:…` | type text (`\n` new line, `\s` a semicolon) |
| `click:x,y` | click at logical pixels |
| `drag:x0,y0,x1,y1` | drag |
| `wheel:n` | mouse wheel |
| `wait:s` | wait |
| `picture:name` | save `name.png` |
| `close` / `quit` | close the window / exit |

The source of truth is the module documentation of `crates/game/src/play.rs`,
`screenshot.rs` and `scenario.rs`.
