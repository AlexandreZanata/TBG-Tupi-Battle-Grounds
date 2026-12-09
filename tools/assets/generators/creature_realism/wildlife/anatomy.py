"""Scaled rest frame and parametric anatomical cross-section stations for Frontier Fauna (ADR-0069).

The skeleton is the Prehistoric Wildlife parametric skeleton (`paleo.body.Skeleton`), so the
rig, clips and ground contact match every other wild species. This module turns a species
`body` profile (dorsal height, ventral depth and half-width at hip, belly and chest, neck,
tail, optional hump) into the 32 axial stations of the closed quad-flow cage:

    0..11   tail (tip -> root)          12..16  hind-limb patch (5 rings around the hip joint)
    17..20  trunk                       21..25  fore-limb patch (5 rings around the glenoid)
    26..31  neck -> occiput

and the hind/fore limb stations lofted from each socket. Units are meters at final size,
+Z up, -Y forward, +X the animal's left.
"""

from math import atan2, degrees, pi, sin

from mathutils import Vector

from generators.creature_realism.herbivores import cage_ops
from generators.paleo.body import Skeleton

TAIL_RINGS = 12
TRUNK_RINGS = 4
NECK_RINGS = 6
HIP_PATCH = 12
SHOULDER_PATCH = 12 + 5 + TRUNK_RINGS


def reference_frame(spec, length_m):
    """Scale the authored skeleton to `length_m` snout-to-tail (soles rest near Z = 0)."""
    sk = Skeleton(spec["skeleton"])
    raw_len = float(sk.tail[-1][1] - sk.snout[1])
    scale = float(length_m) / max(raw_len, 1e-6)

    def xf(pt):
        return Vector((float(pt[0]) * scale, float(pt[1]) * scale, float(pt[2]) * scale))

    bones = {}
    for name, (h, t) in sk.bones().items():
        bones[name] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))) if name == "root" else (xf(h), xf(t))
    return {"skeleton": sk, "spec": spec, "scale": scale, "bones": bones, "xf": xf,
            "plan": spec["skeleton"]["plan"], "length_m": float(length_m)}


def head_basis(bones):
    sb, sn = bones["head"]
    hv = sn - sb
    fwd = hv.normalized()
    up = Vector((-1.0, 0.0, 0.0)).cross(fwd).normalized()
    if up.z < 0.0:
        up = -up
    return sb, sn, fwd, up, hv.length


def fore_names(plan):
    return ("arm", "forearm", "hand") if plan == "biped" else ("upperarm", "forearm", "hand", "finger")


def _smooth(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3.0 - 2.0 * t)


def _spine_points(bones):
    pts = [bones["tail_06"][1]]
    for k in range(6, 0, -1):
        pts.append(bones[f"tail_{k:02d}"][0])
    pts += [bones["spine_01"][0], bones["spine_02"][0], bones["spine_02"][1]]
    return pts


def _spine_z(pts, y):
    """Spine height at `y` by linear interpolation along the (y-decreasing) tail-to-shoulder chain."""
    if y >= pts[0].y:
        return pts[0].z
    for a, b in zip(pts, pts[1:]):
        if a.y >= y >= b.y:
            t = (a.y - y) / max(a.y - b.y, 1e-6)
            return a.z + (b.z - a.z) * t
    return pts[-1].z


def _profile(keys, y):
    """Smoothly interpolate `(rx, top, bot)` between y-sorted (descending) key stations."""
    if y >= keys[0][0]:
        return keys[0][1]
    for (ya, va), (yb, vb) in zip(keys, keys[1:]):
        if ya >= y >= yb:
            t = _smooth((ya - y) / max(ya - yb, 1e-6))
            return tuple(a + (b - a) * t for a, b in zip(va, vb))
    return keys[-1][1]


