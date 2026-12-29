# Architecture

```
seed ─ terrain.rs ─ plan.rs ─ ways.rs ─ build.rs ─ history.rs ─ world.rs ──► gfx.rs ─ image
       relief       hamlet    paths     parts      150 years    rocks, hash  │
       geology      lots      by use    lamps      of forest    beasts       ├ cull.wgsl     parts
       soils        parcels             things.rs  trees.rs     places       ├ scatter.wgsl  ground cover
       water                            129 kinds  one by one                └ passes below
```

## CPU: one world per seed

| File | Role |
|---|---|
| `terrain.rs` | stream-power erosion, a 1 km window on the trunk river, strata, streams and springs; maps of rock (schist, gneiss, limestone), soil depth, moisture, warmth, scree and alluvium |
| `plan.rs` | site of the hamlet, lots, parcels, walls, hedges, orchards, mill, ruin |
| `ways.rs` | who goes where: road, track, sunken lane, trail, lost lane, game runs, the 2 km loop, fords and bridges, and the ground around each |
| `build.rs`, `things.rs` | grammar of the buildings; outdoor objects with wear, and where each one belongs |
| `masonry.rs` | dry stone walls packed stone by stone: the lowest gap is filled first |
| `cliff.rs` | limestone faces, bed by bed along contour lines, broken at the joints, with what fell at the foot |
| `flora.rs` | the 21 woody species: soil, exposure, light, speed, shape, bark, leaf |
| `history.rs` | 150 years in steps: seed, growth, competition for light, coppicing, grazing, abandonment, storms. Its end state is the list of trees |
| `trees.rs` | grows one tree from its history by space colonisation; also the library that stands in from afar |
| `undergrowth.rs` | templates of low plants, fungi and debris, with stages and the conditions they accept |
| `beasts.rs` | animals and where they stand |
| `world.rs` | puts it together: canopy and litter maps, boulders, dead wood, collision, BLAKE3 hash of all placement data |
| `views.rs`, `capture.rs` | cameras found in the world, stills, probes, walks along the loop |
| `cache.rs` | worlds and grown trees on disk, keyed by seed and a hash of the generator's sources |
| `studio.rs`, `trace.rs` | one element on plain ground; a path tracer of simple shapes, as a reference for the light |
| `stats.rs` | what `onekm stats` counts |
| `seen.rs` | what a camera sees, object by object, read back from the identifiers of its image |
| `atmosphere.rs`, `audio.rs` | sky and sun for the hour; sounds synthesised from the listener's surroundings |

Every random draw comes from `util::Rng::new(seed, stream)` or from a hash of integer
coordinates. Parallel loops write to their own slot, so the result does not depend on
the number of threads; a test checks it.

## Detail by scale

| Scale | Source |
|---|---|
| 1 km to 100 m | heightfield and far relief |
| 100 m to 1 m | trees, buildings, walls, boulders: decided on the CPU; the nearest trees are grown one by one, the others borrow a library tree, then a card |
| 1 m to 10 cm | parts: stones, tiles, planks, tools, furniture; branches |
| 10 cm to 1 cm | leaves; grass, ferns, fungi, litter and pebbles sown on the GPU around the camera, each where soil, light, water and host tree suit it |
| 1 cm to 1 mm | materials evaluated per pixel: grain, lichen, cracks, veins, drops |

## GPU: one frame

1. **Cull and scatter** (compute): parts are culled and given a level of detail for the camera
   and each cascade. Ground cover is sown in rings on a world-locked grid.
2. **Shadows**: up to four cascades, the wide ones redrawn in turn.
3. **G-buffer**: normal, four auxiliary values, 32-bit id, reverse-Z depth. All positions are
   relative to the camera.
4. **Ambient occlusion** at half resolution.
5. **Resolve**: rebuilds position from depth, evaluates the material for the id, then sun, sky,
   lamps, contact shadows and fog. Three pipeline variants keep each shader small.
6. **Water**: refraction, reflection traced on screen with the sky as fallback, foam, rain.
7. **Exposure, temporal filter, glow, tone mapping** (AgX), overlay.

A material receives `fp`, the size of the pixel on the surface. `vis(f, fp)` fades an octave of
frequency `f` before it can alias. This is what keeps close views sharp and far views calm.

## Stills

The `still` preset draws off screen, in tiles so that no single submission runs into the
driver's timeout, and averages jittered frames instead of filtering in time. Trees near the
camera are all grown one by one, shading is evaluated below the pixel size, and the light under
the crowns is integrated with more steps. It is slow on purpose and is the reference for detail.

In the shade, a still adds up three things: one direction of the sky per frame, with its own
shadow map and short screen traces for what lies close; light sent back by nearby surfaces,
gathered by rays that walk the depth buffer and read the frames before; and the glow of the
crowns. `studio clay` renders the same scene with the engine and with the path tracer. Real-time
presets keep the cheaper horizon occlusion.

## Fallen leaves

`shaders/litter.wgsl` fills space with cubes that hold leaves at fixed points; the ground cuts
through them, and a leaf close to it is laid flat on it. The scatter pass raises the nearest ones as
geometry, `resolve.wgsl` paints the others: the same leaves at the same places. Nothing is measured
on the map, so a slope stretches nothing. How much litter a place holds comes from the CPU: crowns
drop it (`world::shade`), slopes beyond 31 to 42 degrees lose it (`world::slide`).

## The lens

No camera stands inside a plant. Leaves, blades, low plants and twigs under 3 cm go leaf by leaf between 48
and 38 cm from the lens, in the game as in stills (`shaders/lens.wgsl`).

G-buffer values are 16-bit floats. Where that is too coarse (place along a stem), whole units
travel in one channel and the remainder in another.

## Tools

`studio <element>` renders one wall, tree, trunk, cliff or stream in the sun and in the shade.
`views` renders the twelve frozen views used to compare versions.
`studio plants` lays out every low plant, fungus and scrap; `studio slope:<degrees>` shows the same
square metre of litter at any angle. `loop` walks the two kilometres and measures which finds are
really seen. `still --what` names what a camera sees. `still --walk 10` follows the loop, `still --random 10 --draw N` picks new places, `still
--thing beasts` makes portraits, `stats` counts, `map` draws the plan. `shot`, `probe`, `descent` and `bench` draw without a window. `ONEKM_SHADERS=shaders` reads the
shaders from disk, so they can be edited without a rebuild. `ONEKM_VALIDATE=1` turns wgpu's
shader checks back on and prints errors.
