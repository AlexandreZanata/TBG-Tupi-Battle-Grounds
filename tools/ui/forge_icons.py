"""Render the ECO03 forge material icons and the ECO06 Botica mount remedies (128 px,
transparent) with Blender.

    blender -b -P tools/ui/forge_icons.py -- OUT_DIR [ITEM,ITEM...]

Naming items renders only those, so the other icons are not re-rendered.

Each icon is modelled procedurally from primitives with physically based materials, lit by
a warm key and a cool rim like the field-kit set, rendered at 256 px in Cycles and saved as
`<item>.png` at the field-kit size of 128 px.
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUT = Path(ARGS[0])
ONLY = set(ARGS[1].split(",")) if len(ARGS) > 1 else None


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 96
    scene.cycles.use_denoising = True
    scene.render.resolution_x = scene.render.resolution_y = 256
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Standard"
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.32, 0.30, 0.27, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.2
    scene.world = world
    return scene


def material(name, color, rough=0.6, metal=0.0, grain=None, scale=12.0, bump=0.25,
             band=(0.0, 1.0)):
    """A principled material; `grain` adds a noise or wave pattern between two colours."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    bsdf.inputs["Base Color"].default_value = (*color, 1)
    if grain:
        kind, second = grain
        tex = nodes.new("ShaderNodeTexWave" if kind == "wave" else "ShaderNodeTexNoise")
        tex.inputs["Scale"].default_value = scale
        if kind == "wave":
            tex.inputs["Distortion"].default_value = 2.5
            tex.inputs["Detail"].default_value = 4.0
        ramp = nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].color = (*color, 1)
        ramp.color_ramp.elements[1].color = (*second, 1)
        ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = band
        links.new(tex.outputs["Fac"], ramp.inputs["Fac"])
        links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
        relief = nodes.new("ShaderNodeBump")
        relief.inputs["Strength"].default_value = bump
        links.new(tex.outputs["Fac"], relief.inputs["Height"])
        links.new(relief.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def finish(obj, mat, bevel=0.03, segments=3):
    obj.data.materials.append(mat)
    if bevel:
        mod = obj.modifiers.new("bevel", "BEVEL")
        mod.width, mod.segments = bevel, segments
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj


def box(size, at=(0, 0, 0), rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(location=at, rotation=rot)
    obj = bpy.context.object
    obj.scale = Vector(size) / 2
    bpy.ops.object.transform_apply(scale=True)
    return obj


def cylinder(radius, depth, at=(0, 0, 0), rot=(0, 0, 0), vertices=32):
    bpy.ops.mesh.primitive_cylinder_add(
        radius=radius, depth=depth, location=at, rotation=rot, vertices=vertices
    )
    return bpy.context.object


def torus(major, minor, at=(0, 0, 0), rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_torus_add(
        major_radius=major, minor_radius=minor, location=at, rotation=rot,
        major_segments=64, minor_segments=18,
    )
    return bpy.context.object


WOOD = ((0.26, 0.12, 0.04), (0.52, 0.29, 0.11))
LEATHER = ((0.36, 0.17, 0.07), (0.20, 0.09, 0.03))
DARK_LEATHER = ((0.13, 0.06, 0.03), (0.26, 0.13, 0.06))
BONE = ((0.74, 0.64, 0.45), (0.46, 0.36, 0.22))
ROPE = ((0.50, 0.30, 0.10), (0.24, 0.13, 0.04))
IRON = ((0.22, 0.23, 0.25), (0.10, 0.10, 0.11))


def treated_wood():
    mat = material("wood", WOOD[0], 0.5, grain=("wave", WOOD[1]), scale=2.5, bump=0.5)
    for i, (y, z) in enumerate([(-0.25, 0.0), (0.25, 0.0), (0.0, 0.22)]):
        finish(box((2.2, 0.46, 0.2), (0.05 * i, y, z), (0, 0, 0.03 * i)), mat, 0.04)
    band = material("band", (0.18, 0.12, 0.08), 0.7)
    for x in (-0.7, 0.7):
        finish(box((0.12, 1.05, 0.5), (x, 0, 0.08)), band, 0.02)


def leather_roll(colors, thick=0.55):
    mat = material("leather", colors[0], 0.6, grain=("noise", colors[1]), scale=45.0, bump=0.7)
    finish(cylinder(thick, 2.0, rot=(0, math.pi / 2, 0)), mat, 0.05)
    lip = finish(box((2.0, 0.08, 0.9), (0, thick * 0.9, -0.25), (0.35, 0, 0)), mat, 0.03)
    lip.location.z -= 0.05
    strap = material("strap", (0.12, 0.08, 0.05), 0.6)
    for x in (-0.6, 0.6):
        finish(torus(thick + 0.02, 0.045, (x, 0, 0), (0, math.pi / 2, 0)), strap, 0)


def treated_leather():
    leather_roll(LEATHER, 0.5)


def reinforced_leather():
    mat = material("hide", DARK_LEATHER[0], 0.55, grain=("noise", DARK_LEATHER[1]), scale=35.0, bump=0.8)
    for i in range(3):
        finish(box((1.9 - 0.12 * i, 1.4 - 0.1 * i, 0.16), (0, 0, 0.17 * i), (0, 0, 0.05 * i)), mat, 0.06)
    stitch = material("stitch", (0.75, 0.66, 0.45), 0.6)
    for x in [-0.75 + 0.15 * k for k in range(11)]:
        finish(box((0.07, 0.03, 0.03), (x, 0.58, 0.43)), stitch, 0)


def bone_plate(at=(0, 0, 0)):
    mat = material("bone", BONE[0], 0.7, grain=("noise", BONE[1]), scale=6.0, bump=0.9)
    plate = finish(box((1.9, 1.3, 0.16), at), mat, 0.12, 4)
    holes = material("holes", (0.18, 0.15, 0.11), 0.8)
    for x in (-0.72, 0.72):
        for y in (-0.45, 0.45):
            finish(cylinder(0.07, 0.2, (at[0] + x, at[1] + y, at[2] + 0.02)), holes, 0)
    return plate


def fiber_rope():
    mat = material("rope", ROPE[0], 0.85, grain=("wave", ROPE[1]), scale=70.0, bump=1.2)
    for k in range(3):
        finish(torus(0.78 - 0.02 * k, 0.19, (0, 0, 0.24 * k), (0, 0, 0.4 * k)), mat, 0)
    finish(cylinder(0.15, 1.1, (0.95, 0.35, 0.3), (0.3, math.pi / 2.4, 0.4)), mat, 0)


def reinforced_bone_plate():
    bone_plate((0, 0, 0))
    bone_plate((0.1, 0.08, 0.2))
    mat = material("rope", ROPE[0], 0.85, grain=("wave", ROPE[1]), scale=70.0, bump=1.2)
    for x in (-0.45, 0.5):
        finish(torus(0.72, 0.06, (x, 0.05, 0.1), (0, math.pi / 2, 0)), mat, 0)


def iron_ore():
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=5, radius=0.95)
    rock = bpy.context.object
    tex = bpy.data.textures.new("rough", "CLOUDS")
    tex.noise_scale = 0.55
    disp = rock.modifiers.new("disp", "DISPLACE")
    disp.texture, disp.strength = tex, 0.45
    rock.scale = (1.15, 0.9, 0.75)
    mat = material("ore", (0.11, 0.105, 0.1), 0.9, grain=("noise", (0.46, 0.17, 0.05)), scale=6.0,
                   bump=0.9, band=(0.58, 0.72))
    finish(rock, mat, 0)


def iron_ingot(at=(0, 0, 0), rot=(0, 0, 0)):
    mat = material("iron", IRON[0], 0.38, 0.95, grain=("noise", IRON[1]), scale=18.0, bump=0.15)
    bpy.ops.mesh.primitive_cube_add(location=at, rotation=rot)
    ingot = bpy.context.object
    ingot.scale = (1.0, 0.42, 0.24)
    bpy.ops.object.transform_apply(scale=True)
    for v in ingot.data.vertices:
        if v.co.z > 0:
            v.co.x *= 0.82
            v.co.y *= 0.72
    return finish(ingot, mat, 0.05)


def metal_fittings():
    mat = material("iron", IRON[0], 0.35, 0.95, grain=("noise", IRON[1]), scale=18.0, bump=0.15)
    finish(torus(0.55, 0.12, (-0.45, 0.1, 0), (0.3, 0, 0)), mat, 0)
    finish(torus(0.42, 0.11, (0.55, -0.25, 0), (-0.2, 0.3, 0)), mat, 0)
    for x, y in ((0.3, 0.65), (0.65, 0.45), (-0.2, -0.65), (0.15, -0.8)):
        finish(cylinder(0.09, 0.32, (x, y, 0.05)), mat, 0.02)
        finish(cylinder(0.16, 0.06, (x, y, 0.2)), mat, 0.02)


def metal_plate():
    mat = material("iron", IRON[0], 0.42, 0.95, grain=("noise", IRON[1]), scale=10.0, bump=0.3)
    finish(box((1.9, 1.5, 0.12)), mat, 0.05)
    rivet = material("rivet", (0.45, 0.45, 0.47), 0.3, 1.0)
    for x in (-0.8, 0.8):
        for y in (-0.6, 0.6):
            bpy.ops.mesh.primitive_uv_sphere_add(radius=0.08, location=(x, y, 0.07))
            finish(bpy.context.object, rivet, 0)


def glass(name, tint):
    """Thick, slightly tinted bottle glass."""
    mat = material(name, tint, 0.08)
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Transmission Weight"].default_value = 0.92
    bsdf.inputs["IOR"].default_value = 1.48
    return mat


def leaf_sprig(at, angle, mat, length=0.34):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=length / 2, location=at, segments=24, ring_count=12)
    leaf = bpy.context.object
    leaf.scale = (1.0, 0.36, 0.08)
    leaf.rotation_euler = (0.35, 0.0, angle)
    finish(leaf, mat, 0)


def mount_healing_balm():
    """A squat, glazed clay pot of dark herbal salve with fresh leaves, tied with twine and a
    bone tag."""
    clay = material("clay", (0.24, 0.10, 0.05), 0.7, grain=("noise", (0.36, 0.16, 0.07)),
                    scale=9.0, bump=0.35)
    glaze = material("glaze", (0.08, 0.16, 0.10), 0.25, grain=("noise", (0.14, 0.26, 0.15)),
                     scale=6.0, bump=0.1)
    finish(cylinder(0.62, 0.66, at=(0, 0, 0.33), vertices=48), clay, 0.08)
    finish(cylinder(0.635, 0.16, at=(0, 0, 0.5), vertices=48), glaze, 0.02)
    finish(torus(0.6, 0.07, at=(0, 0, 0.66)), clay, 0)
    salve = material("salve", (0.10, 0.24, 0.06), 0.3, grain=("noise", (0.20, 0.38, 0.10)),
                     scale=14.0, bump=0.6)
    finish(cylinder(0.55, 0.1, at=(0, 0, 0.64), vertices=48), salve, 0.04)
    leaf = material("leaf", (0.06, 0.20, 0.04), 0.5, grain=("noise", (0.14, 0.34, 0.07)),
                    scale=20.0, bump=0.25)
    for i, a in enumerate((0.3, 1.5, 2.7, 3.9, 5.1)):
        leaf_sprig((0.3 * math.cos(a), 0.3 * math.sin(a), 0.74), a + 0.5, leaf, 0.62 - 0.04 * i)
    twine = material("twine", ROPE[0], 0.8, grain=("wave", ROPE[1]), scale=40.0, bump=0.3)
    finish(torus(0.64, 0.04, at=(0, 0, 0.3)), twine, 0)
    bone = material("bone", BONE[0], 0.55, grain=("noise", BONE[1]), scale=12.0, bump=0.3)
    finish(box((0.06, 0.2, 0.3), at=(0.52, -0.42, 0.16), rot=(0.0, 0.2, -0.7)), bone, 0.02)


def mount_restorative_tonic():
    """A round flask of deep amber-red tonic in a rope net, corked, with a claw charm."""
    bottle = glass("flask", (0.42, 0.50, 0.40))
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.55, location=(0, 0, 0.55), segments=48,
                                         ring_count=24)
    body = bpy.context.object
    body.scale = (1.0, 1.0, 0.92)
    finish(body, bottle, 0)
    finish(cylinder(0.16, 0.42, at=(0, 0, 1.12), vertices=32), bottle, 0.03)
    tonic = material("tonic", (0.30, 0.04, 0.02), 0.12)
    nodes = tonic.node_tree.nodes["Principled BSDF"]
    nodes.inputs["Emission Color"].default_value = (0.75, 0.16, 0.03, 1)
    nodes.inputs["Emission Strength"].default_value = 0.35
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.5, location=(0, 0, 0.5), segments=48,
                                         ring_count=24)
    liquid = bpy.context.object
    liquid.scale = (1.0, 1.0, 0.82)
    finish(liquid, tonic, 0)
    rope = material("rope", ROPE[1], 0.85, grain=("wave", ROPE[0]), scale=40.0, bump=0.4)
    for z, r in ((0.2, 0.47), (0.55, 0.57), (0.88, 0.45), (1.05, 0.18)):
        finish(torus(r, 0.035, at=(0, 0, z)), rope, 0)
    for k in range(6):
        a = k * math.pi / 3
        strand = cylinder(0.025, 0.9, at=(0.55 * math.cos(a), 0.55 * math.sin(a), 0.55),
                          rot=(0.0, 0.0, 0.0), vertices=8)
        finish(strand, rope, 0)
    cork = material("cork", (0.40, 0.26, 0.13), 0.85, grain=("noise", (0.26, 0.16, 0.08)),
                    scale=30.0, bump=0.5)
    finish(cylinder(0.14, 0.22, at=(0, 0, 1.4), vertices=24), cork, 0.04)
    bone = material("bone", BONE[0], 0.5, grain=("noise", BONE[1]), scale=12.0, bump=0.3)
    bpy.ops.mesh.primitive_cone_add(radius1=0.07, depth=0.36, location=(0.42, -0.42, 0.62),
                                    rotation=(0.3, 2.6, 0.6))
    finish(bpy.context.object, bone, 0.01)


