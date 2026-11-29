# 0029 — The count solver as a bidirected flow; Symmetry's Auto Detect on by default

2026-11-28. Version 0.4.8.

## The problem

Two decisions after 0.4.6:

- **Symmetry's Auto Detect on by default.** 0.4.6 put Symmetry right (decision [0028](0028-speed-and-symmetry.md)) and left the default for later; it is now on.
- **A flow-based count solver next**, researched first, with the design left to us.

The count solver decides how many quads go along every side of every patch. Until 0.4.6 it was heuristics followed by a general integer program (`microlp`, branch and bound with a node limit) per connected part, and fifteen-patch region programs after. Decision 0028 measured it: most whole-part solves stopped at the node limit, and parts of more than 2,500 free segments got the regions only. A model of many large parts (ChronographWatch, SpecularSilkPouf) never had a whole-part answer at all.

## What others do

**Bi-MDF.** Heistermann, Warnett and Bommes, [Min-Deviation-Flow in Bi-directed Graphs for T-Mesh Quantization](https://www.algohex.eu/publications/bimdf-quantization/) (SIGGRAPH 2023; [libSatsuma](https://www.github.com/cgg-bern/libSatsuma)). A layout's counts are a flow in a *bidirected* network, whose edges may have two heads or two tails, with a convex cost per edge. Patch sides are nodes, segments are head-head edges between them, and each patch has a small template of tail-tail edges inside that makes its total even and, for 3- to 6-sided patches, encodes the Center pattern's closed form (Tarini 2022) as flow conservation. The paper solves it two ways:

- *Approximately*, on the double cover (Hochbaum 2004): every node twice, every edge two directed arcs, so that a directed min-cost flow solves the linear relaxation. With all capacities and demands even, the relaxation's vertices are integer (the paper adjusts the targets' parities with a T-join to make that so).
- *Exactly*, by iterated refinement: the cheapest change that moves no edge by more than two is found as a minimum-weight perfect matching (Edmonds 1967 via Blossom V or LEMON), and repeated until there is none. On QuadWild's 300 models the exact solver takes 0.49% of QuadWild's integer program's time and reaches 11% lower energy.

