"""Limb lofts, quadruped/biped feet and digits for the Frontier Fauna quad-flow cage (ADR-0069).

Each limb leaves a 16-vert torso socket through an organic muscular collar, lofts through
the anatomy stations with zero twist and ends in a cushioned weight-bearing foot whose
digits are extruded as closed manifolds (faces + edges + verts, no bulkheads). Biped arms
end in a closed hand cap; their claws and wing feathers are accessories.
"""

from math import atan2, cos, radians, sin, tau

from mathutils import Vector

from generators.creature_realism.herbivores import cage_ops
from generators.creature_realism.herbivores.cage_ops import (align_loop_to_ring, bridge_rings, build_quadruped_foot,
                                                              cap_symmetric_ring, limb_ring_points, smooth_limb_collar)

from . import anatomy

# Perimeter band faces (vertex pairs on the 16-vert foot ring, 0 = front centre, 4 = outer side).
DIGIT_BANDS = {
    3: ([(15, 0), (0, 1)], [(2, 3), (3, 4)], [(12, 13), (13, 14)]),
    4: ([(12, 13)], [(14, 15)], [(0, 1)], [(2, 3)]),
    5: ([(11, 12)], [(13, 14)], [(15, 0)], [(1, 2)], [(3, 4)]),
}
# Lateral angle of each digit (degrees, + toward the outside of the foot), matching DIGIT_BANDS.
DIGIT_ANGLES = {3: (0.0, 26.0, -26.0), 4: (-34.0, -12.0, 10.0, 30.0), 5: (-58.0, -30.0, -4.0, 22.0, 46.0)}


def _axes(centers):
    out = []
    for i in range(len(centers)):
        a = centers[min(i + 1, len(centers) - 1)] - centers[max(i - 1, 0)]
        out.append(a.normalized())
    return out


def loft_limb(bm, socket_loop, stations, side, reg_layer, reg_limb, reg_foot, foot_rings=2):
    """Collar + lofted rings; returns (collar_ring, last_ring)."""
    centers = [st[1] for st in stations]
    axes = _axes(centers)
    n = len(socket_loop)
    pts0 = limb_ring_points(centers[0], axes[0], side, n, stations[0][2], stations[0][3], stations[0][4], stations[0][5])
    collar, first = smooth_limb_collar(bm, socket_loop, pts0, side, reg_layer, reg_limb)
    prev = first
    cut = len(stations) - foot_rings
    for idx in range(1, len(stations)):
        _, center, rx, ry, fr, rb = stations[idx]
        pts = limb_ring_points(center, axes[idx], side, n, rx, ry, fr, rb)
        ring = [bm.verts.new(p) for p in align_loop_to_ring(prev, pts)]
        bridge_rings(bm, prev, ring, reg_layer, reg_foot if idx >= cut else reg_limb)
        prev = ring
    return collar, prev


def _digit_paths(ball, side, pad, digits, sole_z, sc):
    """Toe paths `[(center, dir, rx, rz_top, rz_bot), ...]` for each digit of the foot spec."""
    s = float(side)
    rx_pad, ry_pad = pad[0] * sc, pad[1] * sc
    count = digits["count"]
    toe_r = digits["radius"] * sc
    length = digits["length"] * sc
    droop = digits.get("droop", 0.06)
    lengths = digits.get("lengths", (1.0,) * count)
    specs = []
    for bands, angle, rel in zip(DIGIT_BANDS[count], DIGIT_ANGLES[count], lengths):
        a = radians(angle * digits.get("splay", 1.0))
        d = Vector((s * sin(a), -cos(a), -droop)).normalized()
        root = Vector((ball.x + s * sin(a) * rx_pad * 0.86, ball.y - cos(a) * ry_pad * 0.86, sole_z))
        segs = []
        steps = digits.get("segments", 2)
        for k in range(steps):
            t = (k + 1) / steps
            c = root + d * (length * rel * t)
            c.z = sole_z + toe_r * (0.66 - 0.16 * t)
            taper = 1.0 - 0.22 * t
            segs.append((c, d, toe_r * taper, toe_r * 0.72 * taper, toe_r * 0.62 * taper))
        specs.append((bands, segs))
    return specs


