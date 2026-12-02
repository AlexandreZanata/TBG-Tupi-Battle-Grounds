"""Rebuild the editable Blender workshop or photograph an existing master on CPU.

blender -b -t 2 -P tools/assets/generators/ancestral_gateway/workshop.py -- --render-existing /tmp/blender.png
"""

import json
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from generators.ancestral_gateway import SOCKETS, assemble, ruin
from generators.ancestral_gateway.surfaces import SOURCE, bake


def move(ob, coll):
    for old in list(ob.users_collection):
        old.objects.unlink(ob)
    coll.objects.link(ob)


def group(label, parent):
    coll = bpy.data.collections.new(label)
    parent.children.link(coll)
    return coll


def authored_scene(archive=False):
    recipe_path = (
        SOURCE / "archived_gate_recipe.json" if archive else SOURCE.with_suffix(".json")
    )
    recipe = json.loads(recipe_path.read_text())
    bake(recipe["seed"])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    sockets = group("Gateway sockets", scene.collection)
    for distant in (False, True):
        assembly = assemble(recipe, distant=distant, with_sockets=not distant)
        layer = group(
            "Gateway distant" if distant else "Gateway near", scene.collection
        )
        # Editable solids retain their individual boundaries and chipped corners.
        for obj in assembly.objects:
            move(obj, layer)
        if distant:
            layer.hide_render = True
            layer.hide_viewport = True
        else:
            for name in SOCKETS if archive else ruin.SOCKETS:
                move(bpy.data.objects[name], sockets)
    for image in bpy.data.images:
        if image.filepath:
            image.filepath = "//" + Path(image.filepath).name
    bpy.context.preferences.filepaths.save_version = 0
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                region = area.spaces.active.region_3d
                region.view_distance = 12.5
                region.view_location = (0, 0, 2.0)
                region.view_rotation = (
                    Vector((0, 0, 2.0)) - Vector((5.0, -12, 6))
                ).to_track_quat("-Z", "Y")
                area.spaces.active.shading.color_type = "TEXTURE"
    bpy.ops.wm.save_as_mainfile(
        filepath=str(SOURCE / (recipe["id"] + ".blend")), compress=True
    )


def studio():
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 4
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 2
    scene.render.resolution_x = 1440
    scene.render.resolution_y = 900
    scene.render.resolution_percentage = 100
    world = bpy.data.worlds.new("Clouded sky")
    world.use_nodes = True
    sky = world.node_tree.nodes["Background"]
    sky.inputs[0].default_value = (0.29, 0.38, 0.42, 1)
    sky.inputs[1].default_value = 0.29
    scene.world = world
    bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0, -0.018))
    floor = bpy.context.object
    mat = bpy.data.materials.new("Studio | clay and duff under soft forest light")
    mat.use_nodes = True
    n = mat.node_tree.nodes
    l = mat.node_tree.links
    shader = n.get("Principled BSDF")
    shader.inputs["Roughness"].default_value = 0.94
    tex = n.new("ShaderNodeTexNoise")
    tex.inputs["Scale"].default_value = 1.25
    tex.inputs["Detail"].default_value = 5
    coords = n.new("ShaderNodeTexCoord")
    l.new(coords.outputs["Object"], tex.inputs["Vector"])
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position = 0.25
    ramp.color_ramp.elements[0].color = (0.032, 0.046, 0.034, 1)
    ramp.color_ramp.elements[1].position = 0.75
    ramp.color_ramp.elements[1].color = (0.085, 0.070, 0.041, 1)
    l.new(tex.outputs["Fac"], ramp.inputs[0])
    l.new(ramp.outputs[0], shader.inputs["Base Color"])
    fine = n.new("ShaderNodeTexNoise")
    fine.inputs["Scale"].default_value = 65
    l.new(coords.outputs["Object"], fine.inputs[0])
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.24
    bump.inputs["Distance"].default_value = 0.035
    l.new(fine.outputs[0], bump.inputs["Height"])
    l.new(bump.outputs[0], shader.inputs["Normal"])
    floor.data.materials.append(mat)

    def area(name, pos, target, power, size, color):
        light = bpy.data.lights.new(name, "AREA")
        light.energy = power
        light.shape = "DISK"
        light.size = size
        light.color = color
        ob = bpy.data.objects.new(name, light)
        scene.collection.objects.link(ob)
        ob.location = pos
        ob.rotation_euler = (
            (Vector(target) - ob.location).to_track_quat("-Z", "Y").to_euler()
        )

    area(
        "Warm break in cloud",
        (-4.2, -4.5, 8.0),
        (-0.3, 0, 1.6),
        1000,
        3.5,
        (1, 0.80, 0.59),
    )
    area("Sky fill", (4.0, -3.6, 5.5), (1, 0, 2.0), 560, 5, (0.58, 0.79, 0.93))
    area(
        "Low sunlight on crown",
        (0, 4.6, 6.1),
        (0, 0.0, 1.5),
        1400,
        4.3,
        (1, 0.71, 0.36),
    )
    bpy.ops.object.camera_add(location=(4.9, -18.2, 7.2))
    camera = bpy.context.object
    camera.rotation_euler = (
        (Vector((0, -0.1, 2.30)) - camera.location).to_track_quat("-Z", "Y").to_euler()
    )
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = 17.3
    scene.camera = camera
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    return scene


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if args[:1] == ["--render-existing"]:
        bpy.ops.wm.open_mainfile(filepath=str(SOURCE / "ancestral_gateway_ruin.blend"))
        args = args[1:]
        for image in bpy.data.images:
            if image.filepath and not Path(bpy.path.abspath(image.filepath)).is_file():
                raise FileNotFoundError(image.filepath)
    else:
        archive = args[:1] == ["--archive"]
        if archive:
            args = args[1:]
        authored_scene(archive)
    if args:
        scene = studio()
        scene.render.filepath = str(Path(args[0]).resolve())
        bpy.ops.render.render(write_still=True)
