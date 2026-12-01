"""Stylized Realism light theropod: sculpt in Blender, ship a baked runtime mesh.

Pipeline (docs/sr/PIPELINE.md):
1. anatomical skeleton -> distance-field masses (skeleton.py, flesh.py)
2. high-poly sculpt via OpenVDB, kept inside Blender (surface.py)
3. runtime mesh: symmetric decimation of the canonical sculpt plus keratin
4. UVs, then Cycles bakes of color, normal, roughness and occlusion
5. Game Rig with ownership skin weights and the clip library (rig, weights, motion)
Variants change only sculpt detail and paint; topology, rig and clips stay shared.
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import mounting
from generators.sculpt import bake as baking, surface

from . import flesh, keratin, motion, rig, shading, uv, weights
from .flesh import MOUTH
from .skeleton import Warp, bones as rest_bones, landmarks as rest_landmarks

SCULPT_VOXEL = 0.0045
RUNTIME_SOURCE_VOXEL = 0.0075
BODY_TRIANGLES = 7400
SUBDIVIDE_SCULPT = 1
AO_SIZE = 512


def _transform(ground, scale):
    return Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))


def _shell_object(shells, matrix):
    mesh = bpy.data.meshes.new("Theropod keratin")
    mesh.from_pydata(shells.vertices, [], shells.faces)
    mesh.transform(matrix)
    data = bmesh.new()
    data.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(mesh)
    data.free()
    return surface.link("keratin", mesh)


def _shading_landmarks(points, prims, matrix):
    eyes = []
    for prim in prims:
        sign = prim.tags.get("eye")
        if sign:
            center = Vector(prim.a)
            outward = center + Vector((sign * prim.radii[0] * 0.9, -0.004, 0.002))
            eyes.append((tuple(matrix @ center), tuple(matrix @ outward)))
    corner, tip = (matrix @ Vector(point) for point in MOUTH)
    eye_radius = next(prim.radii[0] for prim in prims if prim.tags.get("eye")) * matrix.to_scale().x
    return {
        "eyes": eyes,
        "eye_radius": eye_radius,
        "mouth_z": (tip.z, corner.z),
        "mouth_corner_y": corner.y,
        "snout": tuple(matrix @ points["snout"]),
        "skull_base": tuple(matrix @ points["skull_base"]),
    }


def _sculpt(prims, matrix, material):
    sculpt = surface.link("sculpt", surface.field_mesh("Theropod sculpt", prims, SCULPT_VOXEL))
    sculpt.data.transform(matrix)
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    if SUBDIVIDE_SCULPT:
        modifier = sculpt.modifiers.new("smooth sculpt", "SUBSURF")
        modifier.levels = modifier.render_levels = SUBDIVIDE_SCULPT
    sculpt.data.materials.append(material)
    return sculpt


def _runtime(prims, matrix, shells_object):
    body = surface.link("theropod_body", surface.field_mesh("Theropod runtime", prims, RUNTIME_SOURCE_VOXEL))
    body.data.transform(matrix)
    surface.decimate(body, BODY_TRIANGLES)
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    shells_object.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    data = bmesh.new()
    data.from_mesh(body.data)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(body.data)
    data.free()
    for polygon in body.data.polygons:
        polygon.use_smooth = True
    return body


def _keratin_assignment(body, shells, matrix):
    """Keratin vertices keep their rigid joint; match them by exact position."""
    lookup = {}
    for point, bone in zip(shells.vertices, shells.bones):
        lookup[tuple(round(value, 5) for value in matrix @ Vector(point))] = bone
    result = {}
    for vertex in body.data.vertices:
        bone = lookup.get(tuple(round(value, 5) for value in vertex.co))
        if bone:
            result[vertex.index] = bone
    return result


def _cage(body, keratin_vertices, bones, matrix):
    """Inflate by about half the local limb radius; keratin barely moves.

    Around the mouth corners the runtime mesh folds into the lip cut, so the
    cage stays tight there and cannot reach the teeth or the palate.
    """
    corner = matrix @ Vector(MOUTH[0])
    segments = [(matrix @ head, matrix @ tail) for head, tail in bones.values()]
    heads = np.array([tuple(head) for head, _ in segments])
    tails = np.array([tuple(tail) for _, tail in segments])
    axis = tails - heads
    lengths = np.maximum((axis ** 2).sum(axis=1), 1e-12)

    def extrude(_, point):
        if abs(point.y - corner.y) < 0.05 and abs(point.z - corner.z) < 0.05:
            return 0.004
        offset = np.array(tuple(point)) - heads
        t = np.clip((offset * axis).sum(axis=1) / lengths, 0.0, 1.0)
        nearest = np.linalg.norm(offset - t[:, None] * axis, axis=1).min()
        return float(np.clip(0.55 * nearest, 0.004, 0.025))

    return baking.uniform_cage(body, extrude, rigid=keratin_vertices)


def _bake(body, sources, cage, scale):
    maps = baking.images(shading.COLOR_SIZE)
    body.data.materials.clear()
    body.data.materials.append(baking.runtime_material(maps))
    return baking.bake_maps(body, sources, cage, maps, ao_distance=0.25 * scale, ao_size=AO_SIZE)


def _sockets(armature, body, bones):
    """`socket_saddle` on top of the back at the seat station along spine_01,
    `socket_rider` on the saddle's seat above it (ART-007, AF07). Both keep the
    asset axes (+Z up, front -Y), so a saddle or a rider attaches without a
    per-pair offset."""
    hip, chest = bones["spine_01"]
    station = hip + (chest - hip) * mounting.SEAT_ALONG
    scale = (chest - hip).length / 0.40
    top = None
    for reach in (0.02, 0.04, 0.08):
        near = [vertex.co.z for vertex in body.data.vertices
                if abs(vertex.co.x) < reach * scale and abs(vertex.co.y - station.y) < 0.025 * scale]
        if near:
            top = max(near)
            break
    bpy.context.view_layer.update()
    points = {"socket_saddle": Vector((0.0, station.y, top)),
              "socket_rider": Vector((0.0, station.y, top + mounting.SADDLE_SEAT_M))}
    for name, point in points.items():
        socket = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(socket)
        socket.parent = armature
        socket.parent_type, socket.parent_bone = "BONE", "spine_01"
        bpy.context.view_layer.update()
        socket.matrix_world = Matrix.Translation(point)
    return points


def build(recipe):
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    warp = Warp(anatomy)
    canonical = flesh.primitives(anatomy)
    detailed = flesh.primitives(anatomy, appearance["muscle_definition"])
    points = rest_landmarks(anatomy)
    shells = keratin.build(canonical, warp)

    # The canonical sculpt fixes ground and scale for every variant.
    probe = surface.field_mesh("probe", canonical, RUNTIME_SOURCE_VOXEL)
    heights = [vertex.co.z for vertex in probe.vertices] + [vertex[2] for vertex in shells.vertices]
    ground, top = min(heights), max(heights)
    bpy.data.meshes.remove(probe)
    scale = anatomy["height_m"] / (top - ground)
    matrix = _transform(ground, scale)
    landmarks = _shading_landmarks(points, canonical, matrix)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = _sculpt(detailed, matrix, shading.skin_material(appearance, landmarks, recipe["seed"]))
    sculpt_keratin = _shell_object(shells, matrix)
    sculpt_keratin.data.materials.append(shading.keratin_material(appearance, 0.55 * anatomy["height_m"]))
    body = _runtime(canonical, matrix, _shell_object(shells, matrix))
    body.parent = root
    keratin_vertices = _keratin_assignment(body, shells, matrix)
    final_bones = {name: (matrix @ head, matrix @ tail) for name, (head, tail) in rest_bones(anatomy).items()}
    inverse = matrix.inverted()
    reference = np.array([tuple(inverse @ vertex.co) for vertex in body.data.vertices])
    skin = weights.skin(reference, canonical, rest_bones(anatomy), warp)
    for index, bone in keratin_vertices.items():
        skin[index] = [(bone, 1.0)]
    uv.unwrap(body, skin, keratin_vertices, final_bones)
    cage = _cage(body, keratin_vertices, {k: v for k, v in rest_bones(anatomy).items() if k != "root"}, matrix)
    _bake(body, [sculpt, sculpt_keratin], cage, scale)
    for obj in (sculpt, sculpt_keratin, cage):
        bpy.data.objects.remove(obj)

    final_bones["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    armature = rig.create(root, final_bones)
    rig.bind(body, armature, skin)
    _sockets(armature, body, final_bones)
    motion.bake(armature, final_bones, scale)
