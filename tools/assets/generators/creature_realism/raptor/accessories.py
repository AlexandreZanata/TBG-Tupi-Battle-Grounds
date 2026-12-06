"""High-detail closed manifold anatomical sub-shells for the refined Raptor (CR01 / CR02).

Creates 100% closed, outward-wound sub-shells with exact joint ownership:
  1. Multi-layer 3D reptilian eyeballs (separate glossy material + dedicated iris UV)
  2. Natural, varied, slightly recurved dromaeosaurid teeth seated inside the gumlines
  3. Smooth 10-segment grooved keratin claws (iconic sickle talon on Digit II + toe/hand claws)
  4. Sculpted fleshy reptilian tongue nestled on the lower mandible oral floor
"""

from math import cos, pi, radians, sin, tau
import bmesh
import bpy
from mathutils import Quaternion, Vector

from .anatomy import rostrum_y


def _add_swept_tube(bm, rings, tip_pt=None, cap_base=True, cap_tip=True, uv_layer=None, uv_rect=(0, 0, 1, 1)):
    """Add a closed outward-wound swept shell into `bm` from a list of equal-length point rings."""
    n_rings = len(rings)
    sides = len(rings[0])
    u0, v0, u1, v1 = uv_rect
    v_rings = [[bm.verts.new(p) for p in ring] for ring in rings]
    faces = []

    def _face(verts, uvs=None):
        f = bm.faces.new(verts)
        if uv_layer is not None and uvs is not None:
            for lp, uv in zip(f.loops, uvs):
                lp[uv_layer].uv = uv
        faces.append(f)
        return f

    if cap_base:
        # Close base cleanly using a center vert so every base face is a clean triangle.
        bc = sum((v.co for v in v_rings[0]), Vector()) / sides
        bv = bm.verts.new(bc)
        uc = (u0 + u1) * 0.5
        for k in range(sides):
            kn = (k + 1) % sides
            _face((bv, v_rings[0][kn], v_rings[0][k]),
                  ((uc, v0), (u0 + (u1 - u0) * (k + 1) / sides, v0), (u0 + (u1 - u0) * k / sides, v0)))

    for r in range(n_rings - 1):
        va0 = v0 + (v1 - v0) * r / max(n_rings, 1)
        va1 = v0 + (v1 - v0) * (r + 1) / max(n_rings, 1)
        for k in range(sides):
            kn = (k + 1) % sides
            ua0 = u0 + (u1 - u0) * k / sides
            ua1 = u0 + (u1 - u0) * (k + 1) / sides
            _face((v_rings[r][k], v_rings[r][kn], v_rings[r + 1][kn], v_rings[r + 1][k]),
                  ((ua0, va0), (ua1, va0), (ua1, va1), (ua0, va1)))

    if tip_pt is not None and cap_tip:
        tv = bm.verts.new(tip_pt)
        va0 = v0 + (v1 - v0) * (n_rings - 1) / max(n_rings, 1)
        uc = (u0 + u1) * 0.5
        for k in range(sides):
            kn = (k + 1) % sides
            ua0 = u0 + (u1 - u0) * k / sides
            ua1 = u0 + (u1 - u0) * (k + 1) / sides
            _face((v_rings[-1][k], v_rings[-1][kn], tv), ((ua0, va0), (ua1, va0), (uc, v1)))
    elif cap_tip:
        tc = sum((v.co for v in v_rings[-1]), Vector()) / sides
        tv = bm.verts.new(tc)
        uc = (u0 + u1) * 0.5
        for k in range(sides):
            kn = (k + 1) % sides
            _face((v_rings[-1][k], v_rings[-1][kn], tv), ((uc, v1), (uc, v1), (uc, v1)))
    return faces


