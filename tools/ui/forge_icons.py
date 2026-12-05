"""Render the ECO03 forge material icons, the ECO06 Botica mount remedies and the ECO07
regional production materials (128 px, transparent) with Blender.

    blender -b -P tools/ui/forge_icons.py -- OUT_DIR [ITEM,ITEM...]

Naming items renders only those, so the other icons are not re-rendered.

Each icon is modelled procedurally from primitives with physically based materials, lit by
a warm key and a cool rim like the field-kit set, rendered at 256 px in Cycles and saved as
`<item>.png` at the field-kit size of 128 px.
"""

import math
import sys
from pathlib import Path

import bmesh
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


# ECO07 regional production materials (ADR-0050).


def lump(radius, at=(0, 0, 0), scale=(1, 1, 1), strength=0.4, noise=0.55, subdivisions=4):
    """A displaced rock-like blob, the base of every stone and ore icon."""
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=subdivisions, radius=radius, location=at)
    rock = bpy.context.object
    tex = bpy.data.textures.new("rough", "CLOUDS")
    tex.noise_scale = noise
    disp = rock.modifiers.new("disp", "DISPLACE")
    disp.texture, disp.strength = tex, strength
    rock.scale = scale
    return rock


def hardwood():
    """Two dense, dark ipê beams with a cut end grain."""
    mat = material("ipe", (0.11, 0.04, 0.02), 0.45, grain=("wave", (0.24, 0.09, 0.04)),
                   scale=3.0, bump=0.4)
    finish(box((2.2, 0.55, 0.42), (0, -0.32, 0), (0, 0, 0.04)), mat, 0.05)
    finish(box((2.0, 0.55, 0.42), (0.1, 0.32, 0.05), (0, 0, -0.03)), mat, 0.05)
    finish(box((2.1, 0.5, 0.4), (0.05, 0.0, 0.45), (0, 0, 0.01)), mat, 0.05)


def plant_resin():
    """Glowing amber resin lumps in a gourd bowl."""
    gourd = material("gourd", (0.36, 0.22, 0.09), 0.6, grain=("noise", (0.22, 0.12, 0.05)),
                     scale=12.0, bump=0.3)
    finish(cylinder(0.85, 0.22, (0, 0, 0.3), vertices=48), gourd, 0.08)
    finish(torus(0.82, 0.07, (0, 0, 0.42)), gourd, 0)
    amber = material("amber", (0.75, 0.32, 0.03), 0.15)
    bsdf = amber.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Transmission Weight"].default_value = 0.55
    bsdf.inputs["Emission Color"].default_value = (0.9, 0.42, 0.05, 1)
    bsdf.inputs["Emission Strength"].default_value = 0.25
    for x, y, r in ((-0.25, 0.1, 0.32), (0.25, -0.12, 0.28), (0.05, 0.3, 0.24), (0.2, 0.3, 0.2)):
        finish(lump(r, (x, y, 0.62), strength=0.12, noise=0.4, subdivisions=3), amber, 0)


def tree_bark():
    """Curled slabs of rough tanning bark."""
    mat = material("bark", (0.24, 0.15, 0.08), 0.9, grain=("wave", (0.09, 0.05, 0.03)),
                   scale=9.0, bump=1.3)
    for k, (x, z, rot) in enumerate(((-0.1, 0.0, 0.0), (0.15, 0.32, 0.25), (0.0, 0.62, -0.2))):
        bpy.ops.mesh.primitive_cylinder_add(radius=0.5, depth=2.0, vertices=48,
                                            location=(x, 0, z), rotation=(0, math.pi / 2, rot))
        slab = bpy.context.object
        mesh = bmesh.new()
        mesh.from_mesh(slab.data)
        # Keep only the upper half of the tube: a curled slab of bark.
        bmesh.ops.delete(mesh, geom=[f for f in mesh.faces if f.calc_center_median().x > 0.1
                                     or len(f.verts) > 4], context="FACES")
        mesh.to_mesh(slab.data)
        mesh.free()
        mod = slab.modifiers.new("thick", "SOLIDIFY")
        mod.thickness = 0.1
        finish(slab, mat, 0)


