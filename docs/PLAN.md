# Plan for v0.3.0

Goal: fix what breaks the illusion, and nothing else. No new species, object or system. Six
defects seen in the v0.2.0 images, taken in order, each judged by a blind comparison between the
old image and the new one.

This file is the place to resume from. What was tried, measured and missed is in `JOURNAL.md`.

## Judging

- Twelve frozen views (`onekm views`), six of them the worst of the last v0.2.0 series.
- One element alone, in the sun and in the shade: `onekm studio <element>`.
- Blind A/B: old and new side by side in random order. A fix stays when the new version wins at
  least 80 % of the views it concerns. Three approaches at most, then the block is written down.
- Absolute scores only mean something next to real photographs: ten free photographs are mixed
  into every series. They live outside the repository.

## Steps

- [x] 0. World and trees cached on disk, `studio`, `views`, critic calibrated on photographs
- [ ] 1. Dry stone walls
- [ ] 2. Light in the shade
- [ ] 3. Outline of the trees
- [ ] 4. Trunks and stands
- [ ] 5. Water and limestone
- [ ] 6. Leaves and moss up close
- [ ] 7. The loop: silent stretches, doubles among trees, surroundings of the hamlet
- [ ] 8. Final validation on frozen code, version 0.3.0

## Acceptance

- [ ] 40 new probes on 3 seeds, scored with 10 photographs mixed in
- [ ] Mean gap to the photographs of 1 point or less, no probe under 5.5
- [ ] v0.3.0 preferred to v0.2.0 on 10 of the 12 frozen views, blind
- [ ] South of France recognised on 7 wide views out of 10
- [ ] 2 km loop: no reused tree spotted, no stretch over 70 m without a find
- [ ] `low` at 15 fps or more in 1080p on an HD 520, tests green, local tag v0.3.0
