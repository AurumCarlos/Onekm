# onekm

One square kilometre of European mountain valley, generated from a seed, meant to hold up
from the air down to 20 cm above the ground. There is no external asset: no model, texture,
scan or sound file. Everything comes from the code.

![Village](docs/images/village.jpg)

| | |
|---|---|
| ![Valley](docs/images/valley.jpg) | ![Street](docs/images/street.jpg) |
| ![Mill](docs/images/mill.jpg) | ![House](docs/images/interior.jpg) |
| ![Forest](docs/images/forest.jpg) | ![Meadow at 20 cm](docs/images/meadow.jpg) |
| ![Morning mist](docs/images/valley_dawn.jpg) | ![Night](docs/images/village_night.jpg) |

Twenty random spots with the camera 20 cm above the ground (`onekm probe --draw 1`):

![Probe](docs/images/probe.jpg)

Seeds 1, 2 and 3:

![Seeds](docs/images/seeds.jpg)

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
onekm shot --seed 1 --cam mill --out mill.png          # one capture, no window
onekm shot --cam village@22,street@15@1 --out shots    # name@hour@rain
onekm probe --count 20                                 # random spots at 20 cm
onekm descent                                          # 600 m to 20 cm, looks for popping
onekm bench --quality low                              # fps, 1 % low, GPU memory
onekm hash --seed 1                                    # hash of all placement data
onekm cams                                             # the 17 fixed cameras
```

Presets: `low`, `medium`, `high`, `ultra`. The default is `high` on a discrete GPU and `low` otherwise.

## Measured performance

Everything below was measured on one machine: **Intel HD Graphics 520** (integrated, 2015),
7.6 GB of RAM, Mesa 26.3.3, Arch Linux. `onekm bench`, 20 s flight.

| Preset | Output | Average | 1 % low | GPU memory |
|---|---|---|---|---|
| low | 1280x720 | 23.1 fps | 13.7 fps | 291 MB |
| low | 1920x1080 | 15.9 fps | 10.7 fps | 311 MB |
| high | 1920x1080 | 2.7 fps | 1.8 fps | 516 MB |

First frame 8.5 to 8.9 s after launch, and 17.9 s at worst when the driver had to compile
every shader again.

| Budget | Status |
|---|---|
| 60 fps at 1080p, RTX 4070 Laptop | **not measured**, no such GPU was available |
| 60 fps at 1440p, RX 9070 XT | **not measured**, no such GPU was available |
| less than 6 GB of GPU memory | met at 1080p high: 516 MB |
| first launch under 60 s | met on the machine above |

## Determinism

`onekm hash` run twice per seed:

| Seed | Hash |
|---|---|
| 1 | `6f8847c8deb04af18a88aac2f54d0e31` |
| 2 | `f08346b7df376bc095102e72b2cd60e1` |
| 3 | `2168fb96c1e23560b1450a7216fae184` |

A test also compares a run on two threads with a run on all of them. Equality between
different processors or systems has not been checked.

## Known limits

Not run on Windows. Rock seen from a few centimetres is the weakest close view. There is a
single fern shape and five shapes per tree species. The full list is at the end of
[docs/JOURNAL.md](docs/JOURNAL.md).

More: [plan](docs/PLAN.md), [architecture](docs/ARCHITECTURE.md), [decisions](docs/DECISIONS.md).

MIT licence.
