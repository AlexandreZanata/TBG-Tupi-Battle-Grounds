"""Fit the MPFB GameEngine armature to atlas landmarks and transfer its skin weights."""

import bpy
from mathutils import Matrix, Vector
from mathutils.kdtree import KDTree


def end(points, upper):
    """Average the end cap of a long bone instead of using its single extreme vertex."""
    cap = sorted(points, key=lambda p: p.z, reverse=upper)[:max(3, len(points) // 22)]
    return sum(cap, Vector()) / len(cap)


def midpoint(a, b):
    return (a + b) * 0.5


def body_joints(bones, original):
    """Resolve the atlas shoulder, elbow, wrist, hip, knee and ankle landmarks."""
    joints = {name: (head * 1.08, tail * 1.08) for name, (head, tail) in original.items()}
    for side in ("left", "right"):
        suffix = side[0]

        def point(name, upper):
            return end(bones[f"{side} {name}"][0], upper)

        shoulder = point("humerus", True)
        elbow = midpoint(point("humerus", False), point("radius", True))
        wrist = midpoint(point("radius", False), point("ulna", False))
        palm = point("third metacarpal bone", False)
        hip = point("femur", True)
        knee = midpoint(point("femur", False), point("tibia", True))
        ankle = midpoint(point("tibia", False), point("talus", True))
        ball = point("first metatarsal bone", False)
        joints[f"clavicle_{suffix}"] = (point("clavicle", False), shoulder)
        joints[f"upperarm_{suffix}"] = (shoulder, elbow)
        joints[f"lowerarm_{suffix}"] = (elbow, wrist)
        joints[f"hand_{suffix}"] = (wrist, palm)
        joints[f"thigh_{suffix}"] = (hip, knee)
        joints[f"calf_{suffix}"] = (knee, ankle)
        joints[f"foot_{suffix}"] = (ankle, ball)
        joints[f"ball_{suffix}"] = (ball, ball + Vector((0, -0.038, 0)))

        old_wrist = original[f"hand_{suffix}"][0]
        old_palm = original[f"middle_01_{suffix}"][0]
        rotation = (old_palm - old_wrist).rotation_difference(palm - wrist)
        for finger in ("thumb", "index", "middle", "ring", "pinky"):
            catalog_name = "little" if finger == "pinky" else finger
            for index, section in enumerate(("proximal", "middle", "distal"), 1):
                name = f"{finger}_{index:02d}_{suffix}"
                atlas_name = f"{section} phalanx of {side} {catalog_name}"
                if finger != "thumb":
                    atlas_name += " finger"
                part = bones.get(atlas_name)
                if part:
                    joints[name] = (end(part[0], True), end(part[0], False))
                else:
                    a, b = original[name]
                    joints[name] = (wrist + rotation @ (a - old_wrist),
                                    wrist + rotation @ (b - old_wrist))
    return joints


def fit_rig(rig, skeleton):
    """Fit joint locations in the rest pose while preserving MPFB bone names and parents."""
    matrix = rig.matrix_world
    local = matrix.inverted()
    bones = rig.data.bones
    old = {bone.name: bone.matrix_local.copy() for bone in bones}
    lengths = {bone.name: bone.length for bone in bones}
    ends = {bone.name: (matrix @ bone.head_local, matrix @ bone.tail_local) for bone in bones}
    targets = body_joints(skeleton, ends)

    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    for bone in rig.data.edit_bones:
        bone.use_connect = False
    for bone in rig.data.edit_bones:
        head, tail = targets[bone.name]
        old_axis = bone.tail - bone.head
        desired = local @ tail - local @ head
        # Transport the original roll with the axis so left and right keep their frame conventions.
        around = old_axis.rotation_difference(desired) @ bone.matrix.to_3x3().col[2]
        bone.head = local @ head
        bone.tail = local @ tail
        bone.align_roll(around)
    bpy.ops.object.mode_set(mode="OBJECT")
    return {
        bone.name: bone.matrix_local @ Matrix.Diagonal((1, bone.length / lengths[bone.name], 1, 1))
        @ old[bone.name].inverted()
        for bone in rig.data.bones
    }


def weight_donor(body, rig, transforms):
    """Warp the official weighted MPFB surface into the atlas bind pose for interpolation."""
    names = {group.index: group.name for group in body.vertex_groups}
    body_index = body.vertex_groups["body"].index
    samples = []
    weights = []
    for vertex in body.data.vertices:
        if not any(group.group == body_index for group in vertex.groups):
            continue
        influences = [(names[g.group], g.weight) for g in vertex.groups
                      if names[g.group] in transforms and g.weight > 0]
        if not influences:
            continue
        total = sum(weight for _, weight in influences)
        point = sum((transforms[name] @ vertex.co * weight for name, weight in influences), Vector()) / total
        samples.append(rig.matrix_world @ point)
        weights.append(influences)
    if not samples:
        raise RuntimeError("MPFB supplied no weighted body vertices")
    tree = KDTree(len(samples))
    for index, coordinate in enumerate(samples):
        tree.insert(coordinate, index)
    tree.balance()
    return tree, weights


def drive(obj, rig, influences):
    """Create the same Blender armature binding for each editable anatomical layer."""
    groups = {}
    for index, weights in enumerate(influences):
        for name, value in weights:
            if name not in groups:
                groups[name] = obj.vertex_groups.new(name=name)
            groups[name].add([index], value, "REPLACE")
    previous = obj.matrix_world.copy()
    obj.parent = rig
    obj.matrix_world = previous
    modifier = obj.modifiers.new("MPFB GameEngine", "ARMATURE")
    modifier.object = rig
    modifier.use_deform_preserve_volume = True


def transfer_weights(vertices, donor):
    """Interpolate up to four influences from the fitted MPFB reference."""
    tree, weights = donor
    for vertex in vertices:
        values = {}
        for _, index, distance in tree.find_n(vertex, 4):
            coefficient = 1.0 / max(distance, 0.002)**2
            for name, weight in weights[index]:
                values[name] = values.get(name, 0.0) + coefficient * weight
        strongest = sorted(values.items(), key=lambda item: item[1], reverse=True)[:4]
        total = sum(value for _, value in strongest)
        yield [(name, value / total) for name, value in strongest]


def bone_name(part, vertex, rig):
    """Choose rigid joints for atlas bones, using explicit anatomical limb names first."""
    side = part.split(" ", 1)[0]
    direct = {
        "clavicle": "clavicle", "scapula": "clavicle", "humerus": "upperarm",
        "radius": "lowerarm", "ulna": "lowerarm", "femur": "thigh",
        "tibia": "calf", "fibula": "calf", "patella": "thigh",
        "talus": "foot", "calcaneus": "foot",
    }
    if side in ("left", "right"):
        component = part.split(" ", 1)[1]
        if component in direct:
            return f"{direct[component]}_{side[0]}"
        if component == "hip bone":
            return "pelvis"
        if "rib" in component or "cartilage" in component:
            return "spine_03" if vertex.z > 1.18 else "spine_02"
        if "metatarsal" in component or "cuneiform" in component or "cuboid" in component:
            return f"foot_{side[0]}"
        if "metacarpal" in component or component in {
            "scaphoid", "lunate", "triquetral", "pisiform", "trapezium", "trapezoid", "capitate", "hamate"
        }:
            return f"hand_{side[0]}"
    if part in ("skull", "mandible"):
        return "head"
    if part == "sternum":
        return "spine_03"
    if part in ("sacrum", "coccyx"):
        return "pelvis"
    local = rig.matrix_world.inverted() @ vertex

    def distance(bone):
        axis = bone.tail_local - bone.head_local
        fraction = (local - bone.head_local).dot(axis) / axis.length_squared
        nearest = bone.head_local + axis * max(0.0, min(fraction, 1.0))
        return (local - nearest).length_squared

    return min((bone for bone in rig.data.bones if bone.use_deform), key=distance).name
