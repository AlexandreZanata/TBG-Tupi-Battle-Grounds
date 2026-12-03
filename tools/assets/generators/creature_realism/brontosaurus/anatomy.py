"""Anatomical blueprint, proportions and 39-bone rig landmarks for Brontosaurus excelsus.

Coordinates match TBG/Blender conventions (`+Z` up, `-Y` forward, `+X` left, metric).
Target adult length is 30.0 m (28-32 m spec), distinguishing apatosaurine/diplodocid
muscular horizontal posture cleanly from taller sloping Brachiosaurus proportions.
"""

from math import cos, pi, sin
from mathutils import Vector

# Canonical region integer IDs stamped on faces (`cr_region`) at cage construction time.
REGION_BODY = 0
REGION_BACK = 1
REGION_BELLY = 2
REGION_NECK = 3
REGION_HEAD = 4
REGION_JAW = 5
REGION_EYE_SOCKET = 6
REGION_NOSTRIL = 7
REGION_MOUTH = 8
REGION_FORE_L = 9
REGION_FORE_R = 10
REGION_HIND_L = 11
REGION_HIND_R = 12
REGION_FOOT_FORE = 13
REGION_FOOT_HIND = 14
REGION_TAIL = 15

SHARP_MASK_REGIONS = {REGION_MOUTH, REGION_NOSTRIL, REGION_EYE_SOCKET}
PROTECTED_SHRINK_REGIONS = {
    REGION_EYE_SOCKET,
    REGION_NOSTRIL,
    REGION_MOUTH,
    REGION_FOOT_FORE,
    REGION_FOOT_HIND,
}


def params_from_recipe(recipe):
    """Extract normalized anatomical scale factors from resolved recipe sections."""
    anat = (recipe or {}).get("sections", {}).get("anatomy", {})
    length_scale = float(anat.get("length_m", 30.0)) / 30.0
    width_scale = float(anat.get("body_width_scale", 1.0))
    head_scale = float(anat.get("head_scale", 1.0))
    neck_scale = float(anat.get("neck_length_scale", 1.0))
    tail_scale = float(anat.get("tail_length_scale", 1.0))
    return {
        "L": length_scale,
        "W": width_scale,
        "H": head_scale,
        "N": neck_scale,
        "T": tail_scale,
    }


def _scale_pt(x, y, z, p):
    """Map base 30 m coordinate into recipe anatomical proportions while keeping feet near floor."""
    L, W, N, T = p["L"], p["W"], p["N"], p["T"]
    sx = x * L * W
    sz = z * L
    if y < -3.4:
        # Neck + Head stretch forward relative to neck base y = -3.4
        sy = (-3.4 + (y + 3.4) * N) * L
    elif y > 3.2:
        # Tail stretches aft relative to pelvis tail root y = +3.2
        sy = (3.2 + (y - 3.2) * T) * L
    else:
        sy = y * L
    return Vector((sx, sy, sz))


