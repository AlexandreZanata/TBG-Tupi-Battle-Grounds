"""Closed hand-hewn volumes, fluid roots and radial ornaments with local atlas projection."""

import math
import random

import bpy
from mathutils import Vector

from .surfaces import MAPS, SOURCE, TILES


def material(distant):
    from generators.sculpt.bake import runtime_material

    images = {}
    for key, name, space in zip(
        ("color", "normal", "orm"), MAPS, ("sRGB", "Non-Color", "Non-Color")
    ):
        suffix = "_distant" if distant else ""
        image = bpy.data.images.load(
            str(SOURCE / (name + suffix + ".png")), check_existing=True
        )
        image.colorspace_settings.name = space
        images[key] = image
    mat = runtime_material(images)
    mat.name = "Frontier gate | stone, timber, bronze and malachite"
    for node in mat.node_tree.nodes:
        if node.type == "NORMAL_MAP":
            node.inputs["Strength"].default_value = 0.72
    return mat


class Model:
    # Subclasses may publish a different atlas layout with the same surface roles.
    tiles = TILES
    grain = ("wood",)
    rough = ("basalt", "sandstone", "shadow")

    def __init__(self, mat, seed, distant):
        self.mat = mat
        self.rng = random.Random(seed)
        self.distant = distant
        self.objects = []

    def mesh(self, name, points, faces, surface):
        me = bpy.data.meshes.new(name)
        me.from_pydata(points, [], faces)
        me.update()
        ob = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(ob)
        me.materials.append(self.mat)
        self.objects.append(ob)
        uv = me.uv_layers.new(name="SurfaceAtlas")
        row, col = divmod(self.tiles.index(surface), 2)
        arr = [v.co for v in me.vertices]
        ranges = [(min(v[i] for v in arr), max(v[i] for v in arr)) for i in range(3)]
        at = self.rng.uniform(0.04, 0.18)
        for poly in me.polygons:
            major = max(range(3), key=lambda i: abs(poly.normal[i]))
            a, b = ((1, 2), (0, 2), (0, 1))[major]
            if (
                surface in self.grain
                and ranges[b][1] - ranges[b][0] > ranges[a][1] - ranges[a][0]
            ):
                a, b = b, a
            for li in poly.loop_indices:
                v = arr[me.loops[li].vertex_index]
                u = (v[a] - ranges[a][0]) / max(0.001, ranges[a][1] - ranges[a][0])
                t = (v[b] - ranges[b][0]) / max(0.001, ranges[b][1] - ranges[b][0])
                uv.data[li].uv = (
                    (col + at + u * (0.98 - at)) / 2,
                    1 - (row + 0.97 - 0.91 * t) / 4,
                )
        return ob

    def rings(self, name, rings, surface):
        n = len(rings[0])
        faces = [tuple(reversed(range(n)))]
        for j in range(len(rings) - 1):
            a = j * n
            b = (j + 1) * n
            faces.extend(
                [(a + i, a + (i + 1) % n, b + (i + 1) % n, b + i) for i in range(n)]
            )
        faces.append(tuple(range((len(rings) - 1) * n, len(rings) * n)))
        return self.mesh(name, [v for ring in rings for v in ring], faces, surface)

    def block(self, name, center, size, surface, wear=0.1, spin=0):
        x, y, z = center
        w, d, h = size
        bevel = min(w, d) * wear
        xy = [
            (-w / 2 + bevel, -d / 2),
            (w / 2 - bevel, -d / 2),
            (w / 2, -d / 2 + bevel),
            (w / 2, d / 2 - bevel),
            (w / 2 - bevel, d / 2),
            (-w / 2 + bevel, d / 2),
            (-w / 2, d / 2 - bevel),
            (-w / 2, -d / 2 + bevel),
        ]
        if surface in ("verdigris", "bronze") and min(w, d, h) < 0.20:
            xy = [(-w / 2, -d / 2), (w / 2, -d / 2), (w / 2, d / 2), (-w / 2, d / 2)]
        bevel_z = min(h * 0.2, max(0.008, bevel * 0.63))
        rings = []
        levels = [(0.96, -h / 2), (1, h / 2 - bevel_z), (0.9, h / 2)]
        if self.distant or h < 0.28 or surface in ("bronze", "verdigris", "moss"):
            levels = [(1, -h / 2), (0.97, h / 2)]
        for sc, dz in levels:
            ring = []
            for px, py in xy:
                jitter = (
                    self.rng.uniform(-0.026, 0.026) * min(w, d, h)
                    if surface in self.rough
                    else 0
                )
                ring.append(
                    (
                        x + (px * math.cos(spin) - py * math.sin(spin)) * sc + jitter,
                        y + (px * math.sin(spin) + py * math.cos(spin)) * sc,
                        z + dz + jitter * 0.4,
                    )
                )
            rings.append(ring)
        return self.rings(name, rings, surface)

    def beam(self, name, a, b, r, surface, segments=7, other=None):
        v, w = Vector(a), Vector(b)
        axis = (w - v).normalized()
        right = axis.cross(
            Vector((0, 0, 1)) if abs(axis.z) < 0.9 else Vector((0, 1, 0))
        ).normalized()
        up = axis.cross(right).normalized()
        return self.rings(
            name,
            [
                [
                    v0
                    + (
                        right * math.cos(i * math.tau / segments)
                        + up * math.sin(i * math.tau / segments)
                    )
                    * rad
                    for i in range(segments)
                ]
                for v0, rad in ((v, r), (w, r if other is None else other))
            ],
            surface,
        )

    def path(self, name, points, radii, surface, n=5):
        rings = []
        for j, (p, r) in enumerate(zip(points, radii)):
            t = (
                Vector(points[min(j + 1, len(points) - 1)])
                - Vector(points[max(0, j - 1)])
            ).normalized()
            u = t.cross(
                Vector((0, 1, 0)) if abs(t.y) < 0.86 else Vector((0, 0, 1))
            ).normalized()
            v = t.cross(u).normalized()
            rings.append(
                [
                    Vector(p)
                    + (u * math.cos(i * math.tau / n) + v * math.sin(i * math.tau / n))
                    * r
                    for i in range(n)
                ]
            )
        return self.rings(name, rings, surface)

    def band(self, name, center, radius, thick, depth, surface, count=24, turn=0):
        # A closed metal washer facing the approach. The empty centre reveals the stone or crystal.
        count = min(count, 8 if self.distant else 12)
        x, y, z = center
        verts = []
        faces = []
        for rr, yy in (
            (radius, y + depth / 2),
            (radius, y - depth / 2),
            (radius - thick, y - depth / 2),
            (radius - thick, y + depth / 2),
        ):
            verts.extend(
                [
                    (
                        x + rr * math.cos(turn + i * math.tau / count),
                        yy,
                        z + rr * math.sin(turn + i * math.tau / count),
                    )
                    for i in range(count)
                ]
            )
        for layer in range(4):
            for i in range(count):
                j = (i + 1) % count
                a = layer * count
                b = ((layer + 1) % 4) * count
                faces.append((a + i, a + j, b + j, b + i))
        return self.mesh(name, verts, faces, surface)

    def relief(self, name, outline, y, depth, surface):
        # Extrude an inlaid front elevation towards the observer at Blender -Y.
        n = len(outline)
        verts = [
            (x, yy, z) for yy in (y + depth / 2, y - depth / 2) for x, z in outline
        ]
        area = sum(
            outline[i - 1][0] * p[1] - p[0] * outline[i - 1][1]
            for i, p in enumerate(outline)
        )
        faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
        faces.extend((i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n))
        if area < 0:
            faces = [tuple(reversed(f)) for f in faces]
        return self.mesh(name, verts, faces, surface)
