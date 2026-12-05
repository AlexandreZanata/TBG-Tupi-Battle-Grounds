"""Fit the CC0 head loops, ocular globes and facial action units to the published survivor rig."""

from math import atan2, cos, pi, sin, tau
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

SOURCE = (
    Path(__file__).resolve().parents[5] / "asset_source/characters/anatomical-head.npz"
)
EXPRESSIONS = {
    "Relaxed": {"slit": 0.10, "mouth-corner-puller": 0.09},
    "Alert": {"opened-up": 0.32, "up": 0.30},
    "Focused": {"down": 0.42, "slit": 0.22, "mouth-compression": 0.16},
    "SmileSubtle": {"mouth-corner-puller": 0.58, "slit": 0.12},
    "Pain": {
        "nose-left-elevation": 0.50,
        "nose-right-elevation": 0.45,
        "slit": 0.76,
        "mouth-depression": 0.42,
    },
    "Effort": {"down": 0.48, "slit": 0.33, "mouth-compression": 0.58},
    "BlinkLeft": {"eye-left-closure": 1.0},
    "BlinkRight": {"eye-right-closure": 1.0},
    "JawOpen": {"mouth-open": 0.85},
}


# The bake_face relief and every facial pigment are authored on this head; UVs follow its topology.
CANONICAL = {"muscularity": 0.56, "jaw_width": 1.035, "nose_length": 1.03, "face_width": 1.0}
# Resting tone baked into each neutral face from the facial action units: (unit, weight per unit of
# `brow_set` or `mouth_set`). Negative `brow_set` knits the brows, positive raises them.
BROW_SET = {-1: (("down", 0.42), ("slit", 0.16)), 1: (("up", 0.36), ("opened-up", 0.10))}
MOUTH_SET = {-1: (("mouth-depression", 0.34), ("mouth-compression", 0.22)), 1: (("mouth-corner-puller", 0.30),)}


def _gauss(x, h, cx, ch, dx, dh):
    return np.exp(-(((np.abs(x) - cx) / dx) ** 2) - ((h - ch) / dh) ** 2)


def _female(x, h, f, amount):
    """Female facial structure in source units: (x scale, forward offset in meters, z offset in meters)."""
    brow = _gauss(x, h, 0.29, 7.49, 0.30, 0.17)
    forehead = _gauss(x, h, 0.0, 7.85, 0.55, 0.25)
    nose = np.exp(-((x / 0.22) ** 2) - ((h - 6.95) / 0.30) ** 2)
    cheek = _gauss(x, h, 0.47, 7.02, 0.26, 0.26)
    lips = np.exp(-((x / 0.30) ** 2) - ((h - 6.60) / 0.13) ** 2)
    chin = np.exp(-((x / 0.30) ** 2) - ((h - 6.30) / 0.16) ** 2)
    gonion = _gauss(x, h, 0.50, 6.40, 0.18, 0.25)
    buccal = _gauss(x, h, 0.50, 6.75, 0.20, 0.20)
    neck = np.clip((6.35 - h) / 0.30, 0, 1)
    # Smaller ears that sit closer to the head: only the part standing off the skull folds in.
    ear = np.exp(-(((h - 7.30) / 0.42) ** 2)) * np.clip((np.abs(x) - 0.74) / 0.04, 0, 1)
    ears = 1 - 0.25 * amount * ear * np.maximum(np.abs(x) - 0.76, 0) / np.maximum(np.abs(x), 0.5)
    # A smaller, narrower nose and chin, a less flared jaw angle and a slimmer neck; fuller cheeks and
    # lips; a softer brow.
    scale = (1 - amount * (0.10 * nose + 0.06 * chin + 0.05 * gonion + 0.04 * neck - 0.04 * buccal)) * ears
    forward = amount * (-0.0042 * brow + 0.0018 * forehead - 0.0030 * nose + 0.0024 * cheek + 0.0016 * lips
                        - 0.0026 * chin) * f
    # The lips are a little taller around the mouth line, the brow sits a little higher over the eyes and
    # the shorter female chin rises toward the mouth.
    chin_rise = np.exp(-(((h - 6.30) / 0.20) ** 2)) * f
    rise = amount * (0.0012 * np.tanh((h - 6.60) / 0.06) * lips + 0.0010 * brow + 0.0030 * chin_rise)
    return scale, forward, rise


def _weathering(x, h, f, amount):
    """Age: hollower cheeks, a heavier jaw line and a slightly lower brow, in meters."""
    cheek = _gauss(x, h, 0.42, 6.92, 0.18, 0.20)
    jowl = _gauss(x, h, 0.42, 6.36, 0.16, 0.16)
    brow = _gauss(x, h, 0.36, 7.47, 0.22, 0.12)
    scale = 1 + 0.035 * amount * jowl
    forward = -0.0022 * amount * cheek * f
    rise = -0.0016 * amount * (brow + jowl)
    return scale, forward, rise