def reference_landmarks(recipe=None):
    """Compute anatomical bone coordinates, skull/oral features, and foot contacts."""
    p = params_from_recipe(recipe)
    L, W, H = p["L"], p["W"], p["H"]

    def P(x, y, z):
        return _scale_pt(x, y, z, p)

    # Core spine & pelvis anchors (30 m base lengths)
    pelvis_c = P(0.0, 2.35, 4.30)
    sp1_t = P(0.0, 0.70, 4.42)
    sp2_t = P(0.0, -1.25, 4.38)
    sp3_t = P(0.0, -3.20, 4.18)

    # 6-segment robust S-arched neck climbing into proud alert resting carriage (~8.5 m head height)
    n1 = P(0.0, -4.65, 4.42)
    n2 = P(0.0, -6.15, 4.95)
    n3 = P(0.0, -7.60, 5.75)
    n4 = P(0.0, -8.95, 6.72)
    n5 = P(0.0, -10.10, 7.65)
    n6 = P(0.0, -11.02, 8.38)

    head_t = P(0.0, -11.84, 8.06)
    jaw_pivot = P(0.0, -11.04, 8.34)
    jaw_tip = P(0.0, -11.82, 8.045)

    # Head/eye lateral offsets scale cleanly by head_scale
    eye_l = Vector(
        (head_t.x + 0.210 * L * H, n6.y - 0.20 * L * H, n6.z + 0.015 * L * H)
    )
    eye_r = Vector((head_t.x - 0.210 * L * H, eye_l.y, eye_l.z))

    # 8-segment whip-tapering diplodocid tail (extends to y ~ +18.05 m -> total ~30.0 m)
    tail_pts = [
        P(0.0, 3.05, 4.18),
        P(0.0, 4.75, 4.02),
        P(0.0, 6.55, 3.74),
        P(0.0, 8.45, 3.42),
        P(0.0, 10.45, 3.12),
        P(0.0, 12.45, 2.86),
        P(0.0, 14.35, 2.70),
        P(0.0, 16.20, 2.66),
        P(0.0, 18.05, 2.74),
    ]

    bones = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, -1.0 * L, 0.0))),
        "pelvis": (pelvis_c, P(0.0, 1.55, 4.38)),
        "spine_01": (pelvis_c, sp1_t),
        "spine_02": (sp1_t, sp2_t),
        "spine_03": (sp2_t, sp3_t),
        "neck_01": (sp3_t, n1),
        "neck_02": (n1, n2),
        "neck_03": (n2, n3),
        "neck_04": (n3, n4),
        "neck_05": (n4, n5),
        "neck_06": (n5, n6),
        "head": (n6, head_t),
        "jaw": (jaw_pivot, jaw_tip),
        "eye_l": (eye_l, eye_l + Vector((0.0, -0.18 * L * H, 0.0))),
        "lids": (n6, n6 + Vector((0, -0.12 * L, 0))),
        "eye_r": (eye_r, eye_r + Vector((0.0, -0.18 * L * H, 0.0))),
    }
    for i in range(8):
        bones[f"tail_0{i + 1}"] = (tail_pts[i], tail_pts[i + 1])

    # Columnar sauropod limbs (forelimbs shorter/columnar with slight elbow flex; hindlimbs massive)
    fore_x = 1.24
    hind_x = 1.38
    for sgn, s in ((1.0, "l"), (-1.0, "r")):
        sh = P(sgn * fore_x, -2.25, 3.45)
        el = P(sgn * (fore_x + 0.06), -2.02, 2.02)
        wr = P(sgn * fore_x, -2.18, 0.62)
        ft = P(sgn * fore_x, -2.32, 0.14)
        tt = P(sgn * fore_x, -2.72, 0.08)
        bones[f"arm_{s}"] = (sh, el)
        bones[f"forearm_{s}"] = (el, wr)
        bones[f"hand_{s}"] = (wr, ft)
        bones[f"finger_{s}"] = (ft, tt)

        hp = P(sgn * hind_x, 2.38, 4.12)
        kn = P(sgn * (hind_x + 0.05), 2.08, 2.38)
        ak = P(sgn * hind_x, 2.42, 0.72)
        hd = P(sgn * hind_x, 2.18, 0.16)
        ht = P(sgn * hind_x, 1.66, 0.08)
        bones[f"thigh_{s}"] = (hp, kn)
        bones[f"shin_{s}"] = (kn, ak)
        bones[f"foot_{s}"] = (ak, hd)
        bones[f"toe_{s}"] = (hd, ht)

    return {
        "params": p,
        "bones": bones,
        "head_origin": n6,
        "head_tip": head_t,
        "jaw_pivot": jaw_pivot,
        "jaw_tip": jaw_tip,
        "eye_l": eye_l,
        "eye_r": eye_r,
        "eye_radius": 0.043 * L * H,
        "fore_x": fore_x * L * W,
        "hind_x": hind_x * L * W,
        "fore_foot_y": -2.25 * L,
        "hind_foot_y": 2.30 * L,
        "shoulder_center_y": -2.25 * L,
        "pelvis_center_y": 2.38 * L,
        "tail_base": tail_pts[0],
    }


