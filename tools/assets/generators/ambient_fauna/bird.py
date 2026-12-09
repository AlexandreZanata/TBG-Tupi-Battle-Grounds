"""Ambient bird body plan (ENV11): skeleton, sculpted body, feather cards, legs and LOD parts.

The body (head, neck, trunk, thighs) is a smooth union of anatomical masses
polygonized with OpenVDB and decimated; flight feathers, coverts and tail
feathers are thin closed cards painted from a feather atlas with an alpha
outline, each rigid on the bone that carries it in a real wing (primaries on
the hand and the fan joint, secondaries on the forearm, tertials on the
upper arm). Legs and toes are lofted tubes. The left side is built and
mirrored. Everything is authored at the species' reference size and scaled.
"""

import dataclasses
from math import cos, radians, sin

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from generators.sculpt import sdf, skinning, surface

from . import geometry

SKIN_SIZE_M = 1.6  # skinning constants are tuned for animals of this size; small birds are upscaled


def _lerp(a, b, t):
    return a + (b - a) * t


def landmarks(sp):
    p = {name: Vector(value) for name, value in sp["midline"].items()}
    for group in ("leg", "wing"):
        for name, (x, y, z) in sp[group].items():
            p[f"{name}_l"] = Vector((x, y, z))
            p[f"{name}_r"] = Vector((-x, y, z))
    return p


def bones(sp, parents):
    p = landmarks(sp)
    tail_back = p["tail_tip"] + (p["tail_tip"] - p["tail_mid"]).normalized() * 0.4 * (p["tail_tip"] - p["tail_mid"]).length
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.25 * sp["wingspan_m"] * 0.2, 0.0))),
        "pelvis": (p["hip"], p["hip"].lerp(p["chest"], 0.45)),
        "spine_01": (p["hip"], p["chest"]),
        "spine_02": (p["chest"], p["shoulder"]),
        "neck_01": (p["shoulder"], p["neck_mid"]),
        "neck_02": (p["neck_mid"], p["skull_base"]),
        "head": (p["skull_base"], p["beak_tip"]),
        "tail_01": (p["hip"], p["tail_mid"]),
        "tail_02": (p["tail_mid"], p["tail_tip"]),
    }
    for side in ("l", "r"):
        hand_mid = p[f"wrist_{side}"].lerp(p[f"hand_tip_{side}"], 0.35)
        result.update({
            f"upperarm_{side}": (p[f"shoulder_joint_{side}"], p[f"elbow_{side}"]),
            f"forearm_{side}": (p[f"elbow_{side}"], p[f"wrist_{side}"]),
            f"hand_{side}": (p[f"wrist_{side}"], p[f"hand_tip_{side}"]),
            f"fan_{side}": (hand_mid, p[f"hand_tip_{side}"] + (p[f"hand_tip_{side}"] - hand_mid) * 0.3),
            f"secondaries_{side}": (p[f"elbow_{side}"].lerp(p[f"wrist_{side}"], 0.5),
                                    p[f"elbow_{side}"].lerp(p[f"wrist_{side}"], 0.9)),
            f"thigh_{side}": (p[f"hip_joint_{side}"], p[f"knee_{side}"]),
            f"shin_{side}": (p[f"knee_{side}"], p[f"ankle_{side}"]),
            f"tarsus_{side}": (p[f"ankle_{side}"], p[f"ball_{side}"]),
            f"toes_{side}": (p[f"ball_{side}"], p[f"toe_tip_{side}"]),
            f"hallux_{side}": (p[f"ball_{side}"], p[f"hallux_tip_{side}"]),
        })
    if "streamer_l_01" in parents:
        length = sp["streamers"]["length"]
        for side, sign in (("l", 1.0), ("r", -1.0)):
            start = p["tail_tip"] + Vector((sign * 0.0035, 0.0, 0.0))
            mid = start + Vector((sign * 0.003, length * 0.5, -sp["streamers"]["droop"] * 0.35))
            end = start + Vector((sign * 0.006, length, -sp["streamers"]["droop"]))
            result[f"streamer_{side}_01"] = (start, mid)
            result[f"streamer_{side}_02"] = (mid, end)
    if "rectrices_l" in parents:
        for side, sign in (("l", 1.0), ("r", -1.0)):
            result[f"rectrices_{side}"] = (p["tail_mid"] + Vector((sign * 0.004, 0.0, 0.0)),
                                           tail_back + Vector((sign * 0.02, 0.0, 0.0)))
    return {name: result[name] for name in parents}