def _shape(spec, zone, u=1.0):
    table = spec["body"].get("shape", {})
    base = {"tail": {"top_keel": 0.10, "bot_keel": 0.10, "flank_bulge": 0.04, "lower_tuck": 0.08},
            "hip": {"top_keel": 0.06, "dorsal_groove": 0.08, "upper_shelf": 0.08, "flank_bulge": 0.06, "lower_tuck": 0.10},
            "trunk": {"top_keel": 0.04, "dorsal_groove": 0.05, "upper_shelf": 0.05, "flank_bulge": 0.08, "lower_tuck": 0.06,
                      "belly_flat": 0.04},
            "chest": {"top_keel": 0.07, "dorsal_groove": 0.04, "upper_shelf": 0.06, "flank_bulge": 0.05, "bot_keel": 0.05},
            "neck": {"top_keel": 0.10, "bot_keel": 0.08, "dorsal_groove": 0.04, "lower_tuck": 0.06}}[zone]
    return {k: v * u for k, v in {**base, **table.get(zone, {})}.items()}


def patch_spacing(spec, sc):
    patch = spec["body"]["patch"]
    return patch["hind"] * sc, patch["fore"] * sc


def axial_stations(frame):
    """Return 32 monotonic `(tag, y, cz, rx, rz_top, rz_bot, pitch, shape, region)` stations."""
    bones, spec, sc = frame["bones"], frame["spec"], frame["scale"]
    body = spec["body"]
    hip_j = bones["thigh_l"][0]
    glen_j = bones[f"{fore_names(frame['plan'])[0]}_l"][0]
    sh = bones["spine_02"][1]
    spine = _spine_points(bones)
    d_h, d_f = patch_spacing(spec, sc)

    def dims(key):
        return tuple(v * sc for v in body[key])

    hip_d, belly_d, chest_d = dims("hip"), dims("belly"), dims("chest")
    tail_r0, tail_r1, t_top, t_bot = body["tail"]
    y_mid = 0.5 * (hip_j.y + glen_j.y)
    keys = [(hip_j.y + 2.4 * d_h, (hip_d[0] * 0.90, hip_d[1] * 0.96, hip_d[2] * 0.86)),
            (hip_j.y, hip_d), (y_mid, belly_d), (glen_j.y, chest_d)]
    hump = body.get("hump")

    def body_ring(tag, y, zone, region, pitch_bias=0.0):
        rx, top, bot = _profile(keys, y)
        zs = _spine_z(spine, y)
        if hump:
            h, dy, sig = hump
            top += h * sc * pow(2.718281828, -(((y - (sh.y + dy * sc)) / (sig * sc)) ** 2))
        zt, zb = zs + top, zs - bot
        cz = 0.5 * (zt + zb)
        dz = _spine_z(spine, y - 0.05 * sc) - _spine_z(spine, y + 0.05 * sc)
        pitch = -degrees(atan2(dz, 0.10 * sc)) * 0.6 + pitch_bias
        return (tag, y, cz, rx, max(0.02 * sc, zt - cz), max(0.02 * sc, cz - zb), pitch, _shape(spec, zone), region)

    stations = []
    # Tail: 12 rings from tip to just behind the hip patch, blending into the pelvis profile.
    tip_y = bones["tail_06"][1].y
    join_y = hip_j.y + 2.0 * d_h + max(0.6 * d_h, 0.05 * sc)
    root = body_ring("tail_root", join_y, "hip", cage_ops.REGION_TAIL)
    for i in range(TAIL_RINGS):
        u = i / (TAIL_RINGS - 1)
        uy = u ** 0.9
        y = tip_y * (1.0 - uy) + join_y * uy
        zs = _spine_z(spine, y)
        r_tail = (tail_r1 + (tail_r0 - tail_r1) * u ** 1.1) * sc
        tip_top, tip_bot = zs + r_tail * t_top, zs - r_tail * t_bot
        blend = _smooth((u - 0.55) / 0.45)
        zt = tip_top + ((root[2] + root[4]) - tip_top) * blend
        zb = tip_bot + ((root[2] - root[5]) - tip_bot) * blend
        rx = r_tail + (root[3] - r_tail) * blend
        cz = 0.5 * (zt + zb)
        stations.append((f"tail_{i:02d}", y, cz, rx, max(0.01 * sc, zt - cz), max(0.01 * sc, cz - zb), 2.0 * (1 - u),
                         _shape(spec, "tail"), cage_ops.REGION_TAIL))
    for k, off in enumerate((2, 1, 0, -1, -2)):
        stations.append(body_ring(f"hip_{k}", hip_j.y + off * d_h, "hip", cage_ops.REGION_BODY))
    y0, y1 = hip_j.y - 2 * d_h, glen_j.y + 2 * d_f
    for k in range(TRUNK_RINGS):
        t = (k + 1) / (TRUNK_RINGS + 1)
        stations.append(body_ring(f"trunk_{k}", y0 + (y1 - y0) * t, "trunk", cage_ops.REGION_BODY))
    for k, off in enumerate((2, 1, 0, -1, -2)):
        stations.append(body_ring(f"sh_{k}", glen_j.y + off * d_f, "chest", cage_ops.REGION_BODY))
    stations += neck_stations(frame, stations[-1])
    return stations


