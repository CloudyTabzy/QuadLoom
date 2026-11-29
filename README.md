# QuadLoom

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
![Blender 4.2 to 5.2](https://img.shields.io/badge/Blender-4.2%20to%205.2-orange.svg)
![Windows x64](https://img.shields.io/badge/platform-Windows%20x64-lightgrey.svg)
![Status: beta](https://img.shields.io/badge/status-beta-yellow.svg)

Feature-aligned quad remeshing for Blender, written from scratch in safe Rust.

QuadLoom turns a triangle mesh into a quad-dominant mesh while following sharp
features, UV seams and open borders. The remesher runs as a native module
(`quadloom_native`) behind a Python Blender extension, so the viewport stays
responsive and a backend failure can be contained in a worker process.

> **Status:** 0.5.0, Windows x64, Blender 4.2 LTS and later. This is a pre-1.0
> release; the target-count mode is approximate. See [Known limitations](#known-limitations).

## Screenshots

> **Coming soon:** screenshots of the N-panel and before/after results, plus a
> short demo GIF.

## Install

1. Download `quadloom-0.5.0.zip` from the [Releases](https://github.com/CloudyTabzy/QuadLoom/releases) page.
2. In Blender: **Edit → Preferences → Extensions → Install from Disk...**, choose the zip.
3. Enable **QuadLoom** if it is not enabled automatically.
4. When updating from an older version, restart Blender: Windows cannot replace the
   native backend while it is loaded.

The release also carries the native backend on its own
(`quadloom_native-<version>-cp311-abi3-win_amd64.whl`) for scripting outside
Blender with Python 3.11+. The extension zip already contains it.

The extension is currently built for **Windows x64**. Linux and macOS wheels are not
published yet. The add-on's test suite passes on Blender 4.2 LTS, 4.5 LTS and 5.2;
5.0 and 5.1 have not been run.

## Quick start

1. Select a mesh object.
2. Open the 3D Viewport sidebar (`N`) and choose the **QuadLoom** tab.
3. Pick a preset (Balanced, Organic, Hard Surface, Regular Quads, Low Poly, High Detail),
   or press **Detect Settings** to have the mesh read and settings suggested for it
   (Sharp Edges, Ignore Faint Creases, Symmetry).
4. Choose **Density** for a relative quad size, or **Target Quads** for an approximate
   total count.
5. Press **Remesh**. The result is a new object; the original is hidden and left
   untouched. Press Remesh again, with the original or the result selected, and the
   result is replaced in place, keeping its name and the modifiers you added. These
   options are under **Result**.

The main panel also has Adaptive Detail, Layout Attempts, Sharp Edges and Symmetry
(X, Y, Z or Auto Detect; Auto Detect is on by default). Optional UV-seam handling, solver effort, smoothing and
attribute transfer are under **Advanced**.

## Features

- Feature-line-driven tracing and patch layout, with the cross field solved on the
  input surface.
- Quad counts per patch side solved as a network flow (a network simplex of our own),
  proven optimal on most small parts.
- Quad-dominant output with closed-form patch patterns, stitching and a relaxer that
  keeps thin parts and lets feature vertices slide; patches that cannot be filled
  safely fall back to triangles instead of forcing a folded quad.
- Layout Attempts: each connected part is laid out several times and keeps the best
  quads, with the same result on every run.
- Detect Settings: reads a mesh's crease lines and mirror planes and suggests settings.
- Sharp edges, open borders, symmetry (X/Y/Z or auto-detect, an exact mirror whose
  seam follows the model's profile) and per-part fallback for meshes that cannot be
  repaired.
- UVs, materials, vertex groups, colour attributes and armature deformation are
  transferred to the result.
- Remeshing runs in an isolated, memory-limited worker; a backend panic or abort
  does not take Blender down.
- Pure safe Rust (`#![forbid(unsafe_code)]`) with no C/C++ build dependencies.
- Deterministic output for the same input and settings.

## Benchmark

The benchmark set is 70 public meshes (96 files, 272 MB) with per-model license notes
in [`benchmark/sources.json`](benchmark/sources.json). The meshes are downloaded
locally and never committed.

**0.5.0 against QRemeshify 1.5.0** (all 70 models through the add-on at default
settings, Auto Detect on; medians over the 60 that QRemeshify finishes):

| | QuadLoom 0.5.0 | QRemeshify 1.5.0 | QuadLoom better on |
|---|---:|---:|---:|
| Completed | 70 of 70 | 60 of 70 | |
| Mean scaled Jacobian | 0.961 | 0.922 | 55 of 60 |
| 5th-percentile scaled Jacobian | 0.822 | 0.650 | 54 of 60 |
| Irregular vertices | 120 | 248 | 49 of 60 |
| Hausdorff distance, % of diagonal | 0.302 | 0.491 | 48 of 60 |
| Mean distance, % of diagonal | 0.019 | 0.037 | 55 of 60 |
| Results over 1% from the input | 1 | 10 | |
| Results with an inverted or degenerate quad | 38 | 52 | |
| Time | 2.9 s | 13.0 s | 60 of 60 |

Scaled Jacobian is per-quad shape quality (1.0 is a perfect square). The
[full report](benchmark/reports/20261128-q050-default/README.md) has every model;
QuadLoom uses about 1.3 times QRemeshify's quad count at the default Density.

**Target Quads (0.5.0, all 70 models, command line, Auto Detect on):**

| Asked | Within max(4 quads, 5%) | Median miss | Median mean scaled Jacobian |
|---|---:|---:|---:|
| 1,000 | 42 of 70 (0.4.10: 24) | +4.4% (0.4.10: +84%) | 0.747 |
| 4,000 | 57 of 70 (0.4.10: 49) | 3.2% | 0.909 |

Coarse counts cost quad shape (patches too small for a regular pattern get a fan),
and a model whose layout has more patches than the target allows quads stays over:
the armadillo asked for 500 gets about 1,400. Decision
[0034](docs/decisions/0034-coarse-target-counts.md) has the details; the
[0.4.0 target-count report](benchmark/reports/2026-10-24-target-count.md) has the
earlier sweep. The [benchmark README](benchmark/README.md) explains the inventory
and how to fetch the meshes.

## Known limitations

These are the main user-facing limits for 0.5.0; measured details are in the
benchmark reports and release notes.

- **Target Quads is approximate at coarse counts.** A model whose patch layout has
  more patches than the target allows quads stays over (the armadillo asked for 500
  gets about 1,400), and coarse counts cost quad shape.
- **Inverted quads:** 38 of the 70 benchmark results still have a quad with a corner
  at or past straight, 25 of them one past straight. Most such quads have a corner
  exactly straight (the quad lies flat and faces the right way); most of the rest are
  folded across turns sharper than the quad.
- Crowded organic regions can still keep a few patches with multiple singularities.
- UV-sphere poles and similar high-index singularities are not fully handled.
- The count solver is not proven optimal on large organic parts: it ends in a bounded
  search there. Parts over 12,000 edges end without that search.
- Symmetry mirrors across the object's own axes only, through its origin or the
  middle of its bounding box. A mirrored result is a little farther from the input
  than a whole remesh away from the seam, and a face lying in the mirror plane itself
  is left out.
- Shape keys and edge attributes (crease/bevel weights) are not transferred; custom
  normals are recomputed.
- Windows x64 only for now.
- Heavy-noise inputs and very large meshes remain slow; marking sharp edges on a 1M
  triangle mesh can freeze the UI for 1–2 seconds.

## Build from source

Requirements: Rust 1.89+, Python 3.11+, and Blender 4.2 or later (for the extension zip).

```powershell
python tools/build.py
# -> dist/quadloom-<version>.zip
```

`python tools/build.py --dev` builds a fault-injection wheel for the test suite;
never distribute that zip.

The build script uses `QUADLOOM_BLENDER` if set, then looks for `blender` on
`PATH`, then common install locations.

### Tests

```powershell
cargo test --workspace --all-features
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
.venv\Scripts\python -m pytest tests/python -q
```

The Python tests need the development wheel (`python tools/build.py --dev`) and
NumPy. The public repository contains the Rust and Python unit tests; the headless
Blender integration suite is maintained separately and is not included yet.

### CLI

```powershell
cargo run -p quadloom-cli -- info mesh.obj
cargo run -p quadloom-cli -- run mesh.obj remeshed.obj
```

## Documentation

- [`docs/decisions/`](docs/decisions/) — architecture and algorithm decision records.
- [`docs/releases/`](docs/releases/) — release notes and measured results.
- [`benchmark/reports/`](benchmark/reports/) — full benchmark reports.

## License

QuadLoom is licensed under **GPL-3.0-or-later**. See [`LICENSE`](LICENSE).

The design is an independent Rust implementation of the QuadWild-BiMDF pipeline.
QuadWild-BiMDF and QRemeshify are referenced as oracles for comparison; no C++ code
is linked or shipped. Benchmark models keep their original licenses and are never
committed or redistributed.
