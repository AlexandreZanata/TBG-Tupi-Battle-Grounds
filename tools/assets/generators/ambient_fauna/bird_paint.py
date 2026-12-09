"""Plumage painters for the ambient birds: sculpted body, feather cards, coverts, legs (ENV11).

Colours are artistic interpretations. Confuciusornis follows the dark,
spotted pattern reported from melanosome studies (dark body plumage, pale
spots on the wing coverts, a small crest); Ichthyornis and Eoenantiornis
borrow countershaded seabird and cryptic woodland patterns from living birds
of similar ecology; Argentavis takes the dark plumage, bare pale head and neck
and white ruff of the condors. Feathers are drawn with a rachis, barbs, fringe and tip,
and their outline is the alpha mask of the card.
"""

import numpy as np
from mathutils import Vector

from . import paint
from .paint import mix, smoothstep, srgb

PALETTES = {
    "Confuciusornis": {
        "back": srgb(0.25, 0.215, 0.19), "belly": srgb(0.56, 0.52, 0.47), "head": srgb(0.17, 0.155, 0.145),
        "throat": srgb(0.52, 0.49, 0.45), "cheek": srgb(0.40, 0.37, 0.34), "eye_ring": srgb(0.60, 0.58, 0.54),
        "iris": srgb(0.20, 0.11, 0.06), "beak": srgb(0.22, 0.21, 0.21), "beak_tip": srgb(0.36, 0.34, 0.32),
        "teeth": None, "leg": srgb(0.30, 0.27, 0.25), "claw": srgb(0.10, 0.09, 0.09),
        "prim": (srgb(0.17, 0.15, 0.14), srgb(0.11, 0.10, 0.10)), "sec": (srgb(0.24, 0.20, 0.17), srgb(0.15, 0.13, 0.12)),
        "fringe": srgb(0.42, 0.38, 0.33), "covert": srgb(0.23, 0.20, 0.18), "spots": srgb(0.80, 0.76, 0.66),
        "tail": (srgb(0.20, 0.18, 0.16), srgb(0.12, 0.11, 0.10)), "streamer": (srgb(0.14, 0.13, 0.12), srgb(0.09, 0.08, 0.08)),
        "under": srgb(0.46, 0.43, 0.40), "bars": 0.0, "streaks": 0.25, "cap": 0.0,
    },
    "Ichthyornis": {
        "back": srgb(0.60, 0.63, 0.66), "belly": srgb(0.90, 0.90, 0.88), "head": srgb(0.88, 0.88, 0.86),
        "throat": srgb(0.92, 0.92, 0.90), "cheek": srgb(0.86, 0.86, 0.84), "eye_ring": srgb(0.20, 0.21, 0.23),
        "iris": srgb(0.10, 0.08, 0.07), "beak": srgb(0.70, 0.58, 0.34), "beak_tip": srgb(0.20, 0.18, 0.16),
        "teeth": srgb(0.86, 0.82, 0.70), "leg": srgb(0.52, 0.42, 0.32), "claw": srgb(0.14, 0.12, 0.11),
        "prim": (srgb(0.55, 0.58, 0.61), srgb(0.13, 0.13, 0.15)), "sec": (srgb(0.62, 0.65, 0.68), srgb(0.80, 0.81, 0.82)),
        "fringe": srgb(0.85, 0.86, 0.87), "covert": srgb(0.60, 0.63, 0.66), "spots": None,
        "tail": (srgb(0.84, 0.85, 0.86), srgb(0.72, 0.74, 0.76)), "streamer": None,
        "under": srgb(0.88, 0.88, 0.87), "bars": 0.0, "streaks": 0.0, "cap": 0.85,
    },
    "Eoenantiornis": {
        "back": srgb(0.42, 0.30, 0.20), "belly": srgb(0.78, 0.68, 0.52), "head": srgb(0.38, 0.28, 0.20),
        "throat": srgb(0.82, 0.74, 0.60), "cheek": srgb(0.55, 0.43, 0.31), "eye_ring": srgb(0.80, 0.72, 0.58),
        "iris": srgb(0.16, 0.09, 0.05), "beak": srgb(0.30, 0.26, 0.22), "beak_tip": srgb(0.20, 0.18, 0.16),
        "teeth": srgb(0.80, 0.76, 0.66), "leg": srgb(0.46, 0.39, 0.32), "claw": srgb(0.14, 0.12, 0.10),
        "prim": (srgb(0.26, 0.19, 0.14), srgb(0.18, 0.13, 0.10)), "sec": (srgb(0.32, 0.23, 0.16), srgb(0.22, 0.16, 0.12)),
        "fringe": srgb(0.66, 0.52, 0.36), "covert": srgb(0.54, 0.34, 0.20), "spots": None,
        "tail": (srgb(0.36, 0.26, 0.18), srgb(0.22, 0.16, 0.12)), "streamer": None,
        "under": srgb(0.70, 0.62, 0.50), "bars": 0.55, "streaks": 0.55, "cap": 0.0,
    },
    "Argentavis": {
        "back": srgb(0.10, 0.088, 0.078), "belly": srgb(0.14, 0.12, 0.105), "head": srgb(0.66, 0.58, 0.52),
        "throat": srgb(0.60, 0.52, 0.47), "cheek": srgb(0.62, 0.54, 0.49), "eye_ring": srgb(0.42, 0.30, 0.26),
        "iris": srgb(0.42, 0.24, 0.10), "beak": srgb(0.66, 0.62, 0.52), "beak_tip": srgb(0.30, 0.27, 0.22),
        "teeth": None, "leg": srgb(0.46, 0.42, 0.38), "claw": srgb(0.14, 0.12, 0.11),
        "prim": (srgb(0.085, 0.080, 0.075), srgb(0.050, 0.048, 0.046)),
        "sec": (srgb(0.13, 0.12, 0.11), srgb(0.10, 0.095, 0.09)),
        "fringe": srgb(0.26, 0.24, 0.22), "covert": srgb(0.12, 0.105, 0.095), "spots": None,
        "tail": (srgb(0.10, 0.09, 0.085), srgb(0.06, 0.058, 0.055)), "streamer": None,
        "under": srgb(0.30, 0.29, 0.27), "bars": 0.0, "streaks": 0.15, "cap": 0.0, "ruff": srgb(0.88, 0.86, 0.80),
    },
}