def rest_movement(source, anatomy):
    """The neutral's baked resting tone: brow tension, mouth set and one brow riding higher."""
    movement = np.zeros_like(source["points"])
    for key, table in (("brow_set", BROW_SET), ("mouth_set", MOUTH_SET)):
        value = anatomy.get(key, 0.0)
        for name, weight in table.get(int(np.sign(value)), ()):
            movement = movement + unit(source, name) * weight * abs(value)
    # Real faces are never mirror images: positive `asymmetry` lifts the left brow, negative the right,
    # and the other eye narrows a little.
    value = anatomy.get("asymmetry", 0.0)
    side, other = ("left", "right") if value >= 0 else ("right", "left")
    movement = movement + (source[f"eyebrows-{side}-up"] * 0.30 + source[f"eye-{other}-slit"] * 0.10) * abs(value)
    # The female eye sits a little more open under a finer lid.
    return movement + unit(source, "opened-up") * 0.22 * anatomy.get("female", 0.0)


def fit(points, anatomy):
    x, h, depth = points.T
    # IPD and chin-to-crown distance anchor the head to the old eye line and the existing headwear.
    z = 1.656 + (h - 7.28415) * np.where(h < 7.28415, 0.098, 0.0785)
    jaw = np.exp(-(((h - 6.4) / 0.45) ** 2))
    jaw_width = 1 + (anatomy["jaw_width"] - 1) * jaw
    nose = np.exp(-((x / 0.20) ** 2) - ((h - 6.97) / 0.35) ** 2)
    f = np.clip((depth - 0.7) * 1.4, 0, 1)
    y = (0.37 - depth) * 0.091 - (anatomy["nose_length"] - 1) * 0.047 * nose * f
    # Match the established occipital shell where the helmet, braid and collar contact the rig.
    low = np.clip((z - 1.543) / 0.049, 0, 1)
    crown = np.clip((1.756 - z) / 0.037, 0, 1)
    y += (
        0.035
        * np.clip(y / 0.047, 0, 1) ** 2
        * low**2
        * (3 - 2 * low)
        * crown**2
        * (3 - 2 * crown)
    )
    structure = (anatomy["muscularity"] - 0.42) * 3.0
    brow = np.exp(-(((abs(x) - 0.29) / 0.27) ** 2) - ((h - 7.49) / 0.17) ** 2)
    cheek = np.exp(-(((abs(x) - 0.48) / 0.30) ** 2) - ((h - 7.06) / 0.30) ** 2)
    y -= 0.008 * structure * brow * f + 0.0028 * (1 - structure) * cheek * f
    y -= 0.007 * structure * np.exp(-((x / 0.29) ** 2) - ((h - 6.26) / 0.18) ** 2) * f
    female_scale, female_forward, female_rise = _female(x, h, f, anatomy.get("female", 0.0))
    age = np.clip((anatomy.get("age", 0.35) - 0.4) / 0.6, 0, 1)
    age_scale, age_forward, age_rise = _weathering(x, h, f, age)
    y -= female_forward + age_forward
    z = z + female_rise + age_rise
    # The body variation narrows the whole head with the shoulders (`Warp.width`); a skull keeps its
    # breadth whatever the shoulders do, so the face undoes it above the neck seam.
    # The jaw keeps 40% of the variation's breadth: a broad frame carries a broader jaw, and a narrow one a
    # finer jaw, without the full shoulder ratio that would make a V-shaped face. The neck seam keeps it
    # all, so the head meets the sculpted neck without a step.
    seam = np.clip((h - 5.85) / 0.40, 0, 1)
    ramp = np.clip((h - 6.1) / 0.7, 0, 1)
    skull = seam**2 * (3 - 2 * seam) * (0.6 + 0.4 * ramp**2 * (3 - 2 * ramp))
    breadth = 1 + (1 / anatomy.get("shoulder_scale", 1.0) - 1) * skull
    # Slight asymmetry in nasion and lower lip keeps the neutral individual at rest.
    x = (
        (x + 0.010 * nose * f + 0.009 * np.sin(h * 4) * jaw * f)
        * 0.094
        * anatomy["face_width"]
        * jaw_width
        * female_scale
        * age_scale
        * breadth
    )
    return np.stack((x, y, z), axis=1)


def lid_margins():
    """Each eye's lid margin on the canonical face as (u, v, upper) rows ordered around the eye.

    The margin is the ring of eyelid vertices that rests on the globe, where the lashes grow.
    """
    with np.load(SOURCE.with_name("anatomical-head-runtime.npz")) as source:
        points, faces, regions = source["points"], source["faces"], source["regions"]
    lids = np.unique(faces[regions == 3])
    canonical = fit(points, CANONICAL)
    margins = []
    for side in (-1, 1):
        center = np.array([side * 0.30775, 7.28415, 1.24535])
        near = [i for i in lids if np.linalg.norm(points[i] - center) < 0.146 and points[i, 2] > center[2]]
        near.sort(key=lambda i: atan2(points[i, 1] - center[1], points[i, 0] - center[0]))
        margins.append(np.array([(*face_uv(canonical[i]), float(points[i, 1] > center[1])) for i in near]))
    return margins


