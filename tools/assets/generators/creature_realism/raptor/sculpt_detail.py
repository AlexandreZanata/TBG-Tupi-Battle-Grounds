"""Three-level digital sculpting engine for the High-Poly Raptor anatomy (CR01 / CR02).

Takes the controlled quad-flow base cage (`topology.py`), applies Catmull-Clark
Subdivision Surface (`level=3` -> ~220k smooth quads), and performs deterministic
reproducible anatomical 3D sculpting directly on the high-resolution surface:

  Level 1 & 2 (Primary & Secondary Forms — evaluated first in neutral gray clay!):
    - Cranial osteology: carved antorbital fenestra fossa, sharp nasal ridge,
      continuous lacrimal and supraorbital crest, postorbital bar,
      recessed temporal fossa, bulging pterygoideus jaw-adductor cheek, crisp lips
    - Axial osteology & myology: thoracic rib arcs & gastralia, pectoral swell,
      scapula ridge, twin epaxial dorsal spine bands, iliac crest, sunken
      predator flank hollow ahead of the hip (preserving exact `raptor_saddle` fit!)
    - Hindlimb & tail myology: quadriceps front ridge, sweeping caudofemoralis
      longus uniting tail root seamlessly into rear thigh, lateral biceps femoris
      groove, patella knee cap, gastrocnemius calf tapering into taut Achilles
      tendon, calcaneus heel, fleshy plantar foot pads, lateral tail myoseptum

  Level 3 (Tertiary Physical Micro-Sculpt — applied after clay approval / CR02):
    - Non-uniform sculpted 3D dorsal osteoderm scute ridge along nape, back & tail
    - Transverse avian/reptilian dorsal scute plates along metatarsus and toes
    - Anatomical skin flexion folds at throat, armpit, groin, knee pit & ankle
    - Brow/snout cranial rugosity & subtle organic predator asymmetry/scars
"""

from math import cos, exp, pi, sin, sqrt
import bmesh
import bpy
import numpy as np
from mathutils import Vector

from .anatomy import rostrum_y
from .topology import (
    REGION_EYELID,
    REGION_FOOT_L,
    REGION_FOOT_R,
    REGION_HEAD,
    REGION_JAW,
    REGION_LEG_L,
    REGION_LEG_R,
    REGION_NOSTRIL,
    REGION_ORAL_LOWER,
    REGION_ORAL_THROAT,
    REGION_ORAL_UPPER,
)


def _gauss3(pts, center, radii):
    """Anisotropic 3D Gaussian falloff evaluated vectorized on (N, 3) points."""
    d = (pts - np.asarray(center, dtype=np.float64)) / np.asarray(radii, dtype=np.float64)
    return np.exp(-np.sum(d * d, axis=1))


def _capsule_falloff(pts, a, b, radius):
    """Smooth Gaussian tube falloff along anatomical muscle/tendon line segment A->B."""
    a = np.asarray(a, dtype=np.float64)
    b = np.asarray(b, dtype=np.float64)
    ab = b - a
    ab_len2 = max(float(ab @ ab), 1e-12)
    t = np.clip(((pts - a) @ ab) / ab_len2, 0.0, 1.0)
    proj = a + t[:, None] * ab
    dist2 = np.sum((pts - proj) ** 2, axis=1)
    # Taper muscle belly smoothly toward origin (t=0) and insertion (t=1)!
    belly = np.sin(np.pi * np.clip(t, 0.0, 1.0)) ** 0.65
    return np.exp(-dist2 / (radius * radius)) * belly, t


