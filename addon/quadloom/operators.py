# SPDX-License-Identifier: GPL-3.0-or-later
"""Remesh and cancel operators.

A run is a `Job`: the mesh is snapshotted on the main thread, the native call
runs in a memory-limited process managed by a worker thread, and the result is
turned into a new object back on the main thread. At most one job runs at a time.
"""

import array
import threading
import time

import bpy

from . import bridge, mesh_io, props, transfer, wording, worker

_active_job = None


class Job:
    def __init__(self, snapshot, kwargs, scene, warnings=()):
        self.snapshot = snapshot
        self.kwargs = kwargs
        # Set when the job is dropped (undo, file load, unregister): its result
        # must never reach the scene.
        self.discarded = False
        self.collected = False
        self.scene_name = scene.name
        self.scene_pointer = scene.as_pointer()
        # Warnings found before the run (selection, transform), as (message, hint).
        self.preflight = list(warnings)
        # Warnings about the object's scale, shown only if the result is mirrored.
        self.mirror_warnings = []
        # Also build the intermediate meshes (Show Intermediate Steps).
        self.show_steps = False
        # The object remeshed, and (replace, hide, select) as set when the run started.
        self.source = None
        self.placement = (False, False, False)
        self.control = worker.Control()
        self.result = None
        self.error = None
        # The attribute-transfer mapping, or why it failed (the result still lands).
        self.mapping = None
        self.transfer_error = None
        self.started = time.monotonic()
        self.thread = threading.Thread(target=self._work, name="QuadLoom job", daemon=True)

    def _work(self):
        try:
            data = self.snapshot.transfer
            mapping = None if data is None else {
                key: array.array("I", value.tobytes()) if value is not None else None
                for key, value in (("corner_keys", data.corner_keys), ("face_keys", data.face_keys))
            }
            response = worker.run(self.snapshot.positions, self.snapshot.indices, self.control,
                                  mapping=mapping, **self.kwargs)
            self.result, self.mapping = response["result"], response["mapping"]
            self.transfer_error = response["transfer_error"]
        except Exception as e:  # every failure is reported, never re-raised into Blender
            self.error = e

    def matches_scene(self, scene):
        return scene is not None and scene.as_pointer() == self.scene_pointer

    @property
    def done(self):
        return not self.thread.is_alive()

    def elapsed_ms(self):
        return (time.monotonic() - self.started) * 1000.0


def job_running():
    """Reserve the operator until the active result is collected or discarded."""
    if _active_job is not None and not _active_job.matches_scene(bpy.context.scene):
        discard_active_job()
        clear_cache()
    return _active_job is not None


# The last run's work before the quad stage, for Quick Re-run. The backend
# checks it matches (same mesh, same settings outside the quad stage) before
# reusing it. Freed on file load, unregister, or when Quick Re-run is off.
_cache = None


def _rerun_cache(settings):
    global _cache
    if not settings.quick_rerun:
        clear_cache()
        return None
    if _cache is None:
        _cache = worker.Cache()
    return _cache


def clear_cache():
    global _cache
    if _cache is not None:
        _cache.clear()
    _cache = None


# A result's source (an ID property on the result) and a source's last result (on the source).
SOURCE_KEY = "quadloom_source"
RESULT_KEY = "quadloom_result"

# How much of a run each stage takes, roughly (stage timings over the benchmark): the
# progress bar's share for each.
STAGE_WEIGHTS = {
    "validate": 1, "repair": 2, "features": 3, "prep_remesh": 25, "field": 3, "frame": 2,
    "trace": 8, "layout": 1, "quantize": 15, "patterns": 3, "map": 1, "smooth": 10,
    "attempts": 22, "output": 2, "transfer": 2,
}


def result_source(obj, scene=None):
    """The source `obj` is the last QuadLoom result of, if that source still exists (and is in
    `scene`, when given); else None. A copy of a result is not its source's last result."""
    if obj is None:
        return None
    try:
        source = obj.get(SOURCE_KEY)
        if not isinstance(source, bpy.types.Object) or source.type != "MESH" or source.get(RESULT_KEY) != obj:
            return None
        if scene is not None and scene.objects.get(source.name) is not source:
            return None
    except ReferenceError:
        return None
    return source