def face_uv(point):
    x, y, z = point
    return (0.5 + atan2(x, 0.004 - y) / tau, max(0.0, min(1.0, (z - 1.50) / 0.255)))


GLOBE_ANGLES = (0.08, 0.25, 0.405, 0.44, 0.70, 1.18, 1.65, 2.37, 3.03)
GLOBE_SEGMENTS = 22


def globe_coords(side):
    """Source-space rings of one eye's globe, corneal pole first (the Living Identity targets refit them)."""
    center = np.array([side * 0.30775, 7.28415, 1.24535])
    rings = []
    for angle in GLOBE_ANGLES:
        t = np.arange(GLOBE_SEGMENTS) * tau / GLOBE_SEGMENTS
        r = 0.141 * sin(angle)
        anterior = 0.147 * cos(angle) + 0.004 * max(0, 1 - angle / 0.48) ** 2
        rings.append(center + np.column_stack(
            (r * np.cos(t), r * np.sin(t), np.full(GLOBE_SEGMENTS, anterior))
        ))
    return rings


def globe(patch, anatomy, side):
    # Corneal pole, limbus and sclera are independent of both lids.
    rings = []
    segments = GLOBE_SEGMENTS
    for coords in globe_coords(side):
        rings.append([patch.point(point, "head") for point in fit(coords, anatomy)])
    for j, (a, b) in enumerate(zip(rings, rings[1:])):
        for i in range(segments):
            k = (i + 1) % segments
            ids = [a[i], b[i], b[k], a[k]]
            if j < 3:

                def iris_uv(layer, step):
                    radius = (0.09, 0.28, 0.46, 0.49)[layer]
                    return (
                        0.5 + radius * cos(tau * step / segments),
                        0.5 + radius * sin(tau * step / segments),
                    )

                uv = [
                    iris_uv(j, i),
                    iris_uv(j + 1, i),
                    iris_uv(j + 1, k),
                    iris_uv(j, k),
                ]
                patch.polygon(ids, "iris", uv)
            else:
                patch.polygon(
                    ids,
                    "eye",
                    [
                        (i / segments, j / 10),
                        (i / segments, (j + 1) / 10),
                        ((i + 1) / segments, (j + 1) / 10),
                        ((i + 1) / segments, j / 10),
                    ],
                )
    patch.polygon(
        rings[0],
        "iris",
        [
            (0.5 + 0.09 * cos(tau * i / segments), 0.5 + 0.09 * sin(tau * i / segments))
            for i in range(segments)
        ],
    )
    patch.cap(rings[-1], "eye", True)


def unit(source, name):
    if name in ("slit", "opened-up", "up", "down"):
        part = "eyebrows" if name in ("up", "down") else "eye"
        return source[f"{part}-left-{name}"] + source[f"{part}-right-{name}"]
    return source[name]


def build(patch, anatomy, master=False):
    path = SOURCE if master else SOURCE.with_name("anatomical-head-runtime.npz")
    with np.load(path) as source:
        points, faces = source["points"], source["faces"]
        rest = rest_movement(source, anatomy)
        fitted = fit(points + rest, anatomy)
        # Pigments and the baked relief stay on their facial features however the face is shaped.
        canonical = fit(points, CANONICAL)
        ids = [patch.point(p, "head") for p in fitted]
        for poly, region in zip(faces, source["regions"]):
            vertices = [ids[i] for i in poly]
            coords = [face_uv(canonical[i]) for i in poly]
            if max(u for u, v in coords) - min(u for u, v in coords) > 0.5:
                # The seam lies under the occipital hair. Clamp the sliver inside its atlas island.
                high = sum(u for u, v in coords) > len(poly) / 2
                coords = [
                    (1 if high and u < 0.5 else 0 if not high and u > 0.5 else u, v)
                    for u, v in coords
                ]
            tile = ("face", "vermilion", "oral_cavity", "face")[region]
            if region == 1:
                coords = [
                    (
                        max(0, min(1, 0.5 + points[i, 0] * 1.7)),
                        max(0, min(1, (points[i, 1] - 6.48) / 0.26)),
                    )
                    for i in poly
                ]
            patch.polygon(vertices, tile, coords)
        patch.expressions = {}
        for name, components in EXPRESSIONS.items():
            movement = sum(
                unit(source, key) * weight for key, weight in components.items()
            )
            patch.expressions[name] = fit(points + rest + movement, anatomy) - fitted
        patch.skull = BVHTree.FromPolygons([Vector(p) for p in fitted], faces.tolist())
        # Facial hair grows from this surface (survivor.beard).
        patch.face = {"ids": ids, "fitted": fitted, "canonical": canonical, "faces": faces,
                      "regions": source["regions"]}
    for sign in (-1, 1):
        globe(patch, anatomy, sign)