def _crown_and_nape_scutes(pts, normals, head_mask, outer_mask):
    """Grow overlapping scale rows from the cranium down the nape."""
    x, y, z = pts.T
    surface_x = np.abs(x)
    relief = np.zeros_like(x)

    # The leading edge of each scale sits flush; its rear shoulder catches the light.
    brow_centers = (
        (-1.300, 0.036, 1.627), (-1.253, 0.044, 1.663), (-1.205, 0.052, 1.681),
        (-1.156, 0.059, 1.698), (-1.106, 0.063, 1.718), (-1.058, 0.071, 1.739),
        (-1.008, 0.081, 1.754), (-0.964, 0.087, 1.774), (-0.924, 0.087, 1.774),
        (-0.883, 0.086, 1.757),
    )
    for sy, sx, sz in brow_centers:
        along = (y - rostrum_y(sy)) / 0.027
        radius = ((surface_x - sx) / 0.023) ** 2 + ((z - sz) / 0.023) ** 2 + along**2
        lip = np.clip(1.0 - radius, 0.0, 1.0) ** 1.35
        relief = np.maximum(relief, 0.011 * lip * (0.84 + 0.16 * along) * head_mask)
    crown = head_mask * np.clip((z - 1.708) / 0.045, 0.0, 1.0)
    nape = outer_mask * np.clip((z - 1.34) / 0.17, 0.0, 1.0)
    nape *= np.clip((y + 0.88) / 0.07, 0.0, 1.0) * np.clip((-0.37 - y) / 0.12, 0.0, 1.0)
    armor = np.maximum(crown, nape) * np.clip(normals[:, 2] + 0.45, 0.0, 1.0)
    for rank in range(4):
        sx = 0.019 + rank * 0.026
        phase = (15.4 * (y - 0.37 * (z - 1.68)) + rank * 0.46 + 0.11 * np.sin(y * 29.0)) % 1.0
        width = 0.022 * (1.12 - 0.80 * phase)
        stripe = np.clip(1.0 - ((surface_x - sx) / width) ** 2, 0.0, 1.0)
        # A long rise into a narrow rear tip gives each scale an overlapping shingle profile.
        plate = (phase**0.85) * np.clip((1.0 - phase) / 0.18, 0.0, 1.0)
        relief = np.maximum(relief, (0.019 - rank * 0.0025) * stripe * plate * armor)
    return relief


def _apply_subsurf(obj, levels=3):
    """Apply Catmull-Clark Subdivision while preserving `cr_region` face integer tags."""
    mod = obj.modifiers.new("CR_Subsurf", "SUBSURF")
    mod.subdivision_type = "CATMULL_CLARK"
    mod.levels = levels
    mod.render_levels = levels
    deps = bpy.context.evaluated_depsgraph_get()
    ev = obj.evaluated_get(deps)
    mesh = bpy.data.meshes.new_from_object(ev, preserve_all_data_layers=True, depsgraph=deps)
    old = obj.data
    obj.modifiers.clear()
    obj.data = mesh
    bpy.data.meshes.remove(old)
    for p in obj.data.polygons:
        p.use_smooth = True


