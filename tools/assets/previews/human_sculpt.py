"""Compare the actual Cycles source body to its game surface, in matching rest-space clay lighting."""

from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from human_study import studio
from mounted import _load, _play


def render(path, output, sculpt):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    camera = studio(scene)
    if sculpt:
        bpy.ops.wm.ply_import(filepath=str(path))
        obj = bpy.context.object
    else:
        model = _load(path)
        _play(model, "-", 0)
        obj = next(x for x in model["objects"] if x.type == "MESH" and x.vertex_groups)
        # The right atlas belongs to the separately authored face, hands and garment patches.
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        uv = bm.loops.layers.uv.active
        patches = [f for f in bm.faces if all(loop[uv].uv.x > 0.5 for loop in f.loops)]
        bmesh.ops.delete(bm, geom=patches, context="FACES")
        bm.to_mesh(obj.data)
        bm.free()
    obj.data.calc_loop_triangles()
    (output.with_suffix(".txt")).write_text(f"{len(obj.data.loop_triangles)} triangles\n")
    mat = bpy.data.materials.new("Modeling clay")
    mat.use_nodes = True
    mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.23, 0.16, 0.105, 1)
    obj.data.materials.clear()
    obj.data.materials.append(mat)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    center = Vector((0, 0, 1.15))
    view = Vector((0.34, -1, 0.11)).normalized()
    camera.location = center + 3.5 * view
    camera.rotation_euler = (-view).to_track_quat("-Z", "Y").to_euler()
    camera.data.ortho_scale = 1.12
    scene.render.filepath = str(output)
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    high, game, directory = (Path(a).resolve() for a in sys.argv[sys.argv.index("--") + 1 :])
    directory.mkdir(parents=True, exist_ok=True)
    render(high, directory / "sculpt.png", True)
    render(game, directory / "game.png", False)