def remesh_target(context):
    """The object Remesh and Detect Settings work on: the active object, or, if it is the last
    result of a source still in the scene, that source (hidden after the run by default)."""
    obj = context.active_object
    return result_source(obj, context.scene) or obj


def progress_fraction(job):
    """How far the whole run is, 0 to 1, from the stage it is in and how far that stage is."""
    stage, fraction = job.control.progress()
    order = list(STAGE_WEIGHTS)
    if stage not in STAGE_WEIGHTS:
        return 0.0
    done = sum(STAGE_WEIGHTS[s] for s in order[: order.index(stage)])
    total = sum(STAGE_WEIGHTS.values())
    return max(0.0, min(1.0, (done + STAGE_WEIGHTS[stage] * max(0.0, min(1.0, fraction))) / total))


def active_progress():
    """The running job's (overall fraction, status text), or None."""
    job = _active_job
    if job is None or job.done:
        return None
    return progress_fraction(job), progress_message(job)


class _shown:
    """Shows a hidden object while the block runs, so the depsgraph evaluates it."""

    def __init__(self, obj, context):
        self.obj, self.context, self.hidden = obj, context, False

    def __enter__(self):
        if self.obj is None:
            return self
        try:
            self.hidden = self.obj.hide_get()
            if self.hidden:
                self.obj.hide_set(False)
                self.context.view_layer.update()
        except RuntimeError:  # not in the active view layer
            self.hidden = False
        return self

    def __exit__(self, *exc):
        if self.hidden:
            try:
                self.obj.hide_set(True)
            except RuntimeError:
                pass
        return False


def progress_message(job):
    """The running status: the stage and how far it is, e.g. "Quick Re-run: Quad Sizes… 60%"."""
    stage, fraction = job.control.progress()
    text = f"{wording.stage_name(stage)}… {fraction:.0%}"
    cache = job.kwargs.get("cache")
    # The cache's flag belongs to this run once progress has left the first stage.
    if cache is not None and stage != "validate" and cache.reusing():
        text = f"Quick Re-run: {text}"
    return text


def start_job(context):
    """Snapshots the active object and starts a job. Raises on bad input."""
    global _active_job
    if job_running():
        raise RuntimeError("a QuadLoom run is already in progress")
    settings = context.scene.quadloom
    obj = remesh_target(context)
    if obj is not None and obj.mode == "EDIT":
        # Edit Mode changes reach the mesh data only when flushed.
        obj.update_from_editmode()
    preflight = preflight_warnings(context, settings, obj)
    mirror_warnings = scale_warnings(obj, settings)
    keep = transfer.Options.from_settings(settings) if settings.keep_attributes else None
    with _shown(obj, context):
        snapshot = mesh_io.extract(obj, context.evaluated_depsgraph_get(), settings.max_faces, keep)
    kwargs = {"max_faces": settings.max_faces, "memory_limit_mb": settings.worker_memory_mb,
              "runtime": (worker.python_executable(), worker.native_path()),
              "params": props.run_params(settings), **snapshot.feature_kwargs()}
    if settings.debug_fault and bridge.build_info().get("fault_injection"):
        kwargs["fault"] = settings.debug_fault
    cache = _rerun_cache(settings)
    if cache is not None:
        kwargs["cache"] = cache
    job = Job(snapshot, kwargs, context.scene, preflight)
    job.mirror_warnings = mirror_warnings
    job.show_steps = settings.show_steps
    job.source = obj
    job.placement = (settings.replace_result, settings.hide_source, settings.select_result)
    last = context.scene.quadloom_last_run
    last.status, last.message, last.stage, last.hint = "RUNNING", "Starting…", "", ""
    last.faces_in, last.faces_out, last.elapsed_ms, last.report_json = snapshot.face_count, 0, 0.0, ""
    last.quads_out = 0
    last.target_quads = 0
    last.reused = False
    last.repair_summary, last.feature_summary, last.remesh_summary, last.field_summary = "", "", "", ""
    last.trace_summary, last.frame_summary, last.quad_summary = "", "", ""
    last.symmetry_summary = ""
    last.warnings = ""
    _active_job = job
    try:
        job.thread.start()
    except Exception:
        _active_job = None
        last.status, last.message = "ERROR", "Could not start the worker thread"
        raise
    return job


