"""Anatomical masses of the pilot human: bony landmarks, muscle groups and soft tissue on the rest skeleton.

Every mass is placed in the frame of the joint that carries it, from the reference landmarks of
`skeleton.py`, so a variation warps it with its joint. Limb masses belong to their limb group and
only the root masses (shoulder cap, upper thigh) may take body weights (ART-004/005). `muscularity`
swells the muscle bellies, never the bony landmarks, and the smooth-union radii stay small enough
that the separations between muscle groups survive the runtime reduction and the normal bake.

Broad flat muscles (pectoral, shoulder blade) are deep domes sunk into the ribcage, never thin discs:
the rim of a disc stands proud as a hard edge, and every outfit drapes cloth over the torso.

`female` (0 to 1) morphs the same masses toward the female base on the same joints: a narrower
ribcage and waist, a deeper and tilted pelvis with fuller gluteal and hip tissue, a modest bust under
the tunic, a slimmer neck and smaller joints, and softer muscle bellies. Height, shoulder and hip
breadth stay recipe values that the skeleton's `Warp` applies to joints and masses alike.
"""

from mathutils import Vector

from generators.sculpt.sdf import Prim

from .skeleton import ARM, LEG

FRONT = Vector((0.0, -1.0, 0.0))
BACK = Vector((0.0, 1.0, 0.0))


def _ellipsoid(center, radii, bones, axis=(0.0, -1.0, 0.0), up=(0.0, 0.0, 1.0), k=0.02, group="body",
               root=False, subtract=False):
    """`radii` are (across, along `axis`, along `up`)."""
    return Prim("ellipsoid", tuple(center), radii=tuple(radii), axis=tuple(axis), up=tuple(up), k=k,
                bones=bones, group=group, root=root, subtract=subtract)


def _cone(a, b, r1, r2, bones, k=0.02, group="body", aspect=(1.0, 1.0), up=(0.0, 0.0, 1.0), root=False):
    return Prim("cone", tuple(a), tuple(b), r1, r2, aspect=aspect, up=tuple(up), k=k, bones=bones, group=group,
                root=root)


def _mirror(point, sign):
    return Vector((sign * point[0], point[1], point[2]))


def _blend(male, female, f):
    return male + (female - male) * f