# ---------------------------------------------------------------- sculpted body


def _body_axis(p):
    return tuple((p["shoulder"] - p["hip"]).normalized())


def body_prims(sp):
    p = landmarks(sp)
    m = sp["masses"]
    scale = m["torso"][1][2]
    axis = _body_axis(p)
    prim = sdf.Prim
    prims = [
        prim("ellipsoid", m["torso"][0], radii=m["torso"][1], axis=axis, k=0.45 * scale,
             bones=("pelvis", "spine_01", "spine_02")),
        prim("ellipsoid", m["breast"][0], radii=m["breast"][1], axis=axis, k=0.40 * scale, bones=("spine_02", "spine_01")),
        prim("ellipsoid", m["rump"][0], radii=m["rump"][1], axis=axis, k=0.40 * scale, bones=("pelvis", "tail_01")),
        prim("cone", tuple(p["shoulder"] + Vector((0.0, 0.004, -0.006)) * (scale / 0.03)), tuple(p["neck_mid"]),
             r1=m["neck"][0], r2=(m["neck"][0] + m["neck"][1]) / 2, k=0.35 * scale, bones=("spine_02", "neck_01")),
        prim("cone", tuple(p["neck_mid"]), tuple(p["skull_base"]), r1=(m["neck"][0] + m["neck"][1]) / 2, r2=m["neck"][1],
             k=0.30 * scale, bones=("neck_01", "neck_02")),
        prim("ellipsoid", m["head"][0], radii=m["head"][1], axis=(0.0, -1.0, -0.12), k=0.28 * scale, bones=("head",)),
        prim("cone", m["beak_base"], tuple(p["beak_tip"]), r1=m["beak"][0], r2=m["beak"][1],
             aspect=(m["beak"][2], m["beak"][3]), k=0.12 * scale, bones=("head",)),
        prim("cone", tuple(p["hip"].lerp(p["tail_mid"], 0.3)), tuple(p["tail_tip"]), r1=0.42 * scale, r2=0.16 * scale,
             aspect=(0.8, 1.0), k=0.30 * scale, bones=("tail_01", "tail_02")),
    ]
    if m.get("crest"):
        start, end, r1, r2 = m["crest"]
        prims.append(prim("cone", start, end, r1=r1, r2=r2, aspect=(1.0, 0.5), k=0.12 * scale, bones=("head",)))
    if m.get("hook"):
        start, end, r1, r2 = m["hook"]
        prims.append(prim("cone", start, end, r1=r1, r2=r2, aspect=(1.0, 0.6), k=0.04 * scale, bones=("head",)))
    if m.get("ruff"):
        center, radii = m["ruff"]
        prims.append(prim("ellipsoid", center, radii=radii, axis=tuple((p["neck_mid"] - p["shoulder"]).normalized()),
                          k=0.25 * scale, bones=("spine_02", "neck_01")))
    for side, sign in (("l", 1.0), ("r", -1.0)):
        center, radii = m["thigh"]
        knee, ankle = p[f"knee_{side}"], p[f"ankle_{side}"]
        prims.append(prim("ellipsoid", (sign * center[0], center[1], center[2]), radii=radii, axis=(0.0, -0.6, -0.8),
                          k=0.35 * scale, bones=(f"thigh_{side}", f"shin_{side}"), group=f"leg_{side}", root=True))
        prims.append(prim("cone", tuple(knee + Vector((0.0, 0.002, 0.004))), tuple(knee.lerp(ankle, 0.62)),
                          r1=m["drumstick"][0], r2=m["drumstick"][1], k=0.15 * scale, bones=(f"shin_{side}",),
                          group=f"leg_{side}"))
        center, radii = m["shoulder_mass"]
        prims.append(prim("ellipsoid", (sign * center[0], center[1], center[2]), radii=radii, axis=(sign, 0.0, 0.0),
                          k=0.25 * scale, bones=("spine_02", f"upperarm_{side}"), group=f"wing_{side}", root=True))
    return prims


