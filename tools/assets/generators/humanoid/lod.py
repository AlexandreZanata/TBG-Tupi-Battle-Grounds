"""Produce the distant humanoid with a reduced weighted mesh and an atlas 256 px high."""

from pathlib import Path
import sys

import bmesh
import bpy

DISTANT_TRIANGLES = 4700


def main():
    high, low = map(Path, sys.argv[sys.argv.index("--") + 1:])
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    from exporters.gltf import export_glb
    bpy.ops.wm.read_factory_settings(use_empty=True)
    # Re-sample on the same 30 Hz grid as the authored actions.
    bpy.context.scene.render.fps = 30
    bpy.ops.import_scene.gltf(filepath=str(high), merge_vertices=True)
    for obj in list(bpy.data.objects):
        if obj.type != "MESH" or not obj.vertex_groups:
            continue
        # Beyond the near tier, the rest shape carries the silhouette without any expression buffers.
        has_expression_loops = obj.data.shape_keys is not None
        obj.shape_key_clear()
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0000005)
        if obj.data.name.startswith("Survivor runtime"):
            from generators.humanoid.survivor.cleanup import omit_nails
            omit_nails(bm)
        bm.to_mesh(obj.data)
        bm.free()
        bpy.context.view_layer.objects.active = obj
        modifier = obj.modifiers.new("Distant mesh", "DECIMATE")
        guidance = None
        if obj.data.name.startswith("Survivor runtime") and not has_expression_loops:
            from generators.humanoid.survivor.cleanup import protect_face
            guidance = protect_face(obj, modifier)
        # The distant level reads from 36 m and beyond, where a quarter of the near triangles hold the silhouette.
        triangles = sum(len(polygon.vertices) - 2 for polygon in obj.data.polygons)
        modifier.ratio = min(0.42, DISTANT_TRIANGLES / max(triangles, 1))
        modifier.use_collapse_triangulate = True
        bpy.ops.object.modifier_move_to_index(modifier=modifier.name, index=0)
        bpy.ops.object.modifier_apply(modifier=modifier.name)
        if obj.data.name.startswith("Survivor runtime"):
            from generators.humanoid.survivor.cleanup import clean_distant
            clean_distant(obj.data)
        # Quadric collapse extrapolates tiny UV deltas beyond a hair strip's border.
        for loop in obj.data.uv_layers.active.data:
            loop.uv = tuple(min(1.0, max(0.0, value)) for value in loop.uv)
        if guidance:
            obj.vertex_groups.remove(obj.vertex_groups[guidance])
        # Simplification interpolates/deletes weights. Keep normalized four-joint skinning.
        bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
        bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    for image in bpy.data.images:
        if image.type == "IMAGE" and min(image.size) > 256:
            # Keep the atlas aspect: the pilot's atlas is two squares wide.
            factor = min(image.size) // 256
            image.scale(image.size[0] // factor, image.size[1] // factor)
            image.pack()
    export_glb(low, {"export_tangents": True})


if __name__ == "__main__":
    main()