def finish_job(context, job):
    """Applies a finished job's outcome on the main thread. Returns the operator result set."""
    global _active_job
    if job.collected:
        return {"CANCELLED"}, ("INFO", "QuadLoom: Run already collected")
    if job.discarded or not job.matches_scene(context.scene):
        if _active_job is job:
            discard_active_job()
        return {"CANCELLED"}, ("INFO", "QuadLoom: Run dropped")
    if not job.done:
        job.control.cancel()
        return {"CANCELLED"}, ("INFO", "QuadLoom: Run still stopping")
    job.collected = True
    if _active_job is job:
        _active_job = None
    last = context.scene.quadloom_last_run
    last.elapsed_ms = job.elapsed_ms()
    error = job.error
    if job.control.is_cancelled():
        error = worker.WorkerCancelled("cancelled by user", job.control.progress()[0])
    if error is None:
        replace, hide, select = job.placement
        source = _living(job.source)
        previous = _last_result(source, context.scene) if replace and source is not None else None
        try:
            obj = mesh_io.build_result(job.snapshot, job.result, context.scene, replace=previous)
        except Exception as e:  # building the object failed; report, don't crash
            error = e
        else:
            if source is not None:
                obj[SOURCE_KEY] = source
                source[RESULT_KEY] = obj
            last.status, last.message = "OK", f"{'Updated' if previous is not None else 'Created'} {obj.name}"
            last.faces_out = len(obj.data.polygons)
            sides = array.array("i", [0]) * len(obj.data.polygons)
            obj.data.polygons.foreach_get("loop_total", sides)
            last.quads_out = sides.count(4)
            last.target_quads = (job.result.get("quads") or {}).get("report", {}).get("target_quads", 0)
            last.report_json = obj["quadloom_report"]
            last.reused = bool(job.result.get("reused"))
            last.repair_summary = repair_summary(job.result["repair"])
            last.feature_summary = feature_summary(job.result["features"])
            last.remesh_summary = remesh_summary(job.result.get("remesh"), job.kwargs["params"]["remesh"]["enabled"])
            last.field_summary = field_summary(job.result.get("field"))
            last.frame_summary = frame_summary(job.result.get("frame"))
            last.trace_summary = trace_summary(job.result.get("trace"))
            last.quad_summary = quad_summary(job.result.get("quads"), job.result.get("quad_error"))
            last.symmetry_summary = symmetry_summary(job.result.get("symmetry"))
            warnings = job.preflight + [(w["message"], w.get("hint") or "") for w in job.result.get("warnings", [])]
            if any((job.result.get("symmetry") or {}).get("axes") or ()):
                warnings += job.mirror_warnings
            warnings += _apply_transfer(obj, job)
            if job.show_steps:
                try:
                    steps = mesh_io.build_steps(job.snapshot, job.result, context.scene)
                except Exception as e:  # the steps are extras: report, keep the result
                    warnings.append((f"The intermediate steps could not be shown ({e})", ""))
                else:
                    last.message += f" and {len(steps)} hidden steps in \"{mesh_io.STEPS_COLLECTION}\""
            last.warnings = "\n".join(f"{m}\t{h}" for m, h in warnings)
            _place(context, source, obj, hide, select)
            title = "QuadLoom (Quick Re-run)" if last.reused else "QuadLoom"
            if warnings:
                more = f" (+{len(warnings) - 1} more, see the panel)" if len(warnings) > 1 else ""
                return {"FINISHED"}, ("WARNING", f"{title}: {wording.sentence(warnings[0][0])}{more}")
            return {"FINISHED"}, ("INFO", f"{title}: {last.message} ({last.faces_out:,} faces)")

    cancelled = isinstance(error, (bridge.CancelledError, worker.WorkerCancelled))
    last.status = "CANCELLED" if cancelled else "ERROR"
    last.message = wording.sentence(str(error))
    last.stage = getattr(error, "stage", None) or ""
    last.hint = wording.sentence(getattr(error, "hint", None) or "")
    if cancelled:
        return {"CANCELLED"}, ("INFO", "QuadLoom: Cancelled")
    return {"CANCELLED"}, ("ERROR", f"QuadLoom failed: {last.message}")