def _scaled(prims, factor):
    def mul(value):
        return tuple(component * factor for component in value)

    return [dataclasses.replace(prim, a=mul(prim.a), b=mul(prim.b), r1=prim.r1 * factor, r2=prim.r2 * factor,
                                radii=mul(prim.radii), k=prim.k * factor) for prim in prims]


def body_part(sp, rest, triangles, name):
    return sculpt_part(body_prims(sp), rest, sp["body_voxel"], triangles, SKIN_SIZE_M / (2.0 * sp["wingspan_m"]), name)


def sculpt_part(prims, rest, voxel, triangles, factor, name):
    """Polygonize, decimate, unwrap and skin a smooth union of masses; `factor` upscales for skinning."""
    obj = surface.link(name, surface.field_mesh(f"{name} sculpt", prims, voxel))
    surface.decimate(obj, triangles)
    data = bmesh.new()
    data.from_mesh(obj.data)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="BEAUTY", ngon_method="BEAUTY")
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(obj.data)
    data.free()
    _smart_uv(obj)
    points = np.array([tuple(v.co) for v in obj.data.vertices]) * factor
    bones_scaled = {key: (Vector(h) * factor, Vector(t) * factor) for key, (h, t) in rest.items() if key != "root"}
    weights = skinning.skin(points, _scaled(prims, factor), bones_scaled)
    part = geometry.from_blender(obj, weights, "body")
    mesh = obj.data
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(mesh)
    return part


