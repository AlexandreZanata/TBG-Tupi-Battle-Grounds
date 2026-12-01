"""Rigid bony armor shells for the Ankylosaurus Tank Mount (ART-003-I01).

Every spike, horn, osteoderm keel and blunt foot claw is a closed, outward-wound
manifold rigid to a single joint, keeping sharp living-fortress geometry crisp
without wasting OpenVDB voxel resolution:
- Four iconic triangular skull horns (2 swept squamosal brow horns + 2 jugal cheek horns)
- Sweeping heavy shoulder spikes (`spine_02`) & broad pelvic flank spikes (`pelvis`)
  flaring out to ~1.24 m total width while leaving the rider's stirrup channel 100% clear!
- Twin dorsal keel osteoderm rows framing the Tupi war saddle cradle
- Armored lateral tail keels & dramatic lateral spikes along the muscular tail shaft
- Heavy broad blunt claws on all four elephantine feet
"""

from math import cos, radians, sin, tau

from mathutils import Vector

from generators.theropod_sr.keratin import Shells

from .skeleton import LIMBS


def _ring(center, u_vec, v_vec, ru, rv, sides=6):
    return [
        center + u_vec * (cos(tau * k / sides) * ru) + v_vec * (sin(tau * k / sides) * rv)
        for k in range(sides)
    ]


def _spike(shells, base, mid, tip, r_base, bone, tag="spike", sides=6, flatten=0.62, segments=4):
    """Smoothly curved, slightly flattened armored osteoderm spike anchored inside the hide."""
    p0, p1, p2 = Vector(base), Vector(mid), Vector(tip)
    rings = []
    for step in range(segments):
        t = step / segments
        u = 1.0 - t
        center = (u * u) * p0 + (2.0 * u * t) * p1 + (t * t) * p2
        tangent = (2.0 * u * (p1 - p0) + 2.0 * t * (p2 - p1)).normalized()
        ref = Vector((0.0, 0.0, 1.0)) if abs(tangent.z) < 0.85 else Vector((0.0, -1.0, 0.0))
        side_v = tangent.cross(ref).normalized()
        up_v = side_v.cross(tangent).normalized()
        r = r_base * ((1.0 - t) ** 0.88)
        rings.append(_ring(center, side_v, up_v, max(0.003, r), max(0.0025, r * flatten), sides=sides))
    shells.add(rings, p2, bone, tag)


def _osteoderm_keel(shells, center, rx, ry, rz, bone, tag="plate"):
    """Sculpted low pyramidal/keeled dorsal armor scute (classic Ankylosaurus back plate!)."""
    cx, cy, cz = center
    c0 = Vector((cx, cy, cz - rz * 0.25))
    c1 = Vector((cx, cy, cz + rz * 0.35))
    apex = Vector((cx, cy + ry * 0.14, cz + rz))
    u = Vector((1.0, 0.0, 0.0))
    v = Vector((0.0, 1.0, 0.0))
    rings = [
        _ring(c0, u, v, rx, ry, sides=6),
        _ring(c1, u, v, rx * 0.68, ry * 0.72, sides=6),
    ]
    shells.add(rings, apex, bone, tag)


def _skull_horns(shells):
    """Signature 4-horned Ankylosaurus triangular armored head."""
    for sign in (1, -1):
        # Swept-back upper squamosal brow horns
        _spike(
            shells,
            (sign * 0.088, -0.565, 0.455),
            (sign * 0.140, -0.515, 0.490),
            (sign * 0.175, -0.455, 0.512),
            r_base=0.032,
            bone="head",
            tag="horn",
            sides=6,
            flatten=0.72,
            segments=4,
        )
        # Lower cheek jugal horns sweeping outward & slightly back
        _spike(
            shells,
            (sign * 0.092, -0.565, 0.365),
            (sign * 0.138, -0.535, 0.350),
            (sign * 0.168, -0.495, 0.335),
            r_base=0.025,
            bone="head",
            tag="horn",
            sides=6,
            flatten=0.72,
            segments=3,
        )


