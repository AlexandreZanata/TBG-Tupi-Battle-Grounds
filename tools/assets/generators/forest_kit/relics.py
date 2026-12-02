"""Closed, textured nest and fossil landmarks for the Outer Forest hunting grounds."""

from math import cos, pi, sin, tau
from random import Random

import bpy
from mathutils import Vector

from generators.outpost_kit.builder import OutpostBuilder
from generators.sculpt import bake
from . import crowns, relic_textures, specimens, traces


def _curved_stem(mesh, points, radii, band, sides=7):
    rings = []
    for index, point in enumerate(points):
        before = points[max(0, index - 1)]
        after = points[min(index + 1, len(points) - 1)]
        tangent = (after - before).normalized()
        left = tangent.cross(Vector((0, 0, 1))).normalized()
        up = left.cross(tangent).normalized()
        rings.append([point + radii[index] * (cos(tau * k / sides) * left + sin(tau * k / sides) * up)
                      for k in range(sides)])
    mesh.tube(rings, band)


def _egg(mesh, x, y, radius, lean):
    levels = ((-0.95, 0.20), (-0.78, 0.67), (-0.46, 0.94), (0, 1), (0.43, 0.87),
              (0.76, 0.62), (0.95, 0.32), (1.02, 0.10))
    rings = [[Vector((x + radius * (lean * z + breadth * cos(tau * k / 14)),
                      y + radius * breadth * sin(tau * k / 14),
                      0.12 + radius * 1.52 * (z + 0.95))) for k in range(14)]
             for z, breadth in levels]
    mesh.tube(rings, "stone")


def _nest(mesh, rng):
    # Crossed, crooked switches form a shallow bowl whose rim reveals the clutch.
    bed = [[(r * cos(tau * k / 19), 0.86 * r * sin(tau * k / 19), z) for k in range(19)]
           for r, z in ((0.36, -0.02), (0.67, 0.045), (0.78, 0.18), (0.72, 0.19), (0.4, 0.11))]
    mesh.tube(bed, "thatch")
    for level in range(3):
        for index in range(21):
            start = tau * index / 21 + rng.uniform(-0.17, 0.17)
            sweep = rng.uniform(0.7, 1.45)
            radius = 0.66 + level * 0.10 + rng.uniform(-0.07, 0.10)
            points = []
            for j in range(5):
                f = j / 4
                a = start + f * sweep
                r = radius + 0.14 * sin(pi * f) + rng.uniform(-0.04, 0.04)
                points.append(Vector((r * cos(a), r * sin(a) * 0.86,
                                      0.08 + 0.11 * level + rng.uniform(-0.05, 0.05))))
            _curved_stem(mesh, points, [0.017, 0.038, 0.041, 0.027, 0.009],
                         "thatch" if index % 3 == 0 else "timber", 5)
    _egg(mesh, -0.21, 0.04, 0.23, -0.32)
    _egg(mesh, 0.19, -0.19, 0.21, 0.47)
    _egg(mesh, 0.18, 0.23, 0.18, 0.24)


def _fossil(mesh, rng):
    # A partly embedded rib cage, alternating worn vertebrae and broken arches.
    for index in range(9):
        t = index / 8
        x = -1.38 + 2.76 * t
        offset = sin(t * pi * 1.3) * 0.14
        height = 0.12 + sin(t * pi) * 0.15
        mesh.post((x - 0.13, offset, height), (x + 0.14, offset - 0.02, height + 0.01),
                  0.13, 0.115, "stone", sides=8)
        for side in (-1, 1):
            width = (0.46 + 0.43 * sin(t * pi)) * rng.uniform(0.9, 1.06)
            arc = rng.uniform(1.25, 2.65)
            points = []
            for j in range(7):
                angle = arc * j / 6
                points.append(Vector((x + 0.14 * (j / 6)**2,
                                      offset + side * width * sin(angle),
                                      height + (1 - cos(angle)) * width * 0.58)))
            _curved_stem(mesh, points, [0.114, 0.092, 0.076, 0.064, 0.055, 0.045, 0.035], "stone")


def build(recipe):
    kind = recipe["template"][4:-3]
    if kind == "parana_pine":
        return crowns.build_parana_pine(recipe)
    if kind == "cecropia":
        return crowns.build_cecropia(recipe)
    if kind == "tree_fern":
        return crowns.build_tree_fern(recipe)
    builder = OutpostBuilder()
    {"roost_track": traces.track, "camp_hearth": traces.hearth, "roost_nest": _nest, "fossil_ribs": _fossil, "strata": specimens.strata}[kind](builder, Random(recipe["seed"]))
    data = builder.finish()
    mesh = bpy.data.meshes.new(recipe["id"])
    data.to_mesh(mesh)
    data.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = kind != "strata"
    maps = {}
    for name, pixels in relic_textures.paint(recipe["seed"], kind, size=1024).items():
        image = bake.new_image(name, pixels.shape[0], "sRGB" if name == "color" else "Non-Color")
        bake.store(image, pixels)
        maps[name] = image
    material = bake.runtime_material(maps)
    material.name = recipe["id"].replace("_", " ").title()
    mesh.materials.append(material)
    bake.pack(maps)
    body = bpy.data.objects.new(recipe["id"], mesh)
    root = bpy.data.objects.new("asset_root", None)
    for obj in (root, body):
        bpy.context.collection.objects.link(obj)
    body.parent = root
