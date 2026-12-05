"""The twenty-two geometry hair styles of the catalog, each composed from `hair` parts (ART-016).

Each builder fills a `ModuleMesh` for one LOD: 0 with strand cards, 1 with solid parts only. Lengths are
metres of drape from the scalp; head angles are radians from the front (positive toward the body's left).
"""

from math import pi

from mathutils import Vector

from . import hair as h
from .context import smooth


def _short(lift, locks, sweep, width=0.010, part=None, jitter=0.0, reach=0.10):
    def build(m, ctx, lod, rng):
        h.shell(m, ctx, lift, 16 if lod else 40, 4 if lod else 7)
        h.lying_locks(m, ctx, lift, locks, reach, sweep, lod, rng, width=width, part=part, jitter=jitter)
    return build


def _seat(ctx, lift, t, section, back=0.0):
    """(centre, axis) of a knot or bun sitting on the hair at the back of the head: its coil sinks a little
    into the hair under it instead of hovering, and faces out along the scalp's normal."""
    centre, normal = ctx.scalp(pi, t, lift(pi, t) + section * 0.55)
    return centre, tuple((normal + Vector((0.0, back, 0.0))).normalized())


def _swept_knot(m, ctx, lod, rng):
    lift = h.dome(0.005, 0.009)
    _short(lift, 40, 0.45)(m, ctx, lod, rng)
    h.coil(m, *_seat(ctx, lift, 0.55, 0.009), 0.016, 0.009, 1.3, lod)


def _clumped(lift, count, size):
    def build(m, ctx, lod, rng):
        h.shell(m, ctx, lift, 16 if lod else 40, 4 if lod else 7)
        h.blobs(m, ctx, lift, count, size, lod, rng)
    return build


def _hanging(lift, count, length, width, wave=0.0, curl=0.0, top=20, front=0.80, sectors=4):
    def build(m, ctx, lod, rng):
        h.shell(m, ctx, lift, 16 if lod else 36, 4 if lod else 7)
        h.lying_locks(m, ctx, lift, top, 0.05, 0.0, lod, rng, width=0.012, part=0.0)
        h.curtain(m, ctx, lift, length, lod, front=front, wave=wave or curl * 0.5)
        h.hanging_locks(m, ctx, lift, count, length, lod, rng, front=front, width=width, wave=wave, curl=curl,
                        stations=18 if curl else 12)
        h.masses(m, ctx, lift, length, lod, sectors=sectors, front=front, wave=wave)
    return build


def _tousled(m, ctx, lod, rng):
    lift = h.dome(0.007, 0.013)
    h.shell(m, ctx, lift, 16 if lod else 36, 4 if lod else 7)
    h.lying_locks(m, ctx, lift, 26, 0.10, 0.2, lod, rng, width=0.011, jitter=0.35)
    h.curtain(m, ctx, lift, 0.10, lod, front=0.95, wave=0.006)
    h.hanging_locks(m, ctx, lift, 34, 0.10, lod, rng, front=0.95, width=0.015, wave=0.006, t=(0.3, 0.8))
    h.masses(m, ctx, lift, 0.10, lod, sectors=3, front=0.95)


def _gathered(target, count=34):
    def build(m, ctx, lod, rng, lift=h.dome(0.004, 0.008)):
        h.shell(m, ctx, lift, 16 if lod else 36, 4 if lod else 7)
        h.gathered_locks(m, ctx, lift, count, target, lod, rng)
        return lift
    return build


def _single_braid(m, ctx, lod, rng):
    lift = _gathered((pi, 0.30))(m, ctx, lod, rng)
    root = h.back_point(ctx, 0.30, lift, 0.004)
    path = h.resample(ctx.drape(root, Vector((0.0, 0.5, -1.0)), 0.42, 0.020, hug=h.TAIL_HUG, spine=True), 24)
    h.braid(m, path, 0.020, lod)


def _over_hair(point):
    """Clearance of a braid's centre off the body: over the hair at the side of the head, its radius above
    the skin below the nape's hairline."""
    return 0.017 if point.z > 1.59 else 0.011


def _twin_braids(m, ctx, lod, rng):
    lift = h.dome(0.004, 0.008)
    h.shell(m, ctx, lift, 16 if lod else 36, 4 if lod else 7)
    h.lying_locks(m, ctx, lift, 34, 0.02, 0.0, lod, rng, width=0.012, part=0.0)
    for side in (1.0, -1.0):
        # Braided flat down the side of the head behind the ear, past the side of the neck, then forward over
        # the shoulder and down the chest, resting on each instead of hovering beside them.
        scalp = [ctx.scalp(side * angle, t, lift(side * angle, t) + 0.010)[0]
                 for angle, t in ((2.15, 0.42), (2.05, 0.24), (1.98, 0.06))]
        guide = scalp + [Vector((side * 0.070, 0.020, 1.55)), Vector((side * 0.115, -0.06, 1.45)),
                         Vector((side * 0.12, -0.105, 1.36)), Vector((side * 0.115, -0.115, 1.27))]
        path = [ctx.lean(ctx.clear(point, _over_hair(point)), _over_hair(point), 0.8)
                for point in h.resample(guide, 26)]
        path = [ctx.clear(point, _over_hair(point) * 0.85) for point in smooth(path, 4)]
        h.braid(m, path, 0.016, lod)


