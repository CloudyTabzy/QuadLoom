# 0030 — The seam is the middle of the model

2026-11-28. Version 0.4.9.

## The problem

Symmetry's rough edges came next, after decision 0029 made Auto Detect the add-on's default. Every symmetric model a user remeshes now goes through it. Through the add-on, 0.4.8's mirrored results were farther from their input than 0.4.6's whole ones: the largest distance worse on 19 of the 34 mirrored benchmark models, the ogre's 0.29% of its size to 0.75%.

## What was measured first

- **Distance by band from the plane** (34 models; 0.4.6 whole against 0.4.8 mirrored, through the add-on). On the seam itself the typical point was closer than before: seam vertices sit on the plane exactly. But the worst seam point was much farther on 11 models, and away from the seam the two were level. So: local defects at the seam.
- **Which way the distance runs.** From the result to the input it was 0.08% or less on the seams of all ten models looked at; from the input to the result it was up to 0.97%. The result never left the input's surface; it missed parts of it near the plane.
- **Three causes, each found in the code and confirmed on a model:**
  1. *Seam chains stopped at every bend.* `quad::curves` cuts a feature line into chains wherever it turns more than 45°, and a vertex never slides past a chain's end. On a crease that is right: a crease turning that sharply is a layout corner, with a quad vertex on it. A mirror plane cuts a symmetric surface along a geodesic, so the seam never turns within the surface and the layout puts no corner there, but it follows the model's profile, which turns sharply at a furrow, a brow, a lip, a snout. Quad vertices were trapped between stops with none on them. The ogre's seam had a vertex a tenth of a quad edge from the furrow's and then an edge 2.6 quad edges long straight across the brow; DamagedHelmet's longest seam edge was 6.7 quad edges beside one of 0.23.
  2. *Tips on the plane pulled nothing.* The relaxer's cover pull (decision 0023) brings quads out to tips the surface has and the quads left. Its reference points left out every vertex on a feature line, and the seam is one. The teapot's spout tip was 0.49% from the result, WaterBottle's cap 0.41%.
  3. *Seam vertices slid as a feature line's vertices do*: pulled by half their quads, spaced by their two seam neighbours only, with no cover pull.
- **A fourth, found by reading:** the quad stage's turn cap (decision 0026) reads half a tube as 0.05 against a threshold of 0.2, so a tail, a nose or a spout the plane cuts along its length was never capped.
- **Not causes.** Faces lying in the plane, which the cut drops: only Suzanne has one, a fin triangle hanging off a non-manifold edge. Junk, and the whole run misses it too (0.32%). The cross field: aligned with the seam is what the literature prescribes (below).
- **The quad count.** A mirrored result's count was off the whole one's on six models (`thingi10k/906891` 0.59 times, the oloid 0.53). The size fields agree to the quad (bob: 8,062 quads asked for whole, 8,064 mirrored). What differs is how far the count solver goes over them: 1.4 to 1.5 times on the whole models, 1.1 to 1.2 on the mirrored ones, whose seam is a border to the count model, with the parity freedom a border has. The mirrored counts are the nearer to what Density asks. The oloid is the exception: its quarter's prep mesh is a third coarser. Its two crease arcs lie in its two planes; why that makes it coarser is not found.

## What others do