def build_eyeballs(landmarks, name="Raptor_Eyes", segs=18, rings=10):
    """Build anatomical 3D reptilian eyeballs (left & right) with cornea dome & centered iris UVs.

    Each eyeball sits deeply inside the sculpted eyelid opening, facing outward
    and slightly forward (~18 deg binocular predator angle!) with a raised wet
    corneal dome and dedicated planar-polar iris UVs centered at (0.5, 0.5).
    """
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    radius = landmarks["eye_radius"]

    for side in (1, -1):
        center = landmarks["eye_center_l"] if side > 0 else landmarks["eye_center_r"]
        # Predatory binocular outward-forward gaze axis!
        gaze = Vector((side * 0.90, -0.42, 0.04)).normalized()
        up = Vector((0.0, 0.0, 1.0))
        fwd_horiz = up.cross(gaze).normalized()
        if fwd_horiz.y > 0.0:
            fwd_horiz = -fwd_horiz
        true_up = gaze.cross(fwd_horiz).normalized()
        if true_up.z < 0.0:
            true_up = -true_up

        # Latitude-longitude UV sphere aligned to `gaze` (+Z_local = pupil apex!)
        # Cornea bulges subtly outward for angle <= 32 deg so specular catchlights gleam naturally!
        lat_rings = []
        front_pole = center + gaze * (radius * 1.075)
        back_pole = center - gaze * radius
        for r in range(1, rings):
            theta = pi * r / rings  # 0 = cornea apex, pi = back of sclera
            st = sin(theta)
            ct = cos(theta)
            # Subtle realistic corneal bulge near apex!
            cornea_lift = 0.075 * max(0.0, cos(theta * 2.2)) ** 2 if theta < 0.65 else 0.0
            rad_eff = radius * (1.0 + cornea_lift)
            ring_pts = []
            for k in range(segs):
                phi = tau * k / segs
                p = center + gaze * (ct * rad_eff) + (fwd_horiz * cos(phi) + true_up * sin(phi)) * (st * radius)
                ring_pts.append(p)
            lat_rings.append(ring_pts)

        # Build faces with iris-centered azimuthal UVs (apex = (0.5, 0.5), radius scales linearly with theta!).
        fp_v = bm.verts.new(front_pole)
        bp_v = bm.verts.new(back_pole)
        v_rings = [[bm.verts.new(p) for p in ring] for ring in lat_rings]

        def _eye_uv(p):
            rel = (p - center).normalized()
            # Project onto (fwd_horiz, true_up) plane; map front hemisphere into [0.05..0.95] circle!
            u = 0.5 + 0.48 * rel.dot(fwd_horiz) * (1.0 if rel.dot(gaze) >= 0 else 1.02)
            v = 0.5 + 0.48 * rel.dot(true_up) * (1.0 if rel.dot(gaze) >= 0 else 1.02)
            # Push back hemisphere outside iris ring so sclera stays cleanly dark!
            if rel.dot(gaze) < 0.0:
                u = 0.04 if u < 0.5 else 0.96
                v = 0.04 if v < 0.5 else 0.96
            return (max(0.01, min(0.99, u)), max(0.01, min(0.99, v)))

        def _tri(a, b, c):
            f = bm.faces.new((a, b, c))
            for lp in f.loops:
                lp[uv_layer].uv = _eye_uv(lp.vert.co)

        def _quad(a, b, c, d):
            f = bm.faces.new((a, b, c, d))
            for lp in f.loops:
                lp[uv_layer].uv = _eye_uv(lp.vert.co)

        # Front cornea cap
        for k in range(segs):
            kn = (k + 1) % segs
            _tri(fp_v, v_rings[0][k], v_rings[0][kn])
        # Middle bands
        for r in range(len(v_rings) - 1):
            for k in range(segs):
                kn = (k + 1) % segs
                _quad(v_rings[r][k], v_rings[r + 1][k], v_rings[r + 1][kn], v_rings[r][kn])
        # Back sclera cap
        for k in range(segs):
            kn = (k + 1) % segs
            _tri(v_rings[-1][k], bp_v, v_rings[-1][kn])

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def _grooved_claw_rings(base_pt, init_dir, side_axis, length, curl_deg, base_r, segs=9, sides=8):
    """Generate smooth curved laterally-compressed keratin claw rings with dorsal keel & blood grooves.

    Positive `curl_deg` curls DOWNWARD/VENTRALLY around `side_axis` (e.g. +X curls -Y toward -Z!).
    """
    d = init_dir.normalized()
    s_ax = side_axis.normalized()
    # +curl_deg about +X rotates forward (-Y) downward (-Z) into a fierce predatory hook!
    step_q = Quaternion(s_ax, radians(curl_deg / segs))
    step_len = length / segs
    pt = base_pt.copy()
    rings = []
    for i in range(segs):
        t = i / segs
        # Sleek dromaeosaurid talon taper (tucked slightly narrower at root so fleshy toe sheath hugs it!).
        r = base_r * ((1.0 - t) ** 0.70)
        if i == 0:
            r *= 0.94
        n_ax = s_ax.cross(d).normalized()
        ring = []
        for k in range(sides):
            ang = tau * k / sides
            ca = cos(ang)  # +1 = dorsal arch ridge, -1 = razor ventral edge
            sa = sin(ang)  # ±1 = laterally compressed walls with blood groove
            groove = 1.0 - 0.16 * (abs(sa) ** 3.0) * (1.0 - abs(ca)) * (1.0 - t * 0.65)
            keel = 1.15 if ca > 0.5 else (1.12 if ca < -0.5 else 1.0)
            p = pt + n_ax * (ca * r * keel) + s_ax * (sa * r * 0.54 * groove)
            ring.append(p)
        rings.append(ring)
        pt = pt + d * step_len
        d = (step_q @ d).normalized()
    return rings, pt


