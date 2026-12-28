# Architecture

```
seed ─ terrain.rs ─ plan.rs ─ build.rs ─ world.rs ──────────────► gfx.rs ─ image
       relief       paths     parts      trees, rocks, hash       │
       erosion      lots      lamps      groups, places           ├ cull.wgsl     parts
       rivers       parcels   solids                              ├ scatter.wgsl  ground cover
                                                                  └ passes below
```

## CPU: one world per seed

| File | Role |
|---|---|
| `terrain.rs` | 5 km of stream-power erosion, a 1 km window on the trunk river, strata, droplet and thermal erosion, streams, moisture, far relief out to 11 km |
| `plan.rs` | village site (flat, near water), least-slope paths between real places, bridges where they cross the river, lots, parcels, walls, hedges, orchard, mill, ruin |
| `build.rs` | grammar that turns lots into stones, beams, tiles, doors, nails, furniture; also bridges, dry walls, fences, the church, the mill and the ruin |
| `trees.rs` | space-colonisation skeletons for 9 species, several variants each, with wood meshes and leaves in random order |
| `world.rs` | trees by habitat, boulders, dead wood, canopy shade, cameras, collision, and the BLAKE3 hash of all placement data |
| `atmosphere.rs` | sky and sun colours for the hour |
| `audio.rs` | sample-by-sample synthesis from the listener's surroundings |

Every random draw comes from `util::Rng::new(seed, stream)` or from a hash of integer
coordinates. Parallel loops write to their own slot, so the result does not depend on
the number of threads; a test checks it.

## Detail by scale

| Scale | Source |
|---|---|
| 1 km to 100 m | heightfield and far relief |
| 100 m to 1 m | trees, buildings, walls, boulders: instances decided on the CPU |
| 1 m to 10 cm | parts: stones, tiles, planks, tools, furniture; branches |
| 10 cm to 1 cm | leaves; grass, flowers, litter and pebbles sown on the GPU around the camera |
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

## Tools

`shot`, `probe`, `descent` and `bench` draw without a window. `ONEKM_SHADERS=shaders` reads the
shaders from disk, so they can be edited without a rebuild. `ONEKM_VALIDATE=1` turns wgpu's
shader checks back on and prints errors.
