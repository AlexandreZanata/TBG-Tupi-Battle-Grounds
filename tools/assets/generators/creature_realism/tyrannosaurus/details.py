"""D-shaped teeth, gumlines, claws, binocular eyes and moving lids on a shared atlas."""

from math import sin, pi
import bmesh
import bpy
from mathutils import Vector
from ..brontosaurus.accessories import _add_swept_tube, _add_uv_sphere


def build(lod, materials, eyes, family):
    mesh = bmesh.new()
    joint = mesh.verts.layers.int.new("owner")
    kind = mesh.faces.layers.int.new("surface")
    names = list(family.PARENTS)

    def tube(points, radii, bone, material, sides=6):
        _add_swept_tube(
            mesh,
            [Vector(p) for p in points],
            radii,
            names.index(bone),
            joint,
            material,
            kind,
            segs=sides,
        )

    def oval(center, radii, bone, material):
        segs, rings = ((10, 5), (8, 4), (6, 3), (4, 2))[lod]
        _add_uv_sphere(
            mesh,
            Vector(center),
            radii,
            names.index(bone),
            joint,
            material,
            kind,
            segs=segs,
            rings=rings,
        )

    for side, s in (("l", 1), ("r", -1)):

        def p(x, y, z):
            return (s * x, y, z)

        center = eyes[f"eye_{side}"][0]
        # Project only the exposed corneal cap beyond the orbit. The iris and pupil are
        # narrow ellipsoids facing laterally and slightly forwards under the supraorbital.
        oval(center, (0.074, 0.088, 0.072), f"eye_{side}", 3)
        oval(
            center + Vector((s * 0.057, -0.022, 0)),
            (0.026, 0.059, 0.053),
            f"eye_{side}",
            4,
        )
        oval(
            center + Vector((s * 0.078, -0.030, 0)),
            (0.014, 0.032, 0.037),
            f"eye_{side}",
            5,
        )
        if lod < 2:
            for upper in (True, False):
                pts = []
                for k in range(7):
                    u = k / 6
                    arc = sin(pi * u)
                    pts.append(
                        tuple(
                            center
                            + Vector(
                                (
                                    s * (0.018 + 0.043 * arc),
                                    -0.105 + 0.210 * u,
                                    (0.062 if upper else -0.047) * arc - 0.004,
                                )
                            )
                        )
                    )
                radii = [
                    (0.011 + 0.014 * sin(pi * k / 6), 0.014 + 0.019 * sin(pi * k / 6))
                    for k in range(7)
                ]
                tube(pts, radii, f"lid_{side}" if upper else "head", 0, 6)
            oval(p(0.277, -4.79, 3.878), (0.015, 0.069, 0.028), "head", 5)
        if lod < 2:
            for lower in (False, True):
                count = (12, 8)[lod] if not lower else (10, 7)[lod]
                for k in range(count):
                    u = k / (count - 1)
                    y = -3.94 - 0.99 * u
                    x = (0.323 - 0.084 * u - 0.048 * u**4) * (0.89 if lower else 1.0)
                    z = 3.574 + 0.023 * u if not lower else 3.495 + 0.041 * u
                    depth = (
                        (0.074 + 0.087 * sin(pi * u) ** 0.7)
                        * (1 + 0.12 * sin(k * 2.41))
                        * (0.71 if lower else 1.0)
                    )
                    sign = 1 if lower else -1
                    rr = (0.031 + 0.014 * sin(pi * u)) * (0.82 if lower else 1.0)
                    pts = [
                        p(x, y, z),
                        p(x + 0.002, y + 0.005, z + sign * depth * 0.48),
                        p(x - 0.004, y + 0.030, z + sign * depth * 0.83),
                        p(x - 0.012, y + 0.049, z + sign * depth),
                    ]
                    tube(
                        pts,
                        [
                            (rr * 0.78, rr),
                            (rr * 0.67, rr * 0.88),
                            (rr * 0.32, rr * 0.48),
                            (0.005, 0.007),
                        ],
                        "jaw" if lower else "head",
                        1,
                        5 if lod == 0 else 4,
                    )
        if lod < 3:
            for digit in (-1, 0, 1):
                x = 0.71 + digit * 0.34
                y = -0.52 + abs(digit) * 0.20
                tube(
                    [
                        p(x, y + 0.08, 0.10),
                        p(x + digit * 0.026, y - 0.025, 0.091),
                        p(x + digit * 0.046, y - 0.136, 0.043),
                    ],
                    [(0.068, 0.067), (0.052, 0.051), (0.006, 0.009)],
                    f"toe_{side}",
                    2,
                    6 if lod == 0 else 4,
                )
            for digit in (-1, 1):
                x = 0.67 + digit * 0.105
                y = -2.18 + (digit + 1) * 0.022
                tube(
                    [
                        p(x, y + 0.026, 2.46),
                        p(x + digit * 0.012, y - 0.020, 2.424),
                        p(x + digit * 0.018, y - 0.015, 2.376),
                    ],
                    [(0.030, 0.025), (0.023, 0.021), (0.004, 0.005)],
                    f"finger_{side}",
                    2,
                    5 if lod == 0 else 4,
                )
    if lod < 2:
        oval((0, -4.37, 3.525), (0.235, 0.50, 0.055), "jaw", 6)
    mesh.verts.index_update()
    weights = [[(names[v[joint]], 1.0)] for v in mesh.verts]
    for face in mesh.faces:
        face.material_index = face[kind]
        face.smooth = True
    bmesh.ops.recalc_face_normals(mesh, faces=list(mesh.faces))
    data = bpy.data.meshes.new("Dentition, keratin and cornea")
    mesh.to_mesh(data)
    mesh.free()
    obj = bpy.data.objects.new("Facial anatomy", data)
    bpy.context.collection.objects.link(obj)
    for mat in materials:
        data.materials.append(mat)
    return obj, weights