def _rgba(color, alpha):
    return np.concatenate((np.clip(color, 0.0, 1.0), alpha[..., None]), axis=-1)


# ---------------------------------------------------------------- body


def _feather_cells(points, cell, seed):
    """Elongated Voronoi cells: (edge in [0,1], position from front 0 to tip 1)."""
    stretch = np.array((1.0, 0.55, 1.0))
    q = points / (cell * stretch)
    base = np.floor(q).astype(np.int64)
    best = np.full(len(q), np.inf)
    second = np.full(len(q), np.inf)
    along = np.zeros(len(q))
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dz in (-1, 0, 1):
                corner = base + np.array((dx, dy, dz))
                jitter = np.stack([paint._hash(corner[:, 0], corner[:, 1], corner[:, 2], seed + k) for k in range(3)],
                                  axis=-1)
                feature = corner + 0.15 + 0.7 * jitter
                delta = q - feature
                distance = np.sqrt((delta ** 2).sum(axis=1))
                closer = distance < best
                second = np.where(closer, best, np.minimum(second, distance))
                along = np.where(closer, delta[:, 1], along)
                best = np.where(closer, distance, best)
    edge = smoothstep(0.0, 0.18, second - best)
    return edge, np.clip(along + 0.5, 0.0, 1.0)


def body_painter(sp, seed):
    pal = PALETTES[sp["label"]]
    m = sp["masses"]
    head_c = np.array(m["head"][0])
    hr = np.array(m["head"][1])
    eye_c = head_c + np.array((hr[0] * 0.80, -hr[1] * 0.30, hr[2] * 0.20))
    eye_r = hr[2] * 0.30
    beak_base = np.array(m["beak_base"])
    beak_tip = np.array(sp["midline"]["beak_tip"])
    torso_c = np.array(m["torso"][0])
    size = m["torso"][1][2]

    def painter(points, normals):
        x, y, z = points.T
        ax = np.abs(x)
        nz = normals[:, 2]
        dorsal = smoothstep(-0.35, 0.45, nz + 0.35 * (z - torso_c[2]) / size)
        color = mix(pal["belly"], pal["back"], dorsal)
        # Head and throat.
        rel = (points - head_c) / (hr * 1.35)
        head_w = smoothstep(1.25, 0.85, np.sqrt((rel ** 2).sum(axis=1)))
        head_color = mix(pal["throat"], pal["head"], smoothstep(-0.55, 0.15, nz))
        cheek = smoothstep(0.55, 0.95, np.abs(normals[:, 0])) * smoothstep(0.4, -0.2, nz + 0.3)
        head_color = mix(head_color, pal["cheek"], 0.6 * cheek)
        if pal["cap"]:
            behind_eye = smoothstep(eye_r * 3.5, eye_r * 0.8,
                                    np.sqrt((ax - eye_c[0]) ** 2 + ((y - eye_c[1]) * 0.6) ** 2 + (z - eye_c[2]) ** 2 * 2.5))
            behind_eye *= smoothstep(eye_c[1] - eye_r, eye_c[1] + eye_r * 2.5, y)
            head_color = mix(head_color, pal["eye_ring"], pal["cap"] * behind_eye)
        color = mix(color, head_color, head_w)
        if pal.get("ruff") is not None:
            # Bare upper neck in the head's skin colour and a pale feather ruff around its base.
            shoulder, skull = np.array(sp["midline"]["shoulder"]), np.array(sp["midline"]["skull_base"])
            axis = skull - shoulder
            along = np.clip(((points - shoulder) @ axis) / (axis @ axis), 0.0, 1.0)
            off = np.linalg.norm(points - (shoulder + along[:, None] * axis), axis=1)
            neck_w = smoothstep(2.2 * m["neck"][0], 1.4 * m["neck"][0], off) * smoothstep(0.40, 0.60, along)
            color = mix(color, head_color, neck_w * (1.0 - head_w))
            center, radii = m["ruff"]
            rel = (points - np.array(center)) / (np.array(radii) * 1.2)
            color = mix(color, pal["ruff"], smoothstep(1.15, 0.80, np.sqrt((rel ** 2).sum(axis=1))) * (1.0 - head_w))
        # Plumage texture: overlapping contour feathers, streaks.
        edge, tip = _feather_cells(points, 0.07 * size, seed)
        shade = 0.84 + 0.12 * edge + 0.08 * tip
        noise = paint.fbm3(points, 1.0 / (0.25 * size), seed + 3)
        shade *= 0.93 + 0.14 * noise
        if pal["streaks"]:
            streak = paint.fbm3(points * np.array((3.0, 0.6, 3.0)), 1.0 / (0.12 * size), seed + 9)
            shade *= 1.0 - pal["streaks"] * 0.35 * smoothstep(0.55, 0.75, streak) * dorsal
        color = color * shade[:, None]
        # Beak, mouth line and teeth.
        axis = beak_tip - beak_base
        along = np.clip(((points - beak_base) @ axis) / (axis @ axis), -1.0, 1.5)
        beak_w = smoothstep(-0.10, 0.05, along)
        beak_color = mix(pal["beak"], pal["beak_tip"], smoothstep(0.55, 1.0, along))
        color = mix(color, beak_color, beak_w)
        line_z = beak_base[2] + (beak_tip[2] - beak_base[2]) * np.clip(along, 0, 1) - 0.18 * m["beak"][0] * (1 - along)
        mouth = smoothstep(0.10 * m["beak"][0], 0.0, np.abs(z - line_z)) * beak_w * smoothstep(0.98, 0.85, along)
        color = mix(color, pal["beak"] * 0.45, 0.85 * mouth)
        if pal["teeth"] is not None:
            teeth_band = smoothstep(0.30 * m["beak"][0], 0.12 * m["beak"][0], np.abs(z - line_z))
            comb = smoothstep(0.35, 0.6, np.abs(np.sin(along * 40.0)))
            teeth = teeth_band * comb * smoothstep(0.08, 0.2, along) * smoothstep(0.86, 0.7, along)
            color = mix(color, pal["teeth"], 0.9 * teeth)
        # Eye with ring and highlight.
        d_eye = np.sqrt((ax - eye_c[0]) ** 2 + (y - eye_c[1]) ** 2 + (z - eye_c[2]) ** 2)
        ring = smoothstep(eye_r * 1.28, eye_r * 1.04, d_eye)
        color = mix(color, pal["eye_ring"], 0.45 * ring)
        iris = smoothstep(eye_r * 1.02, eye_r * 0.90, d_eye)
        color = mix(color, pal["iris"], iris)
        pupil = smoothstep(eye_r * 0.55, eye_r * 0.45, d_eye)
        color = mix(color, np.array((0.02, 0.02, 0.02)), pupil)
        glint = smoothstep(eye_r * 0.22, eye_r * 0.10,
                           np.sqrt((ax - eye_c[0] - eye_r * 0.2) ** 2 + (y - eye_c[1] + eye_r * 0.35) ** 2
                                   + (z - eye_c[2] - eye_r * 0.35) ** 2))
        color = mix(color, np.array((0.85, 0.85, 0.85)), 0.8 * glint)
        rough = 0.78 - 0.30 * beak_w - 0.55 * iris
        return _rgba(color, np.ones(len(points))), rough

    return painter