def _living(obj):
    """`obj` if it still exists, else None (an object removed during the run)."""
    try:
        return obj if obj is not None and obj.name in bpy.data.objects else None
    except ReferenceError:
        return None


def _last_result(source, scene):
    """The result `source` made last, if it still exists in `scene` and still names `source`."""
    previous = source.get(RESULT_KEY)
    if not isinstance(previous, bpy.types.Object) or previous.type != "MESH":
        return None
    if scene.objects.get(previous.name) is not previous or previous.get(SOURCE_KEY) != source:
        return None
    return previous


def _place(context, source, obj, hide, select):
    """Hides the source and selects the result, as the settings ask, in Object Mode (in Edit
    Mode the scene is left as it is). Never raises."""
    if context.mode != "OBJECT":
        return
    if hide and source is not None and source is not obj:
        try:
            source.hide_set(True)
        except RuntimeError:  # not in the active view layer
            pass
    if select:
        try:
            for other in list(context.selected_objects):
                other.select_set(False)
            obj.select_set(True)
            context.view_layer.objects.active = obj
        except RuntimeError:
            pass


def _apply_transfer(obj, job):
    """Puts the kept attributes on the result. Returns warnings; never raises."""
    if job.snapshot.transfer is None:
        return []
    hint = "The result was created without them"
    if job.transfer_error is not None:
        return [(f"Attributes could not be transferred ({job.transfer_error})", hint)]
    try:
        return transfer.apply(obj, job.snapshot.transfer, job.snapshot.indices, job.snapshot.material, job.mapping)
    except Exception as e:  # the result stays, perhaps with some attributes
        return [(f"Some attributes could not be transferred ({e})", "")]


def _count(count, noun):
    """'1 patch', '3 patches': a count with its noun in the right number."""
    if noun.endswith("y") and noun[-2:-1] not in "aeiou":
        plural = noun[:-1] + "ies"
    else:
        plural = noun + ("es" if noun.endswith(("s", "sh", "ch", "x")) else "s")
    return f"{count:,} {noun if count == 1 else plural}"


def repair_summary(repair):
    """One line describing what cleanup changed, e.g. "Cleanup: Welded 812 Vertices, 2 Parts"."""
    parts = []
    removed = repair["removed_repeated"] + repair["removed_zero_area"] + repair["removed_duplicates"]
    for count, text in (
        (repair["welded_vertices"], "welded {} vertices"),
        (removed, "removed {} degenerate faces"),
        (repair["split_non_manifold_edges"], "split {} non-manifold edges"),
        (repair["split_non_manifold_vertices"], "split {} non-manifold vertices"),
        (repair["flipped_faces"], "flipped {} faces"),
        (repair["cut_edges"], "cut {} edges to fix orientation"),
        (repair["skipped_small_components"], "skipped {} tiny parts"),
    ):
        if count:
            parts.append(text.format(f"{count:,}"))
    parts.append(_count(repair["components"], "part"))
    return wording.title("Cleanup: " + (", ".join(parts) if len(parts) > 1 else f"none needed, {parts[0]}"))


def remesh_summary(remesh, enabled):
    """E.g. "Prep Remesh: 268,686 → 21,414 Triangles"."""
    if not enabled or not remesh:
        return "Prep Remesh: Off"
    return wording.title(f"Prep Remesh: {remesh['input_faces']:,} → {_count(remesh['output_faces'], 'triangle')}")


def field_summary(field):
    """One line about the cross field, e.g. "Cross Field: 32 Singularities, Follows Curvature"."""
    if not field:
        return "Cross Field: Off"
    report = field["report"]
    text = f"Cross Field: {_count(report['singularities'], 'singularity')}"
    if report["curvature_aligned"]:
        text += ", follows curvature"
    if report["fallback_parts"]:
        text += f", {_count(report['fallback_parts'], 'part')} used the fallback field"
    return wording.title(text)