def _smart_uv(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=radians(60), island_margin=0.012, area_weight=0.0, correct_aspect=True,
                             scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.012, rotate=True, scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")


# ---------------------------------------------------------------- wing


def _blend_weights(bounds, t):
    """Piecewise bone ownership along a chain with soft joints: bounds = [(t_joint, before, after, half)]."""
    for joint, before, after, half in bounds:
        if t < joint - half:
            return [(before, 1.0)]
        if t <= joint + half:
            share = (t - (joint - half)) / (2 * half)
            share = share * share * (3 - 2 * share)
            return [(before, 1.0 - share), (after, share)]
    return [(bounds[-1][2], 1.0)]


def _in_plane(span, angle_deg):
    """A wing-plane direction `angle_deg` behind the span axis (toward the trailing edge)."""
    span = Vector(span).normalized()
    trail = Vector((0.0, 1.0, 0.0))
    trail = (trail - span * trail.dot(span)).normalized()
    a = radians(angle_deg)
    return (span * cos(a) + trail * sin(a)).normalized()


def wing_part(sp, lod):
    """The left wing: arm tube, coverts, secondaries, primaries and wing claws."""
    p = landmarks(sp)
    shoulder, elbow, wrist, tip = (p[f"{name}_l"] for name in ("shoulder_joint", "elbow", "wrist", "hand_tip"))
    part = geometry.Part(smooth=False)
    arm = geometry.Part(smooth=True)
    up = Vector((0.0, 0.0, 1.0))
    thickness = sp["slab_thickness"]
    step = sp["lift_step"]
    regions = {kind: (f"{kind}_top", f"{kind}_under", "edge") for kind in ("prim", "sec", "cov", "tail", "str")}

    # Arm tube along humerus, ulna and hand; soft joints at elbow and wrist.
    lengths = [(elbow - shoulder).length, (wrist - elbow).length, (tip - wrist).length]
    total = sum(lengths)
    t_elbow, t_wrist = lengths[0] / total, (lengths[0] + lengths[1]) / total
    stations = 9 if lod == 0 else 5
    path, radii = [], []
    r_s, r_e, r_w, r_t = sp["arm_radius"]
    for index in range(stations):
        t = index / (stations - 1)
        if t <= t_elbow:
            local = t / t_elbow
            path.append(shoulder.lerp(elbow, local))
            radii.append((_lerp(r_s, r_e, local), _lerp(r_s, r_e, local) * 0.72))
        elif t <= t_wrist:
            local = (t - t_elbow) / (t_wrist - t_elbow)
            path.append(elbow.lerp(wrist, local))
            radii.append((_lerp(r_e, r_w, local), _lerp(r_e, r_w, local) * 0.62))
        else:
            local = (t - t_wrist) / (1 - t_wrist)
            path.append(wrist.lerp(tip, local))
            radius = _lerp(r_w, r_t, local)
            radii.append((radius, radius * 0.5))
    joints = [(t_elbow, "upperarm_l", "forearm_l", 0.06), (t_wrist, "forearm_l", "hand_l", 0.05)]
    geometry.loft(arm, path, radii, 6 if lod == 0 else 4, lambda t, _p: _blend_weights(joints, t), "arm",
                  up=(0.0, -1.0, 0.0))

    # Primaries: rigid on the hand; inner ones follow the fan joint that stacks them when folded.
    prim = sp["primaries"]
    count = prim["count"] if lod == 0 else max(5, prim["count"] // 2 + 1)
    span = (tip - wrist).normalized()
    for index in range(count):
        f = index / (count - 1)
        source = f * (prim["count"] - 1)
        length = float(np.interp(source, range(prim["count"]), prim["length"]))
        width = _lerp(prim["width"][0], prim["width"][1], f) * (1.0 if lod == 0 else 1.35)
        angle = _lerp(prim["angle_deg"][0], prim["angle_deg"][1], f)
        base = wrist.lerp(tip, _lerp(0.10, 1.0, f)) + Vector((0.0, 0.25 * r_w, 0.0))
        direction = _in_plane(span, angle)
        fan = (1.0 - f) ** 0.85
        # The quill stays on the hand; the vane swings with the fan joint toward its tip.
        weights = (lambda t, k=fan: [("hand_l", 1.0 - k * t), ("fan_l", k * t)])
        geometry.feather(part, base - direction * 0.08 * length, direction, length, width, up, thickness, weights,
                         regions["prim"], lift=step * (count - index) * 0.8, curve=-0.02 * length)

    # Secondaries: the quill stays on the forearm and the tip rides the secondaries joint, whose
    # translation (bird_motion.secondary_tuck) swings every feather back about its own base.
    lift_base = step * (count + 1) * 0.8
    group = sp["secondaries"]
    n = group["count"] if lod == 0 else max(3, (group["count"] + 1) // 2)
    forearm_axis = (wrist - elbow).normalized()
    for index in range(n):
        f = index / max(1, n - 1)
        length = _lerp(group["length"][0], group["length"][1], f)
        width = group["width"] * (1.0 if lod == 0 else 1.6)
        angle = _lerp(group["angle_deg"][0], group["angle_deg"][1], f)
        base = elbow.lerp(wrist, _lerp(-0.04, 0.97, f)) + Vector((0.0, 0.3 * r_e, 0.0))
        direction = _in_plane(forearm_axis, angle)
        geometry.feather(part, base - direction * 0.06 * length, direction, length, width, up, thickness,
                         lambda t: [("forearm_l", 1.0 - t), ("secondaries_l", t)], regions["sec"], lift=lift_base + step * (0.6 + 0.5 * (n - index)),
                         curve=-0.015 * length)

    # Covert sheets, one per arm segment: the leading edge rides the arm bone, the trailing edge the joint
    # that fans the flight feathers beneath it, so the sheet shears with them when the wing folds. The
    # humeral sheet doubles as scapulars and tertials and tapers toward the shoulder.
    cov = sp["coverts"]
    # The trailing covert edge lies `depth` down the secondaries, so it follows that share of their tips.
    reach = min(1.0, cov["depth"][1] / (0.5 * sum(group["length"])))
    covert_lift = lift_base + step * 8
    sheets = ((shoulder, elbow, [("upperarm_l", 1.0)], [("upperarm_l", 1.0)], (0.35, 1.0)),
              (elbow, wrist, [("forearm_l", 1.0)], [("secondaries_l", reach), ("forearm_l", 1.0 - reach)],
               (1.0, 1.0)),
              (wrist, tip, [("hand_l", 1.0)], [("hand_l", 0.6), ("fan_l", 0.4)], (1.0, 0.55)))
    for (start, end, leading_w, trailing_w, taper), depth in zip(sheets, cov["depth"]):
        axis = (end - start).normalized()
        a = start - axis * 0.10 * (end - start).length
        b = end + axis * 0.08 * (end - start).length
        stations_c = 3 if lod == 0 else 2
        spine = [a.lerp(b, i / (stations_c - 1)) for i in range(stations_c)]
        trailing = [depth * _lerp(taper[0], taper[1], i / (stations_c - 1)) for i in range(stations_c)]
        leading = [cov["lead"]] * stations_c
        # For the left wing `left` (n x d) points to the trailing edge: (right, left) = (leading, trailing).
        geometry.slab(part, spine, trailing, leading, up, thickness * 1.2,
                      lambda t, _p, lw=leading_w, tw=trailing_w: (lw, tw), regions["cov"], lift=covert_lift)

    for claw in sp["wing_claws"]:
        base = wrist.lerp(tip, claw["at"]) + Vector((0.0, -0.7 * r_w, 0.0002))
        forward = Vector((0.35, -1.0, 0.0)).normalized()
        down = Vector((0.0, 0.0, -1.0))
        length, curl, radius = claw["length"], claw["curl"], claw["radius"]
        path = [base - forward * 0.25 * length]
        for k in range(1, 4):
            t = k / 3
            path.append(base + forward * (length * t) + down * (length * curl * t * t))
        geometry.loft(arm, path, [radius, radius * 0.8, radius * 0.45, 0.0], 4, lambda t, _p: [("hand_l", 1.0)],
                      "claw")
    return part, arm


# ---------------------------------------------------------------- legs, tail, ribbons


def _rotate_z(vector, degrees):
    a = radians(degrees)
    return Vector((vector.x * cos(a) - vector.y * sin(a), vector.x * sin(a) + vector.y * cos(a), vector.z))


def leg_part(sp, lod):
    """The left leg below the feathered thigh: tibiotarsus, tarsometatarsus, three toes and the hallux."""
    p = landmarks(sp)
    r = sp["leg_radius"]
    part = geometry.Part(smooth=True)
    knee, ankle, ball = p["knee_l"], p["ankle_l"], p["ball_l"]
    sides = 6 if lod == 0 else 4
    shin = [knee.lerp(ankle, 0.30), knee.lerp(ankle, 0.68), ankle]
    geometry.loft(part, shin, [r["shin"][0], (r["shin"][0] + r["shin"][1]) / 2, r["shin"][1]], sides,
                  lambda t, _p: [("shin_l", 1.0)], "leg")
    top = ankle + (ankle - ball).normalized() * r["shin"][1]
    tarsus = [top, ankle.lerp(ball, 0.5), ball + (ball - ankle).normalized() * 0.3 * r["tarsus"][1]]
    geometry.loft(part, tarsus, [r["tarsus"][0], (r["tarsus"][0] + r["tarsus"][1]) / 2, r["tarsus"][1]], sides,
                  lambda t, _p: [("shin_l", 0.6), ("tarsus_l", 0.4)] if t < 0.08 else [("tarsus_l", 1.0)], "leg")
    forward = p["toe_tip_l"] - ball
    toe_r = r["toe"]
    toe_sides = 5 if lod == 0 else 3
    for angle, length_scale in ((0.0, 1.0), (27.0, 0.84), (-25.0, 0.80)):
        direction = _rotate_z(forward, angle)
        length = direction.length * length_scale
        d = direction.normalized()
        start = ball + d * (-0.3 * toe_r) + Vector((0.0, 0.0, 0.25 * toe_r))
        path = [start, ball + d * (0.40 * length) + Vector((0.0, 0.0, toe_r * 0.15)),
                ball + d * (0.80 * length) + Vector((0.0, 0.0, toe_r * 0.10)),
                ball + d * length + Vector((0.0, 0.0, -0.9 * (ball.z - 0.0004) + 0.0))]
        path[-1].z = max(0.0003, path[-1].z)
        geometry.loft(part, path, [toe_r, toe_r * 0.85, toe_r * 0.62, 0.0], toe_sides,
                      lambda t, _p: [("toes_l", 1.0)], "toe")
    back = p["hallux_tip_l"] - ball
    path = [ball + back.normalized() * (-0.2 * toe_r), ball + back * 0.45 + Vector((0.0, 0.0, toe_r * 0.1)),
            ball + back * 0.85, p["hallux_tip_l"]]
    geometry.loft(part, path, [toe_r * 0.9, toe_r * 0.8, toe_r * 0.55, 0.0], toe_sides,
                  lambda t, _p: [("hallux_l", 1.0)], "toe")
    return part


def tail_part(sp, lod, parents):
    """The tail feathers on the pygostyle; a fan spreads on the rectrices joints when the rig has them."""
    t = sp["tail"]
    p = landmarks(sp)
    part = geometry.Part(smooth=False)
    count = t["count"] if lod == 0 else max(3, t["count"] // 2 + 1)
    center = p["tail_mid"].lerp(p["tail_tip"], 0.55)
    up = Vector((0.0, 0.05, 1.0)).normalized()
    fan = "rectrices_l" in parents
    for index in range(count):
        f = index / max(1, count - 1)
        side = 2.0 * f - 1.0
        angle = side * t["spread_deg"] / 2.0
        direction = Vector((sin(radians(angle)), cos(radians(angle)), -0.10)).normalized()
        base = center + Vector((side * t["width"] * 0.9, 0.0, 0.0)) - direction * 0.12 * t["length"]
        length = t["length"] * (0.94 + 0.06 * cos(side * 1.4))
        weights = [("tail_02", 1.0)]
        if fan and abs(side) > 1e-6:
            share = min(1.0, abs(side))
            weights = [("tail_02", 1.0 - share), ("rectrices_l" if side > 0 else "rectrices_r", share)]
        lift = sp["lift_step"] * (count / 2.0 - abs(index - (count - 1) / 2.0))
        geometry.feather(part, base, direction, length, t["width"] * (1.0 if lod == 0 else 1.4), up,
                         sp["slab_thickness"], weights, ("tail_top", "tail_under", "edge"), lift=lift,
                         curve=-0.02 * length)
    return part


def streamer_part(sp, rest, lod):
    """The left ribbon rectrix of Confuciusornis, bending on two joints."""
    s = sp["streamers"]
    part = geometry.Part(smooth=False)
    a, b = rest["streamer_l_01"]
    _, c = rest["streamer_l_02"]
    stations = 9 if lod == 0 else 4
    spine, half = [], []
    for index in range(stations):
        t = index / (stations - 1)
        point = a.lerp(b, t * 2) if t <= 0.5 else b.lerp(c, t * 2 - 1)
        spine.append(point + Vector((0.0, 0.0, 0.002 * sin(t * 6.0))))
        width = float(np.interp(t, (0.0, 0.5, 1.0), s["width"]))
        half.append(width / 2.0)
    joints = [(0.04, "tail_02", "streamer_l_01", 0.04), (0.5, "streamer_l_01", "streamer_l_02", 0.12)]
    geometry.slab(part, spine, half, half, Vector((0.0, 0.0, 1.0)), sp["slab_thickness"] * 0.9,
                  lambda t, _p: _blend_weights(joints, t), ("str_top", "str_under", "edge"),
                  lift=sp["lift_step"] * 4)
    return part


def _mirror_name(name):
    if name.endswith("_l"):
        return name[:-2] + "_r"
    return name.replace("_l_", "_r_")


def mirrored(part):
    out = geometry.Part(smooth=part.smooth)
    out.verts = [(-x, y, z) for x, y, z in part.verts]
    out.weights = [[(_mirror_name(bone), weight) for bone, weight in influences] for influences in part.weights]
    out.tris = [(a, c, b) for a, b, c in part.tris]
    out.uv = [(first, third, second) for first, second, third in part.uv]
    out.regions = list(part.regions)
    return out


def parts(sp, rest, parents, lod):
    body = body_part(sp, rest, sp["body_triangles"][lod], f"body_lod{lod}")
    feathers, arm = wing_part(sp, lod)
    leg = leg_part(sp, lod)
    result = [body, feathers, mirrored(feathers), arm, mirrored(arm), leg, mirrored(leg), tail_part(sp, lod, parents)]
    if sp["streamers"]:
        ribbon = streamer_part(sp, rest, lod)
        result += [ribbon, mirrored(ribbon)]
    return result
