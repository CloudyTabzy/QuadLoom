# 0.4.9 through the add-on, against QRemeshify 1.5.0

Run 2026-11-28: `dist/releases/quadloom-0.4.9.zip` (production) through the add-on on all 70 models at the add-on's default settings (Layout Attempts 4, Symmetry's Auto Detect on). Two Blender processes at once. The oracle numbers are the 2026-10-21 baseline; the 0.4.8 column is `../20261128-q048-default/`, at the same settings.

```
python benchmark/run_benchmark.py --tool quadloom --zip dist/releases/quadloom-0.4.9.zip --run-id 20261128-q049-default --jobs 2
python benchmark/report.py 20261128-q049-default --tool quadloom
python benchmark/compare_quads.py 20261128-q049-default 20261021-oracle-baseline
```

## Result

**69 of 70 completed.** ABeautifulGame (1.5 million triangles) was refused by the add-on's memory check before it started, twice: about 4 GB of the machine's 16 were free during the run, and the add-on refuses a mesh whose estimate is over half of what is free. It has no mirror plane, so 0.4.9 remeshes it exactly as 0.4.8 did, which completed it. Over the 60 models QuadLoom and the oracle both finished:

| Metric | QuadLoom 0.4.9 | Oracle | Better on | 0.4.8 was better on |
|---|---|---|---|---|
| Scaled Jacobian, mean | 0.960 | 0.922 | 55 of 60 | 55 |
| Scaled Jacobian, 5th percentile | 0.820 | 0.650 | 54 of 60 | 54 |
| Irregular vertices | 120 | 248 | 49 of 60 | 48 |
| Mean distance, % of the diagonal | 0.0191 | 0.0367 | 55 of 60 | 55 |
| Hausdorff, % of the diagonal | 0.302 | 0.491 | 47 of 60 | 46 |
| Tool time, s | 2.9 | 13.0 | 59 of 60 | 60 |

- Further than 1% from the input: 1 result, `common3d/suzanne` at 1.43% (a stray triangle of the input lying in the mirror plane, decision 0030), as in 0.4.8.
- With an inverted or degenerate quad: 36 (0.4.8: 37; the oracle: 52).

## Against 0.4.8, model by model

One run each.

- **The 32 models Auto Detect mirrors:**
  - **Worst distance from the input on the seam:** better by at least 0.005 points on 19 and worse on 2 (median 0.162% to 0.106% of the diagonal). The ogre 0.71% to 0.32%, the teapot 0.49% to 0.22%, `thingi10k/756803` 0.37% to 0.07%, spot 0.41% to 0.18%, SheenChair 0.33% to 0.17%, WaterBottle 0.35% to 0.15%, `thingi10k/472206` 0.32% to 0.09%. Worse: `thingi10k/75117` 0.04% to 0.10%.
  - **Mean scaled Jacobian** better on 28 and worse on 4, its 5th percentile 20 and 6, Hausdorff 14 and 3 (15 the same: their farthest point is away from the seam), mean distance 24 and 7.
  - 93 s for the 32 in both versions; 1.1% fewer quads.
- **The 37 others**: the same results to the last digit. Their time read 422 s and 460 s: the machine was busier during this run.
