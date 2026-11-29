# 0.5.0 through the add-on, against QRemeshify 1.5.0

Run 2026-11-28: `dist/releases/quadloom-0.5.0.zip` (production) through the add-on on all 70 models at the add-on's default settings (Density mode, Layout Attempts 4, Symmetry's Auto Detect on). Two Blender processes at once. The oracle numbers are the 2026-10-21 baseline; the 0.4.9 column is `../20261128-q049-default/`, at the same settings.

```
python benchmark/run_benchmark.py --tool quadloom --zip dist/releases/quadloom-0.5.0.zip --run-id 20261128-q050-default --jobs 2
python benchmark/report.py 20261128-q050-default --tool quadloom
python benchmark/compare_quads.py 20261128-q050-default 20261021-oracle-baseline
```

What changed for this run since 0.4.9 is the relaxer's repair (0.4.10, decision 0031). The result in the scene (0.4.11) and coarse Target Quads (0.5.0) do not change Density-mode quads.

## Result

**70 of 70 completed** (the oracle: 60). Over the 60 models both finished:

| Metric | QuadLoom 0.5.0 | Oracle | Better on | 0.4.9 was better on |
|---|---|---|---|---|
| Scaled Jacobian, mean | 0.961 | 0.922 | 55 of 60 | 55 |
| Scaled Jacobian, 5th percentile | 0.822 | 0.650 | 54 of 60 | 54 |
| Irregular vertices | 120 | 248 | 49 of 60 | 49 |
| Mean distance, % of the diagonal | 0.0190 | 0.0367 | 55 of 60 | 55 |
| Hausdorff, % of the diagonal | 0.302 | 0.491 | 48 of 60 | 47 |
| Tool time, s | 2.9 | 13.0 | 60 of 60 | 59 |

- Further than 1% from the input: 1 result, `common3d/suzanne` at 1.43% (a stray triangle of the input lying in its mirror plane), as in 0.4.9.
- With a quad at 0 or under (the report's "inverted or degenerate"): 38 (0.4.9: 36 of the 69 it finished; the oracle: 52).

## Against 0.4.9, model by model

One run each, over the 69 models both finished (0.4.9 lost ABeautifulGame to the add-on's memory check).

- **Reflex quads** (worst corner under −0.02): 1,129 to 535; results with one 26 to 25. **All quads at 0 or under**: 3,120 to 2,600: the straight-cornered ones (−0.02 to 0, about 2,000 in both runs) sit at the edge of the count and come and go with the run, so the paired command-line runs of decision 0031 are the measure (2,220 and 2,423 to 1,026 and 1,138).
- **Mean scaled Jacobian** better on 32 and worse on 19, its 5th percentile 26 and 17; mean distance 27 and 23; Hausdorff better on 5, worse on 15 and the same on 49 (median 0.297% to 0.299%). The paired runs had the largest distance within chance (3 better, 1 worse).
- 554 s to 433 s for the 69 (the machine was less busy than during 0.4.9's run); 0.2% fewer quads.