def torso(m, f=0.0):
    """Pelvis, abdomen, ribcage, chest, back and neck; `m` is the recipe muscularity, `f` the female blend."""
    swell = 0.86 + 0.28 * m
    # The female waist narrows above a wider, deeper pelvis; the ribcage is smaller and shallower. The
    # clothing is painted on this surface, so the waist stays a working figure's, never a corseted one.
    waist, ribs, depth = _blend(1.0, 0.91, f), _blend(1.0, 0.94, f), _blend(1.0, 0.93, f)
    neck = _blend(1.0, 0.88, f)
    prims = [
        # A tilted female pelvis sits a little further back and is deeper front to back.
        _ellipsoid((0, 0.014 + 0.008 * f, 0.972), (0.140, 0.098 * _blend(1.0, 1.07, f), 0.108), ("pelvis",),
                   k=0.045),
        _ellipsoid((0, -0.004 + 0.004 * f, 1.098), (0.122 * waist, 0.086 * depth, 0.112), ("spine_01",), k=0.05),
        # The ribcage is an egg, widest just under the armpits and flattened across the back.
        _ellipsoid((0, 0.012, 1.262), (0.136 * ribs, 0.103 * depth, 0.158), ("spine_02", "spine_03"), k=0.05),
        _ellipsoid((0, 0.018, 1.362), (0.148 * _blend(1.0, 0.95, f), 0.090, 0.084), ("spine_03",), k=0.045),
        # Abdominal wall: rectus bulge under the ribs, lower belly above the pubis.
        _ellipsoid((0, -0.056 + 0.006 * f, 1.128), (0.064 * waist, 0.030 * depth, 0.088 * swell),
                   ("spine_01", "spine_02"), k=0.04),
        _ellipsoid((0, -0.052, 1.002), (0.080, 0.040, 0.060), ("pelvis",), k=0.04),
        # Upper back between the shoulder blades and the neck.
        _ellipsoid((0, 0.070, 1.405), (0.090, 0.034 * _blend(1.0, 0.85, f), 0.075), ("spine_03",), k=0.04),
        # Neck column and the soft tissue behind the jaw.
        _cone((0, 0.016, 1.420), (0, 0.006, 1.600), 0.0575 * neck, 0.0505 * neck, ("neck",), aspect=(1.0, 1.04),
              k=0.032),
        # The jugular notch between the clavicle heads, kept shallow.
        _ellipsoid((0, -0.040, 1.440), (0.020, 0.012, 0.012), ("spine_03", "neck"), k=0.02),
    ]
    if f < 0.5:
        # The laryngeal prominence.
        prims.append(_ellipsoid((0, -0.043, 1.512), (0.0075, 0.006, 0.011), ("neck",), k=0.012))
    else:
        prims += bust(f)
    hips = _blend(1.0, 1.16, f)
    for s in (1, -1):
        clavicle = f"clavicle_{'l' if s > 0 else 'r'}"
        prims += [
            # Iliac crest and flank (external oblique) over the hip bone; the female crest flares wider.
            _ellipsoid(_mirror((0.104 + 0.006 * f, 0.004, 1.040 - 0.010 * f), s),
                       (0.042 * hips, 0.064, 0.070), ("pelvis", "spine_01"), k=0.04),
            # Gluteus maximus and medius, fuller and rounder on the female pelvis; wider rather than
            # projecting, so the seat reads in the hips and not as a caricature in profile.
            _ellipsoid(_mirror((0.064 + 0.004 * f, 0.074 + 0.006 * f, 0.905 - 0.006 * f), s),
                       (0.070 * _blend(1.0, 1.10, f), 0.056 * swell * _blend(1.0, 1.07, f),
                        0.088 * _blend(1.0, 1.06, f)),
                       ("pelvis",), k=0.035),
            _ellipsoid(_mirror((0.112 + 0.008 * f, 0.040, 0.960), s), (0.050 * hips, 0.050 * hips, 0.060),
                       ("pelvis",), k=0.035),
            # Pectoralis major: a dome whose lower border rises toward the armpit.
            _ellipsoid(_mirror((0.068, -0.040, 1.340), s), (0.080, 0.036 * swell * _blend(1.0, 0.75, f), 0.054),
                       ("spine_03",), axis=FRONT, up=_mirror((-0.36, 0.0, 0.93), s), k=0.035),
            # Its tendon forms the front fold of the armpit, wide enough to leave no pit beside the shoulder.
            _cone(_mirror((0.112, -0.050, 1.334), s), _mirror((0.170, -0.026, 1.366), s), 0.028 * swell, 0.024,
                  ("spine_03", clavicle), k=0.04),
            # Serratus and lateral ribcage under the armpit.
            _ellipsoid(_mirror((0.118 * ribs, -0.020, 1.240), s), (0.025, 0.046, 0.064), ("spine_02", "spine_03"),
                       k=0.05),
            # Latissimus dorsi: the V from the armpit to the lower back.
            _cone(_mirror((0.138, 0.040, 1.318), s), _mirror((0.088 * waist, 0.060, 1.105), s),
                  0.029 * swell * _blend(1.0, 0.8, f), 0.018, ("spine_02", "spine_03"), k=0.036),
            # Shoulder blade, riding on the ribs with the clavicle.
            _ellipsoid(_mirror((0.084, 0.072, 1.338), s), (0.050, 0.031, 0.066), ("spine_03", clavicle),
                       axis=BACK, up=_mirror((0.20, 0.0, 0.98), s), k=0.032),
            # Trapezius slope from the skull base to the acromion: lower and thinner on the female neck.
            _cone(_mirror((0.026, 0.034, 1.535 - 0.012 * f), s), _mirror((0.166, 0.020, 1.438), s),
                  0.034 * _blend(1.0, 0.78, f), 0.026 * _blend(1.0, 0.85, f), ("spine_03", clavicle), k=0.03),
            # Clavicular head of the pectoral over the first ribs: the chest rises to meet the collarbone.
            _ellipsoid(_mirror((0.072, -0.024, 1.414), s), (0.072, 0.030, 0.036), ("spine_03",), k=0.03),
            # Shallow hollow above the clavicle: a deep narrow pit would also trap the bake's cage rays.
            _ellipsoid(_mirror((0.078, -0.010, 1.452), s), (0.040, 0.024, 0.017), ("spine_03", clavicle), k=0.03),
            # Clavicle: a shallow S from the sternal notch to the shoulder.
            # It rests on the chest and trapezius: a free-floating thin rod would become a fin at runtime.
            _cone(_mirror((0.022, -0.046, 1.439), s), _mirror((0.092, -0.044, 1.452), s), 0.0112, 0.0106,
                  ("spine_03", clavicle), k=0.017),
            _cone(_mirror((0.092, -0.044, 1.452), s), _mirror((0.158, -0.013, 1.447), s), 0.0106, 0.0118,
                  ("spine_03", clavicle), k=0.017),
            # Sternocleidomastoid from behind the ear to the sternum.
            _cone(_mirror((0.050 * neck, 0.020, 1.590), s), _mirror((0.016, -0.044, 1.446), s), 0.0120 * neck,
                  0.0095 * neck, ("neck",), k=0.014),
        ]
    # A shallow, wide furrow along the spine between the back muscles.
    prims.append(_cone((0, 0.128, 1.350), (0, 0.112 - 0.004 * f, 1.060), 0.022, 0.022, (), k=0.035))
    prims[-1].subtract = True
    return prims