def _curved_tooth_rings(base_pt, dir_down, side_sign, length, r_ap, r_lat, recurve=0.22, tilt_out=0.04, sides=6):
    """Build a recurved blade-like dromaeosaurid tooth (3 smooth rings + sharp pointed tip)."""
    # Laterally compressed ziphodont predator blade with backward recurve toward the throat!
    u = dir_down.normalized()
    back = Vector((0.0, 1.0, 0.0))
    lat = Vector((side_sign, 0.0, 0.0))
    rings = []
    fracs = (0.0, 0.36, 0.72)
    scales = (1.00, 0.80, 0.44)
    for t, sc in zip(fracs, scales):
        # Smooth parabolic recurve backward (+Y) and slight natural outward/inward flare.
        center = (base_pt
                  + u * (length * t)
                  + back * (length * recurve * (t * t))
                  + lat * (length * tilt_out * t))
        ring = []
        for k in range(sides):
            a = tau * k / sides
            # Sharp anterior/posterior ziphodont serrated carina edges along Y, compressed along X!
            ly = cos(a) * r_ap * sc * 1.18
            lx = sin(a) * r_lat * sc * 0.72
            ring.append(center + back * ly + lat * lx)
        rings.append(ring)
    tip = base_pt + u * length + back * (length * recurve * 1.12) + lat * (length * tilt_out)
    return rings, tip


