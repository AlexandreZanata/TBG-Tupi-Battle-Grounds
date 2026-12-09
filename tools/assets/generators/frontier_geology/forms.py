"""Seeded landform layouts for the biome rocks (Seamless Frontier stage 2).

Each form returns (solids, erosion, landmarks) in metres, Blender space (+Z up), standing
on the origin with its base sunk below grade so it sits on slopes:
- `mesa`: a stepped sandstone butte, hard caprock over cliffs of soft, ledged beds;
- `hoodoo`: wind- and rain-carved sandstone pillars with balanced caprocks;
- `basalt`: a crowded cluster of hexagonal basalt columns with talus blocks;
- `snowcap`: a frost-shattered granite boulder carrying a pillow of snow;
- `cinder`: a pitted, vesicular volcanic boulder cracked by heat;
- `outcrop`: a far-view cluster of tilted sandstone slabs and talus (one low level).
"""

from math import cos, pi, sin, tau
from random import Random

from generators.sculpt.sdf import Prim

from .field import Drape, Erosion, Solid


def _ground(size):
    return Prim("plane", (0.0, 0.0, -0.08 * size), axis=(0.0, 0.0, -1.0), k=0.02 * size, subtract=True)


def mesa(params, seed):
    rng = Random(seed)
    s = params["size_m"]
    tall = s * params["height_ratio"]
    items = []
    # Three stepped tiers, each smaller and offset, so the butte reads as eroding back.
    tiers = ((1.0, 0.0, 0.42), (0.78, 0.42, 0.34), (0.56, 0.76, 0.24))
    yaw = rng.uniform(0, tau)
    for k, (scale, base, height) in enumerate(tiers):
        ox, oy = rng.uniform(-0.08, 0.08) * s, rng.uniform(-0.08, 0.08) * s
        hx, hy = 0.5 * s * scale * rng.uniform(0.9, 1.05), 0.36 * s * scale * rng.uniform(0.9, 1.1)
        hz = tall * height * 0.5
        items.append(Solid("box", (ox, oy, tall * base + hz - 0.05 * s), (hx, hy, hz), yaw=yaw + rng.uniform(-0.25, 0.25),
                           round=0.06 * s * scale, k=0.05 * s))
    # Talus aprons: slumped blocks at the cliff feet.
    for k in range(rng.randint(4, 7)):
        a = rng.uniform(0, tau)
        r = 0.5 * s * rng.uniform(0.8, 1.05)
        items.append(Prim("ellipsoid", (cos(a) * r, sin(a) * r * 0.75, 0.02 * s),
                          radii=(0.12 * s * rng.uniform(0.6, 1.2), 0.16 * s * rng.uniform(0.6, 1.2), 0.08 * s),
                          axis=(cos(a + 1.2), sin(a + 1.2), 0.0), k=0.04 * s))
    # Joint gullies notched into the cliffs.
    for k in range(rng.randint(2, 4)):
        a = yaw + rng.uniform(0, tau)
        items.append(Solid("box", (cos(a) * 0.5 * s, sin(a) * 0.4 * s, tall * 0.5), (0.03 * s, 0.25 * s, tall * 0.6),
                           yaw=a, round=0.02 * s, k=0.04 * s, subtract=True))
    items.append(_ground(s))
    erosion = Erosion(strata=0.014 * s, period=tall / 7.0, lumps=0.02 * s, lump_scale=1.2 / s * 4, seed=seed)
    return items, erosion, {"top": tall}


def hoodoo(params, seed):
    rng = Random(seed)
    s = params["size_m"]
    tall = s * params["height_ratio"]
    items = []
    spires = [(0.0, 0.0, 1.0)] + [(rng.uniform(0, tau), rng.uniform(0.35, 0.55), rng.uniform(0.45, 0.75))
                                   for _ in range(rng.randint(1, 3))]
    for a, dist, scale in spires:
        cx, cy = cos(a) * dist * s, sin(a) * dist * s
        h = tall * scale
        base_r = 0.24 * s * scale
        # Wide base, waisted neck, then a harder, wider caprock.
        items.append(Prim("cone", (cx, cy, -0.05 * s), (cx, cy, h * 0.45), base_r, base_r * 0.62, k=0.05 * s))
        items.append(Prim("cone", (cx, cy, h * 0.4), (cx, cy, h * 0.82), base_r * 0.6, base_r * 0.42, k=0.06 * s))
        lean = rng.uniform(-0.04, 0.04) * s
        items.append(Solid("box", (cx + lean, cy, h * 0.86), (base_r * 0.75, base_r * 0.68, h * 0.06),
                           yaw=rng.uniform(0, tau), round=0.03 * s, k=0.03 * s))
    for k in range(rng.randint(3, 6)):
        a = rng.uniform(0, tau)
        r = s * rng.uniform(0.25, 0.6)
        items.append(Prim("ellipsoid", (cos(a) * r, sin(a) * r, 0.0),
                          radii=(0.08 * s * rng.uniform(0.6, 1.3), 0.1 * s * rng.uniform(0.6, 1.3), 0.06 * s),
                          axis=(cos(a), sin(a), 0.0), k=0.03 * s))
    items.append(_ground(s))
    erosion = Erosion(strata=0.012 * s, period=tall / 7.0, lumps=0.022 * s, lump_scale=5.0 / s, seed=seed)
    return items, erosion, {"top": tall}


