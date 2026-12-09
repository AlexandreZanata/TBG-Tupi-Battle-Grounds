"""Skin painters for the small ground fauna: fur, scales and moist frog skin (ENV12).

Colours are artistic interpretations from living animals of similar size
and habits (no pigment is preserved for these genera): Eomaia as a brown,
pale-bellied shrew-like mammal; Yabeinosaurus as an olive lizard with dark
cross-bands and pale dorsolateral stripes; Callobatrachus as a mottled
olive frog with barred legs and a cream belly; Gobekko as a sand-coloured
desert gecko with broad dark cross-bands, pale tubercles and a banded tail;
Dicrostonyx in its white-grey winter coat with a faint grey dorsal line.
Limbs are told apart from the trunk by their distance to the trunk masses.
"""

import numpy as np

from generators.sculpt import sdf

from . import paint
from .bird_paint import _feather_cells, _rgba
from .paint import mix, smoothstep, srgb
from .tetrapod import body_prims

PALETTES = {
    "Eomaia": {
        "back": srgb(0.33, 0.25, 0.17), "belly": srgb(0.70, 0.62, 0.50), "face": srgb(0.28, 0.21, 0.15),
        "stripe": srgb(0.22, 0.16, 0.11), "ear": srgb(0.52, 0.38, 0.31), "nose": srgb(0.24, 0.14, 0.12),
        "feet": srgb(0.60, 0.47, 0.40), "tail": srgb(0.38, 0.30, 0.24), "iris": srgb(0.03, 0.025, 0.02),
        "claw": srgb(0.20, 0.17, 0.14), "rough": 0.86,
    },
    "Yabeinosaurus": {
        "back": srgb(0.36, 0.33, 0.21), "belly": srgb(0.76, 0.72, 0.57), "face": srgb(0.33, 0.29, 0.19),
        "stripe": srgb(0.62, 0.58, 0.40), "band": srgb(0.17, 0.15, 0.10), "feet": srgb(0.34, 0.31, 0.21),
        "iris": srgb(0.56, 0.40, 0.17), "claw": srgb(0.12, 0.10, 0.08), "rough": 0.52,
    },
    "Callobatrachus": {
        "back": srgb(0.31, 0.34, 0.20), "belly": srgb(0.82, 0.78, 0.64), "face": srgb(0.33, 0.35, 0.21),
        "stripe": srgb(0.55, 0.52, 0.34), "band": srgb(0.13, 0.15, 0.08), "feet": srgb(0.40, 0.40, 0.26),
        "iris": srgb(0.72, 0.56, 0.24), "claw": srgb(0.52, 0.50, 0.36), "rough": 0.32,
    },
    "Gobekko": {
        "back": srgb(0.62, 0.52, 0.36), "belly": srgb(0.86, 0.80, 0.66), "face": srgb(0.60, 0.50, 0.35),
        "stripe": srgb(0.88, 0.80, 0.60), "band": srgb(0.30, 0.22, 0.14), "feet": srgb(0.66, 0.56, 0.42),
        "iris": srgb(0.70, 0.58, 0.36), "claw": srgb(0.24, 0.20, 0.15), "rough": 0.60,
    },
    "Dicrostonyx": {
        "back": srgb(0.74, 0.74, 0.73), "belly": srgb(0.93, 0.93, 0.91), "face": srgb(0.82, 0.82, 0.81),
        "stripe": srgb(0.46, 0.46, 0.47), "ear": srgb(0.70, 0.64, 0.62), "nose": srgb(0.40, 0.30, 0.30),
        "feet": srgb(0.90, 0.89, 0.86), "tail": srgb(0.80, 0.80, 0.79), "iris": srgb(0.02, 0.02, 0.02),
        "claw": srgb(0.62, 0.56, 0.46), "rough": 0.90,
    },
}
FURRED = {"Eomaia", "Dicrostonyx"}
# Pupil shape as (along-head, vertical) weights: round, horizontal (frog) or a vertical slit (gecko).
PUPILS = {"Callobatrachus": (1.0, 2.2), "Gobekko": (3.2, 0.75)}


def _trunk_distance(sp, points):
    trunk = [prim for prim in body_prims(sp) if prim.group == "body"]
    return np.min(np.stack([sdf.distance(prim, points) for prim in trunk]), axis=0)