def bust(f):
    """A modest working bust as it sits under a fitted tunic or wrap.

    The cloth spans the sternum, so a bridging mass fills the gap between the breasts and their lower
    pole eases into the ribcage instead of folding under it. Both breasts ride the upper chest.
    """
    size = 0.70 + 0.30 * f
    chest = ("spine_03", "spine_02")
    prims = [_ellipsoid((0, -0.088, 1.282), (0.034, 0.018 * size, 0.040), chest, k=0.03)]
    for s in (1, -1):
        prims.append(_ellipsoid(_mirror((0.058, -0.084, 1.280), s), (0.054, 0.034 * size, 0.050 * size), chest,
                                axis=_mirror((0.22, -0.97, -0.10), s), up=(0.0, 0.0, 1.0), k=0.032))
    return prims


def arm(s, side, m, f=0.0):
    """Shoulder cap to wrist; the hand itself is a separate articulated patch. `f` slims the joints."""
    swell = 0.82 + 0.34 * m
    bone = _blend(1.0, 0.91, f)
    deltoid = swell * _blend(1.0, 0.86, f)
    sh, el, wr = (Vector(ARM[key]) for key in ("shoulder", "elbow", "wrist"))
    sh, el, wr = _mirror(sh, s), _mirror(el, s), _mirror(wr, s)
    upper_axis = (el - sh).normalized()
    fore_axis = (wr - el).normalized()
    lateral = Vector((s * 0.707, 0.0, 0.707))
    group = f"arm_{side}"
    upper, fore, clavicle = f"upperarm_{side}", f"forearm_{side}", f"clavicle_{side}"

    def on_upper(t, front=0.0, out=0.0):
        return sh + upper_axis * t + FRONT * front + lateral * out

    def on_fore(t, front=0.0, out=0.0):
        return el + fore_axis * t + FRONT * front + lateral * out

    return [
        # Shoulder cap: the root mass that blends the arm into the body.
        _ellipsoid(on_upper(0.012, 0.0, 0.010), (0.052, 0.058, 0.050), (upper, clavicle), axis=upper_axis,
                   up=lateral, k=0.04, group=group, root=True),
        # Humerus core.
        _cone(sh, el, 0.041 * bone, 0.031 * bone, (upper,), k=0.025, group=group),
        # Deltoid: anterior, lateral and posterior heads converging on the deltoid tuberosity.
        _ellipsoid(on_upper(0.058, 0.026, 0.014), (0.024 * deltoid, 0.064, 0.020 * deltoid), (upper,),
                   axis=upper_axis, up=FRONT, k=0.016, group=group),
        _ellipsoid(on_upper(0.066, 0.0, 0.030), (0.030 * deltoid, 0.072, 0.020 * deltoid), (upper,),
                   axis=upper_axis, up=lateral, k=0.016, group=group),
        _ellipsoid(on_upper(0.058, -0.026, 0.016), (0.024 * deltoid, 0.062, 0.019 * deltoid), (upper,),
                   axis=upper_axis, up=BACK, k=0.016, group=group),
        # Biceps in front, the triceps horseshoe behind, brachialis peeking out laterally.
        _ellipsoid(on_upper(0.170, 0.024, -0.002), (0.023 * swell, 0.076, 0.022 * swell), (upper,),
                   axis=upper_axis, up=FRONT, k=0.014, group=group),
        _ellipsoid(on_upper(0.138, -0.025, -0.004), (0.028 * swell, 0.096, 0.023 * swell), (upper,),
                   axis=upper_axis, up=BACK, k=0.016, group=group),
        _ellipsoid(on_upper(0.205, 0.004, 0.020), (0.017, 0.050, 0.014 * swell), (upper,),
                   axis=upper_axis, up=lateral, k=0.012, group=group),
        # Elbow: the joint mass, olecranon behind and both epicondyles.
        _ellipsoid(el, (0.031 * bone, 0.032, 0.029 * bone), (upper, fore), axis=fore_axis, up=lateral, k=0.022,
                   group=group),
        _ellipsoid(el + BACK * 0.020 + fore_axis * 0.004, (0.013, 0.016, 0.012), (fore,), axis=fore_axis,
                   up=BACK, k=0.010, group=group),
        _ellipsoid(el + lateral * 0.024, (0.010, 0.012, 0.009), (upper, fore), axis=fore_axis, up=lateral,
                   k=0.010, group=group),
        _ellipsoid(el - lateral * 0.027, (0.010, 0.013, 0.010), (upper, fore), axis=fore_axis, up=-lateral,
                   k=0.010, group=group),
        # Forearm: a flattened core, the brachioradialis wad, the flexor and the extensor masses.
        _cone(el, wr, 0.031 * bone, 0.022 * bone, (fore,), aspect=(0.74, 1.14), up=lateral, k=0.02, group=group),
        _ellipsoid(on_fore(0.040, 0.016, 0.020), (0.020 * swell, 0.076, 0.018 * swell), (fore,),
                   axis=fore_axis, up=(FRONT + lateral).normalized(), k=0.014, group=group),
        _ellipsoid(on_fore(0.070, 0.006, -0.018), (0.022 * swell, 0.084, 0.017 * swell), (fore,),
                   axis=fore_axis, up=-lateral, k=0.014, group=group),
        _ellipsoid(on_fore(0.080, -0.012, 0.016), (0.019 * swell, 0.084, 0.015 * swell), (fore,),
                   axis=fore_axis, up=lateral, k=0.014, group=group),
        # Wrist: flat and wide across the radius and ulna, with the ulnar head behind.
        _ellipsoid(wr - fore_axis * 0.006, (0.0175 * bone, 0.016, 0.0265 * bone), (fore,), axis=fore_axis, up=FRONT,
                   k=0.014, group=group),
        _ellipsoid(wr + BACK * 0.021 + lateral * 0.004 - fore_axis * 0.012, (0.006, 0.007, 0.006), (fore,),
                   axis=fore_axis, up=BACK, k=0.006, group=group),
    ]