def frame_summary(frame):
    """One line about the rectangular frame, e.g. "Quad Shape: Rotated ≤ 23.7°, Size 0.70–1.91×, …"."""
    return wording.title("Quad Shape: " + _frame_details(frame))


def _frame_details(frame):
    if not frame:
        return "off"
    if frame["solved_parts"] == 0:
        if frame["fallback_parts"]:
            text = "kept the regular field (the field could not be made rectangular)"
        else:
            text = "no part was large enough to shape"
    else:
        text = (
            f"rotated ≤ {frame['max_rotation_deg']:.1f}°, size {frame['size_p5']:.2f}–{frame['size_p95']:.2f}×, "
            f"stretch {frame['stretch_p50']:.1f} (p95 {frame['stretch_p95']:.1f})"
        )
        if frame["fallback_parts"]:
            text += f"; kept the regular field on {_parts(frame['fallback_parts'])}"
    if frame["skipped_parts"]:
        text += f"; {_parts(frame['skipped_parts'])} too large"
    return text


def _parts(count):
    return _count(count, "part")


def trace_summary(trace):
    """One line about the patch layout, e.g. "Patch Layout: 312 Patches (4 Need Fixing)"."""
    if not trace:
        return "Patch Layout: Off"
    report = trace["report"]
    text = f"Patch Layout: {_count(report['patches'], 'patch')}"
    if report["unsolved"]:
        unsolved = report["unsolved"]
        text += f" ({unsolved:,} {'needs' if unsolved == 1 else 'need'} fixing)"
    if report["seams"]:
        text += f", {_count(report['seams'], 'seam')}"
    return wording.title(text)


def quad_summary(quads, error=None):
    """One line about the quad mesh, e.g. "Quads: 1,234 (310 Grid, 40 Center Patches)"."""
    if error:
        return f"Quads: Failed, Showing the Patch Layout ({wording.sentence(error)})"
    if not quads:
        return "Quads: Off"
    report = quads["report"]
    target = report.get("target_quads", 0)
    parts = [f"{report['grid_patches']:,} grid", f"{report['center_patches']:,} center"]
    if report["split_patches"]:
        parts.append(f"{report['split_patches']:,} split")
    if report.get("bridge_patches"):
        parts.append(f"{report['bridge_patches']:,} bridged")
    if report["fan_patches"]:
        parts.append(f"{report['fan_patches']:,} fallback")
    text = f"Quads: {report['quads']:,} (" + ", ".join(parts) + " patches)"
    if report["kept_patches"]:
        kept = report["kept_patches"]
        text += f"; {_count(kept, 'patch')} kept as triangles"
    if target:
        delta = 100.0 * (report["quads"] - target) / target
        text += f"; Target {target:,}, {delta:+.1f}%"
    attempts = report.get("attempts", 1)
    if attempts > 1:
        # "Best of 4 Layouts: 5 of 12 Parts Took Another" (a part is tried again only where a
        # later layout differs from its first).
        text += f"; Best of {attempts} Layouts"
        if report.get("parts_retried"):
            text += f": {report.get('parts_improved', 0):,} of {_count(report['parts_retried'], 'part')} took another"
    return wording.title(text)


def preflight_warnings(context, settings, obj=None):
    """Warnings Blender knows about before the run: (message, hint) pairs. `obj` is the object
    remeshed (the active one, or the source of the active result)."""
    warnings = []
    obj = obj if obj is not None else context.active_object
    active = context.active_object
    selected = [o for o in context.selected_objects if o is not obj and o is not active]
    if selected:
        warnings.append(("Only the active object is remeshed; other selected objects are ignored", ""))
    return warnings


def scale_warnings(obj, settings):
    """Warnings about `obj`'s scale that matter only if the result is mirrored.

    Shown after the run, and only when it found or was given a plane: with Auto Detect on by
    default they would otherwise appear for every scaled object.
    """
    warnings = []
    symmetric = settings.symmetry_auto or settings.symmetry_x or settings.symmetry_y or settings.symmetry_z
    if obj is not None and symmetric:
        scale = obj.matrix_world.to_scale()
        if min(scale) < 0:
            warnings.append(("The object is mirrored by a negative scale: symmetry uses its own (local) axes",
                             "Apply the scale (Ctrl+A) to work in the axes you see"))
        elif max(scale) > 1.0001 * min(scale):
            warnings.append(("The object has a non-uniform scale: symmetry uses its own (local) axes",
                             "Apply the scale (Ctrl+A) to work in the axes you see"))
    return warnings


