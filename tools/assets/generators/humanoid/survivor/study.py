"""Write the evaluated body sculpt before baking removes it; no review mesh enters the game export."""

import bpy


def save_sculpt(obj, path):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.wm.ply_export(
        filepath=str(path),
        export_selected_objects=True,
        apply_modifiers=True,
        export_normals=True,
        export_colors="NONE",
    )