# ---------------------------------------------------------------- feathers


def _profile(v, kind):
    """Vane half-width fraction along the feather (0 at the quill, rounded or pointed tip)."""
    grow = smoothstep(0.02, 0.16, v)
    if kind == "prim":
        tip = np.sqrt(np.clip(1.0 - ((v - 0.70) / 0.30).clip(0, None) ** 2.2, 0.0, 1.0))
    elif kind == "streamer":
        grow = smoothstep(0.01, 0.06, v)
        tip = np.sqrt(np.clip(1.0 - ((v - 0.93) / 0.07).clip(0, None) ** 2, 0.0, 1.0))
        return grow * tip * (0.55 + 0.45 * smoothstep(0.55, 0.9, v))
    else:
        tip = np.sqrt(np.clip(1.0 - ((v - 0.78) / 0.22).clip(0, None) ** 2, 0.0, 1.0))
    return grow * tip


def feather_painter(kind, sp, seed, under=False):
    pal = PALETTES[sp["label"]]
    colors = pal["streamer" if kind == "streamer" else kind]

    def painter(u, v):
        rachis = 0.40 if kind in ("prim", "sec") else 0.5
        prof = _profile(v, "streamer" if kind == "streamer" else kind)
        ragged = 0.035 * (paint.noise2(u * 3, v * 14, 6.0, seed + 5) - 0.5)
        outer = (rachis - 0.05) * prof * (0.75 if kind == "prim" else 0.92)
        inner = (0.95 - rachis) * prof
        du = u - rachis
        inside = (du >= -outer - ragged) & (du <= inner + ragged) & (v < 0.995)
        width = np.where(du < 0, np.maximum(outer, 1e-4), np.maximum(inner, 1e-4))
        edge_dist = 1.0 - np.abs(du) / width
        base_col, tip_col = colors
        color = mix(base_col, tip_col, smoothstep(0.35, 1.0, v))
        if kind == "sec" and sp["label"] == "Confuciusornis":
            color = mix(color, pal["fringe"], 0.5 * smoothstep(0.86, 0.97, v))
        if sp["label"] == "Ichthyornis" and kind == "prim":
            color = mix(base_col, tip_col, smoothstep(0.45, 0.70, v) * (0.4 + 0.6 * smoothstep(0.1, 0.0, du + 0.1)))
        fringe = smoothstep(0.25, 0.0, edge_dist) * (0.55 if kind != "streamer" else 0.2)
        color = mix(color, pal["fringe"], fringe)
        if pal["bars"] and kind in ("prim", "sec", "tail"):
            bars = smoothstep(0.55, 0.8, np.sin(v * 38.0 + du * 6.0) * 0.5 + 0.5)
            color = mix(color, pal["fringe"] * 0.95, pal["bars"] * bars * (du > 0) * smoothstep(0.1, 0.3, v))
        # Barbs: a faint, fine sheen that averages out at play distance instead of reading as stripes.
        barbs = 0.975 + 0.025 * np.sin(v * 340.0 - np.abs(du) * 120.0) * (0.6 + 0.4 * paint.noise2(u, v, 24.0, seed))
        color = color * barbs[..., None]
        shaft = smoothstep(0.022, 0.008, np.abs(du)) * smoothstep(0.0, 0.05, v)
        color = mix(color, color * 0.6 + 0.25, 0.6 * shaft)
        if under:
            color = mix(color, pal["under"], 0.45)
        alpha = inside.astype(np.float64)
        return _rgba(color, alpha), np.full(u.shape, 0.72)

    return painter


