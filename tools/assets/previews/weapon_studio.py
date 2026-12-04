"""Studio renders of a published weapon GLB, at rest or with its ART-015 joints posed.

Usage:
  blender --background --factory-startup --python tools/assets/previews/weapon_studio.py -- JOB.json

JOB.json: {"glb": path, "samples": 24, "shots": [{"out": png, "view": [x, y, z] (Blender
direction from the target toward the camera), "target": [x, y, z] or null (bounds centre),
"span": metres across the frame or null (fit), "size": [w, h], "lens": mm or null (orthographic),
"pose": {joint: {"rotate": [ax, ay, az, degrees]} | {"translate": [x, y, z]}}}]}.
Axes and vectors in "pose" are in the weapon asset frame (glTF: +Y up, +Z muzzle, +X weapon-left);
each joint turns about its own rest origin, as the client does.
"""

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


def _asset_to_blender(vector):
    x, y, z = vector
    return Vector((x, -z, y))


def _studio(scene, samples):
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.film_transparent = False
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    world = bpy.data.worlds.new("WeaponStudio")
    world.use_nodes = True
    nodes = world.node_tree.nodes
    background = nodes["Background"]
    sky = nodes.new("ShaderNodeTexSky")
    sky.sky_type = "NISHITA"
    sky.sun_elevation = math.radians(35.0)
    sky.sun_rotation = math.radians(140.0)
    world.node_tree.links.new(sky.outputs["Color"], background.inputs["Color"])
    background.inputs["Strength"].default_value = 0.10
    # The camera sees a plain backdrop; reflections and fill still come from the sky.
    backdrop = nodes.new("ShaderNodeBackground")
    backdrop.inputs["Color"].default_value = (0.045, 0.047, 0.052, 1.0)
    path = nodes.new("ShaderNodeLightPath")
    mix = nodes.new("ShaderNodeMixShader")
    world.node_tree.links.new(path.outputs["Is Camera Ray"], mix.inputs["Fac"])
    world.node_tree.links.new(background.outputs["Background"], mix.inputs[1])
    world.node_tree.links.new(backdrop.outputs["Background"], mix.inputs[2])
    world.node_tree.links.new(mix.outputs["Shader"], nodes["World Output"].inputs["Surface"])
    scene.world = world
    for name, energy, color, rotation in (("Key", 3.2, (1.0, 0.93, 0.82), (50.0, 0.0, -35.0)),
                                          ("Fill", 0.9, (0.75, 0.85, 1.0), (65.0, 0.0, 120.0))):
        light = bpy.data.lights.new(name, "SUN")
        light.energy = energy
        light.color = color
        light.angle = math.radians(4.0)
        obj = bpy.data.objects.new(name, light)
        obj.rotation_euler = tuple(math.radians(a) for a in rotation)
        scene.collection.objects.link(obj)
    floor = bpy.data.meshes.new("floor")
    floor.from_pydata([(-20, -20, 0), (20, -20, 0), (20, 20, 0), (-20, 20, 0)], [], [(0, 1, 2, 3)])
    floor_obj = bpy.data.objects.new("floor", floor)
    material = bpy.data.materials.new("floor")
    material.use_nodes = True
    material.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.16, 0.16, 0.17, 1.0)
    material.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.8
    floor.materials.append(material)
    scene.collection.objects.link(floor_obj)
    return floor_obj


def _bounds(meshes):
    depsgraph = bpy.context.evaluated_depsgraph_get()
    points = []
    for obj in meshes:
        evaluated = obj.evaluated_get(depsgraph)
        mesh = evaluated.to_mesh()
        points += [obj.matrix_world @ v.co for v in mesh.vertices]
        evaluated.to_mesh_clear()
    low = Vector(tuple(min(p[i] for p in points) for i in range(3)))
    high = Vector(tuple(max(p[i] for p in points) for i in range(3)))
    return low, high, points


def _pose(armatures, pose):
    for rig in armatures:
        for bone in rig.pose.bones:
            bone.matrix_basis = Matrix.Identity(4)
    bpy.context.view_layer.update()
    for rig in armatures:
        for name, motion in (pose or {}).items():
            bone = rig.pose.bones.get(name)
            if bone is None:
                continue
            rest = rig.data.bones[name].matrix_local
            pivot = rest.to_translation()
            if "rotate" in motion:
                ax, ay, az, degrees = motion["rotate"]
                axis = _asset_to_blender((ax, ay, az)).normalized()
                delta = (Matrix.Translation(pivot) @ Matrix.Rotation(math.radians(degrees), 4, axis)
                         @ Matrix.Translation(-pivot))
            else:
                delta = Matrix.Translation(_asset_to_blender(motion["translate"]))
            bone.matrix = delta @ rest
            bpy.context.view_layer.update()


def main():
    job = json.loads(Path(sys.argv[sys.argv.index("--") + 1]).read_text())
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    floor = _studio(scene, job.get("samples", 24))
    bpy.ops.import_scene.gltf(filepath=job["glb"])
    # The importer adds an unparented bone-shape mesh; only the asset's own meshes count.
    meshes = [obj for obj in scene.objects if obj.type == "MESH" and obj is not floor and obj.parent is not None]
    for obj in scene.objects:
        if obj.type == "MESH" and obj is not floor and obj.parent is None:
            obj.hide_render = True
    armatures = [obj for obj in scene.objects if obj.type == "ARMATURE"]
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.sensor_fit = "HORIZONTAL"
    scene.collection.objects.link(camera)
    scene.camera = camera
    for shot in job["shots"]:
        _pose(armatures, shot.get("pose"))
        low, high, points = _bounds(meshes)
        floor.location.z = low.z - 0.002
        floor.hide_render = not shot.get("floor", False)
        target = Vector(shot["target"]) if shot.get("target") else (low + high) * 0.5
        direction = Vector(shot["view"]).normalized()
        rotation = (-direction).to_track_quat("-Z", "Y")
        right, up = rotation @ Vector((1, 0, 0)), rotation @ Vector((0, 1, 0))
        width, height = shot.get("size", [960, 540])
        aspect = width / height
        if shot.get("span"):
            span = shot["span"]
        else:
            sx = max(abs((p - target).dot(right)) for p in points) * 2.0
            sy = max(abs((p - target).dot(up)) for p in points) * 2.0
            span = max(sx, sy * aspect) * 1.08
        distance = shot.get("distance", max(span * 3.0, 1.0))
        camera.location = target + direction * distance
        camera.rotation_euler = rotation.to_euler()
        if shot.get("lens"):
            camera.data.type = "PERSP"
            camera.data.lens = shot["lens"]
            camera.data.sensor_width = 36.0
            camera.data.clip_start = 0.01
        else:
            camera.data.type = "ORTHO"
            camera.data.ortho_scale = span
        camera.data.clip_end = distance + 50.0
        scene.render.resolution_x, scene.render.resolution_y = width, height
        scene.render.filepath = shot["out"]
        bpy.ops.render.render(write_still=True)
        print("rendered", shot["out"])


main()
