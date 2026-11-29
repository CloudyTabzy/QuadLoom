# 0034 — Coarse target counts: the count objective's balance follows the target

2026-11-28. Version 0.5.0.

## The problem

The fourth of the items chosen for 0.5: Target Quads missed small counts badly. Decision 0022 (0.4.0) had measured five coarse misses, the worst 500 asked and 1,660 given (the armadillo). Since then the layouts have grown more detailed (per-part sizing, thin parts, crowded patches), and the misses grew with them. At 0.4.10, on eight models (the bunny, the armadillo, fandisk, the pig, spot, the ogre, Fox, DamagedHelmet) with Auto Detect on:

| Asked | Within max(4, 5%) | Median miss | Worst |
|---|---|---|---|
| 500 | 1 of 8 | +379% | DamagedHelmet 6,772 |
| 1,000 | 2 of 8 | +132% | DamagedHelmet 6,772 |
| 2,000 | 4 of 8 | +20% | DamagedHelmet 6,772 |
| 8,000 | 8 of 8 | 4% | |

## What was measured first

- **The layout sets a floor, but the plan stopped far above it.** Asked for 50 quads, the ogre's layout (450 patches) gave 3,269, the same as asked for 500: about seven quads a patch, where a square patch needs one and a pentagon five.
- **The count objective was why.** A segment's deviation costs `(n − t)² / max(t, 1)`. At a coarse target every segment's ideal count `t` is a fraction of a quad, so the divisor is 1 and raising a segment from 1 quad to 3 costs a few units, against 50 for each unit of pattern a patch lacks. The solver bought valid patterns with counts three to six times the target. Lowering the divisor's floor (1 to 0.25 to 0.05) took the ogre at 500 from 2,439 quads to 1,405 and 778, at the price of fan patterns where no pattern fits (3, 38, 94 of them).
- **The prep remesh's scale was not why.** The prep remesh, the field and the layout are built at Density's scale whatever the target: Instant Meshes, QuadriFlow and QuadWild's scale factor instead size the whole pipeline from the requested size. Coarsening the prep remesh to the target's size did little alone, since its curvature tolerance kept it fine (the armadillo: 36,900 triangles to 26,100, singularities 259 to 224). With the tolerance grown by the square of the coarsening as well, the armadillo fell to 2,836 triangles, 148 singularities and 243 patches, and runs got faster. But counts moved erratically (the pig asked for 2,000 gave 3,653 where it had 2,068), and it was no better than the objective's balance once that was in.

## The design

**The target planner escalates the count objective's balance** (`quad::target`, `quantize::quantize_balanced`). It searches for the quad size at the usual balance (the divisor's floor at 1). If the nearest plan is still over the target and outside the tolerance, it searches again with the floor at 0.25, then at 0.05, each search starting from the size where the last came nearest. The nearest plan of all is kept, a lighter balance only if strictly nearer. A target the usual balance meets is planned as before; Density mode never uses it.

At a light balance short segments' extra quads cost more against the pattern cost, so a coarse target gets counts near it and fan patterns where the layout has more patches than the count allows. The panel's warning about fallback patterns says when they are many.

## What it measured

On the eight models, single runs, against 0.4.10:

| Asked | Within max(4, 5%) | Median miss | Median mean scaled Jacobian | Seconds for the 8 |
|---|---|---|---|---|
| 500 | 1 → 2 of 8 | +379% → +58% | 0.822 → 0.673 | 66 → 92 |
| 1,000 | 2 → 5 of 8 | +132% → +5% | 0.821 → 0.740 | 67 → 93 |
| 2,000 | 4 → 7 of 8 | +20% → +3% | 0.831 → 0.819 | 65 → 85 |
| 8,000 | 8 → 8 of 8 | 4% → 4% (the same results) | 0.932 → 0.932 | 56 → 63 |

- The bunny asked for 500 gets 945 (was 2,861), the ogre 792 (2,396), the pig 756 (2,021), spot 526 (1,002), Fox 486 (1,252). The armadillo (1,399) and DamagedHelmet (2,730) stay well over: their layouts' floors.
- Stopping the escalation at 0.25 gave half the gain for less loss of shape (at 500: median miss +164%, scaled Jacobian 0.760). Taken to 0.05: whoever sets a count asked for it.

### All 70 models

Command line, Auto Detect on, single runs, against 0.4.10:

| Asked | Within max(4, 5%) | Median miss | Median mean scaled Jacobian | Its 5th percentile | Median Hausdorff | Seconds for the 70 |
|---|---|---|---|---|---|---|
| 1,000 | 24 → 42 of 70 | +84% → +4.4% | 0.821 → 0.747 | 0.32 → 0.21 | 1.85% → 1.99% | 972 → 1,303 |
| 4,000 | 49 → 57 of 70 | 3.6% → 3.2% | 0.909 → 0.909 | 0.58 → 0.58 | 0.76% → 0.69% | 1,014 → 1,347 |

- No model ends farther from its target than with 0.4.10 by more than 1% of the target.
- **A lighter balance can leave a patch too few quads to hold:** `thingi10k/906891` asked for 1,000 first came out at 15,032 quads (0.4.10: 2,956), its clashing patches kept as triangles at three quads each. A plan of a lighter balance that cannot be assembled now gives way to the usual balance's plan (2,956 again).
- **The searches at a lighter balance try at most four sizes**, starting where the last came nearest: a run asked for 4,000 took 1,851 s for the 70 with eight, 1,347 s with four, at the same counts.

## Tried and not taken

- **The prep remesh at the target's scale** (nominal length k times the requested quad size, k = 1 and 1.33, with and without the tolerance grown with it): fewer patches and faster coarse runs, erratic counts; with the balance escalation, no better (at 2,000 within tolerance on 4 of 8 where the balance alone gave 5). It also makes Quick Re-run's reuse depend on the target. A coarser layout for coarse targets is still the way to the armadillo's 500.
- **Each lighter balance searching from the first size again**: the same counts or farther, and slower (500: within on 1 of 8, 132 s).

## What it does not do

- **A layout with more patches than the target allows quads** still sets the floor: the armadillo at 500 gets 1,399, DamagedHelmet 2,730.
- **Coarse counts cost quad shape**: fan patterns in patches too small for any other.
- **Coarse targets take longer**: up to three searches of the quad size.
