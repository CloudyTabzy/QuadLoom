# 0.4.8 through the add-on, against QRemeshify 1.5.0

Run 2026-11-28: `dist/releases/quadloom-0.4.8.zip` (production) through the add-on on all 70 models at the add-on's default settings: Layout Attempts 4 and, new in 0.4.8, **Symmetry's Auto Detect on**. Two Blender processes at once. The oracle numbers are the 2026-10-21 baseline; the 0.4.6 column is `../20261127-q046-default/`, which ran with Symmetry off.

```
python benchmark/run_benchmark.py --tool quadloom --zip dist/releases/quadloom-0.4.8.zip --run-id 20261128-q048-default --jobs 2
python benchmark/report.py 20261128-q048-default --tool quadloom
python benchmark/compare_quads.py 20261128-q048-default 20261021-oracle-baseline
```

Two things changed at once here, the count solver and the Symmetry default. The count solver alone is scored as pairs through the command line, Symmetry off, in decision 0029. This run shows what an add-on user gets.

## Result

**70 of 70 completed** (the oracle: 60). Over the 60 models both finished:

| Metric | QuadLoom 0.4.8 | Oracle | Better on | 0.4.6 was better on |
|---|---|---|---|---|
| Scaled Jacobian, mean | 0.960 | 0.922 | 55 of 60 | 53 |
| Scaled Jacobian, 5th percentile | 0.820 | 0.650 | 54 of 60 | 50 |
| Irregular vertices | 120 | 248 | 48 of 60 | 46 |
| Mean distance, % of the diagonal | 0.0191 | 0.0367 | 55 of 60 | 58 |
| Hausdorff, % of the diagonal | 0.309 | 0.491 | 46 of 60 | 52 |
| Tool time, s | 3.0 | 13.0 | 60 of 60 | 60 |

- Further than 1% from the input: 1 result, `common3d/suzanne` at 1.43% (0.4.6: 1.49%; the oracle: 10).
- With an inverted or degenerate quad: 37 (0.4.6: 41; the oracle: 52).
- Over 100,000 quads: 4 results (0.4.6: 3); ChronographWatch is the new one at 105,298. Quads over all 70 models: 1.90 million against 1.87 million.
- The Hausdorff count is the mirroring's cost (below): of the 29 mirrored models among the 60, 22 are closer than the oracle where 0.4.6 had 26; of the 31 others, 24 where 0.4.6 had 26.

## Time

**561 s for the 70 models, against 683 s in 0.4.6** (the add-on's own time, summed): 18% less. The median model takes 0.75 times what it did.

- **Mirrored models take half the time:** 200 s to 96 s over the 34 (the oloid 14 s to 3 s, SheenChair 19 s to 7 s, `thingi10k/756803` 44 s to 18 s).
- **The others:** 483 s to 466 s. ChronographWatch 80 s to 40 s and `thingi10k/271869` 29 s to 15 s, from the new solver; DragonAttenuation 15 s to 41 s, its count stage (decision 0029), and ABeautifulGame 38 s to 47 s.
- With two Blender processes at once a small model's time moves by a second or two with what runs beside it.

## Against 0.4.6, model by model

One run each. Auto Detect mirrored 34 models, the same 34 decision 0028 found symmetric (one plane on 25, two on 9, read from the results: a mirrored result matches its mirror image to a millionth of the diagonal).

| | Mirrored (34) | Whole (36) |
|---|---|---|
| Mean scaled Jacobian, better / worse | 24 / 10 (by more than 0.004: 19 / 6) | 21 / 14 (5 / 5) |
| Its 5th percentile | 22 / 12 (by more than 0.02: 15 / 6) | 20 / 15 (6 / 3) |
| Hausdorff | 13 / 19 | 14 / 13 |
| Mean distance | 11 / 23 | 24 / 11 |
| Median mean scaled Jacobian | 0.966 to 0.970 | 0.936 to 0.939 |
| Median Hausdorff, % of the diagonal | 0.284 to 0.305 | 0.335 to 0.310 |
| Quads | +1.9% | +1.5% |
| Time | 200 s to 96 s | 483 s to 466 s |

- **Mirrored:** better quads and half the time, for a little more distance from the input. The largest moves in Hausdorff: the ogre 0.29% to 0.75%, the teapot 0.25% to 0.49%, `thingi10k/1706457` 0.26% to 0.45%, the beetle 0.32% to 0.55%. As decision 0028 found: a face lying in the mirror plane is left out, and a fault on the side remeshed appears on both.
- **Whole:** within what one run's chance gives, mean distance a little better.

## What it does not show

A run's chance swing: these are single runs. Decision 0029's paired runs are the solver's measurement.