def _row_braids(m, ctx, lod, rng):
    """Seven rows braided flat to the scalp from the front hairline over the top to the nape."""
    for k in range(7):
        offset = (k - 3) * 0.2
        front = [ctx.scalp(offset, t, 0.003)[0] for t in (0.0, 0.2, 0.4, 0.6, 0.8, 0.95)]
        back = [ctx.scalp(pi - offset, t, 0.003)[0] for t in (0.95, 0.75, 0.55, 0.35, 0.18, 0.04)]
        h.braid(m, h.resample(front + back, 26), 0.0055, lod, tie=False)


def _locs(m, ctx, lod, rng):
    lift = h.dome(0.008, 0.012)
    h.shell(m, ctx, lift, 16 if lod else 36, 4 if lod else 7)
    count, sides = (8, 4) if lod else (34, 5)
    for i in range(count):
        angle = 0.75 + (2 * pi - 1.5) * (i + rng.uniform(0.2, 0.8)) / count
        angle = (angle + pi) % (2 * pi) - pi
        path = h.hanging_path(ctx, lift, angle, rng.uniform(0.25, 0.85), 0.24 * rng.uniform(0.85, 1.05),
                              wave=0.003, margin=0.010, count=6 if lod else 12)
        width = 0.012 if lod else 0.0068
        stations = [(p, width * (1 - 0.25 * j / len(path)), width * 0.9, h.carried(p.z)) for j, p in enumerate(path)]
        m.tube(stations, sides, axis=tuple(h.horizontal(angle)))


def _low_bun(m, ctx, lod, rng):
    lift = _gathered((pi, 0.16))(m, ctx, lod, rng)
    h.coil(m, *_seat(ctx, lift, 0.16, 0.012, back=0.5), 0.024, 0.012, 1.75, lod)


def _top_knot(m, ctx, lod, rng):
    lift = _gathered((pi, 0.88))(m, ctx, lod, rng)
    top, normal = ctx.scalp(pi, 0.88, lift(pi, 0.88) + 0.004)
    h.coil(m, top, tuple(normal), 0.021, 0.011, 1.6, lod)


def _ponytail(m, ctx, lod, rng):
    lift = _gathered((pi, 0.42))(m, ctx, lod, rng)
    h.tail(m, ctx, h.back_point(ctx, 0.42, lift, 0.006), 0.32, 0.019, lod)


def _half_tied(m, ctx, lod, rng):
    lift = h.dome(0.006, 0.011)
    h.shell(m, ctx, lift, 16 if lod else 36, 4 if lod else 7)
    h.gathered_locks(m, ctx, lift, 22, (pi, 0.62), lod, rng)
    h.curtain(m, ctx, lift, 0.17, lod, front=0.85, wave=0.005)
    h.hanging_locks(m, ctx, lift, 34, 0.17, lod, rng, front=0.85, width=0.016, wave=0.005, t=(0.15, 0.45))
    h.masses(m, ctx, lift, 0.17, lod, sectors=3, front=0.85, wave=0.005)
    h.tail(m, ctx, h.back_point(ctx, 0.62, lift, 0.005), 0.09, 0.012, lod, sheath=6)


def _shaved_sides_braid(m, ctx, lod, rng):
    lift = h.dome(0.005, 0.008)
    h.strip(m, ctx, lift, 8 if lod else 18, 3 if lod else 6, (0.62, 2.55), 0.30)
    root, _ = ctx.cast((0.0, 0.83, -0.55))
    path = h.resample(ctx.drape(root + Vector((0.0, 0.006, 0.0)), Vector((0.0, 0.4, -1.0)), 0.30, 0.018,
                                hug=h.TAIL_HUG, spine=True), 20)
    h.braid(m, path, 0.017, lod)


def _wrapped_tail(m, ctx, lod, rng):
    lift = _gathered((pi, 0.36))(m, ctx, lod, rng)
    h.tail(m, ctx, h.back_point(ctx, 0.36, lift, 0.007), 0.34, 0.019, lod, wraps=(0.3, 0.55, 0.8), wave=0.004)


STYLES = {
    "short_crop": _short(h.dome(0.0045, 0.0085), 40, 0.25),
    "swept_knot": _swept_knot,
    "side_part": _short(h.dome(0.005, 0.010), 42, 0.0, width=0.011, part=0.45),
    "textured_short": _short(h.dome(0.006, 0.012), 56, 0.15, width=0.008, jitter=0.35),
    "short_curls": _clumped(h.dome(0.007, 0.013), 120, 0.0065),
    "short_coils": _clumped(h.dome(0.009, 0.014), 155, 0.0058),
    "coily_crown": _clumped(h.dome(0.022, 0.050), 140, 0.009),
    "tousled_waves": _tousled,
    "shoulder_straight": _hanging(h.dome(0.006, 0.011), 44, 0.20, 0.018, sectors=3),
    "long_straight": _hanging(h.dome(0.006, 0.011), 44, 0.38, 0.020),
    "long_waves": _hanging(h.dome(0.007, 0.012), 44, 0.36, 0.020, wave=0.008),
    "long_curls": _hanging(h.dome(0.010, 0.016), 30, 0.28, 0.022, curl=0.009),
    "single_braid": _single_braid,
    "twin_braids": _twin_braids,
    "row_braids": _row_braids,
    "locs": _locs,
    "low_bun": _low_bun,
    "top_knot": _top_knot,
    "ponytail": _ponytail,
    "half_tied": _half_tied,
    "shaved_sides_braid": _shaved_sides_braid,
    "leather_wrapped_tail": _wrapped_tail,
}


def build(ctx, style, lod):
    m = h.ModuleMesh()
    STYLES[style](m, ctx, lod, h.rng_for(style))
    return m
