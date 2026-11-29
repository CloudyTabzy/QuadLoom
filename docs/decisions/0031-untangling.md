# 0031 — Untangling: repair that never adds a reflex quad, and the best place for a vertex

2026-11-28. Version 0.4.10.

## The problem

Four items were chosen for 0.5; this is the first: inverted quads. Through the add-on, 35 of 69 results of 0.4.9 had at least one quad whose worst corner, measured in its own plane as the quality report does (`metrics::quality`), is 0 or under: 3,120 such quads over 1.8 million.

## What was measured first

- **Most are not reflex.** By worst corner, 0.4.9's command-line results at default settings (Auto Detect on) had 1,186 quads between −0.02 and 0: a corner straight to within a degree, a quad shaped like a triangle with a spare vertex on one side. It lies flat and faces the right way; the report counts it because 180° has a sine of 0. 1,034 were reflex (under −0.02).
- **Of the reflex ones, most are folded.** Bent more than 30° along both diagonals: 788; flat: 246. The folded ones sit across a turn of the surface sharper than the quad: slivers in the crevice round the ogre's eyeball, tiny quads on the small parts of game assets (ChronographWatch alone: 709). Moving vertices within the surface does not unfold them.
- **The straight corners come from the patterns**: centre patterns most (176 on seven models), then fans (94) and grids (91). A patch corner the layout declared where the boundary is straight gets a quad corner there.
- **Why repair left them.** The relaxer's repair (decision 0023) moves one vertex at a time to the best of a few targets, kept only if the worst quad round it improves. It reads corners against the way the surface faces; the report reads them in each quad's own plane. On a quad bent over the surface the two disagree, and repair kept moves that opened a corner by its own reading and left a quad reflex by the report's, which no later move undid.
- **Where no single move helps.** At most vertices of the reflex quads left, the best single-vertex position by linear programming (below) still left some corner at 0 or under: the quads round a vertex pin it.

## What others do

- **Freitag and Plassmann, untangling** (2000): maximize the smallest element Jacobian by linear programming, then smooth. In 2D the conditions that keep a quad's corners convex are linear in the position of one vertex.
- **Váchal, Garimella, Shashkov, untangling of 2D meshes in ALE simulations** (2004): each element round a vertex confines it to a half-plane, its feasible set; the vertex goes inside their intersection.
- **Gargallo-Peiró, Roca, Sarrate** (2013): untangling triangle and quad meshes on surfaces, nodes kept on the surface, measured by a Jacobian distortion. Their point that Jacobian-based optimization alone does not ensure a tangled mesh can be untangled holds here: the folded quads are not reachable by vertex moves.
- **Garanzha, Kaporin, Kudryavtseva, Protais, Ray, Sokolov, [Foldover-free maps in 50 lines of code](https://arxiv.org/abs/2102.03069)** (SIGGRAPH 2021): a global barrier method for maps; it untangles maps, and our quads are not a map but a mesh put back on the surface each step.

Taken: the linear program for one vertex (Freitag, on Vachal and Shashkov's feasible set), as one more target of repair, and a guard on what repair may keep.

## The design

1. **Repair keeps no move that adds a reflex quad.** A move is kept only if the worst quad round the vertex improves (as before) *and* no more quads round it are reflex or twisted in their own plane than were (`own_worst_corner`, the report's measure).
2. **One more target: the best place** (`smooth::best_place`). In the plane through the vertex square to its normal, or along its feature line, the sine of every corner it touches is linear in where it is once its edges' lengths are taken as they are; the place where the least of them is greatest, within half the vertex's mean edge, is a linear program in two unknowns and that value (`microlp`). Repair tries it part and all of the way, as its other targets.

## What it measured

As pairs (each build run twice, as built and with the remesh tolerance times 1.0005), all 70 models, command line, default settings with Auto Detect on, against 0.4.9:

| | 0.4.9 | 0.4.10 |
|---|---|---|
| Quads at 0 or under, in all | 2,220 and 2,423 | 1,026 and 1,138 |
| of which straight (−0.02 to 0) | 1,186 and 1,388 | 610 and 663 |
| reflex, flat | 246 and 232 | 102 and 120 |
| reflex, folded | 788 and 803 | 314 and 355 |
| Results with a reflex quad | 30 and 25 | 26 and 20 |
| Results with no reflex quad in either run | 39 | 43 |

- **Per model:** fewer quads at 0 or under on 22 models and more on 1; fewer reflex on 18 and more on none (chance gives about 12 either way).
- **The guard does most of it:** alone, 1,168 quads at 0 or under; with the best place, 1,026.
- **Quad shape and distance within chance:** mean scaled Jacobian clearly better on 2 and worse on 4, its 5th percentile 0 and 2, the largest distance 3 and 1, the mean distance 8 and 0.
- **Time:** 507 s to 487 s for the 70 at one run each.

## Tried and not taken

- **Untangling clusters together**: a sequential linear program over every vertex round each cluster of tangled quads, each move in its tangent plane, all corners linear to first order, within a trust region. The program promised improvements the landed vertices never gave, even at an eighth of the step: the straight corners pin its optimum at 0 and no move changes them, and the quads round them only got worse; with the quad's own plane as reference, a nearly degenerate quad's plane swings with the smallest move. With a strict rule (no sound quad tangled, no more reflex) it kept almost nothing: 1,917 where the single-vertex step gave 1,929, at a quarter more time (SpecularSilkPouf 42 s to 157 s).
- **Twice the repair passes**: 951 quads at 0 or under instead of 1,026, for 12% more time.

## What it does not do

- **Straight corners** (610 and 663): a quad corner where the layout declared a patch corner on a straight boundary. The fix is in the layout or the patterns: not declaring such corners, or a pattern that does not put a quad corner on one.
- **Folded quads** (314 and 355): quads across a turn sharper than they are, on small parts of game assets and in crevices. They need smaller quads there or a layout that puts an edge along the turn.
- About a third of the results still have a quad at 0 or under somewhere.