def symmetry_summary(symmetry):
    """One line about symmetry, e.g. "Symmetry: Mirrored X, Z (Auto, Asymmetry 0.12%)"; empty when off."""
    if not symmetry:
        return ""
    skipped = symmetry.get("skipped")
    if skipped and skipped.startswith("no symmetry plane found"):
        # Auto Detect's answer for an asymmetric mesh, with the detail when one side has something extra.
        detail = skipped.partition(":")[2].strip()
        return wording.title("Symmetry: no mirror plane" + (f" ({detail})" if detail else ""))
    if skipped and skipped.startswith("no quad mesh is built"):
        return ""
    if skipped:
        return f"Symmetry: Skipped ({wording.sentence(skipped)})"
    axes = [name for name, on in zip("XYZ", symmetry["axes"]) if on]
    text = "Symmetry: mirrored " + ", ".join(axes)
    measured = [a for a, on in zip(symmetry["asymmetry"], symmetry["axes"]) if on and a >= 0]
    if measured:
        text += f" (auto, asymmetry {100 * max(measured):.2f}%)"
    return wording.title(text)


def feature_summary(features):
    """E.g. "Sharp Features: 266 Edges, 56 Corners"."""
    return wording.title(
        f"Sharp Features: {_count(features['edges'], 'edge')}, {_count(features['corners'], 'corner')}"
    )


def cancel_active_job(join_timeout=None):
    """Requests cancellation of the running job, optionally waiting for its thread."""
    job = _active_job
    if job is None:
        return
    job.control.cancel()
    if join_timeout is not None:
        job.thread.join(join_timeout)


def discard_active_job(join_timeout=5.0):
    """Cancels, waits for, and forgets the active job; its result is never used."""
    if _active_job is not None:
        _active_job.discarded = True
        scene = bpy.data.scenes.get(_active_job.scene_name)
        if _active_job.matches_scene(scene) and hasattr(scene, "quadloom_last_run"):
            scene.quadloom_last_run.status = "CANCELLED"
            scene.quadloom_last_run.message = "The run was dropped (undo or file change)"
    _discard(join_timeout)


def _discard(join_timeout=5.0):
    """Cancels, waits for, and forgets the active job. Its result (if any) is dropped.

    Used when the context the job belongs to goes away: the add-on being
    disabled, or a different .blend being loaded.
    """
    global _active_job
    cancel_active_job(join_timeout)
    _active_job = None


@bpy.app.handlers.persistent
def _on_load_pre(*_args):
    discard_active_job()
    clear_cache()


@bpy.app.handlers.persistent
def _on_undo_pre(*_args):
    # Undo/redo restores an older scene: a running job's result would land in
    # it out of place, so the job is dropped (cancelled without waiting long).
    if job_running():
        discard_active_job(join_timeout=0.5)


def _redraw_panels(context):
    for window in context.window_manager.windows:
        for area in window.screen.areas:
            if area.type == "VIEW_3D":
                area.tag_redraw()