def covert_painter(sp, seed, under=False):
    pal = PALETTES[sp["label"]]

    def painter(u, v):
        # u: 0 leading edge (over the arm) .. 1 trailing edge (scalloped feather tips); v along the arm.
        rows = 3.0
        row = np.floor(u * rows * 0.999)
        local_u = u * rows - row
        cols = 7.0 + 2.0 * row
        cv = v * cols + 0.5 * row
        local_v = cv - np.floor(cv)
        scallop = 0.82 + 0.14 * np.sqrt(np.clip(1.0 - (2.0 * local_v - 1.0) ** 2, 0.0, 1.0))
        alpha = np.where(row < rows - 1, 1.0, (local_u < scallop).astype(np.float64))
        color = pal["covert"] * (0.85 + 0.15 * smoothstep(0.2, 0.9, local_u))[..., None]
        edge = smoothstep(0.10, 0.0, np.abs(local_u - scallop + 0.06))
        color = mix(color, pal["fringe"], 0.35 * edge)
        if pal["spots"] is not None:
            # Pale subterminal spots on some coverts only (melanosome-based reconstructions of Confuciusornis).
            cell = np.floor(cv) + 13.0 * row
            chance = paint._hash(cell.astype(np.int64), row.astype(np.int64), 3, seed)
            jitter_u = 0.62 + 0.12 * paint._hash(cell.astype(np.int64), row.astype(np.int64), 5, seed)
            radius = 0.05 + 0.03 * chance
            spot = smoothstep(radius, radius * 0.55, np.sqrt((local_u - jitter_u) ** 2 + ((local_v - 0.5) * 0.8) ** 2))
            color = mix(color, pal["spots"], 0.55 * spot * (chance > 0.62) * (row > 0))
        if sp["label"] == "Eoenantiornis":
            center = smoothstep(0.30, 0.10, np.abs(local_v - 0.5)) * smoothstep(0.2, 0.6, local_u)
            color = mix(color, pal["prim"][0], 0.55 * center)
        color = color * (0.92 + 0.12 * paint.noise2(u, v, 9.0, seed + 11))[..., None]
        if under:
            color = mix(color, pal["under"], 0.65)
        return _rgba(color, alpha), np.full(u.shape, 0.75)

    return painter