def axial_stations(p):
    """36 axial stations `(y, z_center, rx, rz_top, rz_bot, pitch_deg, tags)` from tail tip -> occiput.

    Note: Station indices include explicit shoulder and pelvis port spans (4 segs each)
    for seamless closed-manifold quad bridging directly into all four limbs.
    """
    L, W, N, T = p["L"], p["W"], p["N"], p["T"]

    def y_neck(val):
        return (-3.4 + (val + 3.4) * N) * L

    def y_tail(val):
        return (3.2 + (val - 3.2) * T) * L

    # Format: (y, zc, rx, rzt, rzb, pitch_deg, dorsal_groove, belly_keel, flank_bulge, region)
    # Tail stations (posterior -> anterior toward pelvis)
    tail = [
        (
            y_tail(18.02),
            2.74 * L,
            0.055 * L * W,
            0.060 * L,
            0.055 * L,
            2.0,
            0.0,
            0.0,
            0.0,
            REGION_TAIL,
        ),
        (
            y_tail(16.80),
            2.68 * L,
            0.085 * L * W,
            0.095 * L,
            0.085 * L,
            1.5,
            0.0,
            0.0,
            0.0,
            REGION_TAIL,
        ),
        (
            y_tail(15.10),
            2.68 * L,
            0.130 * L * W,
            0.145 * L,
            0.130 * L,
            0.5,
            0.02,
            0.0,
            0.02,
            REGION_TAIL,
        ),
        (
            y_tail(13.20),
            2.76 * L,
            0.185 * L * W,
            0.215 * L,
            0.185 * L,
            -2.0,
            0.03,
            0.01,
            0.03,
            REGION_TAIL,
        ),
        (
            y_tail(11.20),
            2.98 * L,
            0.250 * L * W,
            0.295 * L,
            0.255 * L,
            -4.5,
            0.04,
            0.02,
            0.04,
            REGION_TAIL,
        ),
        (
            y_tail(9.10),
            3.28 * L,
            0.340 * L * W,
            0.405 * L,
            0.355 * L,
            -6.5,
            0.05,
            0.03,
            0.06,
            REGION_TAIL,
        ),
        (
            y_tail(7.00),
            3.64 * L,
            0.460 * L * W,
            0.540 * L,
            0.480 * L,
            -8.0,
            0.06,
            0.04,
            0.08,
            REGION_TAIL,
        ),
        (
            y_tail(5.00),
            3.98 * L,
            0.620 * L * W,
            0.720 * L,
            0.640 * L,
            -7.5,
            0.07,
            0.04,
            0.10,
            REGION_TAIL,
        ),
        (
            y_tail(3.60),
            4.18 * L,
            0.840 * L * W,
            0.900 * L,
            0.820 * L,
            -4.5,
            0.06,
            0.03,
            0.12,
            REGION_TAIL,
        ),
    ]

    # Pelvis limb-socket span (4 axial quads bridging cleanly to hindlegs across y = 3.05 .. 1.70)
    pelvis = [
        (
            3.05 * L,
            4.24 * L,
            1.06 * L * W,
            1.05 * L,
            0.98 * L,
            -2.0,
            0.05,
            0.02,
            0.12,
            REGION_BODY,
        ),
        (
            2.60 * L,
            4.30 * L,
            1.24 * L * W,
            1.15 * L,
            1.12 * L,
            -1.0,
            0.04,
            0.02,
            0.10,
            REGION_BODY,
        ),
        (
            2.15 * L,
            4.28 * L,
            1.32 * L * W,
            1.18 * L,
            1.28 * L,
            0.5,
            0.04,
            0.03,
            0.10,
            REGION_BODY,
        ),
        (
            1.70 * L,
            4.20 * L,
            1.38 * L * W,
            1.20 * L,
            1.52 * L,
            2.0,
            0.05,
            0.04,
            0.12,
            REGION_BODY,
        ),
    ]

    # Voluminous sauropod torso / barrel ribcage (broad abdomen tucked gradually toward pelvis)
    torso = [
        (
            0.95 * L,
            4.02 * L,
            1.52 * L * W,
            1.26 * L,
            1.88 * L,
            3.0,
            0.06,
            0.04,
            0.18,
            REGION_BODY,
        ),
        (
            0.10 * L,
            3.88 * L,
            1.62 * L * W,
            1.30 * L,
            2.04 * L,
            1.5,
            0.06,
            0.05,
            0.22,
            REGION_BODY,
        ),
        (
            -0.85 * L,
            3.82 * L,
            1.56 * L * W,
            1.32 * L,
            1.92 * L,
            -1.5,
            0.06,
            0.05,
            0.20,
            REGION_BODY,
        ),
    ]

    # Shoulder limb-socket span (4 axial quads bridging cleanly to forelegs across y = -1.65 .. -2.90)
    shoulder = [
        (
            -1.65 * L,
            3.82 * L,
            1.42 * L * W,
            1.32 * L,
            1.72 * L,
            -4.0,
            0.06,
            0.05,
            0.14,
            REGION_BODY,
        ),
        (
            -2.06 * L,
            3.86 * L,
            1.32 * L * W,
            1.28 * L,
            1.56 * L,
            -6.5,
            0.05,
            0.05,
            0.10,
            REGION_BODY,
        ),
        (
            -2.48 * L,
            3.92 * L,
            1.20 * L * W,
            1.20 * L,
            1.36 * L,
            -9.0,
            0.05,
            0.05,
            0.08,
            REGION_BODY,
        ),
        (
            -2.90 * L,
            4.00 * L,
            1.02 * L * W,
            1.05 * L,
            1.12 * L,
            -12.0,
            0.04,
            0.06,
            0.06,
            REGION_BODY,
        ),
    ]

    # Thick muscular diplodocid neck (never thin hose-like! tapers gradually from pectoral base to occiput)
    neck = [
        (
            y_neck(-3.55),
            4.14 * L,
            0.78 * L * W,
            0.86 * L,
            0.92 * L,
            -14.0,
            0.06,
            0.08,
            0.05,
            REGION_NECK,
        ),
        (
            y_neck(-4.45),
            4.35 * L,
            0.64 * L * W,
            0.72 * L,
            0.78 * L,
            -17.0,
            0.07,
            0.09,
            0.04,
            REGION_NECK,
        ),
        (
            y_neck(-5.45),
            4.66 * L,
            0.54 * L * W,
            0.62 * L,
            0.68 * L,
            -21.0,
            0.07,
            0.09,
            0.03,
            REGION_NECK,
        ),
        (
            y_neck(-6.50),
            5.10 * L,
            0.46 * L * W,
            0.54 * L,
            0.58 * L,
            -25.0,
            0.07,
            0.09,
            0.02,
            REGION_NECK,
        ),
        (
            y_neck(-7.55),
            5.68 * L,
            0.41 * L * W,
            0.48 * L,
            0.52 * L,
            -29.0,
            0.07,
            0.08,
            0.02,
            REGION_NECK,
        ),
        (
            y_neck(-8.55),
            6.38 * L,
            0.36 * L * W,
            0.42 * L,
            0.45 * L,
            -32.0,
            0.06,
            0.07,
            0.01,
            REGION_NECK,
        ),
        (
            y_neck(-9.45),
            7.12 * L,
            0.32 * L * W,
            0.36 * L,
            0.39 * L,
            -34.0,
            0.05,
            0.06,
            0.0,
            REGION_NECK,
        ),
        (
            y_neck(-10.25),
            7.82 * L,
            0.28 * L * W,
            0.30 * L,
            0.32 * L,
            -30.0,
            0.04,
            0.04,
            0.0,
            REGION_NECK,
        ),
        (
            y_neck(-10.88),
            8.28 * L,
            0.25 * L * W,
            0.25 * L,
            0.24 * L,
            -14.0,
            0.02,
            0.02,
            0.0,
            REGION_HEAD,
        ),
    ]
    return tail + pelvis + torso + shoulder + neck


