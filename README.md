# onekm

One square kilometre of the western Aveyron, where the crystalline Ségala meets the limestone
causse, in early October after a few days of rain. The place is made up; it is generated from a
seed and meant to be walked through. There is no external asset: no model, texture, scan or
sound file. Everything comes from the code.

![Hamlet](docs/images/village.jpg)

| | |
|---|---|
| ![Sunken lane](docs/images/lane_sunken.jpg) | ![Trail](docs/images/lane_trail.jpg) |
| ![Old wood](docs/images/wood_old.jpg) | ![Wooded slope](docs/images/wood_slope.jpg) |
| ![Edge of a meadow](docs/images/meadow.jpg) | ![Bridge on the loop](docs/images/bridge.jpg) |

The two-kilometre loop, one image every 100 m:

![Loop](docs/images/loop.jpg)

## Before and after

The twelve frozen views, left v0.3.0, right v0.4.0, same cameras and same `still` preset. Three
blind critics prefer the new image on ten; `lane` and `terrace` were better before.

![Before and after](docs/images/before_after.jpg)

## What is in it

`onekm stats` counts what the generator knows and what a seed holds:

- 21 woody species. The forest is the result of 150 simulated years of competition for light,
  coppicing, grazing, abandonment and storms; near trees are grown one by one.
- 62 low plants (8 ferns), 27 fungi, mosses and lichens, 22 grounds and litters, 5 rocks.
- 129 kinds of outdoor objects, set down where someone would have left them.
- About 7 km of paths drawn by their use: road, track, sunken lane, waymarked trail, a lost
  lane, game runs, fords, stepping stones, footbridges and stone bridges.
- 13 animal poses, insects, falling leaves, and sounds synthesised for each place.

## Build and run

Rust 1.95 or later and a Vulkan driver. On Arch Linux: `rustup`, `alsa-lib` and the Vulkan
driver of your GPU.

```bash
cargo run --release
```

Without sound: `cargo run --release --no-default-features`.

| Key | Action |
|---|---|
| W A S D, mouse | move, look |
| Shift | faster |
| F | walk or fly |
| Space, C | up, down when flying |
| wheel | flying speed |
| T | day cycle |
| R | rain |
| H | hide the overlay |
| Esc | release the mouse, then quit |

## Commands

```bash
onekm --seed 2 --hour 18.5                             # window
onekm --quality still still --cam lane_sunken          # best quality, off screen
onekm --quality still still --random 10 --draw 3       # new random places
onekm --quality high still --walk 10                   # the loop, one image every 10 m
onekm --size 960x540 studio cliff,tree:oak:open        # one element, no valley
onekm --size 960x540 studio plants,slope:45            # every low plant; litter on a slope
onekm --size 960x540 views                             # the twelve frozen views
onekm loop                                             # which finds a walker really sees
onekm --quality still still --random 10 --series ground # probes at 35 cm, or eye at 1.65 m
onekm stats                                            # species, objects, paths, land use
onekm map                                              # plan of the kilometre
onekm shot --cam village@22,street@15@1 --out shots    # name@hour@rain, real-time quality
onekm --quality low bench                              # fps, 1 % low, GPU memory
onekm hash --seed 1                                    # hash of all placement data
onekm cams                                             # the fixed cameras
```

Presets: `low`, `medium`, `high`, `ultra` in real time, and `still` for captures. The default is
`high` on a discrete GPU and `low` otherwise.

## Measured performance

Everything below was measured on one machine: **Intel HD Graphics 520** (integrated, 2015),
Mesa 26.3.3, Arch Linux.

| Preset | Output | Rendered at | Average | 1 % low | GPU memory |
|---|---|---|---|---|---|
| `low` | 1920x1080 | 787x442 | 17.9 fps | 10.3 fps | 417 MB |
| `high` (v0.2.0, not measured again) | 1920x1080 | 1920x1080 | 0.8 fps | 0.5 fps | 647 MB |

`low` reaches its 15 fps only by drawing at 41 % of the width and height and scaling up. The
first frame comes 3 s after launch when the world is in the disk cache; a new seed first takes
about 16 s to generate. A 1120x630 `still` of 8 frames takes about 50 s and 1 GB of GPU memory.

`ultra` is meant for a large discrete GPU and is **not measured**: none was available.

## How good is it

The critics are AI agents that see only images under neutral names. Their absolute scores drift
from one series to the next, so real photographs of the region are mixed in.

- 40 new random places on three seeds, in two series. Eye level, 1.65 m: **mean 6.04, lowest 4.3**.
  Camera at 35 cm: **mean 4.70, lowest 2.8**. Ten photographs in the same series: **9.87**. All fifty were
  told apart. The goals were 7.0 and 6.0: both are missed.
- 20 places drawn before the work began and rendered only once it was over: v0.4.0 is preferred to
  v0.3.0 on **16 of 20**, by majority of three critics.
- Litter on slopes of 0 to 45 degrees: from the shape of the leaves, three critics guessed the angle
  5 times of 18, which is chance.
- The loop: `onekm loop` counts a visible find every 60, 61 and 45 m at most on seeds 1, 2 and 3. A
  reviewer who looked at 98 images of seed 1 does not confirm it: they saw nothing for about 100 m near
  1400 m and for 80 m near 1720 m. The goal, 70 m confirmed by a reviewer, is missed.

All forty, with their scores:

![The 40 probes](docs/images/probes.jpg)


All scores, bad images included, are in [docs/JOURNAL.md](docs/JOURNAL.md).

## Determinism

`onekm hash` run twice per seed:

| Seed | Hash |
|---|---|
| 1 | `4f170d3c768fcdb384e9b2f5853edb64` |
| 2 | `d7a7405f4667599047fe162591fa7569` |
| 3 | `a857d47b34ddeed30937dc43b868495d` |

A test also compares a run on two threads with a run on all of them, and a cached world with a
fresh one. Equality between
different processors or systems has not been checked.

## Known limits

Close to the ground the image still gives itself away: leaves are too flat and too much alike, litter
smears in places, mushrooms, berries and burrs look like toys, and burrs stretch down steep slopes. Bark is
blurred when a trunk stands against the lens, and only foliage fades there, not wood. Evergreen bushes are
egg-shaped. Cows and sheep are simpler than the plants around them. Not run on Windows.

More: [plan](docs/PLAN.md), [architecture](docs/ARCHITECTURE.md), [decisions](docs/DECISIONS.md).

MIT licence.