class QUADLOOM_OT_remesh(bpy.types.Operator):
    bl_idname = "quadloom.remesh"
    bl_label = "Remesh"
    bl_description = ("Remesh the active object into a quad mesh (with a result selected, its source). "
                      "The original is left untouched")
    # UNDO: the step is pushed when the modal operator returns FINISHED, so
    # Ctrl+Z removes exactly the result object. No REGISTER: "Adjust Last
    # Operation" would re-run the background job synchronously, which a modal
    # operator can't do safely.
    bl_options = {"UNDO"}

    _timer = None
    _job = None

    @classmethod
    def poll(cls, context):
        if not bridge.available():
            cls.poll_message_set(f"QuadLoom backend unavailable: {bridge.unavailable_reason}")
            return False
        if job_running():
            cls.poll_message_set("A QuadLoom run is already in progress")
            return False
        obj = remesh_target(context)
        if obj is None or obj.type != "MESH":
            cls.poll_message_set("Select a mesh object")
            return False
        # Faces may come from modifiers alone (Screw, Geometry Nodes, …); the
        # evaluated mesh is checked when the run starts.
        if len(obj.data.polygons) == 0 and not obj.modifiers:
            cls.poll_message_set("The active mesh has no faces")
            return False
        return True

    def execute(self, context):
        try:
            self._job = start_job(context)
        except Exception as e:
            last = context.scene.quadloom_last_run
            last.status, last.message, last.stage, last.hint = "ERROR", str(e), "validate", ""
            self.report({"ERROR"}, f"QuadLoom could not start: {e}")
            return {"CANCELLED"}
        try:
            wm = context.window_manager
            self._timer = wm.event_timer_add(0.1, window=context.window)
            wm.modal_handler_add(self)
        except Exception as e:
            self._remove_timer(context)
            discard_active_job()
            self.report({"ERROR"}, f"QuadLoom could not start its progress timer: {e}")
            return {"CANCELLED"}
        return {"RUNNING_MODAL"}

    def modal(self, context, event):
        job = self._job
        if not job.matches_scene(context.scene) and _active_job is job:
            discard_active_job()
            clear_cache()
        if job.discarded:
            # Dropped by undo, a file load or unregistering: never build its result.
            self._remove_timer(context)
            return {"CANCELLED"}
        if _active_job is not job:
            # The job was discarded underneath us (add-on disabled, file loaded).
            self._remove_timer(context)
            return {"CANCELLED"}
        if event.type == "ESC" and event.value == "PRESS":
            job.control.cancel()
        if event.type != "TIMER":
            return {"PASS_THROUGH"}
        if not job.done:
            context.scene.quadloom_last_run.message = progress_message(job)
            _redraw_panels(context)
            return {"RUNNING_MODAL"}
        self._remove_timer(context)
        result, (level, message) = finish_job(context, job)
        self.report({level}, message)
        _redraw_panels(context)
        return result

    def cancel(self, context):
        # Blender calls this when it drops a running modal operator (file load,
        # window closed). Stop the job and release the add-on for the next run.
        self._remove_timer(context)
        if _active_job is self._job:
            discard_active_job()

    def _remove_timer(self, context):
        if self._timer is not None:
            context.window_manager.event_timer_remove(self._timer)
            self._timer = None


class QUADLOOM_OT_cancel(bpy.types.Operator):
    bl_idname = "quadloom.cancel"
    bl_label = "Cancel"
    bl_description = "Stop the running QuadLoom job"

    @classmethod
    def poll(cls, context):
        return job_running()

    def execute(self, context):
        cancel_active_job()
        return {"FINISHED"}


def _run_job_blocking(context, timeout_s=30.0, on_started=None):
    """Test hook for headless Blender (no event loop): start, wait, finish.

    `on_started(job)` runs on the main thread right after the worker starts, so a
    test can cancel, delete objects, or check `poll()` while the job is in flight.
    """
    job = start_job(context)
    if on_started is not None:
        on_started(job)
    job.thread.join(timeout_s)
    if not job.done:
        job.control.cancel()
        job.thread.join(5.0)
    return finish_job(context, job)


def detection_is_current(context):
    """Whether the stored detection is of the active object as it is now."""
    detection = getattr(context.scene, "quadloom_detection", None)
    obj = remesh_target(context)
    if detection is None or not detection.valid or obj is None or obj.type != "MESH":
        return False
    return (detection.object_name == obj.name
            and detection.fingerprint == props.detection_fingerprint(obj, context.scene.quadloom))


def detection_suggests_symmetry(context):
    """Whether the stored detection found a mirror plane that Symmetry isn't set to find.

    Never a suggestion to turn Symmetry off: a mesh without a plane leaves the setting alone.
    """
    detection, settings = context.scene.quadloom_detection, context.scene.quadloom
    return detection.symmetry and not settings.symmetry_auto


def detection_differs(context):
    """Whether applying the stored detection would change a setting."""
    detection, settings = context.scene.quadloom_detection, context.scene.quadloom
    return (detection.use_angle != settings.use_angle or abs(detection.min_fold - settings.min_fold) > 1e-6
            or detection_suggests_symmetry(context))


