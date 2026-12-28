# Plan

Goal: one square kilometre of European mountain valley, generated from a seed,
with no external asset, that still holds up with the camera 20 cm above the ground.

## Shape of the solution

1. **Global plan, CPU, once per seed.** 5 km macro terrain (stream-power erosion),
   a 1 km window chosen on its trunk river, 1 m heightfield (strata, droplet and
   thermal erosion), river, village, paths, parcels, buildings, trees.
2. **Placement data** is the contract between CPU and GPU: height and surface maps,
   "part" instances (stones, tiles, beams, furniture), tree instances. It is hashed
   with BLAKE3 to prove determinism.
3. **Fine detail, GPU, on demand.** Ground cover is scattered by compute shaders
   around the camera. Materials are functions of position evaluated per pixel, with
   octaves faded by pixel footprint, so there is no texture resolution to run out of.
4. **Renderer.** Thin G-buffer, AO, one material and lighting resolve, water, TAA.

## Steps

| # | Step | Done when |
|---|------|-----------|
| 1 | Skeleton, `shot`, `probe`, `bench`, CI | captures come out without a window |
| 2 | Relief and river | aerial view reads as a real valley |
| 3 | Vertical slice, 20 m x 20 m | detail holds from 100 m to 1 cm |
| 4 | Materials | rock, soil, wood, stone, tile, metal with wear and moisture |
| 5 | Vegetation | grown trees, grass, flowers, litter, wind |
| 6 | Human plan | village, paths, parcels, bridges, walls |
| 7 | Buildings | grammar, roofs, furnished interiors |
| 8 | Water, atmosphere, day/night, weather | |
| 9 | Small detail, wildlife, sound | |
| 10 | Optimisation, `probe` hunt | |
| 11 | README, architecture, release | |

Each step ends with captures that were looked at, three defects written in
`JOURNAL.md`, and fixes for them.
