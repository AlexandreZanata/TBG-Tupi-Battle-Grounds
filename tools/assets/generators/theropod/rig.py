"""Build and weight the pilot Game Rig from the loft's existing station data."""

import bpy
from mathutils import Vector

from generators.theropod_family import PARENTS

from .anatomy import ARM, LEG, limb_stations, spine_stations

REGION_LAYER = "theropod_region"
BODY, LEFT_LEG, RIGHT_LEG, LEFT_ARM, RIGHT_ARM, EYE, TOOTH = range(7)
LEFT_CLAW, RIGHT_CLAW, LEFT_TALON, RIGHT_TALON = range(7, 11)


def _smooth(value):
    fraction = min(1.0, max(0.0, value))
    return fraction * fraction * (3.0 - 2.0 * fraction)


def _blend(first, second, fraction):
    return {first: 1.0 - fraction, second: fraction}


def _chain(stations, coordinate):
    if coordinate <= stations[0][1]:
        return {stations[0][0]: 1.0}
    for (first, low), (second, high) in zip(stations, stations[1:]):
        if coordinate <= high:
            return _blend(first, second, _smooth((coordinate - low) / (high - low)))
    return {stations[-1][0]: 1.0}


def _centers(anatomy):
    return {name: Vector(center) for name, center, _, _ in spine_stations(anatomy)}