ICONS = {
    "treated_wood": treated_wood,
    "treated_leather": treated_leather,
    "reinforced_leather": reinforced_leather,
    "bone_plate": bone_plate,
    "fiber_rope": fiber_rope,
    "reinforced_bone_plate": reinforced_bone_plate,
    "iron_ore": iron_ore,
    "iron_ingot": lambda: (iron_ingot((0, -0.3, 0)), iron_ingot((0.1, 0.35, 0.05), (0, 0, 0.08)),
                           iron_ingot((0.05, 0.02, 0.5), (0, 0, -0.05))),
    "metal_fittings": metal_fittings,
    "metal_plate": metal_plate,
    "mount_healing_balm": mount_healing_balm,
    "mount_restorative_tonic": mount_restorative_tonic,
}


def stage(scene):
    """Frame everything from a three-quarter view under a warm key and a cool rim."""
    objs = [o for o in scene.objects if o.type == "MESH"]
    points = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    centre = sum(points, Vector()) / len(points)
    radius = max((p - centre).length for p in points)
    cam_data = bpy.data.cameras.new("cam")
    cam_data.lens = 70
    cam = bpy.data.objects.new("cam", cam_data)
    scene.collection.objects.link(cam)
    direction = Vector((0.75, -1.0, 0.85)).normalized()
    cam.location = centre + direction * radius * 4.1
    cam.rotation_euler = (centre - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam
    for name, at, energy, color, size in (
        ("key", (-3, -3, 5), 520, (1.0, 0.86, 0.68), 3.0),
        ("rim", (3, 3, 2.5), 320, (0.70, 0.82, 1.0), 2.0),
        ("fill", (4, -2, 1), 90, (1.0, 0.95, 0.9), 4.0),
    ):
        light = bpy.data.lights.new(name, "AREA")
        light.energy, light.color, light.size = energy, color, size
        obj = bpy.data.objects.new(name, light)
        obj.location = centre + Vector(at)
        obj.rotation_euler = (centre - obj.location).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(obj)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for item, build in ICONS.items():
        if ONLY is not None and item not in ONLY:
            continue
        scene = reset()
        build()
        stage(scene)
        path = OUT / f"{item}.png"
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        # Supersampled render, stored at the 128 px of every other field-kit icon.
        image = bpy.data.images.load(str(path))
        image.scale(128, 128)
        image.save()


if __name__ == "__main__":
    main()
