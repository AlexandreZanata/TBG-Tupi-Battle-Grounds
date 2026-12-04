"""Bake the shared subdivided skull's tangent relief and occlusion into the facial UV chart."""

from pathlib import Path
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
from generators.humanoid.survivor import head
from generators.sculpt import bake


def surface(path, name, chart):
    with np.load(path) as source:
        points = head.fit(
            source["points"],
            {
                "muscularity": 0.56,
                "jaw_width": 1.035,
                "nose_length": 1.03,
                "face_width": 1.0,
            },
        )
        faces = source["faces"]
        # Internal mouth loops have their own material and cannot receive the outer facial chart.
        if chart:
            faces = faces[
                (source["regions"] != 2) & (points[faces, 1].mean(axis=1) < 0.012)
            ]
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(points.tolist(), [], faces.tolist())
        mesh.update()
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        if chart:
            layer = mesh.uv_layers.new(name="Face")
        for poly in mesh.polygons:
            poly.use_smooth = True
            if chart:
                for idx in poly.loop_indices:
                    layer.data[idx].uv = head.face_uv(
                        mesh.vertices[mesh.loops[idx].vertex_index].co
                    )
        return obj


def main(out):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 8
    low = surface(
        head.SOURCE.with_name("anatomical-head-runtime.npz"), "Runtime loops", True
    )
    high = surface(head.SOURCE, "Sculpt source", False)
    high.modifiers.new("Subdivided skin", "SUBSURF").render_levels = 2
    mat = bpy.data.materials.new("Sculpt bake target")
    mat.use_nodes = True
    low.data.materials.append(mat)
    target = mat.node_tree.nodes.new("ShaderNodeTexImage")
    mat.node_tree.nodes.active = target
    low.select_set(True)
    high.select_set(True)
    bpy.context.view_layer.objects.active = low
    channels = []
    for kind in ("NORMAL", "AO"):
        im = bpy.data.images.new(kind, width=512, height=256, alpha=False)
        im.colorspace_settings.name = "Non-Color"
        target.image = im
        bpy.ops.object.bake(
            type=kind,
            margin=4,
            use_selected_to_active=True,
            use_cage=True,
            cage_extrusion=0.003,
            max_ray_distance=0.014,
        )
        channels.append(bake.pixels(im))
    normal, ao = channels
    relief = np.stack((normal[:, :, 0], normal[:, :, 1], ao[:, :, 0]), axis=2)
    # Empty/outside texels remain neutral even if sampled by a filtered edge of the chart.
    invalid = (normal[:, :, 2] < 0.55) | (ao[:, :, 0] < 0.02)
    relief[invalid] = (0.5, 0.5, 1.0)
    out.write_bytes(bake.png_bytes(relief))


if __name__ == "__main__":
    main(Path(sys.argv[sys.argv.index("--") + 1]))
