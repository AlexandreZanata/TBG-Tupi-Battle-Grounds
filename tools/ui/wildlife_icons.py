"""Render the ADR-0042 Prehistoric Wildlife material icons (128 px, transparent) with Blender.

    blender -b -P tools/ui/wildlife_icons.py -- OUT_DIR

The same studio, lights and 128 px output as the forge set (`forge_icons.py`); every shape is
modelled from primitives here, so no outside artwork is involved.
"""

import math
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from forge_icons import cylinder, finish, material, reset, stage  # noqa: E402

OUT = Path(sys.argv[sys.argv.index("--") + 1])
HIDE = ((0.24, 0.22, 0.12), (0.10, 0.09, 0.05))
BONE = ((0.72, 0.62, 0.44), (0.42, 0.33, 0.21))
SHELL = ((0.30, 0.25, 0.13), (0.12, 0.10, 0.06))
IVORY = ((0.86, 0.80, 0.64), (0.55, 0.45, 0.30))


def scaled(name, base, groove, scale, bump=1.4, rough=0.6):
    """Voronoi tiles read as reptile scales or carapace scutes; their edges darken into grooves."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = rough
    cells = nodes.new("ShaderNodeTexVoronoi")
    cells.feature = "DISTANCE_TO_EDGE"
    cells.inputs["Scale"].default_value = scale
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*groove, 1)
    ramp.color_ramp.elements[1].color = (*base, 1)
    ramp.color_ramp.elements[1].position = 0.12
    links.new(cells.outputs["Distance"], ramp.inputs["Fac"])
    links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
    relief = nodes.new("ShaderNodeBump")
    relief.inputs["Strength"].default_value = bump
    links.new(ramp.outputs["Color"], relief.inputs["Height"])
    links.new(relief.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def sphere(radius, at=(0, 0, 0), scale=(1, 1, 1), rot=(0, 0, 0), subdivisions=4):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=subdivisions, radius=radius, location=at, rotation=rot)
    obj = bpy.context.object
    obj.scale = scale
    bpy.ops.object.transform_apply(scale=True)
    return obj


def bend(obj, angle, axis="X"):
    """A simple-deform bend gives the curved silhouettes of a tooth or a feather shaft."""
    mod = obj.modifiers.new("bend", "SIMPLE_DEFORM")
    mod.deform_method, mod.angle, mod.deform_axis = "BEND", angle, axis
    return obj


def dinosaur_hide():
    """Folded slabs of scaled hide tied with a cord."""
    scales = scaled("scaled hide", (0.30, 0.27, 0.13), HIDE[1], 18.0)
    for k, (z, tilt) in enumerate(((0.0, 0.0), (0.2, 0.06), (0.38, -0.05))):
        slab = sphere(1.0, (0.06 * k, 0.04 * k, z), (1.15 - 0.08 * k, 0.78 - 0.05 * k, 0.11), (0, 0, tilt))
        finish(slab, scales, 0)
    cord = material("cord", (0.42, 0.27, 0.10), 0.85, grain=("wave", (0.22, 0.12, 0.04)), scale=70.0, bump=1.0)
    bpy.ops.mesh.primitive_torus_add(major_radius=0.62, minor_radius=0.045, location=(0.25, 0, 0.2),
                                     rotation=(0, math.pi / 2, 0))
    finish(bpy.context.object, cord, 0)


def osteoderm_fragment():
    """A keeled, pitted bony scute broken off an armoured hide."""
    bone = material("bone", BONE[0], 0.72, grain=("noise", BONE[1]), scale=14.0, bump=1.4)
    finish(sphere(1.0, (0, 0, 0), (1.0, 0.72, 0.22)), bone, 0)
    keel = sphere(1.0, (0.0, 0.0, 0.2), (0.82, 0.12, 0.36))
    finish(keel, bone, 0)
    pits = material("pits", (0.30, 0.24, 0.15), 0.9)
    for x, y in ((-0.55, 0.32), (-0.3, -0.38), (0.42, 0.36), (0.6, -0.28), (0.05, 0.48)):
        finish(sphere(0.06, (x, y, 0.14), (1, 1, 0.5), subdivisions=2), pits, 0)


def theropod_feather():
    """A long barred vane feather on a pale rachis."""
    vane = material("vane", (0.20, 0.09, 0.035), 0.75, grain=("wave", (0.70, 0.56, 0.34)), scale=3.2, bump=0.4,
                    band=(0.42, 0.58))
    blade = sphere(1.0, (0, 0, 0), (0.42, 1.35, 0.03), (0, 0, 0.5))
    finish(bend(blade, math.radians(-25), "Z"), vane, 0)
    rachis = material("rachis", (0.82, 0.76, 0.62), 0.5)
    shaft = cylinder(0.035, 3.2, (0, 0, 0.03), (math.pi / 2, 0, 0.5), vertices=12)
    finish(bend(shaft, math.radians(-25), "Z"), rachis, 0)


def shell_fragment():
    """Three hexagonal carapace scutes with dark sutures, slightly domed."""
    shell = scaled("carapace", SHELL[0], SHELL[1], 7.0, bump=0.8, rough=0.5)
    suture = material("suture", (0.07, 0.06, 0.04), 0.8)
    for k, (x, y) in enumerate(((0.0, 0.0), (0.86, 0.5), (0.86, -0.5))):
        plate = cylinder(0.56, 0.16, (x, y, 0.04 * k), (0, 0, math.pi / 6), vertices=6)
        finish(plate, shell, 0.06, 2)
        finish(cylinder(0.6, 0.12, (x, y, 0.04 * k - 0.03), (0, 0, math.pi / 6), vertices=6), suture, 0)
        finish(sphere(0.3, (x, y, 0.08 + 0.04 * k), (1, 1, 0.25)), shell, 0)


def predator_tooth():
    """A recurved, laterally flattened tooth with its darker root."""
    enamel = material("enamel", IVORY[0], 0.32, grain=("noise", IVORY[1]), scale=10.0, bump=0.3)
    bpy.ops.mesh.primitive_cone_add(vertices=24, radius1=0.40, radius2=0.0, depth=1.7, location=(0, 0, 0.2))
    crown = bpy.context.object
    crown.scale = (1.0, 0.55, 1.0)
    bpy.ops.object.transform_apply(scale=True)
    finish(bend(crown, math.radians(52), "Y"), enamel, 0)

    root = material("root", (0.46, 0.33, 0.20), 0.8, grain=("noise", (0.25, 0.17, 0.10)), scale=12.0, bump=0.5)
    finish(sphere(0.41, (0, 0, -0.62), (1.0, 0.55, 1.0)), root, 0)


ICONS = {
    "dinosaur_hide": dinosaur_hide,
    "osteoderm_fragment": osteoderm_fragment,
    "theropod_feather": theropod_feather,
    "shell_fragment": shell_fragment,
    "predator_tooth": predator_tooth,
}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for item, build in ICONS.items():
        scene = reset()
        build()
        stage(scene)
        # Fill the frame like the painted field-kit icons; the forge set keeps its looser framing.
        scene.camera.data.lens = 72 if item == "predator_tooth" else 95
        path = OUT / f"{item}.png"
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(str(path))
        image.scale(128, 128)
        image.save()


main()
