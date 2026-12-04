"""Buttressed South American broadleaf canopy trees (`env_tree_v1`: forest_tree_a, forest_tree_b).

Anatomy: plank buttresses and meandering surface roots that dip into the soil, a fluted,
gently S-curved trunk that forks into leaders, structural limbs in a Fibonacci spiral (with
one broken dead limb), secondary branches on the foliage twig strip, and clumped leaf sprays
in four tones (shaded mature, sunlit, young bronze-green tips, ageing leaves with holes).
"""

from math import cos, pi, radians, sin, tau, tan
from random import Random

import numpy as np
from mathutils import Vector

from . import atlas_paint as ap
from . import botanical_atlas as ba
from . import tree_grower as tg
from . import vegetation as veg

LEVELS = 3
REGIONS = tg.regions_grid(2, 2)  # 0 shaded mature, 1 sunlit, 2 young tips, 3 ageing


def _roots(skel, trunk_pt, r1, h, heading, rng):
    azimuths = []
    count = rng.randint(6, 7)
    for i in range(count):
        a = heading + i * tau / count + rng.uniform(-0.25, 0.25)
        azimuths.append(a)
        ray = tg.radial(a)
        side = Vector((-ray.y, ray.x, 0.0))
        reach = r1 * rng.uniform(3.0, 4.2) * (h / 10.0) ** 0.3
        top = rng.uniform(0.95, 1.6) * (h / 10.0) ** 0.5
        meander = rng.uniform(-0.15, 0.15) * reach
        pts, radii = [], []
        steps = 6
        for s in range(steps + 1):
            f = s / steps  # 0 = buried tip, 1 = trunk junction
            dist = reach * (1.0 - f) + r1 * 0.30 * f
            radius = r1 * (0.10 + 0.80 * f ** 1.7)
            # The plank profile stretches the section vertically (2.3 at the trunk); keep its
            # underside within the contract's 0.3 m sink.
            z = max(-0.22 + (top + 0.22) * f ** 2.6, -0.24 + radius * (1.0 + 1.3 * f))
            base = trunk_pt(max(z, 0.0))
            pts.append(Vector((base.x, base.y, 0.0)) + ray * dist + side * (meander * sin(pi * (1 - f)))
                       + Vector((0, 0, z)))
            radii.append(radius)
        # Plank buttress: thin sideways, tall vertically near the trunk, round where it dives.
        skel.limbs.append(tg.Limb(pts, radii, 0.0, "roots", sides=(6, 4, 3), reach_rate=0.0,
                                  profile=tg.ellipse_profile(0.34, 2.3)))
    for i in range(3):
        # Thin exposed surface roots snake outward, sinking into and re-emerging from the soil.
        a = heading + (i + 0.5) * tau / 3 + rng.uniform(-0.4, 0.4)
        ray, side = tg.radial(a), tg.radial(a + pi / 2)
        length = r1 * rng.uniform(4.5, 6.0)
        pts, radii = [], []
        for s in range(7):
            f = s / 6
            wave = sin(f * pi * 2.2 + i) * 0.05
            pts.append(ray * (r1 * 0.8 + length * f) + side * (sin(f * pi * 1.4 + a) * 0.18 * length * f)
                       + Vector((0, 0, -0.03 + 0.7 * wave - 0.20 * f ** 1.5)))
            radii.append(r1 * (0.24 - 0.14 * f))
        pts.reverse()
        radii.reverse()
        skel.limbs.append(tg.Limb(pts, radii, 0.0, "roots", sides=(5, 4, 0), reach_rate=0.0))
    return azimuths