def _bezier(ctrl, n):
    out = []
    for i in range(n):
        t = i / max(n - 1, 1)
        lvl = [Vector(p) for p in ctrl]
        while len(lvl) > 1:
            lvl = [a.lerp(b, t) for a, b in zip(lvl, lvl[1:])]
        out.append(lvl[0])
    return out


def occiput(frame):
    """Occiput ring centre and radii, derived from the head so the skull split lines up."""
    spec, sc = frame["spec"], frame["scale"]
    head = spec["skeleton"]["head"]
    oc = spec["head"]["occiput"]  # (centre up fraction, half-width f, top f, bottom f)
    sb, _, fwd, up, _ = head_basis(frame["bones"])
    hd, hw = head["depth"] * sc, head["width"] * sc
    center = sb + up * (oc[0] * hd) - fwd * (0.02 * sc)
    return center, hw * oc[1], hd * oc[2], hd * oc[3]


def neck_stations(frame, last_body):
    """Six rings curving from the shoulder ring into the occiput ring (pitch eases into the head)."""
    bones, spec, sc = frame["bones"], frame["spec"], frame["scale"]
    neck_rx0, top_r, bot_r = spec["body"]["neck"]
    _, y_last, cz_last, rx_last, rzt_last, rzb_last, pitch_last, _, _ = last_body
    oc_c, oc_rx, oc_top, oc_bot = occiput(frame)
    _, _, fwd, _, _ = head_basis(bones)
    head_pitch = -degrees(atan2(fwd.z, -fwd.y))
    n1 = bones["neck_01"][1]
    gap = (y_last - oc_c.y)
    start = Vector((0.0, y_last, cz_last))
    ctrl = [start,
            Vector((0.0, y_last - gap * 0.38, 0.55 * cz_last + 0.45 * (n1.z + spec["body"].get("neck_lift", 0.0) * sc))),
            Vector((0.0, oc_c.y + gap * 0.30, oc_c.z - fwd.z * gap * 0.25)),
            oc_c]
    pts = _bezier(ctrl, NECK_RINGS + 1)[1:]
    out = []
    r_base = neck_rx0 * sc
    for idx, pt in enumerate(pts):
        f = (idx + 1) / NECK_RINGS
        if idx < NECK_RINGS - 1:
            g = _smooth(f)
            rx = rx_last * (1 - f) + (r_base * (1 - g) + oc_rx * g) * f
            rzt = rzt_last * (1 - f) + (r_base * top_r * (1 - g) + oc_top * g) * f
            rzb = rzb_last * (1 - f) + (r_base * bot_r * (1 - g) + oc_bot * g) * f
            shp = _shape(spec, "neck")
        else:
            rx, rzt, rzb = oc_rx, oc_top, oc_bot
            shp = {"top_keel": 0.06, "bot_keel": 0.04, "upper_shelf": 0.06}
        pitch = pitch_last + (head_pitch - pitch_last) * _smooth(f) * spec["head"].get("occiput_pitch", 0.8)
        out.append((f"neck_{idx}", pt.y, pt.z, rx, rzt, rzb, pitch, shp, cage_ops.REGION_BODY))
    return out


def _lerp_stations(points, radii, ridge):
    return [(f"s{i}", p, r[0], r[1], ridge[i][0], ridge[i][1]) for i, (p, r) in enumerate(zip(points, radii))]


