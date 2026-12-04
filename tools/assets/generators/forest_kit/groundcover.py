"""Forest ground cover with ENV03 wind metadata: fern, grass, flower, reed and lily pads (ENV07/ENV09).

Each plant is one canopy primitive (no woody parts, so nothing here blocks the camera's
trunk rules) on a 512 px `MASK` atlas painted leaf by leaf. Closed thin cards and stalk
tubes carry the `wind` UV: bend 0 at the ground rising to 1 at tips, flutter 1 at leaf and
petal tips. Lower LODs keep the silhouette with fewer, wider cards and segments.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import atlas_paint as ap
from . import botanical_atlas as ba
from . import vegetation as veg

SIZE = 512


def _columns(count, v0=0.0, v1=1.0, u0=0.0, u1=1.0, inset=0.004):
    step = (u1 - u0) / count
    return [(u0 + c * step + inset, v0 + inset, u0 + (c + 1) * step - inset, v1 - inset) for c in range(count)]


GRID = _columns(2, 0.0, 0.5) + _columns(2, 0.5, 1.0)


def _radial(azimuth):
    return Vector((cos(azimuth), sin(azimuth), 0.0))


def _material(recipe, maps, wind, parts="foliage"):
    images = ba.build_blender_maps(maps, rgba_keys=("color",))
    return veg.tag(ba.mask_material(images, f"{recipe['id']} Foliage", cutoff=0.45), parts, wind)


def _rgb(shape, key):
    return (shape[f"{key}_r"], shape[f"{key}_g"], shape[f"{key}_b"])


def _upright_card(plant, base, ray, tilt, length, width, region, arch, nu, nv, pivot, twist=0.0):
    """Card rising from the ground and leaning outward along `ray`; its tip droops outward."""
    fwd = (veg.UP * cos(tilt) + ray * sin(tilt)).normalized()
    side = veg.UP.cross(ray).normalized()
    plant.card(base, fwd, side, length, width, region, 0.0, arch=arch, cup=0.06, twist=twist,
               thickness=0.003, nu=nu, nv=nv, pivot=pivot, pivot_mix=0.45)


def _stalk(plant, points, r0, r1, sides):
    radii = [r0 + (r1 - r0) * i / (len(points) - 1) for i in range(len(points))]
    circumference = tau * (r0 + r1) * 0.5
    plant.tube(points, radii, sides, [ap.TWIG], 0.0, circumference / ap.TWIG_TOP, along_u=True)


def _bloom(plant, centre, size, region, yaw, nu, cup=-0.14, reach=0.0):
    """Horizontal blossom card centred on `centre` (petals face up, rims cupped)."""
    fwd = _radial(yaw)
    side = veg.UP.cross(fwd)
    plant.card(centre - fwd * (size * 0.5), fwd, side, size, size, region, reach, arch=0.0, cup=cup,
               thickness=0.002, nu=nu, nv=nu, flutter_gain=0.35)


# --------------------------------------------------------------------------- fern

FERN_REGIONS = _columns(4)          # 0, 1 mature, 2 young, 3 old
FERN_LODS = ((2, 4, None), (1, 4, 12), (1, 2, 8))


def _fern_fronds(size, seed):
    rng = Random(seed)
    fronds = []
    tiers = ((9, 0.80, 1.05, 0.66, 0.40, (0, 1), 2), (5, 0.50, 0.70, 1.08, 0.28, (2, 0), 2),
             (3, 0.55, 0.75, 0.16, 0.20, (3,), 1))
    for count, l_min, l_max, pitch, arch, variants, keep in tiers:
        offset = rng.uniform(0, tau)
        for i in range(count):
            ray = _radial(offset + tau * i / count + rng.uniform(-0.2, 0.2))
            fronds.append((ray, pi / 2 - (pitch + rng.uniform(-0.08, 0.10)), size * rng.uniform(l_min, l_max),
                           variants[i % len(variants)], arch + rng.uniform(-0.05, 0.05), rng.uniform(-0.3, 0.3),
                           keep))
    return fronds


def paint_fern(seed, base, tip):
    pal = ap.ground_palette(base, tip, (0.24, 0.20, 0.10))
    sheet = ap.Sheet(SIZE, np.random.default_rng(seed + 31))
    rng = np.random.default_rng(seed + 32)
    ap.frond(sheet, FERN_REGIONS[0], pal, rng, pinnae=30, width=0.085)
    ap.frond(sheet, FERN_REGIONS[1], pal, rng, pinnae=27, width=0.090)
    ap.frond(sheet, FERN_REGIONS[2], pal, rng, pinnae=24, young=True, width=0.085)
    ap.frond(sheet, FERN_REGIONS[3], pal, rng, pinnae=24, dead=True, width=0.080)
    return sheet.finish(normal_strength=2.4)


def build_fern(recipe, out_dir):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    size = float(shape["size_m"])
    fronds = _fern_fronds(size, seed)
    mat = _material(recipe, paint_fern(seed, _rgb(shape, "base"), _rgb(shape, "tip")), "fern")
    pivot = Vector((0.0, 0.0, -0.25 * size))

    def level(lod):
        nu, nv, cap = FERN_LODS[lod]
        kept = [f for f in fronds if f[6] >= lod]
        if cap:
            # Every other frond keeps both tiers (outer arch and rising centre) at distance.
            kept = kept[::-(-len(kept) // cap)]
        plant = veg.PlantMesh()
        for ray, tilt, length, variant, arch, twist, _ in kept:
            region = FERN_REGIONS[variant]
            aspect = (region[2] - region[0]) / (region[3] - region[1])
            _upright_card(plant, ray * (size * 0.03) + Vector((0, 0, -0.02)), ray, tilt, length,
                          length * aspect * (1.0 + 0.1 * lod), region, arch, nu, nv, pivot, twist)
        return veg.assemble(recipe["id"], plant, (mat,), 0.0, gamma=1.3)

    return veg.export_chain(out_dir, level, 3)


# --------------------------------------------------------------------------- grass

GRASS_LODS = ((2, 3, 7, 1.0), (1, 2, 4, 1.18))


def _lush(pal):
    """Blade tips nearer the mid tone: pale recipe tips read as straw under strong sun."""
    pal["tip"] = (pal["mid"] + pal["tip"]) * 0.5
    return pal


def paint_grass(seed, base, tip):
    pal = _lush(ap.ground_palette(base, tip))
    sheet = ap.Sheet(SIZE, np.random.default_rng(seed + 41))
    rng = np.random.default_rng(seed + 42)
    ap.blades(sheet, GRID[0], pal, rng, count=20, width=0.030, curve=0.30)
    ap.blades(sheet, GRID[1], pal, rng, count=18, width=0.036, curve=0.25)
    ap.blades(sheet, GRID[2], pal, rng, count=18, dry_every=7, width=0.032, curve=0.35)
    ap.blades(sheet, GRID[3], pal, rng, count=12, width=0.030, curve=0.25)
    ap.seed_culms(sheet, GRID[3], pal, rng, count=3)
    return sheet.finish(normal_strength=2.0)


def build_grass(recipe, out_dir):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    height = float(shape["height_m"])
    rng = Random(seed)
    clumps = [(_radial(rng.uniform(0, tau)), rng.uniform(0.12, 0.38), height * rng.uniform(0.82, 1.08), i % 4,
               rng.uniform(0.06, 0.18)) for i in range(7)]
    mat = _material(recipe, paint_grass(seed, _rgb(shape, "base"), _rgb(shape, "tip")), "grass")
    pivot = Vector((0.0, 0.0, -0.3 * height))

    def level(lod):
        nu, nv, count, gain = GRASS_LODS[lod]
        plant = veg.PlantMesh()
        for k, (ray, tilt, length, variant, arch) in enumerate(clumps[:count]):
            # Spread the remaining cards evenly so fewer cards still read as a full tuft.
            if count < len(clumps):
                ray = _radial(tau * k / count + 0.4)
            _upright_card(plant, ray * 0.02 + Vector((0, 0, -0.015)), ray, tilt, length, length * gain,
                          GRID[variant], arch, nu, nv, pivot)
        return veg.assemble(recipe["id"], plant, (mat,), 0.0, gamma=1.2)

    return veg.export_chain(out_dir, level, 2)


# --------------------------------------------------------------------------- flower

LEAF = (0.004, ap.TWIG_TOP + 0.004, 0.246, 0.496)
LEAF_OLD = (0.254, ap.TWIG_TOP + 0.004, 0.496, 0.496)
BLOOMS = ((0.004, 0.504, 0.496, 0.996), (0.504, 0.504, 0.996, 0.996), (0.504, ap.TWIG_TOP + 0.004, 0.996, 0.496))
FLOWER_LODS = ((2, 3, 4, 2, 7), (1, 2, 3, 1, 5))


def paint_flower(seed, shape):
    pal = ap.ground_palette(_rgb(shape, "base"), _rgb(shape, "tip"), (0.24, 0.34, 0.12))
    sheet = ap.Sheet(SIZE, np.random.default_rng(seed + 51))
    ap.twig_strip(sheet, pal["twig"])
    rng = np.random.default_rng(seed + 52)
    ap.basal_leaf(sheet, LEAF, pal, rng)
    ap.basal_leaf(sheet, LEAF_OLD, pal, rng, old=True)
    ap.blossom(sheet, BLOOMS[0], _rgb(shape, "petal_a"), rng, petals=8)
    ap.blossom(sheet, BLOOMS[1], _rgb(shape, "petal_b"), rng, petals=5, centre_srgb=(0.55, 0.30, 0.06))
    ap.blossom(sheet, BLOOMS[2], _rgb(shape, "petal_a"), rng, petals=7, open_=0.72)
    return sheet.finish(normal_strength=2.0)


def build_flower(recipe, out_dir):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    height = float(shape["height_m"])
    rng = Random(seed)
    leaves = [(_radial(tau * i / 7 + rng.uniform(-0.25, 0.25)), rng.uniform(0.62, 1.05),
               height * rng.uniform(0.52, 0.70), i % 3 == 2, rng.uniform(0.2, 0.32)) for i in range(7)]
    stalks = []
    for i in range(5):
        ray = _radial(tau * i / 5 + rng.uniform(-0.4, 0.4))
        top = height * rng.uniform(0.72, 1.0)
        lean = rng.uniform(0.04, 0.10) * height
        points = [ray * (0.015 + lean * (k / 4) ** 1.5) + Vector((0, 0, -0.01 + (top + 0.01) * k / 4))
                  for k in range(5)]
        stalks.append((points, height * rng.uniform(0.22, 0.30), i % 3, rng.uniform(0, tau)))
    mat = _material(recipe, paint_flower(seed, shape), "groundcover")
    pivot = Vector((0.0, 0.0, -0.2 * height))

    def level(lod):
        nu, nv, stalk_sides, bloom_nu, leaf_count = FLOWER_LODS[lod]
        plant = veg.PlantMesh()
        for ray, tilt, length, old, arch in leaves[:leaf_count]:
            region = LEAF_OLD if old else LEAF
            aspect = (region[2] - region[0]) / (region[3] - region[1])
            _upright_card(plant, ray * 0.01 + Vector((0, 0, -0.01)), ray, tilt, length,
                          length * aspect * (1.0 + 0.15 * lod), region, arch, nu, nv, pivot)
        for points, bloom, variant, yaw in stalks:
            pts = points if lod == 0 else points[::2]
            _stalk(plant, pts, 0.0035, 0.0022, stalk_sides)
            reach = sum((b - a).length for a, b in zip(points, points[1:]))
            _bloom(plant, points[-1] + Vector((0, 0, 0.004)), bloom, BLOOMS[variant], yaw, bloom_nu, reach=reach)
        return veg.assemble(recipe["id"], plant, (mat,), 0.0, gamma=1.2)

    return veg.export_chain(out_dir, level, 2)


# --------------------------------------------------------------------------- reed

REED_BLADES = _columns(2, ap.TWIG_TOP, 1.0, 0.0, 0.66)
REED_HEAD = (0.664, ap.TWIG_TOP + 0.004, 0.996, 0.996)
REED_LODS = ((2, 4, 9, 4, 6), (1, 3, 6, 3, 5), (1, 2, 4, 3, 4))


def paint_reed(seed, shape):
    pal = _lush(ap.ground_palette(_rgb(shape, "base"), _rgb(shape, "tip"), (0.42, 0.40, 0.22)))
    sheet = ap.Sheet(SIZE, np.random.default_rng(seed + 61))
    ap.twig_strip(sheet, pal["twig"])
    rng = np.random.default_rng(seed + 62)
    ap.blades(sheet, REED_BLADES[0], pal, rng, count=9, dry_every=7, width=0.045, curve=0.10)
    ap.blades(sheet, REED_BLADES[1], pal, rng, count=8, dry_every=5, width=0.05, curve=0.12)
    ap.velvet(sheet, REED_HEAD, _rgb(shape, "head"), rng)
    return sheet.finish(normal_strength=2.0)


def build_reed(recipe, out_dir):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    height = float(shape["height_m"])
    rng = Random(seed)
    aspect = (REED_BLADES[0][2] - REED_BLADES[0][0]) / (REED_BLADES[0][3] - REED_BLADES[0][1])
    blades = [(_radial(rng.uniform(0, tau)), rng.uniform(0.03, 0.16), height * rng.uniform(0.80, 1.02), i % 2,
               rng.uniform(0.08, 0.22)) for i in range(9)]
    spikes = []
    for i in range(3):
        ray = _radial(tau * i / 3 + rng.uniform(-0.6, 0.6))
        top = height * rng.uniform(1.0, 1.15)
        points = [ray * (0.02 + 0.05 * height * (k / 4) ** 2) + Vector((0, 0, -0.02 + (top + 0.02) * k / 4))
                  for k in range(5)]
        spikes.append((points, top))
    mat = _material(recipe, paint_reed(seed, shape), "reed")
    pivot = Vector((0.0, 0.0, -0.3 * height))
    head_aspect = (REED_HEAD[3] - REED_HEAD[1]) / (REED_HEAD[2] - REED_HEAD[0])

    def level(lod):
        nu, nv, count, stalk_sides, head_sides = REED_LODS[lod]
        plant = veg.PlantMesh()
        for k, (ray, tilt, length, variant, arch) in enumerate(blades[:count]):
            if count < len(blades):
                ray = _radial(tau * k / count + 0.3)
            _upright_card(plant, ray * 0.02 + Vector((0, 0, -0.02)), ray, tilt, length,
                          length * aspect * (1.0 + 0.12 * lod), REED_BLADES[variant], arch, nu, nv, pivot)
        for points, top in spikes:
            _stalk(plant, points if lod == 0 else points[::2], 0.0055, 0.0025, stalk_sides)
            # Cattail spike: a velvet cylinder around the upper stalk, the bare tip above it.
            head = [points[0].lerp(points[-1], f) for f in (0.68, 0.77, 0.86)]
            radius = 0.024 * height / 1.05
            reach = top * 0.70
            plant.tube(head, [radius * 0.8, radius, radius * 0.85], head_sides, [REED_HEAD], reach,
                       head_aspect * tau * radius, reach_rate=1.0)
        return veg.assemble(recipe["id"], plant, (mat,), 0.0, gamma=1.3)

    return veg.export_chain(out_dir, level, 3)


# --------------------------------------------------------------------------- lily pads

PAD_A, PAD_B, LILY, PAD_UNDER = GRID
LILY_LODS = (2, 1)


def paint_lilypad(seed, shape):
    pal = ap.ground_palette(_rgb(shape, "inner"), _rgb(shape, "outer"))
    sheet = ap.Sheet(SIZE, np.random.default_rng(seed + 71))
    rng = np.random.default_rng(seed + 72)
    ap.lily_pad(sheet, PAD_A, pal, rng)
    ap.lily_pad(sheet, PAD_B, pal, rng, notch=0.30)
    ap.lily_pad(sheet, PAD_UNDER, pal, rng, under=True)
    ap.blossom(sheet, LILY, (0.94, 0.84, 0.86), rng, petals=14, centre_srgb=(0.92, 0.68, 0.14))
    return sheet.finish(normal_strength=1.6)


def build_lilypad(recipe, out_dir):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    radius = float(shape["radius_m"])
    rng = Random(seed)
    pads = []
    for ox, oy, scale in ((0.0, 0.0, 1.05), (1.48, 0.52, 0.80), (-1.18, 0.96, 0.68), (-0.62, -1.18, 0.54)):
        pads.append((Vector((radius * ox + rng.uniform(-0.03, 0.03), radius * oy + rng.uniform(-0.03, 0.03),
                             0.012)), radius * scale, rng.uniform(0, tau)))
    mat = _material(recipe, paint_lilypad(seed, shape), "aquatic")

    def level(lod):
        nu = LILY_LODS[lod]
        plant = veg.PlantMesh()
        for k, (centre, rad, yaw) in enumerate(pads):
            fwd = _radial(yaw)
            plant.card(centre - fwd * rad, fwd, veg.UP.cross(fwd), 2 * rad, 2 * rad, PAD_A if k % 2 == 0 else PAD_B,
                       0.0, arch=0.0, cup=-0.015, thickness=0.006, nu=nu, nv=nu, flutter_gain=0.6,
                       back_region=PAD_UNDER)
        centre, rad, yaw = pads[0]
        # The cupped bloom's petal rims rise 0.3 x its size above its sunken centre.
        bloom_at = centre + _radial(yaw + 1.0) * rad * 0.2 + Vector((0, 0, 0.012 + 0.3 * rad * 0.75))
        for turn in ((0.0, 0.45) if lod == 0 else (0.0,)):
            _bloom(plant, bloom_at + Vector((0, 0, turn * 0.02)), rad * 0.75, LILY, yaw + turn * 1.6, nu, cup=-0.30)
        # Pads float: keep bend small so the client only bobs them gently.
        return veg.assemble(recipe["id"], plant, (mat,), 0.0, full_reach=8.0 * radius, gamma=1.0,
                            bent_normals=False)

    return veg.export_chain(out_dir, level, 2)