- **Panozzo, Lipman, Puppo, Zorin, [Fields on Symmetric Surfaces](https://cs.nyu.edu/~dzorin/papers/panozzo2012fss.pdf) (SIGGRAPH 2012).** On the line a reflection leaves fixed, a symmetric cross field must be aligned with the line or at 45° to it; the authors always align it, and found constraining the field there "crucial for high-quality results". QuadLoom's seam as a feature line is the aligned case: the field was not the problem.
- **Podolak, Golovinskiy, Rusinkiewicz, [Symmetry-Enhanced Remeshing of Surfaces](https://gfx.cs.princeton.edu/pubs/Podolak_2007_SRO/sgp07.pdf) (SGP 2007).** The mesh is made to follow symmetric correspondences: a point and its image are treated together.
- **Blender's QuadriFlow symmetry** cuts, remeshes one side, mirrors and welds, as QuadLoom does; its bug reports are this family of failure at the seam: [holes at the centre](https://developer.blender.org/T70342), [vertices on the axis unwelded](https://developer.blender.org/T79778).

Taken: **mirror boundary conditions** at the seam, the ghost cells of numerical methods. A step that reads a neighbourhood near the seam reads the mirror image across it as well, so the half behaves as the whole model it stands for would, and the seam is its middle, not its edge.

## The design

1. **Seam chains run through bends** (`Curves::new_bending`). A chain does not stop at a vertex on one plane only, between two on the same plane, where the surface crosses the plane smoothly. It still stops at ends and junctions, where two planes meet (the seams turn a corner of the model there: a cube's face centres), and where a face at the seam leans out of the plane by more than 17.5° (`symmetry::smooth_across`): it meets its mirror image at more than the feature angle's default of 35°, so the seam is a crease of the model there, and its bends are corners.
2. **A seam vertex moves as the whole model's vertex there would** (`smooth::on_the_plane`). The quads round it and their mirror images pull it (`F + R F R`, `w + R w`, with `R` the reflection), its seam neighbours and its other neighbours with their images space it, and the cover pull's part in the plane reaches it. It lands on the nearest point of the seam within the stretch it may reach (`Chain::nearest_within`): the tangent where it stands points the wrong way round a sharp bend.
3. **The cover pull reads the seam's points**, with the whole model's normal there (in the plane).
4. **The turn cap reads mirror images** in its balls: a vertex in the ball adds its image across each set of planes if the image falls in the ball.

The planes reach the quad stage in `quad::Sizing::mirror`. A model with no mirror plane runs as before, byte for byte.

## What it measured

As pairs (each build run twice, as built and with the remesh tolerance times 1.0005; a model counts when both new runs beat or lose to both old ones; chance gives about 5 either way), command line, Auto Detect on, the 32 models mirrored in every run:

| Measure | Clearly better than 0.4.8 | Clearly worse | Median, 0.4.8 to 0.4.9 |
|---|---|---|---|
| Worst distance from the input on the seam | 15 | 4 | 0.172% to 0.114% of the diagonal |
| Worst distance within three quad edges of it | 15 | 1 | 0.226% to 0.195% |
| Worst distance farther away | 2 | 2 | 0.252% to 0.246% |
| Mean scaled Jacobian | 12 | 0 | 0.9680 to 0.9687 |
| Scaled Jacobian, 5th percentile | 8 | 0 | 0.856 to 0.856 |
| Largest distance from the input | 7 | 1 | 0.315% to 0.289% |
| Mean distance from the input | 10 | 0 | 0.0196% to 0.0194% |

- **Model by model, the worst seam distance** (both runs): the teapot's spout tip 0.49% and 0.62% to 0.22% and 0.22%; WaterBottle 0.41% to 0.14%; `thingi10k/472206` 0.31% to 0.10%; `thingi10k/71712` 0.16% to 0.03%; `thingi10k/250397` 0.15% to 0.02%; the ogre 0.28% and 0.32% to 0.20% and 0.18%; spot 0.27% and 0.47% to 0.14% and 0.20%; `thingi10k/756803` 0.21% and 0.31% to 0.07% and 0.08%; DamagedHelmet 0.42% and 0.39% to 0.32%.
- **Against whole-model runs** (0.4.8, Symmetry off) on the same 32 models: the largest distance worse mirrored on 14 where 0.4.8 had 17, the median model's excess 0.039 points to 0.013; quad shape better mirrored on 18 and worse on 5 (0.4.8: 17 and 7). By band from the plane, the mean distance on the seam is now 0.81 times the whole runs' (0.4.8: 0.87). Away from it mirrored results stay 2 to 6% farther, which is their density: the median model has 4% fewer quads mirrored (the count solver's overshoot, above), and distance goes with the square of the quad size.
- **Time:** 79 s to 75 s per run for the 32 models; quads 0.04% fewer.
- **The turn cap's images at Low Poly's size** (edge scale 1.5) change 3 of the 32 models: `thingi10k/906891`'s holes on the plane get their quads (6,784 to 6,920 and 6,576 to 6,976), its mean distance better in both runs; the teapot and SciFiHelmet move within their twins' spread. At the default size no benchmark model has a thin part on the plane that needs the cap.

### Through the add-on

All 70 models through the production zip at the add-on's defaults (`benchmark/reports/20261128-q049-default/`, one run against 0.4.8's): on the 32 mirrored models the worst seam distance better on 19 and worse on 2 (median 0.162% to 0.106%), quad shape better on 28 and worse on 4, Hausdorff 14 and 3; the other 37 the same to the last digit. Against the oracle's 60: better by mean scaled Jacobian on 55 (0.4.8: 55) and by Hausdorff on 47 (46). ABeautifulGame was refused by the add-on's memory check with 4 GB of the machine free (it has no mirror plane; 0.4.8 completed it).

## Tried and not taken

- **A bend rule that asked only that the three vertices lie on some plane.** Where two planes meet, the vertex lies on both and its neighbours on one each: the corner slid. The oloid's worst seam distance went 0.07% to 0.43%, `thingi10k/49382`'s 0.07% to 0.50%. The cube test (`the_corners_where_planes_meet_stay_on_a_cube`) fails on that rule.
- **Bends without the crease test.** CAD parts have ridges and slots on their middle: `thingi10k/906891`'s slot ending in a point on the plane lost its point (0.35% to 0.46%).
- **Counting crease seam edges as features in the part sizing**, for the oloid's coarser quarter: no change.

## What it does not do

- `thingi10k/75117` is a little worse at the seam (0.04% to 0.10%, 0.07 units on a model 71.5 across): a sliver where a cylinder wall meets a flat face near the plane, in both versions, a little larger now.
- Suzanne's fin triangle in the plane is dropped (0.97%), as before.
- The oloid's mirrored result has half the whole one's quads, closer to its input than the whole one.
- Away from the seam a mirrored result is 2 to 6% farther from its input than a whole one, with 4% fewer quads.
- Mirror planes along the object's own axes only, through its origin or the middle of its bounding box (decision 0028).
