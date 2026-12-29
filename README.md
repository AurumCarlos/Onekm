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
| ![Valley](docs/images/valley.jpg) | ![Bridge on the loop](docs/images/bridge.jpg) |

The two-kilometre loop, one image every 90 m:

![Loop](docs/images/loop.jpg)

## Before and after

Left v0.1.0, right v0.2.0, same camera names and same `still` preset. The world was rebuilt, so
the places are not the same: each camera looks for a kind of place, such as an old wood.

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
onekm --size 960x540 views                             # the twelve frozen views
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
| `low` | 1920x1080 | 787x442 | 16.2 and 16.5 fps (two runs) | 9.4 and 9.8 fps | 365 MB |
| `high` | 1920x1080 | 1920x1080 | 0.8 fps | 0.5 fps | 647 MB |

`low` reaches its 15 fps only by drawing at 41 % of the width and height and scaling up. The
first frame comes 17 s after launch. A 1120x630 `still` of 8 frames takes 40 s to 2 min and up to about
1 GB of GPU memory.

`ultra` is meant for a large discrete GPU and is **not measured**: none was available.

## How good is it

Reviewers who knew neither the code nor the intent scored images on a scale where 8 is a
current open world at its best settings.

- 40 new random places on three seeds: **mean 6.4, lowest 4.0**, nine images under 6. The goal
  was a mean of 8 and none under 6, so it is not reached.
- Ten wide views: six recognised as southern France in autumn, one as France, three taken for
  the Appalachians because no building shows. The goal was seven.
- The loop: no scene copied, but some trees look like the same model, and two stretches of
  about 120 m have nothing new to find.

All forty, with their scores:

![The 40 probes](docs/images/probes.jpg)


All scores, bad images included, are in [docs/JOURNAL.md](docs/JOURNAL.md).

## Determinism

`onekm hash` run twice per seed:

| Seed | Hash |
|---|---|
| 1 | `9834ea81e8628dd2cb0784b4153b0d4f` |
| 2 | `934b0de8614b56eaf4a84cd1039d1168` |
| 3 | `1a253964785560cecf46f0db3e9e7d5b` |

A test also compares a run on two threads with a run on all of them. Equality between
different processors or systems has not been checked.

## Known limits

Close to the lens, leaves are stiff and too large, bark is blurred and moss looks painted on.
Shaded woods lack contact shadows. Narrow trees read as columns of leaves. Limestone cliffs are
the weakest scenery. Cows and sheep are simpler than the plants around them. Not run
on Windows.

More: [plan](docs/PLAN.md), [architecture](docs/ARCHITECTURE.md), [decisions](docs/DECISIONS.md).

MIT licence.
