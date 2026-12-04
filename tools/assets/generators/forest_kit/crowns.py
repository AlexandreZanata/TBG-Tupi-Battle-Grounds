"""South American landmark trees: Cecropia, Parana pine (Araucaria) and Cyathea tree fern.

Each grows a seeded skeleton (tree_grower) and exports lod0-lod2 with a woody bark primitive
(roots, trunk, structural limbs) and a canopy primitive (petioles/stipes on the twig strip,
leaf cards) carrying the ENV03 wind UV and material extras.
- Cecropia: pale ringed trunk on arching stilt roots, candelabra limbs, rosettes of huge
  peltate palmate leaves with silvery undersides (separate underside atlas regions).
- Parana pine: tall plated red-brown column, self-pruned broken stubs and a grey snag,
  candelabra whorls whose upturned limbs end in dense needle tufts.
- Tree fern: fibrous trunk with a splayed root mantle, a crown of arching pinnate fronds,
  a skirt of hanging dead fronds and young fiddleheads.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import atlas_paint as ap
from . import botanical_atlas as ba
from . import tree_grower as tg
from . import vegetation as veg

LEVELS = 3
FAN_REGIONS = tg.regions_grid(2, 2)        # 0 mature top, 1 mature underside, 2 young top, 3 young underside
FAN_BACKS = [FAN_REGIONS[1], FAN_REGIONS[1], FAN_REGIONS[3], FAN_REGIONS[3]]
TUFT_REGIONS = tg.regions_grid(2, 2)       # 0 shaded, 1 sunlit, 2 young tips, 3 ageing
FROND_REGIONS = tg.regions_grid(3, 1)      # 0 mature, 1 dead, 2 young


def _materials(recipe, skel, bark_maps, foliage_maps, wind):
    woody, canopy = tg.parts_of(skel)
    bark = veg.tag(ba.opaque_material(ba.build_blender_maps(bark_maps, rgba_keys=()), f"{recipe['id']} Bark"),
                   woody, wind, skel.trunk_radius, skel.trunk_height)
    leaf = veg.tag(ba.mask_material(ba.build_blender_maps(foliage_maps, rgba_keys=("color",)),
                                    f"{recipe['id']} Foliage", cutoff=0.45), canopy, wind)
    return bark, leaf


def _stilt_roots(skel, r1, count, top, reach, rng, profile=None, sides=(5, 4, 3), stretch=1.0):
    azimuths = []
    for i in range(count):
        a = i * tau / count + rng.uniform(-0.3, 0.3)
        azimuths.append(a)
        ray = tg.radial(a)
        z_top = top * rng.uniform(0.75, 1.15)
        dist = reach * rng.uniform(0.8, 1.15)
        pts, radii = [], []
        for s in range(6):
            f = s / 5  # 0 = buried foot, 1 = trunk
            radius = r1 * (0.28 + 0.22 * f)
            # Underside (radius times the profile's vertical stretch) stays within the 0.3 m sink.
            z = max(-0.22 + (z_top + 0.22) * f ** 1.6, -0.27 + radius * stretch)
            pts.append(ray * (dist * (1 - f) ** 1.25 + r1 * 0.4 * f) + Vector((0, 0, z)))
            radii.append(radius)
        skel.limbs.append(tg.Limb(pts, radii, 0.0, "roots", sides=sides, reach_rate=0.0, profile=profile))
    return azimuths


# --------------------------------------------------------------------------- Cecropia

def cecropia_skeleton(seed):
    rng = Random(seed)
    top = 4.9
    r1 = 0.15
    heading = rng.uniform(0, tau)
    skel = tg.Skeleton(trunk_radius=r1, trunk_height=top - 0.6, still_reach=2.2)
    _stilt_roots(skel, r1, 6, 0.95, 0.85, rng, sides=(5, 3, 0))
    bend = tg.radial(heading)
    zs = [-0.25 + (top + 0.25) * i / 9 for i in range(10)]
    pts = [Vector((0, 0, z)) + bend * (0.30 * sin(pi * z / top * 0.8)) for z in zs]
    trunk = tg.Limb(pts, [r1 * (1.12 - 0.36 * max(z, 0) / top) for z in zs], 0.0, "main_trunk",
                    sides=(10, 8, 6), wraps=2, profile=tg.lobed_trunk([], top, 0.0, seed))
    skel.limbs.append(trunk)
    tips = []
    pos, rad, reach, tangent = tg.point_at(trunk, 1.0)
    leader = tg.grow_path(pos - tangent * 0.2, tangent + Vector((0, 0, 0.6)), 1.2, 3, rng, up=0.1, wobble=0.06)
    skel.limbs.append(tg.Limb(leader, tg.taper(rad * 0.85, 0.05, len(leader)), reach - 0.2, "structural_branches",
                              sides=(7, 5, 4)))
    tips.append(skel.limbs[-1])
    for i in range(5):
        f = 0.72 + 0.26 * i / 4
        pos, rad, reach, _ = tg.point_at(trunk, f)
        a = heading + i * 2.39996 + rng.uniform(-0.2, 0.2)
        direction = (tg.radial(a) * 0.85 + veg.UP * rng.uniform(0.55, 0.9)).normalized()
        path = tg.grow_path(pos - direction * rad * 0.5, direction, rng.uniform(1.3, 1.9), 4, rng, up=0.16, wobble=0.07)
        limb = tg.Limb(path, tg.taper(rad * 0.75, 0.04, len(path), 0.8), reach, "structural_branches",
                       sides=(7, 5, 4), collar=0.2)
        skel.limbs.append(limb)
        tips.append(limb)
    serial = 0
    for limb in tips:
        pos, _, reach, tangent = tg.point_at(limb, 1.0)
        count = rng.randint(8, 10)
        for k in range(count):
            a = rng.uniform(0, tau) if k else 0.0
            young = k == 0
            out = (tangent * (2.2 if young else 0.25) + tg.radial(a + k * 2.39996) * (0.25 if young else 1.0)
                   + Vector((0, 0, rng.uniform(0.05, 0.45)))).normalized()
            petiole = tg.grow_path(pos, out, rng.uniform(0.25, 0.35) if young else rng.uniform(0.45, 0.7), 2, rng,
                                   gravity=0.0 if young else 0.12, wobble=0.05)
            skel.limbs.append(tg.Limb(petiole, [0.016, 0.012, 0.009], reach, "secondary_branches",
                                      sides=(4, 3, 0)))
            end, _, ereach, etan = tg.point_at(skel.limbs[-1], 1.0)
            serial += 1
            leaf_dir = (etan * 0.5 + Vector((etan.x, etan.y, 0)).normalized() * 0.7 + Vector((0, 0, -0.15))).normalized()
            if young:
                leaf_dir = (etan + Vector((0, 0, 0.8))).normalized()
            skel.clusters.append(tg.Cluster(end, leaf_dir, rng.uniform(0.6, 0.8) if young else rng.uniform(1.25, 1.6),
                                            ereach, (2,) if young else (0,), seed * 1000 + serial, style="fan",
                                            keep=1 if young else 2, cards=1, aspect=1.0, arch=(0.06, 0.16),
                                            cup=-0.10 if not young else 0.20))
    tg.crown_pivots(skel, lift=0.4, toward=0.35)
    return skel


def paint_cecropia(seed):
    pal = ap.palette((0.24, 0.36, 0.17), (0.38, 0.47, 0.24), (0.42, 0.40, 0.35), desaturate=0.15)
    pal["under"] = ap.lin((0.58, 0.62, 0.55))
    pal["under_tip"] = ap.lin((0.66, 0.68, 0.60))
    pal["under_vein"] = ap.lin((0.78, 0.76, 0.66))
    pal["vein"] = ap.lin((0.52, 0.56, 0.38))
    sheet = ap.Sheet(1024, np.random.default_rng(seed + 23))
    ap.twig_strip(sheet, ap.lin((0.40, 0.42, 0.30)))
    for top, under, young, lobe_seed in ((0, 1, False, seed + 1), (2, 3, True, seed + 2)):
        ap.palmate(sheet, FAN_REGIONS[top], pal, np.random.default_rng(lobe_seed), lobes=9, young=young)
        ap.palmate(sheet, FAN_REGIONS[under], pal, np.random.default_rng(lobe_seed), lobes=9, under=True)
    return sheet.finish(normal_strength=2.4)


def build_cecropia(recipe, out_dir):
    seed = int(recipe["seed"])
    skel = cecropia_skeleton(seed)
    mats = _materials(recipe, skel, ap.paint_bark("ringed", seed + 7, 1024, (0.56, 0.54, 0.49), 0.35, 0.85),
                      paint_cecropia(seed), "tree")
    return veg.export_chain(out_dir, lambda lod: tg.mesh_level(recipe["id"], skel, lod, mats, FAN_REGIONS, FAN_BACKS),
                            LEVELS)


# --------------------------------------------------------------------------- Parana pine

def pine_skeleton(seed):
    rng = Random(seed)
    top = 9.4
    r1 = 0.30
    heading = rng.uniform(0, tau)
    lean = tg.radial(heading) * 0.025
    skel = tg.Skeleton(trunk_radius=r1, trunk_height=6.4, still_reach=3.6)
    azimuths = _stilt_roots(skel, r1, 5, 0.55, 1.05, rng, profile=tg.ellipse_profile(0.5, 1.5), sides=(6, 4, 3),
                             stretch=1.5)
    zs = [-0.25 + (top + 0.25) * i / 11 for i in range(12)]
    pts = [Vector((0, 0, z)) + lean * z + tg.radial(heading + 1.6) * 0.08 * sin(pi * z / top) for z in zs]
    radii = [r1 * (1.0 + 0.45 * max(0.0, 1 - (z + 0.25) / 1.1) ** 2) * (1 - 0.58 * max(z, 0) / top) for z in zs]
    trunk = tg.Limb(pts, radii, 0.0, "main_trunk", sides=(12, 8, 6), wraps=2,
                    profile=tg.lobed_trunk(azimuths, top + 0.25, 0.28, seed))
    skel.limbs.append(trunk)
    for i in range(6):
        # Self-pruned stubs of former whorls along the bare column.
        f = 0.30 + 0.36 * i / 5
        pos, rad, reach, _ = tg.point_at(trunk, f)
        a = heading + i * 2.1 + rng.uniform(-0.3, 0.3)
        direction = (tg.radial(a) + Vector((0, 0, rng.uniform(-0.1, 0.2)))).normalized()
        path = tg.grow_path(pos - direction * rad * 0.5, direction, rad + rng.uniform(0.12, 0.30), 1, rng)
        skel.limbs.append(tg.Limb(path, [0.06, 0.045], reach, "structural_branches", sides=(5, 4, 0), collar=0.3,
                                  broken=True))
    pos, rad, reach, _ = tg.point_at(trunk, 0.62)
    direction = (tg.radial(heading + 2.6) + Vector((0, 0, -0.25))).normalized()
    snag = tg.grow_path(pos - direction * rad * 0.5, direction, 1.6, 3, rng, gravity=0.08, wobble=0.08)
    skel.limbs.append(tg.Limb(snag, tg.taper(0.07, 0.025, len(snag)), reach, "structural_branches",
                              sides=(5, 4, 0), collar=0.2, broken=True, dead_wood=True))
    whorls = ((0.70, 2.9, 5), (0.79, 2.6, 6), (0.88, 2.0, 5), (0.96, 1.25, 4))
    serial = 0
    for level, (f, span, count) in enumerate(whorls):
        for j in range(count):
            pos, rad, reach, _ = tg.point_at(trunk, f + rng.uniform(-0.012, 0.012))
            a = heading + tau * (j / count + level * 0.23) + rng.uniform(-0.15, 0.15)
            direction = (tg.radial(a) + Vector((0, 0, rng.uniform(-0.12, 0.05)))).normalized()
            length = span * rng.uniform(0.85, 1.12)
            path = tg.grow_path(pos - direction * rad * 0.5, direction, length, 4, rng, up=0.22, wobble=0.05)
            limb = tg.Limb(path, tg.taper(min(rad * 0.55, 0.11), 0.035, len(path), 0.8), reach,
                           "structural_branches", sides=(6, 4, 3), collar=0.25)
            skel.limbs.append(limb)
            for g in (0.62, 0.84, 1.0):
                if g < 1.0 and rng.random() < 0.25:
                    continue
                cpos, _, creach, ctan = tg.point_at(limb, g)
                serial += 1
                variants = (3, 0, 3) if rng.random() < 0.15 else ((2, 1, 1) if g == 1.0 else (0, 1, 0))
                skel.clusters.append(tg.Cluster(cpos, (ctan * 0.6 + veg.UP).normalized(),
                                                rng.uniform(1.3, 1.6) * (1.0 - 0.12 * level), creach, variants,
                                                seed * 1000 + serial, style="tuft", keep=2 if serial % 3 else 1,
                                                cards=3, tilt=(0.35, 1.05), aspect=0.95, arch=(-0.12, 0.05), cup=0.12))
    pos, _, reach, _ = tg.point_at(trunk, 1.0)
    for k in range(3):
        serial += 1
        skel.clusters.append(tg.Cluster(pos + Vector((0, 0, 0.1)), veg.UP, 1.1, reach, (2, 1), seed * 1000 + serial,
                                        style="tuft", cards=3, tilt=(0.4, 1.0), aspect=0.95, arch=(-0.1, 0.0)))
    tg.crown_pivots(skel, lift=-0.4, toward=0.4)
    return skel


def paint_pine(seed):
    pal = ap.palette((0.12, 0.27, 0.13), (0.24, 0.40, 0.18), (0.34, 0.22, 0.15), desaturate=0.12)
    pal["old"] = ap.lin((0.30, 0.27, 0.12))
    sheet = ap.Sheet(1024, np.random.default_rng(seed + 19))
    ap.twig_strip(sheet, pal["twig"])
    rng = np.random.default_rng(seed + 20)
    for region, young, old in zip(TUFT_REGIONS, (False, False, True, False), (False, False, False, True)):
        local = dict(pal)
        if old:
            local["tip"] = pal["old"]
        if region is TUFT_REGIONS[1]:
            local["deep"], local["tip"] = pal["mid"], pal["tip"] * 1.08
        ap.needle_tuft(sheet, region, local, rng, young=young)
    return sheet.finish(normal_strength=2.6)


def build_parana_pine(recipe, out_dir):
    seed = int(recipe["seed"])
    skel = pine_skeleton(seed)
    mats = _materials(recipe, skel, ap.paint_bark("plated", seed + 5, 1024, (0.36, 0.25, 0.18), 0.40, 0.35),
                      paint_pine(seed), "conifer")
    return veg.export_chain(out_dir, lambda lod: tg.mesh_level(recipe["id"], skel, lod, mats, TUFT_REGIONS),
                            LEVELS)


# --------------------------------------------------------------------------- Tree fern

def fern_skeleton(seed):
    rng = Random(seed)
    top = 1.7
    r1 = 0.14
    skel = tg.Skeleton(trunk_radius=r1, trunk_height=top, still_reach=0.9)
    for i in range(9):
        # A mantle of fibrous adventitious roots splays out and dives into the soil.
        a = i * tau / 9 + rng.uniform(-0.25, 0.25)
        ray = tg.radial(a)
        z_top = rng.uniform(0.25, 0.55)
        dist = rng.uniform(0.32, 0.50)
        pts = [ray * (dist * (1 - f) + r1 * 0.6 * f) + Vector((0, 0, -0.2 + (z_top + 0.2) * f ** 1.3))
               for f in (0.0, 0.33, 0.66, 1.0)]
        skel.limbs.append(tg.Limb(pts, [0.022, 0.03, 0.038, 0.045], 0.0, "roots", sides=(5, 4, 0), reach_rate=0.0))
    crook = tg.radial(rng.uniform(0, tau)) * 0.08
    zs = [-0.2 + (top + 0.2) * i / 7 for i in range(8)]
    pts = [Vector((0, 0, z)) + crook * sin(pi * z / top) for z in zs]
    radii = [r1 * (1.0 + 0.5 * max(0.0, 1 - (z + 0.2) / 0.7) ** 2) * (1 - 0.12 * max(z, 0) / top) for z in zs]
    trunk = tg.Limb(pts, radii, 0.0, "main_trunk", sides=(12, 8, 6), wraps=2,
                    profile=tg.lobed_trunk([], top, 0.0, seed))
    skel.limbs.append(trunk)
    crown, _, reach, _ = tg.point_at(trunk, 1.0)
    serial = 0
    tiers = ((9, 1.55, 1.95, 0.30, 0, 2), (6, 1.10, 1.45, 0.75, 0, 2), (5, 0.85, 1.1, -1.20, 1, 1), (3, 0.45, 0.6, 1.3, 2, 0))
    for count, l_min, l_max, pitch, variant, keep in tiers:
        offset = rng.uniform(0, tau)
        for i in range(count):
            a = offset + tau * i / count + rng.uniform(-0.2, 0.2)
            p = pitch + rng.uniform(-0.12, 0.12)
            direction = (tg.radial(a) * cos(p) + veg.UP * sin(p)).normalized()
            stipe_len = 0.12 if variant == 2 else rng.uniform(0.22, 0.32)
            stipe = tg.grow_path(crown + Vector((0, 0, -0.05)), direction, stipe_len, 2, rng, wobble=0.04)
            skel.limbs.append(tg.Limb(stipe, [0.028, 0.022, 0.018], reach, "secondary_branches",
                                      sides=(5, 4, 0) if variant != 2 else (4, 0, 0)))
            end, _, ereach, etan = tg.point_at(skel.limbs[-1], 1.0)
            serial += 1
            arch = (0.32, 0.48) if variant == 0 else ((0.05, 0.12) if variant == 1 else (0.9, 1.2))
            skel.clusters.append(tg.Cluster(end, etan, rng.uniform(l_min, l_max), ereach, (variant,),
                                            seed * 1000 + serial, style="frond", keep=keep, cards=1, aspect=0.40,
                                            arch=arch, cup=0.10 if variant != 1 else 0.02))
    tg.crown_pivots(skel, lift=0.2, toward=0.3)
    return skel


def paint_fern(seed):
    pal = ap.palette((0.16, 0.34, 0.11), (0.36, 0.52, 0.18), (0.26, 0.18, 0.11), desaturate=0.12)
    pal["dead"] = ap.lin((0.30, 0.20, 0.10))
    pal["dead_tip"] = ap.lin((0.42, 0.31, 0.16))
    sheet = ap.Sheet(1024, np.random.default_rng(seed + 31))
    ap.twig_strip(sheet, ap.lin((0.22, 0.17, 0.10)))
    rng = np.random.default_rng(seed + 32)
    ap.frond(sheet, FROND_REGIONS[0], pal, rng, pinnae=19)
    ap.frond(sheet, FROND_REGIONS[1], pal, rng, pinnae=17, dead=True)
    ap.frond(sheet, FROND_REGIONS[2], pal, rng, pinnae=15, young=True)
    return sheet.finish(normal_strength=2.4)


def build_tree_fern(recipe, out_dir):
    seed = int(recipe["seed"])
    skel = fern_skeleton(seed)
    mats = _materials(recipe, skel, ap.paint_bark("fibrous", seed + 13, 1024, (0.24, 0.17, 0.12), 0.65, 0.25),
                      paint_fern(seed), "tree_fern")
    return veg.export_chain(out_dir, lambda lod: tg.mesh_level(recipe["id"], skel, lod, mats, FROND_REGIONS),
                            LEVELS)