def shaped_axial_ring(station, sides):
    """Return `sides` 3D vertices (`index 0` dorsal midline, `sides//2` ventral) around station."""
    y, zc, rx, rzt, rzb, pitch_deg, groove, keel, bulge, _ = station
    pr = pitch_deg * pi / 180.0
    cp, sp = cos(pr), sin(pr)
    pts = []
    for k in range(sides):
        ang = 2.0 * pi * k / sides
        # cos(ang)=+1 at dorsal (k=0), -1 at ventral (k=sides//2)
        cz = cos(ang)
        sx = sin(ang)
        rz = rzt if cz >= 0.0 else rzb
        x_loc = sx * rx
        z_loc = cz * rz
        # Epaxial dorsal twin-ridge groove (strong in apatosaurids along neck & spine)
        if cz > 0.35:
            x_loc *= 1.0 + groove * (cz - 0.35)
            z_loc -= groove * rz * 0.45 * max(0.0, 1.0 - abs(sx) * 3.2) * cz
        # Ventral chevron / cervical muscle keel
        if cz < -0.40:
            z_loc -= keel * rz * (-cz - 0.40) * max(0.0, 1.0 - abs(sx) * 2.2)
        # Ribcage / abdominal barrel bulge along lower-mid flank
        flank_w = max(0.0, sin(abs(ang)))
        if -0.55 < cz < 0.35:
            x_loc += (1.0 if sx >= 0.0 else -1.0) * bulge * rx * flank_w
        # Rotate ring around local +X by pitch_deg so loops follow arched spine/neck cleanly
        pts.append(Vector((x_loc, y + z_loc * sp, zc + z_loc * cp)))
    return pts