def _eye(sp):
    m = sp["masses"]
    if m["eyes"]:
        # A bulging eye: the iris is a cap on the outer, upper face of the eyeball.
        (x, y, z), radii = m["eyes"]
        out = np.array((0.80, -0.25, 0.55))
        out /= np.linalg.norm(out)
        return np.array((x, y, z)) + np.array((radii[0], radii[1], radii[2])) * out, radii[2] * 0.80
    center, radii = np.array(m["head"][0]), np.array(m["head"][1])
    return center + np.array((radii[0] * 0.80, -radii[1] * 0.32, radii[2] * 0.42)), radii[2] * 0.26


def body_painter(sp, seed):
    label = sp["label"]
    pal = PALETTES[label]
    m = sp["masses"]
    head_c, head_r = np.array(m["head"][0]), np.array(m["head"][1])
    snout_tip = np.array(sp["midline"]["snout_tip"])
    hip = np.array(sp["midline"]["hip"])
    size = m["torso"][1][2]
    eye_c, eye_r = _eye(sp)
    limb_r = sp["masses"]["front"][0][0]

    def painter(points, normals):
        x, y, z = points.T
        ax = np.abs(x)
        nz = normals[:, 2]
        limb = smoothstep(0.25 * limb_r, 1.1 * limb_r, _trunk_distance(sp, points))
        dorsal = smoothstep(-0.45, 0.35, nz + 0.6 * (z - hip[2]) / size)
        color = mix(pal["belly"], pal["back"], dorsal)
        rel = (points - head_c) / (head_r * 1.3)
        head_w = smoothstep(1.2, 0.8, np.sqrt((rel ** 2).sum(axis=1)))
        color = mix(color, mix(pal["belly"], pal["face"], smoothstep(-0.5, 0.1, nz)), head_w)
        color, rough = _species_pattern(label, pal, sp, seed, points, normals, color, dorsal, limb, size)
        feet = limb * smoothstep(0.4 * size, 0.1 * size, z)
        color = mix(color, pal["feet"], 0.8 * feet)
        # Eye: dark glossy (mammal) or iris with a pupil (lizard round, frog horizontal).
        d = np.sqrt((ax - eye_c[0]) ** 2 + (y - eye_c[1]) ** 2 + (z - eye_c[2]) ** 2)
        iris = smoothstep(eye_r * 1.02, eye_r * 0.88, d)
        color = mix(color, pal["iris"] * 0.55, smoothstep(eye_r * 1.25, eye_r * 1.02, d) * 0.7)
        color = mix(color, pal["iris"], iris)
        if label not in FURRED:
            along, squash = PUPILS.get(label, (1.0, 1.0))
            pupil = smoothstep(eye_r * 0.42, eye_r * 0.32,
                               np.sqrt(((y - eye_c[1]) * along) ** 2 + ((z - eye_c[2]) * squash) ** 2
                                       + (ax - eye_c[0]) ** 2 * 0.2))
            color = mix(color, np.array((0.02, 0.02, 0.02)), pupil * iris)
        glint = smoothstep(eye_r * 0.30, eye_r * 0.12,
                           np.sqrt((ax - eye_c[0] - eye_r * 0.3) ** 2 + (y - eye_c[1] + eye_r * 0.35) ** 2
                                   + (z - eye_c[2] - eye_r * 0.45) ** 2))
        color = mix(color, np.array((0.70, 0.70, 0.70)), 0.5 * glint * iris)
        if label not in FURRED:
            # Lip margin: a dark line where the jaw level meets the side of the head.
            along = np.clip((y - head_c[1]) / (snout_tip[1] - head_c[1]), 0.0, 1.0)
            line_z = head_c[2] - 0.35 * head_r[2] + (snout_tip[2] - head_c[2] + 0.35 * head_r[2]) * along
            lip = smoothstep(0.0007, 0.0002, np.abs(z - line_z)) * smoothstep(0.6, 0.3, np.abs(normals[:, 2]))
            lip *= smoothstep(head_c[1] + 0.4 * head_r[1], head_c[1], y)
            color = mix(color, pal["band"] * 0.6, 0.8 * lip)
        nose = smoothstep(0.32 * m["snout"][2] + 0.0015, 0.0006, np.linalg.norm(points - snout_tip, axis=1))
        if label in FURRED:
            color = mix(color, pal["nose"], nose)
        rough = rough + (0.30 - rough) * iris - (0.3 * nose if label in FURRED else 0.0)
        return _rgba(color, np.ones(len(points))), np.clip(rough, 0.08, 1.0)

    return painter