def hind_stations(frame, side):
    """Twelve hind-limb stations (hip collar -> knee -> hock -> ball of the foot)."""
    bones, sc = frame["bones"], frame["scale"]
    s = "l" if side > 0 else "r"
    limb = frame["spec"]["limbs"]["hind"]
    hip, knee, ankle, ball = (bones[f"{n}_{s}"][0] for n in ("thigh", "shin", "foot", "toe"))
    th0, th1 = (v * sc for v in limb["thigh"])
    sh0, sh1 = (v * sc for v in limb["shin"])
    m0, m1 = (v * sc for v in limb["meta"])
    out = Vector((side * limb.get("hip_out", 0.0) * sc, 0.0, 0.0))
    pts = [hip.lerp(knee, 0.16) + out, hip.lerp(knee, 0.48) + out * 0.6, hip.lerp(knee, 0.78) + out * 0.3,
           hip.lerp(knee, 0.92), knee, knee.lerp(ankle, 0.16), knee.lerp(ankle, 0.42), knee.lerp(ankle, 0.74),
           knee.lerp(ankle, 0.92), ankle, ankle.lerp(ball, 0.48), ankle.lerp(ball, 0.84)]
    radii = [(th0 * 0.62, th0 * 1.10), (th0 * 0.62, th0 * 0.98), (th1 * 0.88, th1 * 1.12), (th1 * 0.84, th1 * 1.02),
             (sh0 * 0.84, sh0 * 1.02), (sh0 * 0.84, sh0 * 1.06), (sh0 * 0.72, sh0 * 0.92), (sh1 * 0.84, sh1 * 0.96),
             (sh1 * 0.80, sh1 * 0.98), (m0 * 0.94, m0 * 1.08), (m0 * 0.90, m0 * 0.96), (m1 * 1.06, m1 * 1.08)]
    ridge = [(0.14, 0.22), (0.18, 0.20), (0.16, 0.12), (0.20, 0.08), (0.24, 0.10), (0.10, 0.24), (0.08, 0.22),
             (0.06, 0.16), (0.08, 0.18), (0.10, 0.20), (0.08, 0.12), (0.08, 0.10)]
    return _lerp_stations(pts, radii, ridge)


def fore_stations(frame, side):
    """Ten fore-limb stations (shoulder collar -> elbow -> wrist -> palm or hand)."""
    bones, sc = frame["bones"], frame["scale"]
    s = "l" if side > 0 else "r"
    names = fore_names(frame["plan"])
    limb = frame["spec"]["limbs"]["fore"]
    a0, a1, a2, a3 = (v * sc for v in limb["arm"])
    sh, elbow, wrist = (bones[f"{n}_{s}"][0] for n in names[:3])
    end = bones[f"{names[2]}_{s}"][1] if len(names) == 3 else bones[f"{names[3]}_{s}"][0]
    out = Vector((side * limb.get("shoulder_out", 0.0) * sc, 0.0, 0.0))
    pts = [sh.lerp(elbow, 0.16) + out, sh.lerp(elbow, 0.52) + out * 0.5, sh.lerp(elbow, 0.84), elbow,
           elbow.lerp(wrist, 0.20), elbow.lerp(wrist, 0.52), elbow.lerp(wrist, 0.82), wrist,
           wrist.lerp(end, 0.50), wrist.lerp(end, 0.84)]
    radii = [(a0 * 0.66, a0 * 1.16), (a0 * 0.72, a0 * 1.0), (a1 * 0.88, a1 * 1.06), (a1 * 0.86, a1 * 1.04),
             (a1 * 0.84, a1 * 0.98), (a2 * 0.96, a2 * 1.04), (a2 * 0.88, a2 * 0.94), (a3 * 0.96, a3 * 1.02),
             (a3 * 1.00, a3 * 1.04), (a3 * 1.06, a3 * 1.08)]
    ridge = [(0.12, 0.22), (0.10, 0.20), (0.08, 0.22), (0.08, 0.24), (0.12, 0.16), (0.12, 0.12), (0.10, 0.10),
             (0.08, 0.10), (0.10, 0.10), (0.10, 0.10)]
    return _lerp_stations(pts, radii, ridge)


def angle_of(v):
    return atan2(v.z, -v.y) * 180.0 / pi


def wave(t):
    return sin(pi * max(0.0, min(1.0, t)))