def skeleton(shape, seed):
    rng = Random(seed)
    h = float(shape["height_m"])
    spread = float(shape["canopy_scale"])
    heading = rng.uniform(0.0, tau)
    lean = tg.radial(heading) * tan(radians(shape["lean_deg"]))
    perp = tg.radial(heading + pi / 2)
    fork = h * rng.uniform(0.44, 0.50)
    sway_phase = rng.uniform(0, tau)
    r1 = 0.040 * h

    def trunk_pt(z):
        t = z / h
        # The sway eases in from the ground so the buried base ring stays level (contract sink 0.3 m).
        # Tubes resample by arc length, so distant LODs see the first metre as one segment.
        ramp = min(max(t, 0.0) / 0.25, 1.0) ** 2
        return (Vector((0.0, 0.0, z)) + lean * h * max(t, 0.0) ** 1.4
                + perp * ramp * (0.035 * h * sin(pi * 1.3 * t + sway_phase) - 0.035 * h * sin(sway_phase)))

    def trunk_r(z):
        if z < 1.0:
            return r1 * (1.0 + 0.62 * ((1.0 - z) / 1.25) ** 2)
        return r1 * (1.0 - 0.36 * (z - 1.0) / (fork - 1.0))

    skel = tg.Skeleton(trunk_radius=r1, trunk_height=fork, still_reach=0.5 * fork)
    azimuths = _roots(skel, trunk_pt, r1, h, heading, rng)
    zs = [-0.25 + (fork + 0.25) * i / 11 for i in range(12)]
    trunk = tg.Limb([trunk_pt(z) for z in zs], [trunk_r(z) for z in zs], 0.0, "main_trunk", sides=(12, 8, 6),
                    wraps=2, profile=tg.lobed_trunk(azimuths, fork + 0.25, 0.55, seed))
    skel.limbs.append(trunk)

    # Leaders: the trunk forks into two or three ascending stems that carry most of the crown.
    leaders = []
    count = rng.choice((2, 3, 3))
    top_r = trunk_r(fork)
    for i in range(count):
        a = heading + 1.1 + i * tau / count + rng.uniform(-0.3, 0.3)
        direction = (tg.radial(a) * rng.uniform(0.55, 0.80) + veg.UP).normalized()
        start = trunk_pt(fork - 0.35 * top_r * 4)
        length = (h - fork) * rng.uniform(0.62, 0.78)
        pts = tg.grow_path(start, direction, length, 6, rng, up=0.05, wobble=0.07)
        leader = tg.Limb(pts, tg.taper(top_r * 0.80, top_r * 0.30, len(pts), 0.9), fork - 0.35 * top_r * 4 + 0.25,
                         "structural_branches", sides=(9, 6, 4), collar=0.0)
        leaders.append(leader)
        skel.limbs.append(leader)

    # Structural limbs spiral out from the leaders and the trunk top.
    hosts = [(trunk, f) for f in (0.74, 0.88, 0.96)] + [(ld, f) for ld in leaders for f in (0.35, 0.62, 0.88)]
    limbs = []
    golden = rng.uniform(0, tau)
    for index, (host, f) in enumerate(hosts):
        pos, rad, reach, tangent = tg.point_at(host, f)
        a = golden + index * 2.39996
        elevation = rng.uniform(0.25, 0.55) + 0.25 * f * (host is not trunk)
        direction = (tg.radial(a) * cos(elevation) + veg.UP * sin(elevation)).normalized()
        length = h * spread * rng.uniform(0.26, 0.38) * (1.15 if host is trunk else 1.0)
        pts = tg.grow_path(pos - direction * rad * 0.6, direction, length, 5, rng, up=-0.03, wobble=0.10)
        limb = tg.Limb(pts, tg.taper(min(rad * 0.62, 0.20 * h / 10), 0.035 * h / 10, len(pts), 0.8),
                       reach, "structural_branches", sides=(7, 5, 4), collar=0.18)
        limbs.append(limb)
        skel.limbs.append(limb)

    # A broken limb stub low on the trunk shows its splintered end grain.
    pos, rad, reach, _ = tg.point_at(trunk, rng.uniform(0.42, 0.55))
    a = heading + pi + rng.uniform(-0.6, 0.6)
    direction = (tg.radial(a) + Vector((0, 0, rng.uniform(0.0, 0.35)))).normalized()
    pts = tg.grow_path(pos - direction * rad * 0.5, direction, rad + h * rng.uniform(0.035, 0.05), 2, rng, wobble=0.05)
    skel.limbs.append(tg.Limb(pts, tg.taper(rad * 0.34, rad * 0.26, len(pts)), reach, "structural_branches",
                              sides=(7, 5, 0), collar=0.30, broken=True))
    # A bare, weathered dead snag pokes out of the crown.
    host = leaders[0]
    pos, rad, reach, tangent = tg.point_at(host, 0.5)
    direction = (tangent + tg.radial(heading + 2.0) * 1.2).normalized()
    pts = tg.grow_path(pos, direction, h * 0.16, 3, rng, up=0.02, wobble=0.12)
    skel.limbs.append(tg.Limb(pts, tg.taper(rad * 0.35, rad * 0.12, len(pts)), reach, "structural_branches",
                              sides=(5, 4, 0), collar=0.15, broken=True, dead_wood=True))

    _crown(skel, limbs, leaders, h, spread, rng, seed)
    tg.crown_pivots(skel, lift=0.05 * h, toward=0.45)
    return skel