def _lateral_flank_spikes(shells):
    """Iconic sweeping armored shoulder, pelvic & tail-edge spikes (clear of rider stirrups!)."""
    for sign in (1, -1):
        # 1. Cervical neck-ring spikes
        _spike(
            shells,
            (sign * 0.110, -0.415, 0.510),
            (sign * 0.168, -0.405, 0.532),
            (sign * 0.210, -0.382, 0.548),
            r_base=0.028,
            bone="neck",
            tag="spike",
            sides=6,
            flatten=0.62,
        )
        # 2. HUGE forward shoulder ram-spike (`spine_02`, ahead of rider knees!)
        _spike(
            shells,
            (sign * 0.158, -0.325, 0.482),
            (sign * 0.248, -0.340, 0.504),
            (sign * 0.318, -0.315, 0.520),
            r_base=0.054,
            bone="spine_02",
            tag="spike",
            sides=6,
            flatten=0.62,
        )
        # 3. Rear shoulder flank spike (`spine_02`, framing front of rider leg bay!)
        _spike(
            shells,
            (sign * 0.165, -0.205, 0.492),
            (sign * 0.245, -0.195, 0.514),
            (sign * 0.298, -0.165, 0.526),
            r_base=0.048,
            bone="spine_02",
            tag="spike",
            sides=6,
            flatten=0.62,
        )
        # 4. Forward hip flank spike (`pelvis`, framing back of rider leg bay!)
        _spike(
            shells,
            (sign * 0.172, 0.165, 0.492),
            (sign * 0.258, 0.185, 0.514),
            (sign * 0.320, 0.220, 0.528),
            r_base=0.054,
            bone="pelvis",
            tag="spike",
            sides=6,
            flatten=0.62,
        )
        # 5. Broad sweeping rear hip spike (`pelvis`)
        _spike(
            shells,
            (sign * 0.178, 0.305, 0.478),
            (sign * 0.258, 0.345, 0.495),
            (sign * 0.310, 0.390, 0.502),
            r_base=0.050,
            bone="pelvis",
            tag="spike",
            sides=6,
            flatten=0.62,
        )
        # 6. Armored tail-shaft side blades leading cleanly to the massive war club!
        _spike(
            shells,
            (sign * 0.100, 0.495, 0.412),
            (sign * 0.168, 0.540, 0.418),
            (sign * 0.212, 0.590, 0.420),
            r_base=0.038,
            bone="tail_01",
            tag="spike",
            sides=6,
            flatten=0.52,
            segments=3,
        )
        _spike(
            shells,
            (sign * 0.068, 0.715, 0.362),
            (sign * 0.125, 0.760, 0.364),
            (sign * 0.162, 0.805, 0.366),
            r_base=0.030,
            bone="tail_02",
            tag="spike",
            sides=6,
            flatten=0.52,
            segments=3,
        )


def _dorsal_osteoderms(shells):
    """Rows of bold sculpted dorsal armor scutes framing the saddle fore and aft."""
    for sign in (1, -1):
        _osteoderm_keel(shells, (sign * 0.072, -0.31, 0.610), 0.048, 0.062, 0.052, "spine_02")
        _osteoderm_keel(shells, (sign * 0.145, -0.25, 0.572), 0.042, 0.056, 0.046, "spine_02")
        _osteoderm_keel(shells, (sign * 0.075, 0.21, 0.625), 0.052, 0.066, 0.054, "pelvis")
        _osteoderm_keel(shells, (sign * 0.155, 0.24, 0.585), 0.046, 0.060, 0.048, "pelvis")
        _osteoderm_keel(shells, (sign * 0.068, 0.34, 0.598), 0.044, 0.056, 0.046, "pelvis")
        _osteoderm_keel(shells, (sign * 0.048, 0.50, 0.488), 0.036, 0.046, 0.038, "tail_01")
    _osteoderm_keel(shells, (0.0, -0.40, 0.556), 0.042, 0.048, 0.040, "neck")
    _osteoderm_keel(shells, (0.0, 0.29, 0.638), 0.048, 0.062, 0.050, "pelvis")
    _osteoderm_keel(shells, (0.0, 0.42, 0.585), 0.040, 0.052, 0.042, "tail_01")


def _foot_claws(shells):
    """Three broad visible blunt elephantine hoof-claws on the leading rim of each foot."""
    for sign, side in ((1, "l"), (-1, "r")):
        for limb in ("hind", "fore"):
            toe_bone = f"toe_{side}" if limb == "hind" else f"finger_{side}"
            tx, ty, tz = LIMBS[limb]["toe_tip"]
            tx *= sign
            for offset_x, offset_y, radius in ((-0.044, 0.012, 0.022), (0.0, -0.006, 0.026), (0.044, 0.012, 0.022)):
                base = Vector((tx + offset_x, ty + offset_y - 0.008, tz + 0.016))
                mid = base + Vector((offset_x * 0.20, -0.028, -0.004))
                tip = base + Vector((offset_x * 0.30, -0.052, -0.014))
                _spike(shells, base, mid, tip, r_base=radius, bone=toe_bone, tag="claw",
                       sides=5, flatten=0.68, segments=2)


def build():
    """Return all rigid bony armor shells (skull horns, flank spikes, dorsal plates, claws)."""
    shells = Shells()
    _skull_horns(shells)
    _lateral_flank_spikes(shells)
    _dorsal_osteoderms(shells)
    _foot_claws(shells)
    return shells