def charcoal():
    """A heap of black charcoal sticks with glowing seams."""
    mat = material("charcoal", (0.03, 0.03, 0.03), 0.85, grain=("wave", (0.12, 0.11, 0.10)),
                   scale=14.0, bump=1.0)
    rng = [(-0.45, -0.2, 0.0, 0.3), (0.3, -0.25, 0.0, -0.4), (0.0, 0.3, 0.05, 1.2),
           (-0.2, 0.05, 0.3, 0.7), (0.25, 0.1, 0.32, -0.9), (0.0, -0.05, 0.55, 0.2)]
    for x, y, z, yaw in rng:
        stick = cylinder(0.2, 1.4, (x, y, z), (0, math.pi / 2, yaw), vertices=7)
        tex = bpy.data.textures.new("crack", "CLOUDS")
        tex.noise_scale = 0.3
        disp = stick.modifiers.new("disp", "DISPLACE")
        disp.texture, disp.strength = tex, 0.06
        finish(stick, mat, 0.03)
    ember = material("ember", (0.3, 0.05, 0.0), 0.5)
    bsdf = ember.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Emission Color"].default_value = (1.0, 0.32, 0.04, 1)
    bsdf.inputs["Emission Strength"].default_value = 2.0
    finish(lump(0.12, (0.05, 0.0, 0.32), strength=0.05), ember, 0)


STONE = ((0.46, 0.44, 0.40), (0.30, 0.29, 0.27))


def raw_stone():
    """Three rough field stones."""
    mat = material("stone", STONE[0], 0.85, grain=("noise", STONE[1]), scale=8.0, bump=0.8)
    for at, r in (((-0.45, 0.0, 0.0), 0.62), ((0.45, -0.2, -0.05), 0.5), ((0.1, 0.45, 0.05), 0.42)):
        finish(lump(r, at, (1.1, 0.95, 0.75), 0.3), mat, 0)


def cut_stone():
    """Two dressed ashlar blocks with chisel marks."""
    mat = material("ashlar", (0.58, 0.55, 0.49), 0.8, grain=("noise", (0.42, 0.40, 0.36)),
                   scale=22.0, bump=0.6)
    finish(box((1.5, 0.95, 0.7), (-0.15, 0, 0)), mat, 0.04, 2)
    finish(box((1.1, 0.8, 0.6), (0.2, 0.05, 0.66), (0, 0, 0.2)), mat, 0.04, 2)


def flint():
    """Knapped flint nodules with glassy conchoidal faces."""
    mat = material("flint", (0.12, 0.11, 0.10), 0.25, grain=("noise", (0.30, 0.26, 0.20)),
                   scale=5.0, bump=0.2)
    cortex = material("cortex", (0.78, 0.74, 0.64), 0.9, grain=("noise", (0.6, 0.56, 0.48)),
                      scale=14.0, bump=0.6)
    core = lump(0.6, (-0.35, 0.0, 0.0), (1.1, 0.85, 0.75), 0.25, subdivisions=2)
    finish(core, cortex, 0)
    for x, y, z, r in ((0.4, -0.3, -0.05, 0.42), (0.5, 0.35, 0.0, 0.34), (0.0, 0.2, 0.42, 0.3)):
        flake = lump(r, (x, y, z), (1.2, 0.8, 0.55), 0.12, subdivisions=1)
        finish(flake, mat, 0)
        # Knapped flint breaks into flat glassy facets.
        for poly in flake.data.polygons:
            poly.use_smooth = False


def basalt_block():
    """A dark hexagonal basalt column section."""
    mat = material("basalt", (0.09, 0.09, 0.10), 0.75, grain=("noise", (0.18, 0.18, 0.19)),
                   scale=16.0, bump=0.7)
    finish(cylinder(0.75, 1.1, (0, 0, 0), vertices=6), mat, 0.05, 2)
    finish(cylinder(0.5, 0.7, (0.95, 0.4, -0.2), (0, 0, 0.3), vertices=6), mat, 0.04, 2)


