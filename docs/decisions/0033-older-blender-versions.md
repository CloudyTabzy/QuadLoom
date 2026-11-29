# 0033 — Tested on Blender 4.2 LTS and 4.5 LTS

2026-11-28. For 0.5.0.

## The problem

The third of the four items chosen for 0.5. The add-on's manifest says it needs Blender 4.2 or later (`blender_version_min = "4.2.0"`), and the public release says the same, but only Blender 5.2 had ever run it. Between 4.2 and 5.2 Blender moved to Python 3.13, removed deprecated APIs in 5.0 and added others (`UILayout.progress`, used since 0.4.11, came in 4.0; layout panels in 4.1).

## What was done

- **Two portable builds from download.blender.org**, the latest of each long-term-support line on 2026-11-28: **4.2.23 LTS** (Python 3.11.7) and **4.5.17 LTS** (Python 3.11.15), each checked against the release's published SHA-256.
- **All 52 Blender scenarios on each**, with the 0.4.11 dev zip: crash containment, cancel, undo, attribute transfer, rig binding, Symmetry, Quick Re-run, Layout Attempts, target count, the result in the scene, and the two that drive the real modal operator. **52 of 52 pass on 4.2.23 and on 4.5.17**, as on 5.2. No change to the add-on was needed: the backend wheel (`abi3`, Python 3.11 and later) loads in all three, and nothing the add-on calls is missing from 4.2.
- **To repeat it:** `tools/fetch_blender.py <version>` (a development tool, not in the public repository) downloads, checks and unpacks a portable build into `%LOCALAPPDATA%/QuadLoom/blender` (outside the repository) and prints its `blender.exe`; `tests/blender/run.py --blender <exe>` (the Blender test suite, not in the public repository either) runs the scenarios with it and prints the version and Python it ran.

## What it does not do

- **Blender 5.0 and 5.1 were not run.** 4.5 and 5.2 both pass, the APIs 5.0 removed are absent from 5.2 too, and the add-on uses nothing added after 4.2, so the versions between are not expected to differ; they are not proven.
- **Windows only.** Linux and macOS need their own wheels first.
