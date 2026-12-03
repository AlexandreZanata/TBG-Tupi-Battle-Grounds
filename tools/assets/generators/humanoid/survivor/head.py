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
    # Slight asymmetry in nasion and lower lip keeps the neutral individual at rest.
    x = (
        (x + 0.010 * nose * f + 0.009 * np.sin(h * 4) * jaw * f)
        * 0.094
        * anatomy["face_width"]
        * jaw_width
    )
    return np.stack((x, y, z), axis=1)


def face_uv(point):
    x, y, z = point
    return (0.5 + atan2(x, 0.004 - y) / tau, max(0.0, min(1.0, (z - 1.50) / 0.255)))


def globe(patch, anatomy, side):
    center = np.array([side * 0.30775, 7.28415, 1.24535])
    # Corneal pole, limbus and sclera are independent of both lids.
    rings = []
    segments = 22
    for angle in (0.08, 0.25, 0.405, 0.44, 0.70, 1.18, 1.65, 2.37, 3.03):
        t = np.arange(segments) * tau / segments
        r = 0.141 * sin(angle)
        anterior = 0.147 * cos(angle) + 0.004 * max(0, 1 - angle / 0.48) ** 2
        coords = center + np.column_stack(
            (r * np.cos(t), r * np.sin(t), np.full(segments, anterior))
        )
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
        fitted = fit(points, anatomy)
        ids = [patch.point(p, "head") for p in fitted]
        for poly, region in zip(faces, source["regions"]):
            vertices = [ids[i] for i in poly]
            coords = [face_uv(fitted[i]) for i in poly]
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
            patch.expressions[name] = fit(points + movement, anatomy) - fitted
        patch.skull = BVHTree.FromPolygons([Vector(p) for p in fitted], faces.tolist())
    for sign in (-1, 1):
        globe(patch, anatomy, sign)