def limestone():
    """Pale limestone blocks with fossil shell flecks."""
    mat = material("lime", (0.80, 0.76, 0.64), 0.85, grain=("noise", (0.64, 0.60, 0.48)),
                   scale=30.0, bump=0.9, band=(0.35, 0.8))
    finish(lump(0.65, (-0.3, 0, 0), (1.3, 0.9, 0.7), 0.4, 0.4), mat, 0)
    finish(lump(0.45, (0.55, 0.25, -0.05), (1.1, 0.9, 0.7), 0.3, 0.4), mat, 0)


def mineral_fragments():
    """A pile of mixed mineral chips."""
    tones = ((0.40, 0.30, 0.22), (0.25, 0.30, 0.28), (0.55, 0.50, 0.42), (0.20, 0.17, 0.16))
    spots = ((-0.4, -0.2), (0.3, -0.3), (0.0, 0.25), (0.45, 0.25), (-0.35, 0.35), (0.05, -0.05),
             (-0.1, -0.45), (0.55, -0.05))
    for k, (x, y) in enumerate(spots):
        c = tones[k % 4]
        mat = material(f"chip{k}", c, 0.6, grain=("noise", tuple(v * 0.7 for v in c)), scale=10.0)
        finish(lump(0.22 + 0.04 * (k % 3), (x, y, 0.12 * (k % 2)), strength=0.15,
                    subdivisions=1), mat, 0)


def copper_ore():
    """Dark rock streaked with malachite green and native copper."""
    rock = lump(0.95, scale=(1.15, 0.9, 0.75), strength=0.45)
    mat = material("copper_ore", (0.10, 0.09, 0.08), 0.85, grain=("noise", (0.10, 0.42, 0.28)),
                   scale=5.0, bump=0.9, band=(0.55, 0.7))
    finish(rock, mat, 0)
    native = material("copper", (0.80, 0.38, 0.18), 0.35, 1.0)
    for x, y, z in ((0.3, -0.55, 0.3), (-0.4, -0.45, 0.2)):
        finish(lump(0.16, (x, y, z), strength=0.06), native, 0)


def rare_minerals():
    """A dark geode cracked open on violet and gold crystals."""
    shell = material("geode", (0.20, 0.17, 0.15), 0.9, grain=("noise", (0.32, 0.27, 0.22)),
                     scale=9.0, bump=0.8)
    rock = lump(0.9, scale=(1.0, 1.0, 0.7), strength=0.2)
    finish(rock, shell, 0)
    violet = material("amethyst", (0.32, 0.10, 0.50), 0.1)
    violet.node_tree.nodes["Principled BSDF"].inputs["Transmission Weight"].default_value = 0.5
    gold = material("pyrite", (0.75, 0.60, 0.25), 0.3, 1.0)
    for k in range(9):
        a = k * 2 * math.pi / 9
        r = 0.3 + 0.12 * (k % 2)
        bpy.ops.mesh.primitive_cone_add(vertices=6, radius1=0.12, depth=0.45,
                                        location=(r * math.cos(a), r * math.sin(a), 0.6),
                                        rotation=(0.35 * math.sin(a), -0.35 * math.cos(a), 0))
        finish(bpy.context.object, gold if k % 4 == 0 else violet, 0)


