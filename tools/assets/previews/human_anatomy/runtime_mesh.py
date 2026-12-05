"""Fit the anatomical study exterior to Origins' installed humanoid bind pose."""

import argparse
import json
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Vector
import numpy as np


def native_joint(name):
    for source, target in (("lowerarm_", "forearm_"), ("calf_", "shin_"), ("ball_", "toe_")):
        if name.startswith(source):
            return target + name[-1]
    if name.startswith("thumb_"):
        return "thumb_" + name[-1]
    if name.startswith(("index_", "middle_", "ring_", "pinky_")):
        return "fingers_" + name[-1]
    return {"Root": "root", "neck_01": "neck"}.get(name, name)


def transforms(rig, native):
    """Use source and destination limb axes rather than assuming equal bind orientations."""
    ends = {}
    for side in ("l", "r"):
        ends.update({f"{a}_{side}": f"{b}_{side}" for a, b in (
            ("upperarm", "forearm"), ("forearm", "hand"), ("hand", "fingers"),
            ("thigh", "shin"), ("shin", "foot"), ("foot", "toe"),
        )})
    ends.update({"pelvis": "spine_01", "spine_01": "spine_02", "spine_02": "spine_03",
                 "spine_03": "neck", "neck": "head"})
    for bone in rig.data.bones:
        old = rig.matrix_world @ bone.head_local
        axis = (rig.matrix_world @ bone.tail_local) - old
        joint = native_joint(bone.name)
        target = native[joint]
        source = bone.name
        if joint == "head":
            old = Vector((0.0, -0.024, 1.506))
        elif joint == "neck":
            old = Vector((0.0, 0.004, 1.392))
            axis = Vector((0.0, -0.028, 0.114))
        elif joint == "spine_03":
            old = Vector((0.0, 0.007, 1.264))
            axis = Vector((0.0, -0.003, 0.128))
        if joint in ends and axis.length > 0.001:
            wanted = native[ends[joint]] - target
            rotation = axis.rotation_difference(wanted).to_matrix()
            # The MPFB hand line is shorter than the hand-to-knuckle distance in Origins.
            length_ratio = min(1.24, max(0.80, wanted.length / axis.length))
        elif joint.startswith(("thumb_", "fingers_", "toe_")):
            # An individual digit keeps its shape while the whole hand follows its wrist.
            base = ("foot_" if joint.startswith("toe_") else "hand_") + joint[-1]
            old = rig.matrix_world @ rig.data.bones[base].head_local
            axis = (rig.matrix_world @ rig.data.bones[base].tail_local) - old
            target = native[base]
            rotation = axis.rotation_difference(native[ends[base]] - target).to_matrix()
            length_ratio = 1.0
        else:
            rotation = axis.rotation_difference(axis).to_matrix()
            length_ratio = 1.0
        unit = axis.normalized()
        yield source, (joint, old, target, rotation, unit, length_ratio)


def allowed(coordinate, native, surface):
    x, _, z = coordinate
    armlimb = native.startswith(("clavicle_", "upperarm_", "forearm_", "hand_", "thumb_", "fingers_"))
    leg = native.startswith(("thigh_", "shin_", "foot_", "toe_"))
    if surface == "garment":
        return native in ("pelvis", "spine_01", "spine_02", "thigh_l", "thigh_r")
    if z > 1.495:
        return native == "head"
    if abs(x) > 0.194 and z < 1.28 and z > 0.70:
        return armlimb
    if z < 0.81 and abs(x) < 0.192:
        return leg or native == "pelvis"
    return not armlimb or (z > 1.28 and abs(x) > 0.135)


def fallback(coordinate, surface):
    x, _, z = coordinate
    side = "l" if x >= 0 else "r"
    if surface == "garment":
        return "pelvis" if z > 0.865 else f"thigh_{side}"
    if z >= 1.495:
        return "head"
    if abs(x) > 0.194 and z > 0.70:
        return f"{'upperarm' if z > 1.09 else 'lowerarm' if z > 0.885 else 'hand'}_{side}"
    if z < 0.81:
        return f"{'foot' if z < 0.08 else 'calf' if z < 0.44 else 'thigh'}_{side}"
    return "neck_01" if z > 1.39 else "spine_03" if z > 1.21 else "spine_02" if z > 1.07 else "pelvis"


