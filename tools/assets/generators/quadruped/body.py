"""Runtime mesh, rigid shells, bake cage and UV regions for sculpted quadrupeds (SR12, SR13)."""

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from generators.sculpt import bake as baking, surface


def region(influences, regions, limbs):
    """Name a vertex's UV region from its dominant joint: a body region or `<limb>_<side>`."""
    bone = max(influences, key=lambda item: item[1])[0]
    if bone in regions:
        return regions[bone]
    for prefix, name in limbs:
        if bone.startswith(prefix + "_"):
            return f"{name}_{bone[-1]}"
    return "barrel"


def shell_object(shells, matrix, name):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(shells.vertices, [], shells.faces)
    mesh.transform(matrix)
    data = bmesh.new()
    data.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(mesh)
    data.free()
    return surface.link(name, mesh)


def runtime(prims, object_name, mesh_name, voxel, triangles):
    """The decimated runtime surface in authoring space; grounding is measured on it."""
    body = surface.link(object_name, surface.field_mesh(mesh_name, prims, voxel))
    surface.decimate(body, triangles)
    return body


def finish_runtime(body, matrix, shells_object=None):
    """Scale into place, join rigid shells, triangulate and smooth-shade."""
    body.data.transform(matrix)
    if shells_object is not None:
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


def rigid_assignment(body, shells, matrix):
    """Shell vertices keep their joint; match them by exact position."""
    lookup = {tuple(round(value, 5) for value in matrix @ Vector(point)): bone
              for point, bone in zip(shells.vertices, shells.bones)}
    result = {}
    for vertex in body.data.vertices:
        bone = lookup.get(tuple(round(value, 5) for value in vertex.co))
        if bone:
            result[vertex.index] = bone
    return result


def cage(body, rigid, bones, matrix, mouth_corner, largest=0.02, lip=(0.04, 0.03), mouth_tip=None,
         mouth_extrude=0.008):
    """Inflate by about half the local limb radius, at most `largest` m.

    Within `lip` (depth, height in m) of the mouth corner the cage stays
    compact (`mouth_extrude`, thick enough to stay outside the decimated
    sculpt without crossing into the opposite lip). With `mouth_tip`, that
    band follows the whole mouth line from the corner to the tip.
    """
    corner = matrix @ Vector(mouth_corner)
    tip = None if mouth_tip is None else matrix @ Vector(mouth_tip)
    segments = [(matrix @ head, matrix @ tail) for head, tail in bones.values()]
    heads = np.array([tuple(head) for head, _ in segments])
    tails = np.array([tuple(tail) for _, tail in segments])
    axis = tails - heads
    lengths = np.maximum((axis ** 2).sum(axis=1), 1e-12)

    def near_mouth(point):
        line = corner
        if tip is not None:
            along = min(max((point.y - corner.y) / (tip.y - corner.y), 0.0), 1.0)
            line = corner.lerp(tip, along)
        return abs(point.y - line.y) < lip[0] and abs(point.z - line.z) < lip[1]

    def extrude(_, point):
        if near_mouth(point):
            return mouth_extrude
        offset = np.array(tuple(point)) - heads
        t = np.clip((offset * axis).sum(axis=1) / lengths, 0.0, 1.0)
        nearest = np.linalg.norm(offset - t[:, None] * axis, axis=1).min()
        return float(np.clip(0.5 * nearest, mouth_extrude, largest))

    return baking.uniform_cage(body, extrude, rigid=rigid)
