# Plan for v0.4.0

Goal: what lies less than 5 m from the camera, and a list of anomalies. No new content, no new
system. This file is the place to resume from. What was tried, measured and missed is in
`JOURNAL.md`.

## Judging

- Two series of random probes, never mixed: `eye` (1.65 m, near the horizontal) and `ground` (35 cm).
- Twenty hidden positions (`docs/hidden_places.txt`), rendered once, on frozen code.
- `studio` for one element, `views` for the twelve frozen views, then blind A/B with three critics
  and a majority vote. A fix stays at 80 % of the views it concerns; three approaches at most.
- Ten photographs are mixed into every scored series. They live outside the repository.

## Steps

- [x] 0. Two series, foliage fades near the lens, hidden places, reference scores
- [x] 1. Anomalies, and a board of every model
- [x] 2. Relief
- [x] 3. Litter
- [x] 4. Plants near the eye
- [x] 5. Feet of trunks, dead wood, moss
- [ ] 6. The loop, measured by what is seen: done, but the reviewer does not confirm it
- [x] 7. Final validation on frozen code, version 0.4.0: verdict at the end of `JOURNAL.md`
