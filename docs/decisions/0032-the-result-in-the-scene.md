# 0032 — The result in the scene

2026-11-28. Version 0.4.11.

## The problem

The second of the four items chosen for 0.5. The result landed on top of its source, which stayed visible and selected, so the artist had to hide one to see the other; every re-run added another object (`Cube_QuadLoom.001`, `.002`, …) to be cleaned up; and the panel showed progress as a line of text that restarted at 0% with every stage.

## What others do

- **NexTopo** (Blender, LODs): generating again replaces the previous levels, and a copy the user made of a level is left alone.
- **Quadmend**, **Retopogen**: the original is never modified; the result is a new object, and Ctrl+Z undoes the run.
- **Smart Remesh**: a "Replace Original" mode writes into the model, with a restore option. Not taken: QuadLoom never touches the source.

Taken: the original untouched, the result a new object the first time and replaced in place afterwards, a copy never replaced, undo as one step.

## The design

Three settings in a new collapsed **Result** sub-panel, all on by default; presets leave them alone.

- **Replace Last Result.** A result names its source (`quadloom_source`, an ID property, so renaming either keeps the link) and the source names its last result (`quadloom_result`). A re-run gives that result the new mesh in place (`mesh_io.build_result(replace=…)`): the object keeps its name, collections and the modifiers the user put on it. What the earlier run put on it goes: its vertex groups (they weighted the old mesh's vertices), the Armature modifiers and the parent Bind to Rig added (recorded on the result when added). A copy of a result carries `quadloom_source` too, but its source does not name it, so it is never replaced. Off: a new object every run, as before.
- **Hide Source.** The source is hidden once its result is made.
- **Select Result.** The result is selected and made active.
- **A result's source is what Remesh works on.** With the source hidden and the result selected, pressing Remesh again (after changing Density, say) must not remesh the quads: `operators.remesh_target` takes the active object, or, if it is its source's last result, that source. Detect Settings does the same. The panel says so under the Remesh button. A hidden source is shown for the moment its mesh is read, so the depsgraph evaluates it.
- **In Edit Mode** nothing is hidden or selected: the scene is left as it is.
- **A progress bar** (`UILayout.progress`, Blender 4.0 and later; the add-on needs 4.2) for the whole run: each stage has a share of the bar from its typical time over the benchmark (the prep remesh and the layout attempts about a quarter each, the count solve 15%, smoothing 10%), so the bar no longer starts again at each stage.

The native backend is unchanged (add-on API still 13).

## What it measured

- A new Blender scenario (`result_replaces_hides_and_selects`): the first run hides the source and selects the result; a modifier put on the result survives a re-run at another density, which updates the same object (one result, its mesh changed, the message "Updated"); with the result active the run reads its source; undo brings the earlier result back; a copy of the result is remeshed itself; with the three settings off, a second object is added and the source stays visible and active.
- The attribute scenario now checks that replacing drops the first run's Armature modifier and rig parent.
- All 52 Blender scenarios pass.

## What it does not do

- A result the user edited by hand is replaced like any other: turn Replace Last Result off to keep it, or make a copy.
- The source's own visibility is not restored when its result is deleted.
