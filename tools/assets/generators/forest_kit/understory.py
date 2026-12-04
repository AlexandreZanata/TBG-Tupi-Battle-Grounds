"""Understory shrub (`env_shrub_v1`): woody multi-stem base and a dome of broad-leaved sprays.

Woody primitive: a short root crown and four to six crooked stems on a 512 px bark sheet.
Canopy primitive: twigs on the foliage twig strip and clumped closed spray cards (shaded,
sunlit, young and ageing heart-shaped leaves) with the ENV03 wind UV and extras.
"""

from math import tau
from random import Random

import numpy as np
from mathutils import Vector

from . import atlas_paint as ap
from . import botanical_atlas as ba
from . import tree_grower as tg
from . import vegetation as veg

LEVELS = 3
REGIONS = tg.regions_grid(2, 2)


def skeleton(shape, seed):
    rng = Random(seed)
    size = float(shape["size_m"])
    skel = tg.Skeleton(still_reach=0.38)
    for i in range(4):
        a = i * tau / 4 + rng.uniform(-0.4, 0.4)
        ray = tg.radial(a)
        pts = [ray * (0.16 * size * (1 - f) + 0.01 * f) + Vector((0, 0, -0.08 + 0.13 * size * f ** 1.5))
               for f in (0.0, 0.5, 1.0)]
        skel.limbs.append(tg.Limb(pts, [0.010 * size, 0.016 * size, 0.022 * size], 0.0, "roots", sides=(5, 4, 0),
                                  reach_rate=0.0))
    stems = []
    count = rng.randint(5, 6)
    for i in range(count):
        a = i * tau / count + rng.uniform(-0.3, 0.3)
        lean = rng.uniform(0.35, 0.75) if i else 0.12
        direction = (tg.radial(a) * lean + veg.UP).normalized()
        path = tg.grow_path(Vector((0, 0, -0.06)), direction, size * rng.uniform(0.42, 0.62), 4, rng,
                            up=-0.02, wobble=0.12)
        stem = tg.Limb(path, tg.taper(0.024 * size, 0.008 * size, len(path)), 0.0,
                       "main_trunk" if i == 0 else "structural_branches", sides=(6, 4, 3))
        skel.limbs.append(stem)
        stems.append(stem)
    serial = 0
    for stem in stems:
        for g in (0.55, 0.8, 1.0):
            pos, rad, reach, tangent = tg.point_at(stem, g)
            if g < 1.0:
                out = (tangent + tg.radial(rng.uniform(0, tau)) * 0.9 + Vector((0, 0, 0.2))).normalized()
                twig = tg.grow_path(pos, out, size * rng.uniform(0.14, 0.22), 2, rng, up=0.05, wobble=0.1)
                skel.limbs.append(tg.Limb(twig, [rad * 0.7, rad * 0.5, rad * 0.35], reach, "twigs", sides=(4, 3, 0)))
                pos, _, reach, tangent = tg.point_at(skel.limbs[-1], 1.0)
            serial += 1
            variants = (3, 0, 0) if rng.random() < 0.15 else ((2, 1, 1) if g == 1.0 else (0, 1, 0))
            skel.clusters.append(tg.Cluster(pos, (tangent + Vector((0, 0, 0.6))).normalized(),
                                            size * rng.uniform(0.40, 0.52), reach, variants, seed * 1000 + serial,
                                            keep=2 if serial % 2 else 1, cards=3, tilt=(0.5, 1.25),
                                            arch=(0.20, 0.36), cup=0.12))
    tg.crown_pivots(skel, lift=-0.1 * size, toward=0.5)
    return skel


def paint_foliage(seed, leaf_srgb, alt_srgb):
    pal = ap.palette(leaf_srgb, alt_srgb, (0.26, 0.20, 0.13), desaturate=0.14)
    sheet = ap.Sheet(1024, np.random.default_rng(seed + 17))
    ap.twig_strip(sheet, pal["twig"])
    rng = np.random.default_rng(seed + 18)
    heart = {"p": 0.58, "q": 0.80, "veins": 7, "asym": 0.08, "slant": 1.4}
    for region, kind in zip(REGIONS, ("mature", "sun", "young", "old")):
        ap.spray(sheet, region, pal, rng, kind=kind, shape=heart, leaf_len=0.30, leaf_w=0.085, side_twigs=3,
                 per_twig=3)
    return sheet.finish()


def build(recipe, out_dir):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    skel = skeleton(shape, seed)
    leaf = (shape["leaf_r"], shape["leaf_g"], shape["leaf_b"])
    alt = (shape["leaf_alt_r"], shape["leaf_alt_g"], shape["leaf_alt_b"])
    woody, canopy = tg.parts_of(skel)
    bark = ba.build_blender_maps(ap.paint_bark("smooth", seed + 3, 512, (0.30, 0.24, 0.17), 0.5, 0.3), rgba_keys=())
    foliage = ba.build_blender_maps(paint_foliage(seed, leaf, alt), rgba_keys=("color",))
    mats = (veg.tag(ba.opaque_material(bark, f"{recipe['id']} Stems"), woody, "shrub"),
            veg.tag(ba.mask_material(foliage, f"{recipe['id']} Foliage", cutoff=0.45), canopy, "shrub"))
    return veg.export_chain(out_dir, lambda lod: tg.mesh_level(recipe["id"], skel, lod, mats, REGIONS), LEVELS)
