"""Reduce the source head in Blender, transferring action fields and protecting the eyelid margins."""

from pathlib import Path
import sys

import bpy
import numpy as np


def reduce(source, destination):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    with np.load(source) as master:
        points = master["points"]
        mesh = bpy.data.meshes.new("Head with facial action fields")
        mesh.from_pydata(points.tolist(), [], master["faces"].tolist())
        mesh.update()
        obj = bpy.data.objects.new("Runtime head", mesh)
        bpy.context.collection.objects.link(obj)
        for label in ("Skin", "Lip", "Mouth", "Lid"):
            mesh.materials.append(bpy.data.materials.new(label))
        for face, region in zip(mesh.polygons, master["regions"]):
            face.material_index = int(region)
        units = [
            name for name in master.files if name not in ("points", "faces", "regions")
        ]
        for name in units:
            attr = mesh.attributes.new(name, "FLOAT_VECTOR", "POINT")
            attr.data.foreach_set("vector", master[name].ravel())
        protect = obj.vertex_groups.new(name="Facial articulation")
        for i, (x, y, z) in enumerate(points):
            eyelid = 0.14 < abs(x) < 0.51 and 7.20 < y < 7.40 and z > 1.28
            lip = abs(x) < 0.27 and 6.45 < y < 6.75 and z > 1.39
            if eyelid or lip:
                protect.add([i], 1.0, "REPLACE")
        modifier = obj.modifiers.new(
            "Concentrate topology at the expression loops", "DECIMATE"
        )
        modifier.ratio = 0.47
        modifier.vertex_group = protect.name
        modifier.invert_vertex_group = True
        modifier.vertex_group_factor = 3.0
        modifier.use_collapse_triangulate = True
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.modifier_apply(modifier=modifier.name)
        mesh = obj.data
        compact = {
            "points": np.array([v.co[:] for v in mesh.vertices], dtype="f4"),
            "faces": np.array([p.vertices[:] for p in mesh.polygons], dtype="u2"),
            "regions": np.array([p.material_index for p in mesh.polygons], dtype="u1"),
        }
        for name in units:
            values = np.empty((len(mesh.vertices), 3), dtype="f4")
            mesh.attributes[name].data.foreach_get("vector", values.ravel())
            compact[name] = values
        np.savez_compressed(destination, **compact)
        print("Runtime head", len(mesh.vertices), len(mesh.polygons), "triangles")


if __name__ == "__main__":
    reduce(*(Path(p) for p in sys.argv[sys.argv.index("--") + 1 :]))
