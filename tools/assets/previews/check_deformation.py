"""Sample every exported clip against the bind mesh in Blender (ART-004).

    blender --background --factory-startup --python check_deformation.py -- \
        <species model directory> <report.json>

Counts are edge occurrences per frame. The minimum reference length of 3 mm
excludes near-zero edges. Ratios below 0.1 are candidates for visual review.
UV splits can repeat the same geometric edge in the export.
"""

import json
from pathlib import Path
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from creature_realism_studio import _load_glb, _play


def positions(obj):
    evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = evaluated.to_mesh()
    try:
        coords = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", coords)
        return coords.reshape((-1, 3))
    finally:
        evaluated.to_mesh_clear()


def edge_lengths(obj, edges):
    points = positions(obj)
    return np.linalg.norm(points[edges[:, 0]] - points[edges[:, 1]], axis=1)


def inspect(model):
    _play(model, None, 0)
    lengths = []
    for obj in model["meshes"]:
        edges = np.empty(len(obj.data.edges) * 2, dtype=np.int32)
        obj.data.edges.foreach_get("vertices", edges)
        edges = edges.reshape((-1, 2))
        reference = edge_lengths(obj, edges)
        keep = reference >= 0.003
        if keep.any():
            lengths.append((obj, edges[keep], reference[keep]))
    if not lengths or not model["strips"]:
        raise ValueError("Expected a rigged mesh and exported clips")

    result = {}
    scene = bpy.context.scene
    state = model["armature"].animation_data
    for name, strip in sorted(model["strips"].items()):
        state.action = strip.action
        if strip.action_slot is not None:
            state.action_slot = strip.action_slot
        first, last = (round(v) for v in strip.action.frame_range)
        peak, minimum, collapsed, invalid = 0.0, float("inf"), 0, 0
        for frame in range(first, last + 1):
            scene.frame_set(frame)
            bpy.context.view_layer.update()
            ratio = np.concatenate([edge_lengths(obj, edges) / rest for obj, edges, rest in lengths])
            finite = np.isfinite(ratio)
            invalid += int((~finite).sum())
            ratio = ratio[finite]
            collapsed += int((ratio < 0.1).sum())
            if len(ratio):
                peak = max(peak, float(np.percentile(ratio, 99)))
                minimum = min(minimum, float(np.percentile(ratio, 1)))
        result[name] = {
            "frames": last - first + 1, "p99_max": round(peak, 4),
            "p01_min": round(minimum, 4) if np.isfinite(minimum) else None,
            "collapsed": collapsed, "non_finite": invalid,
        }
    return result


def main():
    model_dir, report = map(Path, sys.argv[sys.argv.index("--") + 1:])
    lods = sorted(model_dir.glob("lod[0-3].glb"))
    if not lods:
        raise ValueError(f"No GLB LODs in {model_dir}")
    results = {}
    for lod in lods:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.context.scene.render.fps = 30
        results[lod.stem] = inspect(_load_glb(lod))
    report.write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()
