"""Save the editable neutral head, corrective expression shapes and non-destructive sculpt subdivision."""

from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from factory import recipes
from generators.humanoid.survivor import atlas, groom, head, hair
from generators.sculpt import bake
from generators.humanoid.survivor.patches import Patches


def main(destination):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    recipe = recipes.load("human_base")["sections"]
    patch = Patches(2)
    head.build(patch, recipe["anatomy"], master=True)
    hair.build(patch, recipe["anatomy"], 0, 0)
    patch.close_boundaries()
    # The source preserves the sculpt-friendly quads. The Factory triangulates only the runtime copy.
    mesh = bpy.data.meshes.new("Anatomy and scalp")
    mesh.from_pydata(patch.vertices, [], patch.faces)
    mesh.update()
    layer = mesh.uv_layers.new(name="Survivor atlas")
    for face, uv in zip(mesh.polygons, patch.uv):
        face.use_smooth = True
        face.material_index = int(face.index in patch.filament_faces)
        for index, point in zip(face.loop_indices, uv):
            layer.data[index].uv = point
    obj = bpy.data.objects.new("Explorer head – expression sculpt", mesh)
    bpy.context.collection.objects.link(obj)
    appearance = recipe["appearance"]
    maps = bake.images(1024)
    obj.data.materials.append(bake.runtime_material(maps))
    atlas.integrate(
        maps, appearance, recipe["anatomy"], 0, recipes.load("human_base")["seed"]
    )
    obj.data.materials.append(
        groom.material(appearance, recipes.load("human_base")["seed"])
    )
    obj.shape_key_add(name="Neutral")
    for name, offsets in patch.expressions.items():
        key = obj.shape_key_add(name=name)
        for index, delta in enumerate(offsets):
            key.data[index].co += Vector(delta)
    smooth = obj.modifiers.new("Sculpt subdivision", "SUBSURF")
    smooth.levels = 1
    smooth.render_levels = 2
    # Center the viewport on the asset without changing its rig-space coordinates.
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            area.spaces.active.region_3d.view_distance = 0.45
            area.spaces.active.region_3d.view_location = (0, 0, 1.64)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(destination), compress=True)


if __name__ == "__main__":
    main(Path(sys.argv[sys.argv.index("--") + 1]).resolve())