def _species_pattern(label, pal, sp, seed, points, normals, color, dorsal, limb, size):
    if label in FURRED:
        return _fur(pal, sp, seed, points, normals, color, dorsal, limb, size)
    if label == "Yabeinosaurus":
        return _scales(pal, sp, seed, points, color, dorsal, limb, size)
    if label == "Gobekko":
        return _gecko(pal, sp, seed, points, color, dorsal, limb, size)
    return _frog_skin(pal, sp, seed, points, color, dorsal, limb, size)


def _fur(pal, sp, seed, points, normals, color, dorsal, limb, size):
    x, y, z = points.T
    tail_start = sp["tail"][0][1]
    tail = smoothstep(tail_start - 0.004, tail_start + 0.012, y) * (1.0 - limb)
    # Dark mid-dorsal stripe fading onto the tail; grizzled guard hairs; strands stretched along the body.
    stripe = smoothstep(0.55 * size, 0.15 * size, np.abs(x)) * dorsal * (1.0 - tail)
    color = mix(color, pal["stripe"], 0.45 * stripe)
    strands = paint.fbm3(points * np.array((1.0, 0.18, 1.0)), 1.0 / (0.06 * size), seed + 21)
    ticks = paint.value_noise3(points, 1.0 / (0.025 * size), seed + 23)
    color = color * (0.86 + 0.24 * strands)[:, None]
    color = mix(color, color * 1.45 + 0.05, 0.25 * smoothstep(0.72, 0.9, ticks) * dorsal)
    rings = 0.9 + 0.1 * np.sin(y * (2 * np.pi / 0.0016))
    color = mix(color, pal["tail"] * rings[:, None], 0.85 * tail)
    ears = sp["masses"]["ears"]
    if ears:
        (ex, ey, ez), _ = ears
        ear = smoothstep(0.0040, 0.0022, np.sqrt((np.abs(x) - ex) ** 2 + (y - ey) ** 2 * 0.5 + (z - ez) ** 2))
        inner = ear * smoothstep(0.0, -0.6, normals[:, 1])  # the front face of the ear is pinker
        color = mix(color, pal["ear"], 0.5 * ear + 0.4 * inner)
    rough = pal["rough"] - 0.15 * tail
    return color, np.full(len(points), 1.0) * rough


def _scales(pal, sp, seed, points, color, dorsal, limb, size):
    x, y, z = points.T
    head = smoothstep(sp["midline"]["shoulder"][1] - 0.004, sp["midline"]["shoulder"][1] - 0.016, y)
    # Small granular body scales, larger plates on the head.
    edge, _ = _feather_cells(points, 0.0013, seed + 31)
    edge_head, _ = _feather_cells(points, 0.0024, seed + 37)
    edges = edge + (edge_head - edge) * head
    # Pale dorsolateral stripes from the eye to the tail, dark cross-bands broken by noise.
    stripe = smoothstep(0.30 * size, 0.12 * size, np.abs(np.abs(x) - 0.62 * size)) * dorsal * (1.0 - limb)
    bands_noise = paint.fbm3(points, 1.0 / (0.5 * size), seed + 33)
    bands = smoothstep(0.55, 0.85, np.sin(y * (2 * np.pi / 0.016) + 2.0 * bands_noise) * 0.5 + 0.5)
    tail_or_trunk = smoothstep(sp["midline"]["shoulder"][1], sp["midline"]["shoulder"][1] + 0.01, y)
    color = mix(color, pal["band"], 0.38 * bands * dorsal * tail_or_trunk * (1.0 - 0.5 * limb))
    color = mix(color, pal["stripe"], 0.6 * stripe * tail_or_trunk * (1.0 - bands * 0.6))
    flecks = paint.value_noise3(points, 1.0 / (0.12 * size), seed + 35)
    color = mix(color, pal["stripe"], 0.25 * smoothstep(0.78, 0.92, flecks) * dorsal)
    color = color * (0.80 + 0.20 * edges)[:, None]
    rough = pal["rough"] + 0.12 * (1.0 - edges)
    return color, rough