def basalt(params, seed):
    rng = Random(seed)
    s = params["size_m"]
    tall = s * params["height_ratio"]
    inr = 0.1 * s
    items = []
    yaw = rng.uniform(0, pi / 3)
    pitch = inr * 2.0 * 0.98
    cells = []
    for i in range(-3, 4):
        for j in range(-3, 4):
            x = (i + 0.5 * (j % 2)) * pitch
            y = j * pitch * 0.866
            cells.append((x, y))
    rng.shuffle(cells)
    ridge = rng.uniform(0, tau)
    kept = 0
    for x, y in cells:
        d = (x * x + y * y) ** 0.5 / s
        if d > 0.5 + rng.uniform(-0.08, 0.06):
            continue
        # Columns step down from a ridge line, like a weathered colonnade.
        along = (x * cos(ridge) + y * sin(ridge)) / s
        h = tall * max(0.18, 1.0 - 1.3 * d - 0.35 * abs(along) + rng.uniform(-0.12, 0.08))
        cx = x * cos(yaw) - y * sin(yaw)
        cy = x * sin(yaw) + y * cos(yaw)
        items.append(Solid("hex", (cx, cy, h * 0.5 - 0.06 * s), (inr * rng.uniform(0.9, 0.98), inr, h * 0.5 + 0.03 * s),
                           yaw=yaw + rng.uniform(-0.06, 0.06), round=0.012 * s, k=0.006 * s,
                           tilt=(rng.uniform(-0.03, 0.03), rng.uniform(-0.03, 0.03))))
        kept += 1
    for k in range(rng.randint(3, 5)):
        a = rng.uniform(0, tau)
        r = s * rng.uniform(0.5, 0.68)
        lie = rng.uniform(0, tau)
        length = s * rng.uniform(0.12, 0.3)
        # Fallen column pieces lie on their side: a low box of the same girth.
        items.append(Solid("box", (cos(a) * r, sin(a) * r, inr * 0.6), (length * 0.5, inr * 0.85, inr * 0.7), yaw=lie,
                           round=0.02 * s, k=0.01 * s))
    items.append(_ground(s))
    erosion = Erosion(strata=0.0, lumps=0.008 * s, lump_scale=6.0 / s, seed=seed)
    return items, erosion, {"top": tall, "columns": kept}


def snowcap(params, seed):
    rng = Random(seed)
    s = params["size_m"]
    items = []
    rot = rng.uniform(0, tau)
    cores = ((0.0, 0.0, 0.2, 0.56, 0.46, 0.34), (0.3, 0.14, 0.14, 0.4, 0.34, 0.26), (-0.28, -0.16, 0.12, 0.38, 0.32, 0.24))
    for cx, cy, cz, rx, ry, rz in cores:
        a = rot + rng.uniform(-0.3, 0.3)
        wx = (cx * cos(rot) - cy * sin(rot)) * s
        wy = (cx * sin(rot) + cy * cos(rot)) * s
        items.append(Prim("ellipsoid", (wx, wy, cz * s), radii=(rx * s, ry * s, rz * s), axis=(cos(a), sin(a), 0.1),
                          k=0.05 * s))
    # Frost-shattered facets: planar joints cut about the boulder's own centre.
    centre = (0.0, 0.0, 0.18 * s)
    for index in range(7):
        angle = rot + index * tau / 7 + rng.uniform(-0.25, 0.25)
        slope = rng.uniform(0.5, 0.95) if index < 5 else rng.uniform(0.15, 0.35)
        normal = (cos(angle) * slope, sin(angle) * slope, (1.0 - slope * slope) ** 0.5)
        dist = rng.uniform(0.36, 0.44) * s if index < 5 else rng.uniform(0.3, 0.36) * s
        items.append(Prim("plane", tuple(c + n * dist for c, n in zip(centre, normal)), axis=normal, k=0.02 * s,
                          subtract=True))
    items.append(_ground(s))
    # Snow settles over the upper half as a feathered blanket, deeper with `cover`.
    floor = s * (0.3 - 0.12 * params["cover"])
    items.append(Drape(thick=s * (0.02 + 0.035 * params["cover"]), floor=floor, blend=0.12 * s, k=0.02 * s,
                       wobble=0.09 * s, wobble_scale=2.2 / s, seed=seed + 5))
    erosion = Erosion(strata=0.0, lumps=0.012 * s, lump_scale=4.0 / s, seed=seed)
    return items, erosion, {"top": 0.55 * s, "snow_floor": floor}