class QUADLOOM_OT_detect(bpy.types.Operator):
    bl_idname = "quadloom.detect"
    bl_label = "Detect Settings"
    bl_description = ("Read the active mesh's crease lines and mirror planes and suggest Sharp Edges "
                      "and Symmetry settings for it. Nothing changes until you apply the suggestion")

    @classmethod
    def poll(cls, context):
        return QUADLOOM_OT_remesh.poll(context)

    def execute(self, context):
        settings, detection = context.scene.quadloom, context.scene.quadloom_detection
        obj = remesh_target(context)
        detection.valid = False
        try:
            if obj.mode == "EDIT":
                obj.update_from_editmode()
            with _shown(obj, context):
                snapshot = mesh_io.extract(obj, context.evaluated_depsgraph_get(), settings.max_faces)
            advice = bridge.advise(snapshot.positions, snapshot.indices, bridge.new_control(),
                                   max_faces=settings.max_faces, params=props.run_params(settings),
                                   **snapshot.feature_kwargs())
        except Exception as e:
            self.report({"ERROR"}, f"QuadLoom could not read the mesh: {e}")
            return {"CANCELLED"}
        detection.object_name = obj.name
        detection.fingerprint = props.detection_fingerprint(obj, settings)
        detection.kind = advice["kind"]
        detection.lines = advice["lines"]
        detection.form_lines = advice["form_lines"]
        detection.form_share = advice["form_share"]
        detection.scraps = advice["scraps"]
        detection.scrap_fold_deg = advice["scrap_fold_deg"]
        detection.use_angle = advice["use_angle"]
        detection.min_fold = advice["min_fold"]
        found = list(advice["mirror_axes"])
        detection.mirror_axes = found
        detection.mirror_asymmetry = max((a for a, on in zip(advice["mirror_asymmetry"], found) if on), default=0.0)
        detection.mirror_worst = max((w for w, on in zip(advice["mirror_worst"], found) if on), default=0.0)
        detection.symmetry = advice["symmetry"]
        detection.valid = True
        _redraw_panels(context)
        self.report({"INFO"}, f"QuadLoom: {wording.kind(detection.kind)[0]}")
        return {"FINISHED"}


class QUADLOOM_OT_apply_detected(bpy.types.Operator):
    bl_idname = "quadloom.apply_detected"
    bl_label = "Apply Suggested Settings"
    bl_description = ("Set Sharp Edges and Ignore Faint Creases to what Detect Settings suggested, "
                      "and turn on Symmetry's Auto Detect if it found a mirror plane")
    bl_options = {"UNDO"}

    @classmethod
    def poll(cls, context):
        if not detection_is_current(context):
            cls.poll_message_set("Detect the active mesh's settings first")
            return False
        return True

    def execute(self, context):
        settings, detection = context.scene.quadloom, context.scene.quadloom_detection
        settings.use_angle = detection.use_angle
        settings.min_fold = detection.min_fold
        if detection.symmetry:
            settings.symmetry_auto = True
        _redraw_panels(context)
        self.report({"INFO"}, "QuadLoom: suggested settings applied")
        return {"FINISHED"}


classes = (QUADLOOM_OT_remesh, QUADLOOM_OT_cancel, QUADLOOM_OT_detect, QUADLOOM_OT_apply_detected)


def register_handlers():
    if _on_load_pre not in bpy.app.handlers.load_pre:
        bpy.app.handlers.load_pre.append(_on_load_pre)
    for handlers in (bpy.app.handlers.undo_pre, bpy.app.handlers.redo_pre):
        if _on_undo_pre not in handlers:
            handlers.append(_on_undo_pre)


def unregister_handlers():
    discard_active_job()
    clear_cache()
    if _on_load_pre in bpy.app.handlers.load_pre:
        bpy.app.handlers.load_pre.remove(_on_load_pre)
    for handlers in (bpy.app.handlers.undo_pre, bpy.app.handlers.redo_pre):
        if _on_undo_pre in handlers:
            handlers.remove(_on_undo_pre)