**Quad Mesh Quantization Without a T-Mesh** (Coudert-Osmont, Desobry, Heistermann, Bommes, Ray, Sokolov; [CGF 2024](https://diglib.eg.org/handle/10.1111/cgf14928)) quantizes on a decimated surface instead of a patch layout: a different pipeline from ours, not taken.

**Incremental Interval Assignment** (Mitchell, [CAD 2023](https://www.osti.gov/servlets/purl/2311654)): an integer solution by Hermite normal form, improved by integer combinations of nullspace vectors. A heuristic with no optimality notion; the flow structure says more.

Taken: the Bi-MDF model, nearly as the paper writes it; the double cover and the even trick, inside a solver of our own; and the exact method's optimality argument as our stopping rule.

## The design

### The model (`quad/flowmodel.rs`)

One node per patch side. A segment is an edge with a head at the side node of each patch it borders (a border segment's second head is at a shared border node that drains even amounts through a tail-tail loop); its flow is its count, its cost the deviation `(n − t)² / max(t, 1)`, its bounds the count's floor and ceiling as before. A fixed segment is an edge with equal bounds. Inside each patch:

- **Four sides:** a tail-tail edge between each pair of opposite sides carries their common count. What a side has more than its opposite drains through a tail-tail edge to a neighbouring side or a tail-tail loop at twice the regularity weight, so the cost is the weight times the imbalance: exactly the old objective.
- **Three, five or six sides:** a tail-tail edge from every side to the side after next, at least one, carries a split of the Center pattern; a head-head edge beside it gives a unit back at twice the weight. The cost is the weight times the pattern's deficit, exactly as before. A hexagon's two triangles of sides trade a unit through neighbour edges.
- **Other side counts:** sides drain into a hub with a free loop; an even total is all that is asked.

So the network's cost is the count solver's old objective, and a flow is a valid set of counts: every patch total even by construction.

### The solver (`flow/`)

**Our own network simplex** (`flow/simplex.rs`): the primal method with a spanning tree rooted at an artificial node, block-search pricing and the strongly feasible leaving rule (Cunningham 1976), the tree held as parent pointers with doubly linked child lists. Integer capacities and costs (the costs scaled by 10⁶). Tested against brute force on 400 random graphs.

**Rounds** (`flow::refine`), each the best change within a window of the current flow, by the relaxation on the double cover:

- *Even rounds* read every edge's cost only at changes of two, in pieces of capacity two. With every capacity even, every vertex of the cover's polytope is even, so the relaxation's answer is an integer change, and it lowers the true cost by at least what it claims (convexity). They run while they help.
- *A unit round* reads the costs exactly within a window of two. If its relaxation costs nothing, the flow is optimal: two integer flows differ by a sum of circuits that each move no edge by more than two (Bi-MDF's Theorem 3.8), and with convex costs one of them would improve on its own. If the relaxation is integral it is the best change and is made. If it is half-integral, its cover flow is split into cycles, each cycle with its mirror image is an integer change, and those that lower the true cost are made; failing that, a small branch and bound on each independent piece of the fractional part.

On 1,500 random bidirected networks the rounds reach the brute-force optimum from the dearest feasible flow and prove it.

**The last step, where the rounds cannot prove optimality** (`flow::integer`): far from it, what is left is *parity*, which odd cycles of the templates take a unit, paired across the part: the paper's matching. Here it goes to a branch and bound (`microlp`) on the integer program of the flow itself, starting from the rounds' answer, with linear costs priced on the integer variables directly. Its relaxation is the same half-integral one, so it is tight. Up to 2,000 nodes for a part of 3,000 edges, fewer for larger ones, none past 12,000 edges, all times the solver effort.

**What went.** The old formulation's integer program and the region programs (`quad/ilp.rs`), and with them the 2,500-segment limit.

### Symmetry's Auto Detect on by default

The add-on's Auto Detect starts on. The core library and the command line keep Symmetry off unless asked: a library call should not cut a mesh in half unasked, and the benchmark scores stay comparable. Three things had to change for a default:

- **Finding no plane is not a warning.** The result line says "Symmetry: No Mirror Plane", with the detail when one side has something extra.
- **Auto Detect looks for nothing when no quad mesh is built** (quads, the patch layout or the cross field off): only the quad mesh is mirrored, and cutting the mesh then left one side.
- **The scale warnings** (a negative or uneven object scale) appear only when the result was mirrored.
- **The small-side warning allows for more than one plane.** It warned when less than a quarter of the surface was kept, and a model with three planes keeps an eighth of itself (a Blender scenario's cube did). The threshold now halves for each plane after the first.

The Blender scenarios that test a stage's summary on a cube (its 8 corners, its 6 patches) turn Auto Detect off; the monkey's scenario checks that it is on by default.

## What it measured

### The count cost, at one attempt

All 70 inputs through the command line at one layout attempt, the count solver's own objective (deviation plus the regularity weight times the pattern cost) summed over a model's solves, against 0.4.6's solver:

- **Lower on 68 of 70 models**; the other two within 0.3% (`thingi10k/124040`, max-planck).
- **The sum over all 70: 1,021,000 to 390,000.** Most of it is models of many large parts that used to get the region programs only: SpecularSilkPouf 163,720 to 27,996, `thingi10k/756803` 307,847 to 85,987, ChronographWatch 158,606 to 53,394, SciFiHelmet 50,047 to 17,801.
- **Organic single parts:** the armadillo 2,507 to 2,471 in 2.4 s where the old program took 3.9 s; the pig 1,400 to 1,390; `thingi10k/271869`'s two solves 7,067 and 8,031 to 6,586 and 6,937, in 11 s where they took 30 s.
- **The count stage over all 70: 153.5 s to 181.7 s.** Three huge noisy parts pay for it (756803 5 s to 30 s, DragonAttenuation 3 s to 19 s, ChronographWatch 10 s to 16 s), all for counts three to six times better; 26 models are faster.

### Quads at the default settings, as pairs

Each build run twice on all 70 (as built, and with the remesh tolerance times 1.0005), a model counted only when both new runs beat or lose to both old ones; chance gives about 12 either way. Symmetry off in both (the command line's default).

| Measure | Clearly better than 0.4.6 | Clearly worse | Median, 0.4.6 to 0.4.8 |
|---|---|---|---|
| Mean scaled Jacobian | 16 | 8 | 0.9565 to 0.9547 |
| Scaled Jacobian, 5th percentile | 14 | 10 | 0.805 to 0.795 |
| Largest distance from the input | 14 | 6 | 0.320% to 0.310% of the diagonal |
| Mean distance from the input | 23 | 6 | 0.0160% to 0.0162% |

- **The gains are on the hard models:** `thingi10k/756803` mean scaled Jacobian 0.795 to 0.849 and its 5th percentile 0.26 to 0.36, DragonAttenuation 0.770 to 0.801, SunglassesKhronos 0.920 to 0.934 (5th percentile 0.54 to 0.64), ChronographWatch, ToyCar, MaterialsVariantsShoe, the pig.
- **The losses are small except one:** `thingi10k/271869` 0.915 to 0.882 (two runs each, averaged), with a third more quads. The oloid, the alligator, `thingi10k/1514900` and `650187` lose a few thousandths.
- **The quad count stays where Density puts it on most models** (median ratio 1.004, 80% of models within −3% and +7%). Six get more: `thingi10k/94990` 12%, SciFiHelmet 15%, SpecularSilkPouf 18%, 271869 33%, DragonAttenuation 50%, 756803 71%. The solver now finds every trade the objective offers: at the regularity weight, many unit steps of deviation on short segments cost less than one unit of pattern cost, and on noisy models it buys valid patterns that way (756803: fans 1,294 to 234, splits 936 to 223). 650187 gets 19% fewer. All 70 together: 3.7% more.
- **A run takes 8% less time:** 910 s to 838 s for the 70 (each the mean of a pair).
- Against QRemeshify over the 60 models it finishes, better by mean scaled Jacobian on 54 and 53 (0.4.6: 56 and 53), by its 5th percentile on 54 and 52 (52 and 51), by Hausdorff on 49 and 48 (52 and 51). No result over 1% from its input in either run.

### Through the add-on, at its defaults

All 70 through the production zip, Auto Detect on (`benchmark/reports/20261128-q048-default/`, one run): 70 of 70; against the oracle's 60, mean scaled Jacobian better on 55 (0.4.6: 53), its 5th percentile on 54 (50), Hausdorff on 46 (52); 561 s for the 70 against 0.4.6's 683 s. Auto Detect mirrored 34 models, in half the time and with better quads (mean scaled Jacobian better than 0.4.6 on 24, worse on 10), and farther from the input (largest distance worse on 19, better on 13). That is most of the Hausdorff line: 22 of the 29 mirrored models the oracle finishes are closer than its result, where 0.4.6 had 26.

## Tried and not taken

- **Branching on the whole fractional relaxation** (32 nodes): far from the optimum the relaxation is half-integral on a hundred edges, and the branching found nothing.
- **Wider even windows** (8, 16): fewer rounds but slower ones, and no better.
- **One drain hub per four-sided patch** in place of corner edges and loops: three edges fewer, and its loop is an odd cycle reachable from every side; the rounds stalled far higher (271869: 16,454 against 11,558).
- **The old integer program after the rounds**: it reaches the same answer as from the heuristic start, in the same time.
- **The integer program restricted to the region the relaxation moves**: faster and worse on large organic parts (the armadillo 2,772 against 2,471).
- **Linear costs on continuous twin columns** in the integer program (the first version): twice the columns and rows, and several times slower; 271869 took 47 s.
- **A knee on the count**, a deviation ten times steeper past twice the target, to stop the inflation on noisy models. It does stop it (DragonAttenuation 42,300 quads to 28,500, keeping most of its gain in shape), and it trades the other way everywhere else. On twelve models at default settings, single runs, against 0.4.6 (medians of ratios, means of differences):

  | | Quads | Mean scaled Jacobian | 5th percentile | Irregular vertices | Mean distance |
  |---|---|---|---|---|---|
  | No knee (taken) | ×0.999 | +0.005 | +0.010 | ×0.997 | ×0.992 |
  | Knee past the target + 4 | ×0.983 | +0.006 | +0.012 | ×1.023 | ×1.002 |
  | Knee past the target + 2 | ×0.959 | +0.008 | +0.026 | ×1.060 | ×1.009 |
  | Knee at twice the target | ×0.921 | +0.009 | +0.029 | ×1.081 | ×1.030 |

  Every knee buys quad shape with fewer quads, more irregular vertices and more distance from the input; with none, every measure improves at the same density. Paired over all 70, the knee at twice the target gave mean scaled Jacobian clearly better on 24 and worse on 7, but the mean distance worse on 23 and better on 15, irregular vertices up 2.5% on the median model (without the knee: unchanged), and 2% fewer quads. Not taken: the objective's balance between deviation and pattern cost is a study of its own, now that a solver reaches its optimum.

## What it does not do

- **It is not exact everywhere.** The rounds prove most small parts optimal; a large organic part ends in a node-limited search, and a part past 12,000 edges ends where the rounds stop. The exact step is a minimum-weight perfect matching on graphs of tens of thousands of nodes (the armadillo's refinement would be about 55,000), which needs a matching solver of Blossom V's class. That is the next step for the count solver.
- **Huge noisy parts take longer than before.** `thingi10k/756803` (7,800 patches): its count stage 5 s to 30 s, with counts 3.5 times better.
- **The objective was tuned for the old solver.** The regularity weight of 50 was set when the solver could not reach the trades it allows; reached, it puts more quads on short segments of noisy models (above) and costs `thingi10k/271869` its shape. Retuning the balance is the next step for quality.