def crystal_shard():
    """A cluster of clear, faintly glowing quartz shards."""
    quartz = material("quartz", (0.75, 0.88, 0.95), 0.05)
    bsdf = quartz.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Transmission Weight"].default_value = 0.85
    bsdf.inputs["IOR"].default_value = 1.54
    bsdf.inputs["Emission Color"].default_value = (0.55, 0.80, 1.0, 1)
    bsdf.inputs["Emission Strength"].default_value = 0.3
    base = material("matrix", (0.30, 0.28, 0.26), 0.9, grain=("noise", (0.18, 0.17, 0.16)),
                    scale=10.0, bump=0.6)
    finish(lump(0.6, (0, 0, -0.3), (1.2, 1.0, 0.45), 0.15), base, 0)
    for x, y, h, tilt, yaw in ((0, 0, 1.6, 0.0, 0), (0.3, 0.1, 1.1, 0.4, 0.3),
                               (-0.3, 0.05, 1.2, -0.35, 0.1), (0.05, -0.3, 0.9, 0.3, 1.6)):
        bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=0.17, depth=h,
                                            location=(x, y, h / 2 - 0.2),
                                            rotation=(tilt * math.sin(yaw), tilt * math.cos(yaw), 0))
        prism = bpy.context.object
        for v in prism.data.vertices:
            if v.co.z > 0:
                v.co.x *= 0.15 if v.co.z > h / 2 - 0.01 else 1.0
                v.co.y *= 0.15 if v.co.z > h / 2 - 0.01 else 1.0
        finish(prism, quartz, 0)


def fine_leather():
    """A supple, burnished leather roll with a tooled edge."""
    leather_roll(((0.48, 0.24, 0.10), (0.34, 0.16, 0.06)), 0.45)


def leather_strips():
    """A coiled bundle of cut leather strips tied with a knot."""
    mat = material("strip", LEATHER[0], 0.6, grain=("noise", LEATHER[1]), scale=40.0, bump=0.5)
    for k in range(4):
        bpy.ops.mesh.primitive_torus_add(major_radius=0.7 - 0.1 * k, minor_radius=0.06,
                                         location=(0, 0, 0.1 * k), major_segments=64,
                                         minor_segments=6)
        strip = bpy.context.object
        strip.scale = (1.0, 1.0, 0.6)
        finish(strip, mat, 0)
    for x in (-0.15, 0.15):
        finish(box((0.12, 1.3, 0.04), (0.8 + x, -0.4, 0.0), (0, 0, 0.5 + x)), mat, 0.01)


def leather_components():
    """Cut and punched leather parts: a strap with buckle and stitched panels."""
    leather = material("parts", (0.30, 0.14, 0.06), 0.55, grain=("noise", (0.18, 0.08, 0.03)),
                       scale=35.0, bump=0.6)
    finish(box((1.4, 1.0, 0.1), (-0.25, 0.1, 0), (0, 0, 0.15)), leather, 0.08)
    finish(box((1.1, 0.8, 0.1), (0.2, -0.05, 0.12), (0, 0, -0.2)), leather, 0.08)
    finish(box((2.0, 0.2, 0.06), (0.1, -0.6, 0.22), (0, 0, 0.1)), leather, 0.02)
    brass = material("brass", (0.70, 0.52, 0.22), 0.3, 1.0)
    finish(torus(0.13, 0.03, (0.95, -0.52, 0.26), (0, 0, 0)), brass, 0)
    stitch = material("stitch", (0.80, 0.70, 0.48), 0.6)
    for k in range(8):
        finish(box((0.06, 0.025, 0.025), (-0.15 + 0.11 * k, 0.28 - 0.04 * k, 0.19),
                   (0, 0, -0.2)), stitch, 0)


def cloth_bolt(colors, at=(0, 0, 0), radius=0.45, length=1.9):
    mat = material("cloth", colors[0], 0.9, grain=("wave", colors[1]), scale=60.0, bump=0.4)
    finish(cylinder(radius, length, at, (0, math.pi / 2, 0), vertices=48), mat, 0.04)
    finish(box((length * 0.95, 0.04, 0.7), (at[0], at[1] - radius * 0.9, at[2] - 0.3),
               (0.2, 0, 0)), mat, 0.02)


def rustic_cloth():
    """A folded stack of coarse undyed cloth tied with twine."""
    cloth = material("rustic", (0.66, 0.58, 0.44), 0.95, grain=("wave", (0.50, 0.42, 0.30)),
                     scale=80.0, bump=0.7)
    for k in range(3):
        finish(box((1.8 - 0.06 * k, 1.2, 0.22), (0.03 * k, 0, 0.23 * k), (0, 0, 0.04 * k)),
               cloth, 0.1, 4)
    twine = material("twine", ROPE[0], 0.8, grain=("wave", ROPE[1]), scale=40.0, bump=0.3)
    finish(torus(0.66, 0.035, (0.1, 0, 0.25), (0, math.pi / 2, 0)), twine, 0)