def build_foot(bm, last_ring, ball, side, foot, bone_name, reg_layer, reg_foot, sc):
    """Close a 16-vert ankle ring into a weight-bearing foot; return keratin anchors for accessories."""
    pad = foot["pad"]
    digits = foot.get("digits", {"count": 0})
    sole_z = 0.006 * sc
    pad_h = max(pad[2] * sc, ball.z * 0.90)
    specs = _digit_paths(ball, side, pad, digits, sole_z, sc) if digits["count"] else []
    anchors = build_quadruped_foot(bm, last_ring, ball, side, pad[0] * sc, pad[1] * sc, pad_h, specs, reg_layer,
                                   reg_foot, sole_z=sole_z)
    out = [(bone_name, c, d, rx, rzt, rzb) for (c, d, rx, rzt, rzb) in anchors]
    nails = foot.get("nails")
    if nails:
        # Columnar pad feet (proboscideans) carry flat nails around the front rim of the sole.
        for k in range(nails["count"]):
            a = radians(nails["spread"] * (k / max(nails["count"] - 1, 1) - 0.5) * 2.0)
            d = Vector((side * sin(a), -cos(a), 0.0))
            c = Vector((ball.x + side * sin(a) * pad[0] * sc * 0.98, ball.y - cos(a) * pad[1] * sc * 0.98,
                        sole_z + nails["height"] * sc * 0.55))
            r = nails["width"] * sc
            out.append((bone_name, c, d, r, nails["height"] * sc * 0.55, nails["height"] * sc * 0.45))
    return out


def _socket_column(grid_rings, ring_idx, joint, below):
    """First patch column so the 4-column socket is centred on the limb's exit point."""
    ring = grid_rings[ring_idx]
    cz = sum((v.co.z for v in ring), 0.0) / len(ring)
    p = joint.lerp(below, 0.25)
    angle = atan2(abs(p.x), p.z - cz)
    col = angle / (tau / 32.0)
    return max(5, min(11, int(round(col - 2.0))))


def build_limbs(bm, grid_rings, face_lookup, frame, reg_layer):
    """Extract torso sockets and build both pairs of limbs; return (smooth verts, keratin anchors)."""
    spec, sc, plan, bones = frame["spec"], frame["scale"], frame["plan"], frame["bones"]
    fore0 = anatomy.fore_names(plan)[0]
    cols = dict(spec["body"].get("patch_cols", {}))
    cols.setdefault("hind", _socket_column(grid_rings, anatomy.HIP_PATCH + 2, bones["thigh_l"][0], bones["shin_l"][0]))
    cols.setdefault("fore", _socket_column(grid_rings, anatomy.SHOULDER_PATCH + 2, bones[f"{fore0}_l"][0],
                                           bones[f"{fore0}_l"][1]))
    smooth, anchors, hands = set(), [], []
    sides = (1, -1)
    for side in sides:
        s = "l" if side > 0 else "r"
        hc = cols["hind"] if side > 0 else 32 - cols["hind"] - 4
        fc = cols["fore"] if side > 0 else 32 - cols["fore"] - 4
        hip_loop = cage_ops.extract_patch_loop(bm, grid_rings, anatomy.HIP_PATCH, anatomy.HIP_PATCH + 4, hc, hc + 4,
                                               face_lookup, 32)
        reg_l = cage_ops.REGION_HIND_L if side > 0 else cage_ops.REGION_HIND_R
        reg_f = cage_ops.REGION_HIND_FOOT_L if side > 0 else cage_ops.REGION_HIND_FOOT_R
        collar, last = loft_limb(bm, hip_loop, anatomy.hind_stations(frame, side), side, reg_layer, reg_l, reg_f)
        anchors += build_foot(bm, last, bones[f"toe_{s}"][0], side, spec["limbs"]["hind"]["foot"], f"toe_{s}",
                              reg_layer, reg_f, sc)
        smooth.update(hip_loop + collar)

        sh_loop = cage_ops.extract_patch_loop(bm, grid_rings, anatomy.SHOULDER_PATCH, anatomy.SHOULDER_PATCH + 4,
                                              fc, fc + 4, face_lookup, 32)
        reg_l = cage_ops.REGION_FORE_L if side > 0 else cage_ops.REGION_FORE_R
        reg_f = cage_ops.REGION_FORE_FOOT_L if side > 0 else cage_ops.REGION_FORE_FOOT_R
        if plan == "biped":
            collar, last = loft_limb(bm, sh_loop, anatomy.fore_stations(frame, side), side, reg_layer, reg_l, reg_f,
                                     foot_rings=3)
            hand_h, hand_t = bones[f"hand_{s}"]
            cap_symmetric_ring(bm, last, hand_t + (hand_t - hand_h).normalized() * 0.01 * sc, reg_layer, reg_f,
                               flip=False, shrink=0.42)
            hands.append((f"hand_{s}", hand_h.copy(), hand_t.copy(), side))
        else:
            collar, last = loft_limb(bm, sh_loop, anatomy.fore_stations(frame, side), side, reg_layer, reg_l, reg_f)
            anchors += build_foot(bm, last, bones[f"finger_{s}"][0], side, spec["limbs"]["fore"]["foot"],
                                  f"finger_{s}", reg_layer, reg_f, sc)
        smooth.update(sh_loop + collar)

    lateral = set()
    for v in smooth:
        for e in v.link_edges:
            ov = e.other_vert(v)
            if abs(ov.co.x) > 0.25 * abs(v.co.x):
                lateral.add(ov)
    return list(smooth | lateral), anchors, hands