def _gecko(pal, sp, seed, points, color, dorsal, limb, size):
    """Granular skin with pale raised tubercles, broad dark cross-bands and a ringed tail."""
    x, y, z = points.T
    shoulder = sp["midline"]["shoulder"][1]
    tail_start = sp["tail"][0][1]
    edge, _ = _feather_cells(points, 0.0011, seed + 51)
    tubercles = smoothstep(0.80, 0.88, paint.value_noise3(points, 1.0 / 0.0032, seed + 53)) * dorsal
    noise = paint.fbm3(points, 1.0 / (0.6 * size), seed + 55)
    bands = smoothstep(0.48, 0.74, np.sin(y * (2 * np.pi / 0.024) + 1.4 * noise) * 0.5 + 0.5)
    behind_head = smoothstep(shoulder - 0.004, shoulder + 0.006, y)
    tail = smoothstep(tail_start - 0.004, tail_start + 0.006, y)
    band_weight = (0.62 * dorsal + 0.40 * tail * (1.0 - dorsal)) * behind_head * (1.0 - 0.6 * limb)
    color = mix(color, pal["band"], band_weight * bands)
    # A dark stripe from the nostril through the eye to the ear opening.
    head_c = np.array(sp["masses"]["head"][0])
    eye_line = smoothstep(0.0024, 0.0008, np.abs(z - head_c[2] - 0.0035)) * smoothstep(0.4, 0.8, 1.0 - dorsal + 0.4)
    eye_line *= smoothstep(shoulder - 0.002, shoulder - 0.012, y)
    color = mix(color, pal["band"], 0.45 * eye_line)
    color = mix(color, pal["stripe"], 0.55 * tubercles * (1.0 - 0.5 * bands))
    color = color * (0.82 + 0.18 * edge)[:, None]
    rough = pal["rough"] + 0.12 * (1.0 - edge) - 0.08 * tubercles
    return color, rough


def _frog_skin(pal, sp, seed, points, color, dorsal, limb, size):
    x, y, z = points.T
    blotch = paint.fbm3(points, 1.0 / (0.55 * size), seed + 41)
    spots = smoothstep(0.58, 0.68, blotch) * dorsal
    color = mix(color, pal["band"], 0.75 * spots * (1.0 - limb))
    # Dorsolateral folds: pale ridges from behind the eye to the hips.
    fold = smoothstep(0.20 * size, 0.06 * size, np.abs(np.abs(x) - 0.55 * size - 0.12 * size * (y > 0)))
    fold *= dorsal * (1.0 - limb) * smoothstep(-0.026, -0.018, y) * smoothstep(0.036, 0.024, y)
    color = mix(color, pal["stripe"], 0.6 * fold)
    # Cross-bars on the legs, measured along the limb with the distance to the mid-line.
    along = np.sqrt(x ** 2 + y ** 2 + z ** 2)
    bars = smoothstep(0.45, 0.75, np.sin(along * (2 * np.pi / 0.0075) + 1.2 * blotch) * 0.5 + 0.5)
    color = mix(color, pal["band"], 0.7 * bars * limb * dorsal)
    granules = paint.value_noise3(points, 1.0 / (0.06 * size), seed + 43)
    color = color * (0.90 + 0.16 * granules)[:, None]
    throat = smoothstep(-0.2, -0.7, (z - sp["masses"]["head"][0][2]) / size) * smoothstep(0.0, -0.03, y)
    color = mix(color, pal["belly"] * 0.92, 0.3 * throat)
    rough = pal["rough"] + 0.15 * (1.0 - dorsal) + 0.1 * granules
    return color, rough


def digit_painter(sp):
    pal = PALETTES[sp["label"]]

    def painter(u, v):
        claw = smoothstep(0.70, 0.80, v) if sp["label"] != "Callobatrachus" else smoothstep(0.85, 0.95, v) * 0.5
        color = mix(pal["feet"] * (0.9 + 0.1 * np.sin(v * 30.0))[..., None], pal["claw"], claw)
        rough = pal["rough"] - 0.25 * claw
        return _rgba(color, np.ones(u.shape)), np.full(u.shape, 1.0) * rough

    return painter


def layout():
    rect = paint.Rect
    return {"body": rect(0.0, 0.0, 1.0, 0.90), "digit": rect(0.0, 0.90, 0.25, 1.0)}


def painters(sp, seed):
    return {"body": ("projected", body_painter(sp, seed)), "digit": ("planar", digit_painter(sp))}
