"""Stylized Realism light theropod: sculpt in Blender, ship a baked runtime mesh.

Pipeline (docs/assets/SR-PIPELINE.md):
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

from . import flesh, keratin, motion, rig, shading, surface, uv, weights
from .flesh import MOUTH
from .skeleton import Warp, bones as rest_bones, landmarks as rest_landmarks

SCULPT_VOXEL = 0.005
RUNTIME_SOURCE_VOXEL = 0.008
BODY_TRIANGLES = 6800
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
    """Inflate the runtime mesh by about half the local limb radius for tracing."""
    cage = surface.link("bake_cage", body.data.copy())
    segments = [(matrix @ head, matrix @ tail) for head, tail in bones.values()]
    heads = np.array([tuple(head) for head, _ in segments])
    tails = np.array([tuple(tail) for _, tail in segments])
    points = np.array([tuple(vertex.co) for vertex in cage.data.vertices])
    axis = tails - heads
    lengths = np.maximum((axis ** 2).sum(axis=1), 1e-12)
    t = np.clip(np.einsum("vbk,bk->vb", points[:, None, :] - heads[None], axis) / lengths, 0.0, 1.0)
    nearest = np.linalg.norm(points[:, None, :] - (heads[None] + t[..., None] * axis[None]), axis=2).min(axis=1)
    normals = [vertex.normal.copy() for vertex in cage.data.vertices]
    for index, vertex in enumerate(cage.data.vertices):
        extrude = 0.0015 if index in keratin_vertices else float(np.clip(0.55 * nearest[index], 0.004, 0.025))
        vertex.co = vertex.co + normals[index] * extrude
    return cage


def _bake(body, sources, cage, scale):
    images = {
        "color": shading.new_image("theropod_color", shading.COLOR_SIZE, "sRGB"),
        "normal": shading.new_image("theropod_normal", shading.NORMAL_SIZE, "Non-Color"),
        "orm": shading.new_image("theropod_orm", shading.ORM_SIZE, "Non-Color"),
    }
    roughness = shading.new_image("bake_roughness", shading.COLOR_SIZE, "Non-Color")
    occlusion = shading.new_image("bake_occlusion", AO_SIZE, "Non-Color")
    body.data.materials.clear()
    body.data.materials.append(shading.runtime_material(images))
    bpy.context.scene.world = bpy.data.worlds.new("bake")
    bpy.context.scene.world.light_settings.distance = 0.25 * scale
    shading.bake(body, sources, cage, [
        (images["normal"], "NORMAL", None, 4, True),
        (images["color"], "DIFFUSE", {"COLOR"}, 4, True),
        (roughness, "ROUGHNESS", None, 4, True),
        (occlusion, "AO", None, 32, False),
    ])
    shading.finish(images, occlusion, roughness)
    nodes = body.active_material.node_tree.nodes
    nodes.remove(nodes["bake_target"])
    for image in (roughness, occlusion):
        bpy.data.images.remove(image)
    return shading.pack(images)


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
    motion.bake(armature, final_bones, scale)