def arm_painter(sp, seed):
    pal = PALETTES[sp["label"]]

    def painter(u, v):
        color = pal["covert"] * (0.85 + 0.15 * paint.noise2(u * 2, v * 6, 8.0, seed + 13))[..., None]
        return _rgba(color, np.ones(u.shape)), np.full(u.shape, 0.78)

    return painter


def leg_painter(sp, seed, toes=False):
    pal = PALETTES[sp["label"]]

    def painter(u, v):
        scutes = 0.88 + 0.12 * smoothstep(0.2, 0.5, np.abs(np.sin(v * (40.0 if toes else 26.0))))
        color = pal["leg"] * scutes[..., None]
        rough = np.full(u.shape, 0.62)
        if toes:
            claw = smoothstep(0.74, 0.82, v)
            color = mix(color, pal["claw"], claw)
            rough = rough - 0.3 * claw
        return _rgba(color, np.ones(u.shape)), rough

    return painter


def claw_painter(sp):
    pal = PALETTES[sp["label"]]

    def painter(u, v):
        color = mix(pal["claw"] * 1.6, pal["claw"], smoothstep(0.0, 0.7, v))
        return _rgba(color, np.ones(u.shape)), np.full(u.shape, 0.35)

    return painter


def layout(has_streamers):
    rect = paint.Rect
    regions = {
        "body": rect(0.0, 0.0, 0.62, 0.62),
        "prim_top": rect(0.62, 0.0, 0.70, 0.62), "prim_under": rect(0.70, 0.0, 0.78, 0.62),
        "sec_top": rect(0.78, 0.0, 0.86, 0.40), "sec_under": rect(0.86, 0.0, 0.94, 0.40),
        "tail_top": rect(0.78, 0.40, 0.86, 0.62), "tail_under": rect(0.86, 0.40, 0.94, 0.62),
        "cov_top": rect(0.0, 0.62, 0.25, 1.0), "cov_under": rect(0.25, 0.62, 0.50, 1.0),
        "arm": rect(0.50, 0.62, 0.60, 1.0), "leg": rect(0.60, 0.62, 0.70, 1.0), "toe": rect(0.70, 0.62, 0.80, 1.0),
        "claw": rect(0.80, 0.62, 0.86, 0.80), "edge": rect(0.80, 0.84, 0.86, 0.92),
    }
    if has_streamers:
        regions["str_top"] = rect(0.94, 0.0, 0.97, 0.62)
        regions["str_under"] = rect(0.97, 0.0, 1.0, 0.62)
    return regions


