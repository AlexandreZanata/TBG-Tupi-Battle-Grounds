"""Blender entry: render a terrain composite from the game camera (review only).

    blender --background --python preview_render.py -- ALBEDO NORMAL ORM RAPTOR.glb OUT.png

A 24 m plane carries the composite maps; a dark water plane fills the test
pond corner; the raptor stands on the path for scale. The camera matches the
online follow camera: 8.4 m up and 10 m back (about 40 degrees, 13 m away).
"""

import math
import sys

import bpy

EXTENT = 24.0


def image(path, color_space):
    loaded = bpy.data.images.load(path)
    loaded.colorspace_settings.name = color_space
    return loaded


def ground(albedo, normal, orm):
    bpy.ops.mesh.primitive_plane_add(size=EXTENT)
    plane = bpy.context.active_object
    material = bpy.data.materials.new("terrain_preview")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    color = nodes.new("ShaderNodeTexImage")
    color.image = image(albedo, "sRGB")
    links.new(color.outputs["Color"], shader.inputs["Base Color"])
    normal_image = nodes.new("ShaderNodeTexImage")
    normal_image.image = image(normal, "Non-Color")
    normal_map = nodes.new("ShaderNodeNormalMap")
    links.new(normal_image.outputs["Color"], normal_map.inputs["Color"])
    links.new(normal_map.outputs["Normal"], shader.inputs["Normal"])
    orm_image = nodes.new("ShaderNodeTexImage")
    orm_image.image = image(orm, "Non-Color")
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(orm_image.outputs["Color"], split.inputs[0])
    links.new(split.outputs["Green"], shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    plane.data.materials.append(material)


def water():
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(EXTENT / 2 - 2.25, -(-EXTENT / 2 + 2.25), 0.02))
    pond = bpy.context.active_object
    pond.scale = (4.5, 4.5, 1.0)
    material = bpy.data.materials.new("water")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (0.02, 0.05, 0.05, 1.0)
    shader.inputs["Roughness"].default_value = 0.07
    pond.data.materials.append(material)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    albedo, normal, orm, raptor, out = argv
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = False
    scene.render.resolution_x, scene.render.resolution_y = 1280, 720
    scene.view_settings.view_transform = "Standard"
    ground(albedo, normal, orm)
    water()
    bpy.ops.import_scene.gltf(filepath=raptor)
    for obj in bpy.context.selected_objects:
        if obj.parent is None:
            obj.location = (-1.0, 1.0, 0.0)
            obj.rotation_euler = (0.0, 0.0, math.radians(200.0))
    # Blender is Z-up; the game's ground plane maps x -> x and z -> -y.
    bpy.ops.object.camera_add(location=(-1.0, -9.0, 8.4))
    camera = bpy.context.active_object
    camera.rotation_euler = (math.radians(90.0 - 40.0), 0.0, 0.0)
    camera.data.lens_unit = "FOV"
    camera.data.angle = math.radians(64.0)
    scene.camera = camera
    bpy.ops.object.light_add(type="SUN", rotation=(math.radians(40.0), math.radians(15.0), math.radians(35.0)))
    sun = bpy.context.active_object
    sun.data.energy = 3.2
    sun.data.color = (1.0, 0.93, 0.80)
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.42, 0.52, 0.62, 1.0)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.9
    scene.world = world
    scene.render.filepath = out
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