def leg(s, side, m, f=0.0):
    """Upper thigh to toes; the boot masses in `wardrobe` dress the foot and shin.

    The female thigh carries more tissue at the hip and inner thigh over slimmer knees and ankles.
    """
    swell = 0.84 + 0.30 * m
    hip_pad, joint = _blend(1.0, 1.10, f), _blend(1.0, 0.93, f)
    hip, knee, ankle, ball, toe = (_mirror(Vector(LEG[key]), s) for key in ("hip", "knee", "ankle", "ball", "toe_tip"))
    thigh_axis = (knee - hip).normalized()
    shin_axis = (ankle - knee).normalized()
    out = Vector((s, 0.0, 0.0))
    group = f"leg_{side}"
    thigh, shin, foot, toes = (f"{name}_{side}" for name in ("thigh", "shin", "foot", "toe"))

    def on_thigh(t, front=0.0, lateral=0.0):
        return hip + thigh_axis * t + FRONT * front + out * lateral

    def on_shin(t, front=0.0, lateral=0.0):
        return knee + shin_axis * t + FRONT * front + out * lateral

    return [
        # Upper thigh: the root mass shared with the pelvis.
        _ellipsoid(hip + Vector((s * (0.014 + 0.008 * f), 0.004 * f, -0.060)), (0.082 * hip_pad, 0.084, 0.108),
                   (thigh, "pelvis"), k=0.04, group=group, root=True),
        _cone(hip, knee, 0.074 * _blend(1.0, 1.04, f), 0.050 * joint, (thigh,), k=0.035, group=group),
        # Quadriceps: vastus lateralis, rectus femoris and the vastus medialis teardrop.
        _ellipsoid(on_thigh(0.210, 0.006, 0.040), (0.038 * swell, 0.150, 0.032 * swell), (thigh,),
                   axis=thigh_axis, up=out, k=0.03, group=group),
        _ellipsoid(on_thigh(0.180, 0.044, 0.004), (0.032 * swell, 0.150, 0.026 * swell), (thigh,),
                   axis=thigh_axis, up=FRONT, k=0.03, group=group),
        _ellipsoid(on_thigh(0.330, 0.026, -0.028), (0.028 * swell, 0.062, 0.024 * swell), (thigh,),
                   axis=thigh_axis, up=(FRONT - out).normalized(), k=0.022, group=group),
        # Adductors on the inner thigh, hamstrings behind.
        _ellipsoid(on_thigh(0.120, 0.000, -0.040), (0.042 * hip_pad, 0.110, 0.032 * swell * hip_pad), (thigh,),
                   axis=thigh_axis, up=-out, k=0.03, group=group),
        _ellipsoid(on_thigh(0.220, -0.044, 0.000), (0.044 * swell, 0.150, 0.030 * swell), (thigh,),
                   axis=thigh_axis, up=BACK, k=0.03, group=group),
        # Knee: joint mass, kneecap and the patellar tendon.
        _ellipsoid(knee + FRONT * 0.010, (0.042 * joint, 0.040, 0.034 * joint), (thigh, shin), axis=shin_axis,
                   up=FRONT, k=0.03, group=group),
        _ellipsoid(knee + FRONT * 0.034 + thigh_axis * 0.006, (0.020, 0.023, 0.009), (thigh, shin),
                   axis=shin_axis, up=FRONT, k=0.014, group=group),
        _ellipsoid(on_shin(0.040, 0.034, 0.0), (0.012, 0.024, 0.008), (shin,), axis=shin_axis, up=FRONT,
                   k=0.010, group=group),
        # Shin: the tibia's front edge, tibialis anterior and both heads of the calf.
        _cone(knee, ankle, 0.044 * joint, 0.029 * joint, (shin,), k=0.03, group=group),
        _ellipsoid(on_shin(0.140, 0.026, 0.014), (0.016, 0.110, 0.012 * swell), (shin,), axis=shin_axis,
                   up=(FRONT + out).normalized(), k=0.016, group=group),
        _ellipsoid(on_shin(0.130, -0.036, -0.016), (0.031 * swell, 0.092, 0.032 * swell), (shin,),
                   axis=shin_axis, up=(BACK - out * 0.4).normalized(), k=0.02, group=group),
        _ellipsoid(on_shin(0.110, -0.032, 0.020), (0.027 * swell, 0.076, 0.028 * swell), (shin,),
                   axis=shin_axis, up=(BACK + out * 0.4).normalized(), k=0.02, group=group),
        # Ankle and foot; the boot covers them but they carry the skin weights of the foot joints.
        _ellipsoid(ankle, (0.032, 0.032, 0.032), (shin, foot), k=0.02, group=group),
        _ellipsoid(ankle + Vector((0.0, 0.026, -0.045)), (0.032, 0.040, 0.036), (foot,), k=0.02, group=group),
        _cone(ankle + Vector((0.0, 0.0, -0.030)), ball, 0.036, 0.038, (foot,), aspect=(0.62, 1.25), k=0.02,
              group=group),
        _cone(ball, toe, 0.035, 0.024, (toes,), aspect=(0.55, 1.3), k=0.012, group=group),
    ]


def body(m, f=0.0):
    """Every mass of the pilot body: `m` is the recipe muscularity, `f` the recipe `female` blend."""
    prims = torso(m, f)
    for s, side in ((1, "l"), (-1, "r")):
        prims += arm(s, side, m, f) + leg(s, side, m, f)
    return prims