def forelimb_stations(p, sgn):
    """Top-to-sole columnar sauropod forelimb stations (`11` rings incl. wrist/pad & crescentic foot)."""
    L, W = p["L"], p["W"]
    fx = sgn * 1.24 * L * W
    # (cx, cy, cz, rx, ry, heel_pad_ext)
    return [
        (fx + sgn * 0.04 * L * W, -2.24 * L, 3.28 * L, 0.36 * L * W, 0.44 * L, 0.0),
        (fx + sgn * 0.06 * L * W, -2.14 * L, 2.70 * L, 0.33 * L * W, 0.37 * L, 0.0),
        (
            fx + sgn * 0.07 * L * W,
            -2.02 * L,
            2.15 * L,
            0.29 * L * W,
            0.31 * L,
            0.0,
        ),  # elbow up
        (
            fx + sgn * 0.06 * L * W,
            -2.02 * L,
            1.98 * L,
            0.28 * L * W,
            0.30 * L,
            0.0,
        ),  # elbow pivot
        (fx + sgn * 0.05 * L * W, -2.06 * L, 1.50 * L, 0.27 * L * W, 0.29 * L, 0.0),
        (fx + sgn * 0.03 * L * W, -2.12 * L, 1.00 * L, 0.26 * L * W, 0.28 * L, 0.0),
        (
            fx + sgn * 0.01 * L * W,
            -2.18 * L,
            0.60 * L,
            0.27 * L * W,
            0.30 * L,
            0.0,
        ),  # wrist
        (
            fx,
            -2.24 * L,
            0.36 * L,
            0.31 * L * W,
            0.34 * L,
            0.08 * L,
        ),  # metacarpal column
        (fx, -2.30 * L, 0.16 * L, 0.35 * L * W, 0.39 * L, 0.14 * L),  # flared hoof-pad
        (
            fx,
            -2.32 * L,
            0.03 * L,
            0.36 * L * W,
            0.41 * L,
            0.16 * L,
        ),  # ground contact sole
    ]


def hindlimb_stations(p, sgn):
    """Top-to-sole massive sauropod hindlimb stations (`12` rings incl. thigh, knee, calf, heel & 3-toe foot)."""
    L, W = p["L"], p["W"]
    hx = sgn * 1.38 * L * W
    return [
        (hx + sgn * 0.06 * L * W, 2.34 * L, 3.85 * L, 0.44 * L * W, 0.56 * L, 0.0),
        (hx + sgn * 0.07 * L * W, 2.22 * L, 3.15 * L, 0.41 * L * W, 0.50 * L, 0.0),
        (
            hx + sgn * 0.06 * L * W,
            2.10 * L,
            2.48 * L,
            0.34 * L * W,
            0.40 * L,
            0.0,
        ),  # knee upper
        (
            hx + sgn * 0.05 * L * W,
            2.08 * L,
            2.28 * L,
            0.33 * L * W,
            0.38 * L,
            0.0,
        ),  # knee pivot
        (
            hx + sgn * 0.04 * L * W,
            2.18 * L,
            1.82 * L,
            0.32 * L * W,
            0.38 * L,
            0.0,
        ),  # thick calf
        (hx + sgn * 0.02 * L * W, 2.30 * L, 1.32 * L, 0.29 * L * W, 0.34 * L, 0.0),
        (hx, 2.40 * L, 0.78 * L, 0.28 * L * W, 0.32 * L, 0.0),  # ankle/tarsal
        (hx, 2.26 * L, 0.44 * L, 0.34 * L * W, 0.44 * L, 0.14 * L),  # tarsal wedge
        (
            hx,
            2.12 * L,
            0.18 * L,
            0.40 * L * W,
            0.52 * L,
            0.20 * L,
        ),  # wide plantigrade pad
        (
            hx,
            2.10 * L,
            0.03 * L,
            0.41 * L * W,
            0.54 * L,
            0.22 * L,
        ),  # ground contact sole
    ]