def build_keratin_and_tongue(landmarks, high_poly=False):
    """Build closed manifold Teeth, Grooved Claws and Fleshy Tongue shells with joint tags.

    Returns (object, vertex_bone_map, face_kind_map) where `face_kind_map` tags each
    face as 'tooth', 'claw', or 'tongue' for crisp region-specific shading!
    """
    bm = bmesh.new()
    kind_layer = bm.faces.layers.int.new("cr_acc_kind")  # 1=tooth, 2=claw, 3=tongue
    # Track exact joint per vertex using a vertex integer layer into BONE_LIST.
    bone_names = ["head", "jaw", "toe_l", "toe_r", "foot_l", "foot_r", "hand_l", "hand_r"]
    bone_layer = bm.verts.layers.int.new("cr_bone_id")

    def _tag_faces_and_verts(faces, kind_id, bone_name):
        bid = bone_names.index(bone_name)
        for f in faces:
            f[kind_layer] = kind_id
            for v in f.verts:
                v[bone_layer] = bid

    # ------------------------------------------------------------------
    # 1. NATURAL VARIED CURVED DROMAEOSAURID TEETH (12 upper + 10 lower per side!)
    # Non-uniform predator rhythm: smaller sharp premaxillary front teeth ->
    # larger predatory mid-maxillary fangs -> tapering rear shearing teeth,
    # with subtle organic size/spacing/angle variation (NO artificial saw blade!).
    # ------------------------------------------------------------------
    # Upper maxillary arcade stations (t from front premaxilla 0.0 -> rear cheek 1.0):
    upper_arcade = [
        # (y,      x_abs, z_gum,  len_m,  r_ap,   r_lat,  recurve)
        (-1.318, 0.011, 1.560, 0.016, 0.0038, 0.0029, 0.14),
        (-1.300, 0.020, 1.558, 0.019, 0.0044, 0.0033, 0.18),
        (-1.278, 0.028, 1.556, 0.024, 0.0052, 0.0037, 0.22),
        (-1.250, 0.036, 1.555, 0.030, 0.0060, 0.0041, 0.26),  # prominent anterior fang!
        (-1.216, 0.043, 1.554, 0.026, 0.0055, 0.0038, 0.25),
        (-1.179, 0.049, 1.555, 0.032, 0.0062, 0.0043, 0.28),  # primary maxillary fang!
        (-1.140, 0.056, 1.557, 0.028, 0.0057, 0.0040, 0.26),
        (-1.100, 0.062, 1.559, 0.025, 0.0053, 0.0037, 0.24),
        (-1.059, 0.068, 1.561, 0.022, 0.0049, 0.0035, 0.22),
        (-1.019, 0.073, 1.563, 0.019, 0.0045, 0.0033, 0.20),
        (-0.980, 0.078, 1.565, 0.016, 0.0041, 0.0031, 0.18),
        (-0.944, 0.082, 1.567, 0.013, 0.0037, 0.0029, 0.16),
    ]
    # Lower dentary arcade (seated cleanly medial of upper fangs so jaws interlock with zero lip graze!)
    lower_arcade = [
        (-1.298, 0.009, 1.542, 0.013, 0.0033, 0.0025, 0.14),
        (-1.278, 0.016, 1.542, 0.016, 0.0038, 0.0029, 0.18),
        (-1.252, 0.023, 1.542, 0.020, 0.0044, 0.0032, 0.22),
        (-1.220, 0.030, 1.542, 0.022, 0.0047, 0.0033, 0.23),
        (-1.185, 0.036, 1.543, 0.019, 0.0044, 0.0032, 0.22),
        (-1.148, 0.042, 1.544, 0.021, 0.0046, 0.0033, 0.23),
        (-1.109, 0.049, 1.546, 0.018, 0.0042, 0.0031, 0.21),
        (-1.069, 0.055, 1.548, 0.016, 0.0039, 0.0029, 0.19),
        (-1.029, 0.060, 1.550, 0.014, 0.0036, 0.0027, 0.18),
        (-0.989, 0.065, 1.552, 0.011, 0.0033, 0.0025, 0.16),
    ]
    t_sides = 8 if high_poly else 6
    for side in (1, -1):
        for idx, (y, x, z, ln, rap, rlat, rec) in enumerate(upper_arcade):
            # Subtle organic variation so teeth never look robotically cloned!
            asym = 1.0 + 0.07 * sin(idx * 2.3 + side * 1.1)
            tilt = 0.03 + 0.04 * cos(idx * 1.7 + side)
            # The revised maxilla overhangs the tooth row. Keep the tooth roots within the palate.
            muzzle_drop = 0.019 * max(0.0, min(1.0, (-y - 1.05) / 0.17))
            base = Vector((side * x * 1.09, y, z + 0.008 - muzzle_drop))
            rings, tip = _curved_tooth_rings(base, Vector((0.0, 0.0, -1.0)), side,
                                             ln * asym * 0.94, rap, rlat, rec, tilt, sides=t_sides)
            faces = _add_swept_tube(bm, rings, tip)
            _tag_faces_and_verts(faces, 1, "head")
        for idx, (y, x, z, ln, rap, rlat, rec) in enumerate(lower_arcade):
            asym = 1.0 + 0.07 * cos(idx * 2.1 - side * 0.9)
            tilt = -0.02 + 0.03 * sin(idx * 1.9 + side)
            muzzle_drop = 0.011 * max(0.0, min(1.0, (-y - 1.10) / 0.16))
            base = Vector((side * x * 0.95, y, z - 0.008 - muzzle_drop))
            rings, tip = _curved_tooth_rings(base, Vector((0.0, 0.0, 1.0)), side,
                                             ln * asym, rap, rlat, rec, tilt, sides=t_sides)
            faces = _add_swept_tube(bm, rings, tip)
            _tag_faces_and_verts(faces, 1, "jaw")

    # ------------------------------------------------------------------
    # 2. SMOOTH MULTI-SEGMENT GROOVED KERATIN CLAWS (14 claws total!)
    # Especially the ICONIC dromaeosaurid killing SICKLE TALON on Digit II!
    # ------------------------------------------------------------------
    c_segs = 12 if high_poly else 9
    c_sides = 10 if high_poly else 8
    for side in (1, -1):
        s = float(side)
        t_bone = "toe_l" if side > 0 else "toe_r"
        f_bone = "foot_l" if side > 0 else "foot_r"
        h_bone = "hand_l" if side > 0 else "hand_r"

        # A. ICONIC RAISED SICKLE CLAW (Digit II — fierce forward-up launch curving DOWNWARD into a killer hook!)
        # Emerges seamlessly inside the Digit II sheath tip at (s*0.106, 0.184, 0.116).
        sickle_base = Vector((s * 0.109, 0.196, 0.114))
        sickle_dir = Vector((-s * 0.06, -0.74, 0.67)).normalized()
        sickle_axis = Vector((1.0, -s * 0.06, 0.0)).normalized()
        rings, tip = _grooved_claw_rings(sickle_base, sickle_dir, sickle_axis,
                                         length=0.174, curl_deg=146.0, base_r=0.0200,
                                         segs=c_segs, sides=c_sides)
        _tag_faces_and_verts(_add_swept_tube(bm, rings, tip), 2, t_bone)

        # B. Digit III center running talon (sturdy curved downward-gripping claw!)
        t3_base = Vector((s * 0.175, 0.098, 0.023))
        t3_dir = Vector((0.0, -0.94, 0.32)).normalized()
        rings, tip = _grooved_claw_rings(t3_base, t3_dir, Vector((1.0, 0.0, 0.0)),
                                         length=0.068, curl_deg=62.0, base_r=0.0145,
                                         segs=max(6, c_segs - 2), sides=c_sides)
        _tag_faces_and_verts(_add_swept_tube(bm, rings, tip), 2, t_bone)

        # C. Digit IV outer running talon
        t4_base = Vector((s * 0.246, 0.150, 0.021))
        t4_dir = Vector((s * 0.22, -0.92, 0.30)).normalized()
        t4_ax = Vector((0.97, s * 0.22, 0.0)).normalized()
        rings, tip = _grooved_claw_rings(t4_base, t4_dir, t4_ax,
                                         length=0.056, curl_deg=58.0, base_r=0.0128,
                                         segs=max(6, c_segs - 2), sides=c_sides)
        _tag_faces_and_verts(_add_swept_tube(bm, rings, tip), 2, t_bone)

        # D. Rear Hallux dewclaw (curves downward/backward cleanly from inner heel!)
        h_base = Vector((s * 0.132, 0.390, 0.062))
        h_dir = Vector((-s * 0.28, 0.90, -0.30)).normalized()
        h_ax = Vector((-0.95, -s * 0.30, 0.0)).normalized()
        rings, tip = _grooved_claw_rings(h_base, h_dir, h_ax,
                                         length=0.032, curl_deg=55.0, base_r=0.0080,
                                         segs=5, sides=6)
        _tag_faces_and_verts(_add_swept_tube(bm, rings, tip), 2, f_bone)

        # E. 3 Long Curved Avian Grasping Hand Claws (curling inward/backward toward the palm!)
        hand_claws = (
            (Vector((s * 0.136, -0.620, 0.754)), Vector((-s * 0.22, -0.78, -0.58)), 0.058, 78.0, 0.0092),
            (Vector((s * 0.148, -0.644, 0.716)), Vector((-s * 0.18, -0.80, -0.56)), 0.068, 84.0, 0.0098),
            (Vector((s * 0.163, -0.625, 0.708)), Vector((-s * 0.16, -0.78, -0.60)), 0.052, 76.0, 0.0082),
        )
        # Curl about +X so forward-down (-Y,-Z) curls BACKWARD (+Y,-Z) toward the chest/palm!
        hand_ax = Vector((1.0, 0.0, 0.0))
        for hb, hd, hl, hc, hr in hand_claws:
            rings, tip = _grooved_claw_rings(hb, hd.normalized(), hand_ax,
                                             length=hl, curl_deg=hc, base_r=hr,
                                             segs=6, sides=6)
            _tag_faces_and_verts(_add_swept_tube(bm, rings, tip), 2, h_bone)

    # ------------------------------------------------------------------
    # 3. SCULPTED FLESHY REPTILIAN TONGUE (weighted 100% to `jaw`!)
    # ------------------------------------------------------------------
    tongue_stations = [
        # (y,      z_center, half_w, thick_up, thick_dn)
        (-0.880, 1.530, 0.040, 0.017, 0.015),
        (-0.940, 1.530, 0.036, 0.015, 0.013),
        (-1.005, 1.531, 0.030, 0.014, 0.012),
        (-1.068, 1.532, 0.024, 0.012, 0.010),
        (-1.126, 1.534, 0.018, 0.010, 0.008),
        (-1.178, 1.536, 0.012, 0.008, 0.006),
        (-1.220, 1.537, 0.007, 0.005, 0.004),
    ]
    tg_sides = 10
    tg_rings = []
    for y, zc, hw, tu, td in tongue_stations:
        ring = []
        for k in range(tg_sides):
            a = tau * k / tg_sides
            sx = sin(a)
            cz = cos(a)
            # Subtle fleshy medial dorsal sulcus along top center of tongue!
            groove = -0.18 * (max(0.0, cz) ** 3) * (1.0 - min(1.0, abs(sx) * 2.5))
            pz = zc + (tu * (cz + groove) if cz >= 0 else td * cz)
            px = sx * hw
            ring.append(Vector((px, y, pz)))
        tg_rings.append(ring)
    tg_tip = Vector((0.0, -1.242, 1.529))
    _tag_faces_and_verts(_add_swept_tube(bm, tg_rings, tg_tip), 3, "jaw")

    # Keep the tooth rows and oral tissue aligned to the stretched palate and dentary.
    for vert in bm.verts:
        vert.co.y = rostrum_y(vert.co.y, vert.co.x, vert.co.z)

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    non_m = [e for e in bm.edges if not e.is_manifold]
    if non_m:
        raise RuntimeError(f"Accessories mesh has {len(non_m)} non-manifold edges!")

    mesh = bpy.data.meshes.new("Raptor_Accessories_HP" if high_poly else "Raptor_Accessories")
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj, bone_names