def _variants(rng, height, tip):
    if rng.random() < 0.12:
        return (3, 0, 3)
    if tip and height > 0.5:
        return (2, 1, 1)
    if height > 0.35:
        return (1, 0, 1)
    return (0, 0, 3)


def _crown(skel, limbs, leaders, h, spread, rng, seed):
    s = h / 10.0
    serial = 0
    crown_top = max(p.z for limb in leaders for p in limb.points)
    span = max(crown_top - skel.trunk_height, 1.0)

    def add(pos, axis, reach, size, tip, keep):
        nonlocal serial
        serial += 1
        height = (pos.z - skel.trunk_height) / span
        skel.clusters.append(tg.Cluster(pos, axis.normalized(), size, reach, _variants(rng, height, tip),
                                        seed * 1000 + serial, keep=keep, cards=3))

    for limb in limbs + leaders:
        tip_pos, _, tip_reach, tip_dir = tg.point_at(limb, 1.0)
        add(tip_pos, tip_dir + Vector((0, 0, 0.5)), tip_reach, h * spread * rng.uniform(0.20, 0.25), True, 2)
        mid_pos, _, mid_reach, mid_dir = tg.point_at(limb, 0.68)
        add(mid_pos, mid_dir + Vector((0, 0, 0.8)), mid_reach, h * spread * rng.uniform(0.17, 0.20), False, 1)
        for f in (0.52, 0.82):
            if rng.random() < 0.25:
                continue
            pos, rad, reach, tangent = tg.point_at(limb, f)
            out = (tangent + tg.radial(rng.uniform(0, tau)) * rng.uniform(0.8, 1.1)
                   + Vector((0, 0, rng.uniform(0.1, 0.5)))).normalized()
            length = h * spread * rng.uniform(0.12, 0.17) * (1.1 - 0.3 * f)
            pts = tg.grow_path(pos, out, length, 2, rng, up=0.06, wobble=0.12)
            sec = tg.Limb(pts, tg.taper(max(0.014 * s, min(rad * 0.55, 0.06 * s)), 0.010 * s, len(pts)), reach,
                          "secondary_branches", sides=(5, 4, 0))
            skel.limbs.append(sec)
            cpos, _, creach, ctan = tg.point_at(sec, 1.0)
            add(cpos, ctan + Vector((0, 0, 0.35)), creach, h * spread * rng.uniform(0.18, 0.22), True,
                2 if serial % 2 else 1)


def paint_foliage(seed, leaf_srgb, alt_srgb, bark_srgb):
    pal = ap.palette(leaf_srgb, alt_srgb, tuple(min(1.0, c * 0.8) for c in bark_srgb))
    sheet = ap.Sheet(1024, np.random.default_rng(seed + 29))
    ap.twig_strip(sheet, pal["twig"])
    rng = np.random.default_rng(seed + 31)
    for region, kind in zip(REGIONS, ("mature", "sun", "young", "old")):
        ap.spray(sheet, region, pal, rng, kind=kind)
    return sheet.finish()


def build(recipe, out_dir):
    shape = recipe["sections"]["shape"]
    seed = int(recipe["seed"])
    skel = skeleton(shape, seed)
    bark_srgb = (shape["bark_r"], shape["bark_g"], shape["bark_b"])
    bark = ba.build_blender_maps(ap.paint_bark("furrowed", seed + 11, 1024, bark_srgb, 0.55, 0.45), rgba_keys=())
    leaf = (shape["leaf_r"], shape["leaf_g"], shape["leaf_b"])
    alt = (shape["leaf_alt_r"], shape["leaf_alt_g"], shape["leaf_alt_b"])
    foliage = ba.build_blender_maps(paint_foliage(seed, leaf, alt, bark_srgb), rgba_keys=("color",))
    woody, canopy = tg.parts_of(skel)
    mat_bark = veg.tag(ba.opaque_material(bark, f"{recipe['id']} Bark"), woody, "tree",
                       skel.trunk_radius, skel.trunk_height)
    mat_leaf = veg.tag(ba.mask_material(foliage, f"{recipe['id']} Foliage", cutoff=0.45), canopy, "tree")
    return veg.export_chain(out_dir, lambda lod: tg.mesh_level(recipe["id"], skel, lod, (mat_bark, mat_leaf), REGIONS),
                            LEVELS)