def painters(sp, seed, has_streamers):
    result = {
        "body": ("projected", body_painter(sp, seed)),
        "prim_top": ("planar", feather_painter("prim", sp, seed)),
        "prim_under": ("planar", feather_painter("prim", sp, seed, under=True)),
        "sec_top": ("planar", feather_painter("sec", sp, seed + 1)),
        "sec_under": ("planar", feather_painter("sec", sp, seed + 1, under=True)),
        "tail_top": ("planar", feather_painter("tail", sp, seed + 2)),
        "tail_under": ("planar", feather_painter("tail", sp, seed + 2, under=True)),
        "cov_top": ("planar", covert_painter(sp, seed)),
        "cov_under": ("planar", covert_painter(sp, seed, under=True)),
        "arm": ("planar", arm_painter(sp, seed)),
        "leg": ("planar", leg_painter(sp, seed)),
        "toe": ("planar", leg_painter(sp, seed, toes=True)),
        "claw": ("planar", claw_painter(sp)),
    }
    if has_streamers:
        result["str_top"] = ("planar", feather_painter("streamer", sp, seed + 4))
        result["str_under"] = ("planar", feather_painter("streamer", sp, seed + 4, under=True))
    return result


def eye_center(sp):
    m = sp["masses"]
    head_c, hr = Vector(m["head"][0]), Vector(m["head"][1])
    return head_c + Vector((hr[0] * 0.80, -hr[1] * 0.30, hr[2] * 0.20))
