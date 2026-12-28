# Plan for v0.2.0

Goal: walking through this square kilometre should feel like walking through a real
forest of the western Aveyron, where the crystalline Ségala meets the limestone causse,
in early October after a few days of rain. All the effort goes outdoors; interiors stay
as they were in v0.1.0. Still no external asset: everything comes from code and a seed.

This file is the place to resume from. `[x]` steps are committed.

## Shape of the solution

1. **Site first.** Geology (schist, gneiss, limestone), soil depth and acidity, water,
   exposure are maps. Every species, stone and path reads them; nothing is placed by a
   habitat name.
2. **History next.** The forest is the result of 150 simulated years: competition for
   light, coppicing, grazing, abandonment, storms, regrowth. Position, size, lean and
   crown of a tree come out of it.
3. **Paths by use.** Someone goes from one place to another, for some time, with some
   load. Width, wear, mud, leaves and verges follow.
4. **Detail around the eye.** Trees near the camera are grown one by one, plants and
   litter are sown by compute shaders, materials are functions of position.
5. **Two judges.** `still` renders off screen at full quality, in tiles, and decides on
   detail. `low` in real time has to hold 15 fps in 1080p on an Intel HD 520.

## Steps

- [x] 1. Reference: `still`, 12 new cameras, captures before the work
- [x] 2. Terrain: geology, soils, moisture, springs, exposure, habitats
- [x] 3. Light under the canopy: sky light through the crowns, transmission, sun flecks,
      morning mist, wet ground
- [x] 4. Pilot plot: 40 m x 40 m of chestnut wood with a sunken lane, a rill, a dry
      stone wall and a fallen tree, taken to the final level
- [x] 5. Forest history, 150 years
- [x] 6. Trees: growth, bark, crowns, roots, autumn leaves, hollows, ivy, coppice
- [x] 7. Paths: whole network and the 2 km loop
- [x] 8. Floor and undergrowth: litter, plants, mosses, fungi, dead wood, rocks
- [x] 9. Water: river, rills, banks, current, wet pebbles, floating leaves
- [x] 10. Countryside: meadows, hedges, walls, orchards, hamlet, small heritage
- [x] 11. Life: animals, tracks, wind, falling leaves, sounds by place
- [x] 12. Defect hunt, docs, tests, README before/after, local tag v0.2.0

## Targets, counted by `onekm stats`

| Domain | Target |
|---|---|
| Trees | 18 species, one shape per near tree, from seedling to hollow veteran and snag |
| Low plants | 50 species, 5 of them ferns, several stages |
| Fungi, mosses, lichens | 25 species |
| Soils and litters | 20 types with continuous transitions |
| Rocks | schist, gneiss, limestone, river pebbles, scree |
| Outdoor objects | 100 parametric types with wear |
| Materials | sharp at 0.5 mm with the camera at 20 cm |

## Acceptance

- [ ] Targets above reached and counted by `onekm stats`: every counted row is met; sharpness at
      0.5 mm is not counted, and reviewers still find bark blurred up close
- [x] At least 6 km of paths, all leading somewhere (animal runs and the abandoned
      lane excepted)
- [ ] 2 km loop, one image every 10 m: no repetition spotted, a find every 50 m or so:
      some trees suspected to be the same model, two stretches of about 120 m without a find
- [ ] 40 new probes on 3 seeds: mean of 8 or more, none under 6: 6.43, lowest 4.0
- [ ] Out of 10 wide views the critic recognises southern France in autumn 7 times: 6
- [x] `low` at 15 fps or more in 1080p on the HD 520: 16.2 and 16.5, drawn at 787x442 and scaled up
- [x] Last probes and last bench run after the last change

## Quality loop

After each visual step: `still` of the fixed cameras plus 10 new random positions, 7 of
them in the forest, given to a reviewer that knows neither the code nor the intent. It
scores each image out of 10, guesses region and season, and names the three things that
look computer generated. Fix the cause in the generator, never one position. Repeat
while the mean is under 8 or one image under 6; after three passes without progress,
write the obstacle down and move on. Scores go to `JOURNAL.md` as given.

## Resuming

`JOURNAL.md` says what was done, what was seen, and what is known to be wrong.
`ARCHITECTURE.md` describes the code as it is. Nothing is pushed: commits stay local.