def fit_mesh(obj, mapping, indices, triangles, color, surface="skin"):
    copy = obj.copy()
    copy.data = obj.data.copy()
    bpy.context.scene.collection.objects.link(copy)
    copy.matrix_world = obj.matrix_world.copy()
    bpy.context.view_layer.objects.active = copy
    for modifier in list(copy.modifiers):
        copy.modifiers.remove(modifier)
    reduce = copy.modifiers.new("Preview triangle budget", "DECIMATE")
    reduce.ratio = min(1.0, triangles / sum(len(p.vertices) - 2 for p in copy.data.polygons))
    bpy.ops.object.modifier_apply(modifier=reduce.name)

    groups = {group.index: mapping[group.name] for group in copy.vertex_groups if group.name in mapping}
    joints = np.zeros((len(copy.data.vertices), 4), dtype=np.uint8)
    weights = np.zeros((len(copy.data.vertices), 4), dtype=np.float32)
    positions = np.empty((len(copy.data.vertices), 3), dtype=np.float32)
    for vertex in copy.data.vertices:
        coordinate = copy.matrix_world @ vertex.co
        point = Vector()
        if surface == "skin" and 0.715 < coordinate.z < 0.835 and abs(coordinate.x) < 0.060:
            coordinate.y = max(coordinate.y, -0.075)
        choices = [(groups[e.group], e.weight) for e in vertex.groups
                   if e.group in groups and e.weight > 0.000001 and allowed(coordinate, groups[e.group][0], surface)]
        if not choices:
            choices = [(mapping[fallback(coordinate, surface)], 1.0)]
        influences = {}
        for (joint, old, new, rotation, unit, ratio), weight in choices:
            relative = coordinate - old
            point += weight * (new + rotation @ (relative + unit * relative.dot(unit) * (ratio - 1)))
            influences[joint] = influences.get(joint, 0.0) + weight
        point /= sum(influences.values())
        best = sorted(influences.items(), key=lambda pair: pair[1], reverse=True)[:4]
        total = sum(weight for _, weight in best)
        for column, (joint, weight) in enumerate(best):
            joints[vertex.index, column] = indices[joint]
            weights[vertex.index, column] = weight / total
        positions[vertex.index] = point.x, point.z, -point.y
        vertex.co = copy.matrix_world.inverted() @ point
    mesh = copy.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    mesh.calc_loop_triangles()
    normals = np.asarray([(v.normal.x, v.normal.z, -v.normal.y) for v in mesh.vertices], dtype=np.float32)
    faces = np.asarray([tri.vertices[:] for tri in mesh.loop_triangles], dtype=np.uint32)
    colors = np.tile(np.asarray(color, dtype=np.uint8), (len(positions), 1))
    bpy.data.objects.remove(copy, do_unlink=True)
    return positions, normals, joints, weights, colors, faces


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("joints", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    native = {k: Vector(v) for k, v in json.loads(args.joints.read_text()).items()}
    indices = {name: i for i, name in enumerate(native)}
    rig = next(obj for obj in bpy.context.scene.objects if obj.type == "ARMATURE")
    bpy.context.view_layer.update()
    mapping = dict(transforms(rig, native))
    objects = bpy.context.scene.objects
    skin = next(o for o in objects if o.name.startswith("Human exterior"))
    shorts = next(o for o in objects if o.name.startswith("Preview garment"))
    eyes = [o for o in objects if o.name.endswith((" iris", " sclera"))]
    for lod, skin_tris, shorts_tris, eye_tris in ((0, 4200, 510, 52), (1, 1930, 290, 40)):
        pieces = [
            fit_mesh(skin, mapping, indices, skin_tris, (114, 69, 49, 255)),
            fit_mesh(shorts, mapping, indices, shorts_tris, (10, 15, 18, 255), surface="garment"),
            *(fit_mesh(o, mapping, indices, eye_tris,
                       (145, 136, 110, 255) if o.name.endswith("sclera") else (22, 14, 8, 255))
              for o in eyes),
        ]
        merged = [np.concatenate([p[i] for p in pieces]) for i in range(5)]
        offset = 0
        faces = []
        for piece in pieces:
            faces.append(piece[5] + offset)
            offset += len(piece[0])
        np.savez(args.out / f"lod{lod}.npz", positions=merged[0], normals=merged[1], joints=merged[2],
                 weights=merged[3], colors=merged[4], faces=np.concatenate(faces))


if __name__ == "__main__":
    main()