def _vertex_regions(mesh):
    """Map each vertex to its dominant semantic `cr_region` ID."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    layer = bm.faces.layers.int.get("cr_region")
    n = len(bm.verts)
    reg = np.zeros(n, dtype=np.int32)
    if layer is not None:
        # Priority order: oral/eyelid/nostril never get overridden by outer body!
        priority = {
            REGION_ORAL_UPPER: 10, REGION_ORAL_LOWER: 10, REGION_ORAL_THROAT: 10,
            REGION_EYELID: 9, REGION_NOSTRIL: 9,
        }
        best_p = np.full(n, -1, dtype=np.int32)
        for f in bm.faces:
            rid = f[layer]
            p = priority.get(rid, 1)
            for v in f.verts:
                if p > best_p[v.index]:
                    best_p[v.index] = p
                    reg[v.index] = rid
    bm.free()
    return reg


def sculpt_highpoly(cage_obj, subsurf_levels=3, include_tertiary=True, name="Raptor_HighPoly_Sculpt"):
    """Duplicate the clean quad cage, subdivide to high-poly and sculpt 3 levels of anatomy."""
    hp_mesh = cage_obj.data.copy()
    hp_mesh.name = name
    hp_obj = bpy.data.objects.new(name, hp_mesh)
    bpy.context.collection.objects.link(hp_obj)

    _apply_subsurf(hp_obj, levels=subsurf_levels)

    mesh = hp_obj.data
    n = len(mesh.vertices)
    pts = np.empty(n * 3, dtype=np.float64)
    nrm = np.empty(n * 3, dtype=np.float64)
    mesh.vertices.foreach_get("co", pts)
    mesh.vertices.foreach_get("normal", nrm)
    pts = pts.reshape((n, 3))
    nrm = nrm.reshape((n, 3))
    reg = _vertex_regions(mesh)

    x, y, z = pts[:, 0], pts[:, 1], pts[:, 2]
    ax = np.abs(x)
    sx = np.where(x >= 0.0, 1.0, -1.0)

    # Protect delicate inner mouth mucosa and recessed eye sockets from external body sculpting!
    is_oral = (reg == REGION_ORAL_UPPER) | (reg == REGION_ORAL_LOWER) | (reg == REGION_ORAL_THROAT)
    is_eye = (reg == REGION_EYELID) | (reg == REGION_NOSTRIL)
    outer_mask = (~is_oral & ~is_eye).astype(np.float64)

    # Protect exact saddle seat top (`y in [0.02..0.28], z > 1.24`) from bulging above 1.425 m!
    saddle_guard = 1.0 - 0.85 * np.exp(-((y - 0.155) / 0.14) ** 2) * np.clip((z - 1.22) / 0.16, 0.0, 1.0)

    disp = np.zeros_like(pts)  # accumulated 3D displacement vectors!

    # =========================================================================
    # PASS 1 — CRANIAL OSTEOLOGY (Skull, Fenestrae, Lacrimal Crest, Jaw Muscle)
    # =========================================================================
    head_mask = ((reg == REGION_HEAD) & ~is_oral & ~is_eye).astype(np.float64)
    jaw_mask = ((reg == REGION_JAW) & ~is_oral).astype(np.float64)

    for side in (1.0, -1.0):
        # A broad, fleshed-over antorbital depression follows the upper jaw.
        f_ant = _gauss3(pts, (side * 0.061, rostrum_y(-1.110), 1.647), (0.042, 0.100, 0.044)) * head_mask
        disp[:, 0] -= side * 0.0085 * f_ant

        # Sweep the nasal plane back into the orbital brow without an isolated hornlet.
        w_crest, _ = _capsule_falloff(pts, (side * 0.044, rostrum_y(-1.244), 1.678), (side * 0.077, -0.907, 1.773), 0.032)
        disp += nrm * (0.0120 * w_crest * head_mask)[:, None]
        f_lac = _gauss3(pts, (side * 0.078, -0.973, 1.764), (0.034, 0.062, 0.023)) * head_mask
        disp[:, 0] += side * 0.0065 * f_lac
        disp[:, 2] += 0.0040 * f_lac

        # 1c. Sculpted POSTORBITAL BAR behind eye + recessed LATERAL TEMPORAL FOSSA behind it!
        w_post, _ = _capsule_falloff(pts, (side * 0.076, -0.896, 1.760), (side * 0.086, -0.888, 1.648), 0.022)
        disp += nrm * (0.0090 * w_post * head_mask)[:, None]
        f_temp = _gauss3(pts, (side * 0.088, -0.840, 1.700), (0.034, 0.048, 0.042)) * head_mask
        disp[:, 0] -= side * 0.0110 * f_temp

        # Build an adductor pad below the temporal fossa and over the jaw hinge.
        f_cheek = _gauss3(pts, (side * 0.102, -0.872, 1.584), (0.043, 0.091, 0.070)) * (head_mask + 0.8 * jaw_mask)
        disp[:, 0] += side * 0.0200 * f_cheek
        disp[:, 2] -= 0.0060 * f_cheek

        # 1e. Crisp MAXILLARY LABIAL RIDGE running cleanly above the upper teeth!
        w_mlip, _ = _capsule_falloff(pts, (side * 0.053, rostrum_y(-1.294), 1.535), (side * 0.106, -0.862, 1.576), 0.019)
        disp[:, 0] += side * 0.0045 * w_mlip * head_mask

        # 1f. Sculpted MANDIBULAR ANGULAR / SURANGULAR BONY RIDGE along lower jaw edge!
        w_jridge, _ = _capsule_falloff(pts, (side * 0.044, rostrum_y(-1.293), 1.492), (side * 0.081, -0.874, 1.475), 0.027)
        disp += nrm * (0.0072 * w_jridge * jaw_mask)[:, None]
        # Crisp sleek predator chin symphysis
        f_chin = _gauss3(pts, (0.0, rostrum_y(-1.300), 1.494), (0.020, 0.030, 0.016)) * jaw_mask
        disp[:, 2] -= 0.0035 * f_chin

    # Subtle cranial midline sagittal valley between the twin nasal crests!
    f_nasal_mid = _gauss3(pts, (0.0, -1.09, 1.73), (0.022, 0.16, 0.045)) * head_mask
    disp[:, 2] -= 0.0065 * f_nasal_mid

    # Muscular pectoral chest cleavage & athletic sternal keel between shoulders (breaks round front silhouette!)
    f_chest_mid = _gauss3(pts, (0.0, -0.45, 1.09), (0.035, 0.08, 0.14)) * outer_mask
    disp[:, 1] += 0.0110 * f_chest_mid
    # Sculpted throat trachea cord along ventral neck midline!
    w_trach, _ = _capsule_falloff(pts, (0.0, -0.76, 1.50), (0.0, -0.50, 1.15), 0.024)
    disp += nrm * (0.0065 * w_trach * outer_mask)[:, None]

    # =========================================================================
    # PASS 2 — AXIAL, TORSO, NECK & TAIL MYOLOGY (Functional Predator Power!)
    # =========================================================================
    for side in (1.0, -1.0):
        # 2a. NECK MUSCULATURE: sternomastoid oblique strap + cervical trachea hollow!
        w_sterno, _ = _capsule_falloff(pts, (side * 0.072, -0.74, 1.58), (side * 0.128, -0.45, 1.19), 0.044)
        disp += nrm * (0.0105 * w_sterno * outer_mask)[:, None]
        # Dorsal nuchal crest muscle band flanking neck midline!
        w_nape, _ = _capsule_falloff(pts, (side * 0.038, -0.72, 1.66), (side * 0.070, -0.34, 1.37), 0.046)
        disp += nrm * (0.0110 * w_nape * outer_mask)[:, None]
        # Lateral cervical hollow between dorsal nape & ventral throat/trachea!
        w_nhol, _ = _capsule_falloff(pts, (side * 0.095, -0.66, 1.48), (side * 0.130, -0.48, 1.24), 0.038)
        disp -= nrm * (0.0085 * w_nhol * outer_mask)[:, None]

        # 2b. SCAPULA SHOULDER BLADE RIDGE + PECTORALIS CHEST POWER!
        w_scap, _ = _capsule_falloff(pts, (side * 0.125, -0.26, 1.32), (side * 0.155, -0.40, 1.10), 0.055)
        disp += nrm * (0.0120 * w_scap * outer_mask * saddle_guard)[:, None]
        f_pec = _gauss3(pts, (side * 0.105, -0.36, 0.99), (0.085, 0.140, 0.095)) * outer_mask
        disp += nrm * (0.0115 * f_pec)[:, None]

        # 2c. SUBTLE THORACIC RIBCAGE ARCS (5 gentle anatomical ribs visible on athletic lower flank!)
        for r_i, ry in enumerate((-0.24, -0.17, -0.10, -0.03, 0.04)):
            w_rib, _ = _capsule_falloff(pts, (side * 0.195, ry + 0.02, 1.24), (side * 0.185, ry - 0.04, 0.90), 0.026)
            disp += nrm * (0.0052 * w_rib * outer_mask * saddle_guard)[:, None]

        # 2d. ICONIC PREDATOR FLANK HOLLOW (athletic tucked oblique recess just ahead of the thigh!)
        f_flank = _gauss3(pts, (side * 0.215, 0.08, 0.96), (0.075, 0.115, 0.110)) * outer_mask
        disp[:, 0] -= side * 0.0150 * f_flank

        # 2e. PROMINENT ILIAC CREST (pelvic bone ridge crowning the hip!)
        w_ilium, _ = _capsule_falloff(pts, (side * 0.125, 0.14, 1.35), (side * 0.145, 0.44, 1.34), 0.050)
        disp += nrm * (0.0125 * w_ilium * outer_mask * saddle_guard)[:, None]

        # 2f. MASSIVE CAUDOFEMORALIS LONGUS (sweeps seamlessly from proximal tail into rear thigh!)
        # Completely eliminates the old model's pinched pelvis-to-tail step!
        w_caudo, _ = _capsule_falloff(pts, (side * 0.115, 0.92, 1.17), (side * 0.168, 0.30, 0.99), 0.095)
        disp += nrm * (0.0175 * w_caudo * outer_mask)[:, None]

        # 2g. HINDLIMB MYOLOGY (Quadriceps, Hamstring Groove, Patella, Gastrocnemius, Achilles Tendon!)
        # Front thigh QUADRICEPS / ILIOTIBIALIS muscular crest
        w_quad, _ = _capsule_falloff(pts, (side * 0.175, 0.20, 1.06), (side * 0.190, 0.08, 0.74), 0.068)
        disp += nrm * (0.0155 * w_quad * outer_mask)[:, None]
        # Lateral thigh INTERMUSCULAR SEPTUM GROOVE (separates quadriceps from biceps femoris!)
        w_tgrv, _ = _capsule_falloff(pts, (side * 0.245, 0.27, 1.02), (side * 0.235, 0.13, 0.77), 0.030)
        disp -= nrm * (0.0105 * w_tgrv * outer_mask)[:, None]
        # Crisp BONY PATELLA / KNEE CONDYLE
        f_knee = _gauss3(pts, (side * 0.185, 0.032, 0.708), (0.042, 0.040, 0.044)) * outer_mask
        disp += nrm * (0.0080 * f_knee)[:, None]
        # Muscular GASTROCNEMIUS CALF BELLY on upper back of shin!
        w_calf, _ = _capsule_falloff(pts, (side * 0.182, 0.165, 0.635), (side * 0.180, 0.305, 0.460), 0.052)
        disp += nrm * (0.0145 * w_calf * outer_mask)[:, None]
        # Sharp TAUT ACHILLES TENDON CORD sweeping down posterior lower shin to calcaneus heel!
        w_ach, _ = _capsule_falloff(pts, (side * 0.178, 0.310, 0.455), (side * 0.174, 0.485, 0.275), 0.018)
        disp += nrm * (0.0085 * w_ach * outer_mask)[:, None]
        # Recessed hollows flanking the Achilles tendon (makes the tendon read like living anatomy!)
        for lat_off in (-0.026, 0.026):
            w_ahol, _ = _capsule_falloff(pts, (side * 0.178 + lat_off, 0.325, 0.435),
                                         (side * 0.174 + lat_off, 0.458, 0.295), 0.020)
            disp -= nrm * (0.0065 * w_ahol * outer_mask)[:, None]
        # Prominent CALCANEUS HEEL KNOB + TIBIAL CREST!
        f_heel = _gauss3(pts, (side * 0.174, 0.492, 0.276), (0.026, 0.028, 0.028)) * outer_mask
        disp += nrm * (0.0070 * f_heel)[:, None]

        # 2h. FORELIMB MYOLOGY (Deltoid cap, Triceps, Forearm extensors!)
        f_delt = _gauss3(pts, (side * 0.162, -0.388, 1.055), (0.044, 0.056, 0.052)) * outer_mask
        disp += nrm * (0.0080 * f_delt)[:, None]
        w_tri, _ = _capsule_falloff(pts, (side * 0.175, -0.365, 1.01), (side * 0.194, -0.270, 0.88), 0.028)
        disp += nrm * (0.0060 * w_tri * outer_mask)[:, None]

        # 2i. TAIL LATERAL MYOSEPTUM GROOVE (separates dorsal epaxial & ventral hypaxial tail muscles!)
        w_tmyo, _ = _capsule_falloff(pts, (side * 0.165, 0.72, 1.20), (side * 0.032, 2.15, 1.06), 0.032)
        disp -= nrm * (0.0060 * w_tmyo * outer_mask)[:, None]
        # Dorsal tail epaxial twin ridge!
        w_tdor, _ = _capsule_falloff(pts, (side * 0.065, 0.65, 1.34), (side * 0.018, 2.20, 1.09), 0.038)
        disp += nrm * (0.0055 * w_tdor * outer_mask)[:, None]

    # =========================================================================
    # PASS 3 — TERTIARY PHYSICAL MICRO-SCULPT (Osteoderms, Toe Scutes, Skin Folds)
    # =========================================================================
    if include_tertiary:
        # 3a. NON-UNIFORM DORSAL OSTEODERM SCUTES along nape, back & dorsal tail ridge!
        # Keep saddle contact zone (`y in [0.00..0.28]`) sleek and low so the saddle rests flush!
        scute_stations = [
            # (y, z_approx, width, length, height)
            (-0.70, 1.71, 0.016, 0.024, 0.0085),
            (-0.65, 1.63, 0.017, 0.026, 0.0095),
            (-0.59, 1.54, 0.018, 0.028, 0.0105),
            (-0.53, 1.46, 0.019, 0.030, 0.0110),
            (-0.46, 1.39, 0.020, 0.030, 0.0105),
            (-0.38, 1.38, 0.020, 0.030, 0.0090),
            (-0.29, 1.40, 0.020, 0.032, 0.0080),
            (-0.19, 1.41, 0.019, 0.032, 0.0070),
            (-0.08, 1.42, 0.018, 0.032, 0.0050),
            # Skip saddle seat center (`0.02..0.28`) -> resume behind saddle over pelvis & tail!
            (0.32,  1.41, 0.020, 0.034, 0.0075),
            (0.43,  1.40, 0.021, 0.036, 0.0095),
            (0.55,  1.39, 0.020, 0.036, 0.0100),
            (0.68,  1.38, 0.019, 0.035, 0.0095),
            (0.82,  1.36, 0.018, 0.034, 0.0090),
            (0.96,  1.33, 0.017, 0.034, 0.0085),
            (1.11,  1.30, 0.016, 0.032, 0.0080),
            (1.26,  1.27, 0.015, 0.030, 0.0072),
            (1.42,  1.23, 0.014, 0.028, 0.0065),
            (1.58,  1.20, 0.012, 0.026, 0.0058),
            (1.74,  1.16, 0.011, 0.024, 0.0050),
            (1.91,  1.13, 0.010, 0.022, 0.0042),
            (2.08,  1.10, 0.009, 0.020, 0.0035),
        ]
        dorsal_facing = np.clip(nrm[:, 2], 0.0, 1.0) ** 1.5
        for idx, (sy, sz, sw, sl, sh) in enumerate(scute_stations):
            # Subtle organic size irregularity!
            var = 1.0 + 0.14 * sin(idx * 1.9)
            f_sc = np.exp(-((x / (sw * var)) ** 2 + ((y - sy) / sl) ** 2 + ((z - sz) / 0.085) ** 2))
            disp += nrm * (sh * var * f_sc * dorsal_facing * outer_mask)[:, None]

        # 3b. TRANSVERSE AVIAN/REPTILIAN SCUTE PLATES across front of metatarsus & dorsal toes!
        is_foot = ((reg == REGION_FOOT_L) | (reg == REGION_FOOT_R)).astype(np.float64)
        # Toe dorsal transverse scutes (spaced every ~1.6 cm along -Y on top of toes!)
        toe_zone = is_foot * np.clip((0.30 - y) / 0.06, 0.0, 1.0) * np.clip(nrm[:, 2], 0.0, 1.0)
        toe_wave = np.power(0.5 + 0.5 * np.sin(y * 340.0), 1.6)
        disp += nrm * (0.0024 * toe_wave * toe_zone)[:, None]
        # Metatarsus anterior transverse scute bands!
        meta_zone = is_foot * np.clip((z - 0.07) / 0.04, 0.0, 1.0) * np.clip((0.26 - z) / 0.04, 0.0, 1.0) * np.clip(-nrm[:, 1], 0.0, 1.0)
        meta_wave = np.power(0.5 + 0.5 * np.sin(z * 260.0), 1.5)
        disp += nrm * (0.0022 * meta_wave * meta_zone)[:, None]
        # Plantar foot pad fleshy cushion swells underneath sole & toe knuckles!
        sole_zone = is_foot * np.clip(-nrm[:, 2], 0.0, 1.0)
        pad_wave = 0.5 + 0.5 * np.cos((y - 0.16) * 140.0)
        disp[:, 2] -= 0.0025 * pad_wave * sole_zone

        # 3c. ANATOMICAL FLEXION SKIN FOLDS (throat curve, armpit, groin, knee pit!)
        # Throat curve horizontal skin creases under jaw & lower neck!
        throat_zone = (outer_mask * np.clip(-nrm[:, 2] + 0.35 * (-nrm[:, 1]), 0.0, 1.0)
                       * np.exp(-((y + 0.62) / 0.16) ** 2) * np.exp(-((z - 1.38) / 0.18) ** 2))
        throat_folds = np.sin((y * 0.7 + z * 0.7) * 175.0) * 0.5
        disp += nrm * (0.0032 * throat_folds * throat_zone)[:, None]

        # Groin & armpit soft radial crease folds!
        for side in (1.0, -1.0):
            f_groin = _gauss3(pts, (side * 0.155, 0.16, 0.88), (0.065, 0.085, 0.075)) * outer_mask
            disp += nrm * (0.0030 * np.sin((y - z * 0.8) * 180.0) * f_groin)[:, None]
            f_pit = _gauss3(pts, (side * 0.145, -0.34, 1.02), (0.055, 0.065, 0.065)) * outer_mask
            disp += nrm * (0.0024 * np.sin((y + z * 0.6) * 210.0) * f_pit)[:, None]

        # Larger overlapping plates interrupt the fine-scale field along the crown and nape.
        disp += nrm * _crown_and_nape_scutes(pts, nrm, head_mask, outer_mask)[:, None]

        # 3d. SUBTLE CRANIAL BROW & SNOUT RUGOSITY (organic armored bosses above eyes & nasal bridge!)
        brow_zone = head_mask * np.clip((z - 1.64) / 0.05, 0.0, 1.0) * np.clip((-0.90 - y) / 0.08, 0.0, 1.0)
        rugose = (np.sin(y * 230.0) * np.cos(ax * 260.0) + 0.5 * np.sin((y + ax) * 410.0)) * 0.5
        disp += nrm * (0.0018 * rugose * brow_zone)[:, None]

        # 3e. SUBTLE ORGANIC PREDATOR SCAR (left snout cheek & right thigh — natural asymmetry!)
        w_scar1, _ = _capsule_falloff(pts, (0.064, -1.06, 1.635), (0.052, -1.13, 1.590), 0.0055)
        disp -= nrm * (0.0022 * w_scar1 * head_mask)[:, None]
        w_scar2, _ = _capsule_falloff(pts, (-0.235, 0.20, 0.94), (-0.215, 0.11, 0.84), 0.0080)
        disp -= nrm * (0.0026 * w_scar2 * outer_mask)[:, None]

    # Apply sculpted displacements and re-ground feet cleanly at Z = 0.000!
    pts_new = pts + disp
    min_z = float(pts_new[:, 2].min())
    pts_new[:, 2] -= min_z
    mesh.vertices.foreach_set("co", pts_new.ravel())
    mesh.update()
    return hp_obj, min_z