def fine_cloth():
    """Two bolts of fine indigo and madder-red woven cloth."""
    cloth_bolt(((0.08, 0.14, 0.38), (0.15, 0.24, 0.52)), (0, -0.3, 0))
    cloth_bolt(((0.48, 0.10, 0.08), (0.62, 0.22, 0.12)), (0.1, 0.35, 0.55), 0.4, 1.7)


def seeds():
    """A small cloth pouch spilling maize and bean seeds."""
    sack = material("sack", (0.55, 0.45, 0.30), 0.95, grain=("wave", (0.40, 0.32, 0.20)),
                    scale=60.0, bump=0.6)
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.62, location=(-0.3, 0.1, 0.45), segments=32,
                                         ring_count=16)
    pouch = bpy.context.object
    pouch.scale = (1.0, 1.0, 1.15)
    finish(pouch, sack, 0)
    twine = material("twine", ROPE[0], 0.8, grain=("wave", ROPE[1]), scale=40.0, bump=0.3)
    finish(torus(0.22, 0.05, (-0.3, 0.1, 1.08)), twine, 0)
    maize = material("maize", (0.85, 0.62, 0.12), 0.4)
    bean = material("bean", (0.35, 0.08, 0.05), 0.35)
    for k in range(14):
        a = k * 2.4
        r = 0.25 + 0.05 * (k % 4)
        bpy.ops.mesh.primitive_uv_sphere_add(radius=0.1, location=(0.45 + r * math.cos(a),
                                             -0.2 + r * math.sin(a) * 0.8, 0.05 + 0.06 * (k % 2)),
                                             segments=12, ring_count=8)
        seed = bpy.context.object
        seed.scale = (1.0, 0.7, 0.55)
        seed.rotation_euler = (0, 0, a)
        finish(seed, maize if k % 2 else bean, 0)


def animal_feed():
    """A woven basket of cut grass and grain fodder."""
    basket = material("basket", (0.48, 0.34, 0.16), 0.85, grain=("wave", (0.30, 0.20, 0.08)),
                      scale=40.0, bump=0.9)
    bpy.ops.mesh.primitive_cylinder_add(radius=0.85, depth=0.7, location=(0, 0, 0.35),
                                        vertices=48)
    body = bpy.context.object
    for v in body.data.vertices:
        if v.co.z < 0:
            v.co.x *= 0.78
            v.co.y *= 0.78
    finish(body, basket, 0.04)
    finish(torus(0.86, 0.06, (0, 0, 0.7)), basket, 0)
    grass = material("fodder", (0.42, 0.42, 0.12), 0.8, grain=("wave", (0.62, 0.52, 0.20)),
                     scale=45.0, bump=1.0)
    finish(lump(0.8, (0, 0, 0.72), (1.0, 1.0, 0.45), 0.25, 0.25), grass, 0)
    for k in range(10):
        a = k * 0.63
        stalk = cylinder(0.02, 0.8, (0.45 * math.cos(a), 0.45 * math.sin(a), 0.95),
                         (0.5 * math.sin(a), -0.5 * math.cos(a), 0), vertices=6)
        finish(stalk, grass, 0)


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
    "hardwood": hardwood,
    "plant_resin": plant_resin,
    "tree_bark": tree_bark,
    "charcoal": charcoal,
    "raw_stone": raw_stone,
    "cut_stone": cut_stone,
    "flint": flint,
    "basalt_block": basalt_block,
    "limestone": limestone,
    "mineral_fragments": mineral_fragments,
    "copper_ore": copper_ore,
    "rare_minerals": rare_minerals,
    "crystal_shard": crystal_shard,
    "fine_leather": fine_leather,
    "leather_strips": leather_strips,
    "leather_components": leather_components,
    "rustic_cloth": rustic_cloth,
    "fine_cloth": fine_cloth,
    "seeds": seeds,
    "animal_feed": animal_feed,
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