def _bones(anatomy, scaled):
    spine = _centers(anatomy)
    hip = spine["hip"]
    hinge = spine["jaw_hinge"] + Vector((0.0, .025, -.045))
    tail_names = ("tail_root", "tail_base", "tail_lower", "tail_mid", "tail_upper", "tail_sweep", "tail_tip")
    points = {
        "pelvis": (hip, spine["hip_front"]),
        "spine_01": (hip, spine["ribcage"]),
        "spine_02": (spine["ribcage"], spine["shoulder"]),
        "neck_01": (spine["collar_front"], spine["neck_mid"]),
        "neck_02": (spine["neck_mid"], spine["skull_base"]),
        "head": (spine["skull_base"], spine["snout"]),
        "jaw": (hinge, spine["jaw_front"] + Vector((0.0, -.07, -.078))),
    }
    for index, (first, second) in enumerate(zip(tail_names, tail_names[1:]), 1):
        points[f"tail_{index:02}"] = (spine[first], spine[second])

    for side, sign in (("l", 1), ("r", -1)):
        leg = {name: Vector(center) for name, center, _, _ in limb_stations(LEG, anatomy, sign)}
        arm = {name: Vector(center) for name, center, _, _ in limb_stations(ARM, anatomy, sign)}
        hip_center = Vector((leg["thigh"].x * .77, hip.y, hip.z - .115))
        toes = leg["toes"] + Vector((0.0, -.073, 0.0))
        points[f"thigh_{side}"] = (hip_center, leg["knee"])
        points[f"shin_{side}"] = (leg["knee"], leg["ankle"])
        points[f"foot_{side}"] = (leg["ankle"], toes)
        points[f"toe_{side}"] = (toes, toes + Vector((0.0, -.15, -.009)))
        points[f"arm_{side}"] = (arm["upper_arm"] + Vector((-.032 * sign, .02, .12)), arm["elbow"])
        points[f"forearm_{side}"] = (arm["elbow"], arm["wrist"])
        points[f"hand_{side}"] = (arm["wrist"], arm["fingers"])

    points = {name: tuple(scaled(point) for point in pair) for name, pair in points.items()}
    points["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    return points


def _body_weights(point, spine):
    stations = [
        ("head", spine["jaw_front"].y),
        ("neck_02", spine["neck_high"].y),
        ("neck_01", spine["neck_low"].y),
        ("spine_02", spine["shoulder"].y),
        ("spine_01", spine["ribcage"].y),
        ("pelvis", spine["hip"].y),
    ]
    for index, name in enumerate(
        ("tail_root", "tail_base", "tail_lower", "tail_mid", "tail_upper", "tail_sweep"), 1
    ):
        stations.append((f"tail_{index:02}", spine[name].y))
    weights = _chain(stations, point.y)
    # The closed pilot mesh flexes its lower muzzle across the hinge.
    front = _smooth((spine["jaw_hinge"].y + .035 - point.y) / .135)
    lower = _smooth((spine["jaw_front"].z - point.z) / .079)
    jaw = front * lower
    return {**{name: weight * (1.0 - jaw) for name, weight in weights.items()}, "jaw": jaw}


def _leg_weights(point, leg, side):
    weights = _chain([
        (f"foot_{side}", leg["ankle"].z - .075),
        (f"shin_{side}", leg["ankle"].z + .084),
        (f"thigh_{side}", leg["knee"].z + .12),
        ("pelvis", leg["thigh"].z + .221),
    ], point.z)
    toe = _smooth((leg["toes"].y + .03 - point.y) / .14)
    toe *= _smooth((leg["ankle"].z - .038 - point.z) / .11)
    return {**{name: weight * (1.0 - toe) for name, weight in weights.items()}, f"toe_{side}": toe}


def _arm_weights(point, arm, side):
    return _chain([
        (f"hand_{side}", arm["fingers"].z),
        (f"forearm_{side}", arm["wrist"].z + .055),
        (f"arm_{side}", arm["elbow"].z + .085),
        ("spine_02", arm["upper_arm"].z + .13),
    ], point.z)


def _weight(body, anatomy, scale, ground):
    regions = tuple(tag.value for tag in body.data.attributes[REGION_LAYER].data)
    body.data.attributes.remove(body.data.attributes[REGION_LAYER])
    spine = _centers(anatomy)
    limbs = {
        (chain is LEG, side): {name: Vector(center) for name, center, _, _ in
                              limb_stations(chain, anatomy, sign)}
        for chain in (LEG, ARM) for side, sign in (("l", 1), ("r", -1))
    }
    groups = {name: body.vertex_groups.new(name=name) for name in PARENTS if name != "root"}
    rigid = {
        EYE: "head", TOOTH: "jaw", LEFT_CLAW: "hand_l", RIGHT_CLAW: "hand_r",
        LEFT_TALON: "toe_l", RIGHT_TALON: "toe_r",
    }
    for vertex, region in zip(body.data.vertices, regions):
        point = vertex.co / scale + Vector((0, 0, ground))
        if region in rigid:
            weights = {rigid[region]: 1.0}
        elif region in (LEFT_LEG, RIGHT_LEG):
            side = "l" if region == LEFT_LEG else "r"
            weights = _leg_weights(point, limbs[True, side], side)
        elif region in (LEFT_ARM, RIGHT_ARM):
            side = "l" if region == LEFT_ARM else "r"
            weights = _arm_weights(point, limbs[False, side], side)
        else:
            weights = _body_weights(point, spine)
        influences = sorted(weights.items(), key=lambda value: (-value[1], value[0]))[:4]
        total = sum(weight for _, weight in influences)
        for name, weight in influences:
            if weight > 1e-7:
                groups[name].add([vertex.index], weight / total, "REPLACE")


def attach(root, body, anatomy, scale, ground):
    """Create one deform-only rig and assign stable, region-driven weights."""
    shift = Vector((0, 0, ground))
    points = _bones(anatomy, lambda point: (point - shift) * scale)
    rig = bpy.data.objects.new("rig", bpy.data.armatures.new("Theropod Game Rig"))
    rig.parent = root
    bpy.context.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent in PARENTS.items():
        bone = rig.data.edit_bones.new(name)
        bone.head, bone.tail = points[name]
        if parent:
            bone.parent = rig.data.edit_bones[parent]
            bone.align_roll(Vector((1, 0, 0)))
    bpy.ops.object.mode_set(mode="OBJECT")
    body.parent = rig
    modifier = body.modifiers.new("Theropod Skin", "ARMATURE")
    modifier.object = rig
    _weight(body, anatomy, scale, ground)
    return rig, points