def cinder(params, seed):
    rng = Random(seed)
    s = params["size_m"]
    items = []
    for k in range(rng.randint(3, 5)):
        a = rng.uniform(0, tau)
        r = 0.16 * s * k ** 0.5
        items.append(Prim("ellipsoid", (cos(a) * r, sin(a) * r, 0.2 * s * rng.uniform(0.7, 1.1)),
                          radii=(0.32 * s * rng.uniform(0.7, 1.1), 0.4 * s * rng.uniform(0.7, 1.1), 0.3 * s * rng.uniform(0.7, 1.0)),
                          axis=(cos(a + 1), sin(a + 1), rng.uniform(-0.2, 0.2)), k=0.05 * s))
    # Fracture facets: blunt planar breaks with sharp-ish arrises.
    for index in range(9):
        angle = index * tau / 9 + rng.uniform(-0.25, 0.25)
        slope = rng.uniform(0.35, 0.95)
        normal = (cos(angle) * slope, sin(angle) * slope, (1.0 - slope * slope) ** 0.5)
        items.append(Prim("plane", tuple(n * rng.uniform(0.3, 0.42) * s for n in normal), axis=normal, k=0.015 * s,
                          subtract=True))
    # Gas pockets broken open at the surface.
    for index in range(rng.randint(3, 5)):
        a = rng.uniform(0, tau)
        u = rng.uniform(0.15, 0.45)
        items.append(Prim("ellipsoid", (cos(a) * 0.42 * s, sin(a) * 0.42 * s, u * s),
                          radii=(0.07 * s, 0.09 * s, 0.06 * s), axis=(cos(a + 1.5), sin(a + 1.5), 0.0), k=0.02 * s,
                          subtract=True))
    items.append(_ground(s))
    erosion = Erosion(strata=0.0, lumps=0.03 * s, lump_scale=4.5 / s, seed=seed)
    return items, erosion, {"top": 0.55 * s}


def outcrop(params, seed):
    """A far-view outcrop: tilted sandstone slabs and blocks over a talus skirt."""
    rng = Random(seed)
    s = params["size_m"]
    tall = s * params["height_ratio"]
    items = []
    dip = rng.uniform(0, tau)
    for k in range(rng.randint(6, 8)):
        a = rng.uniform(0, tau)
        r = s * 0.32 * rng.random() ** 0.7
        scale = (1.0 - 0.55 * r / (s * 0.32)) * rng.uniform(0.7, 1.0)
        hx, hy = s * 0.16 * scale * rng.uniform(0.8, 1.3), s * 0.11 * scale * rng.uniform(0.8, 1.3)
        hz = tall * 0.5 * scale
        items.append(Solid("box", (cos(a) * r, sin(a) * r, hz * 0.8 - 0.04 * s), (hx, hy, hz),
                           yaw=dip + rng.uniform(-0.4, 0.4), round=0.015 * s, k=0.02 * s,
                           tilt=(cos(dip) * 0.18, sin(dip) * 0.18)))
    for k in range(rng.randint(5, 8)):
        a = rng.uniform(0, tau)
        r = s * rng.uniform(0.35, 0.5)
        items.append(Prim("ellipsoid", (cos(a) * r, sin(a) * r, 0.0),
                          radii=(0.06 * s * rng.uniform(0.6, 1.3), 0.08 * s * rng.uniform(0.6, 1.3), 0.04 * s),
                          axis=(cos(a), sin(a), 0.0), k=0.02 * s))
    items.append(_ground(s))
    erosion = Erosion(strata=0.012 * s, period=tall / 6.0, lumps=0.01 * s, lump_scale=6.0 / s, seed=seed)
    return items, erosion, {"top": tall}


FORMS = {"mesa": mesa, "outcrop": outcrop, "hoodoo": hoodoo, "basalt": basalt, "snowcap": snowcap, "cinder": cinder}
