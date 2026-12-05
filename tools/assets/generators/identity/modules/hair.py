"""Hair modules: a closed scalp shell plus each style's locks, braids, buns, coils and tails (ART-016).

Every style starts from the scalp shell fitted to the canonical head by ray casts and stops at the same
hairline (`identity.hairline`: down the nape, a sideburn, a tight arc over the ear) as the `scalp.*` overlay
layer under it; the shell's edge samples the texture's strand tips, so it breaks up into hair. Locks are
3-sided strand-card tubes, alpha-clipped, at LOD 0; LOD 1 keeps the shell and the solid parts and turns
hanging locks into a few solid masses. Hanging hair is draped from the scalp under gravity and pushed out of
the canonical body (`Canonical.drape`), so long hair clears the shoulders and the back; long styles add a
sheet behind the shoulders under their locks, and tied tails and braids lie on the nape and the back.
"""

from math import cos, pi, sin, tau

import numpy as np
from mathutils import Vector

from generators.humanoid.survivor.hair import _carried as carried

from .context import resample
from .mesh import ModuleMesh
from .texture import TIE_V

# The shell's inner surface sits this far inside the scalp so no skin shows at its edge.
INSET_M = 0.0015
EDGE_M = 0.0010
TIE = (TIE_V[0] + 0.01, TIE_V[1] - 0.01)
# Shells run the solid texture this many times round the head, so its strand tips break the hairline.
SHELL_REPEAT = 8
# The rim under a shell's edge samples the bare bottom of the fringe: the edge shows strand tips, not a wall.
RIM_V = (0.0, 0.002)
# A tied tail or braid rests on the hair and the nape: this far beyond its own radius, settling a share of the
# way back toward that distance at each step of its drape.
TAIL_CLEARANCE_M = 0.005
TAIL_HUG = 0.35
# Head angle (radians from the front) where the long-hair curtain starts on either side: behind the ears, so
# the sheet falls down the back and not over the shoulders like a cape.
CURTAIN_FRONT = 1.75
# Share of its full length the curtain keeps at its sides: its hem curves up from the spine like hair parting
# over the shoulder blades instead of ending in a level cut.
CURTAIN_SIDE_LENGTH = 0.70


def horizontal(angle):
    """The head's horizontal tangent at `angle` (toward increasing angle)."""
    return Vector((cos(angle), sin(angle), 0.0))


def rng_for(style):
    return np.random.default_rng(sum(map(ord, style)))


# --- Shell -------------------------------------------------------------------------------------------


def shell(m, ctx, lift, columns, rings, clear_ears=True):
    """Closed slab over the scalp: outer surface `lift(angle, t)` above it, inner surface just inside, both
    closed over the top of the head with fans and joined by a rim along the hairline."""
    angles = [(i / columns - 0.5) * tau for i in range(columns)]
    outer, inner = [], []
    for t in np.linspace(0.0, 0.965, rings):
        o_ring, i_ring = [], []
        for angle in angles:
            base, normal = ctx.scalp(angle, t, 0.0, clear_ears)
            skin = ctx.skin_at(base)
            o_ring.append(m.point(base + normal * lift(angle, t), skin))
            i_ring.append(m.point(base - normal * INSET_M, skin))
        outer.append(o_ring)
        inner.append(i_ring)
    m.grid(outer, (0.5, 1.0), (0.0, 0.88), repeat=SHELL_REPEAT)
    m.grid(inner, (0.5, 1.0), (0.0, 0.88), reverse=True, repeat=SHELL_REPEAT)
    _rim(m, inner[0], outer[0], True)
    top, normal = ctx.cast((0.0, 0.0, 1.0))
    m.fan(outer[-1], top + normal * lift(0.0, 1.0), "head", (0.5, 1.0), 0.88, False)
    m.fan(inner[-1], top - normal * INSET_M, "head", (0.5, 1.0), 0.88, True)
    return outer


def _rim(m, low, high, wrap):
    """Quads joining two matching rows of points (inner to outer), facing away from the shell."""
    n = len(low)
    for i in range(n if wrap else n - 1):
        k = (i + 1) % n
        m.face([low[i], low[k], high[k], high[i]],
               [(0.6, RIM_V[0]), (0.62, RIM_V[0]), (0.62, RIM_V[1]), (0.6, RIM_V[1])])


def even(thickness):
    return lambda angle, t: thickness * (0.35 + 0.65 * min(1.0, t / 0.15))


def dome(side, top):
    """Thickness rising from `side` at the hairline to `top` over the crown; at the front the hair builds
    up over a longer run so the hairline reads as growth, not a ledge, and at the hairline itself the shell is
    only a millimetre or so thick."""
    def lift(angle, t):
        run = 0.12 + 0.30 * max(0.0, cos(angle))
        ramp = min(1.0, t / run)
        # A constant floor keeps the thin front edge above the faceted scalp between its ray casts.
        return EDGE_M + (0.1 + 0.9 * ramp * ramp * (3 - 2 * ramp)) * (side + (top - side) * t ** 0.8)
    return lift


# --- Locks -------------------------------------------------------------------------------------------


def _lock(m, path, widths, depth, axis, lod, skin=None, sides=3):
    """A strand-card tube along `path` (root first); LOD 1 keeps no strand cards."""
    if lod:
        return
    stations = []
    for point, width in zip(path, widths):
        stations.append((point, width, depth, skin or carried(point.z)))
    m.tube(stations, sides, axis=axis, card=True)


def _taper(count, root, middle, tip):
    out = []
    for j in range(count):
        s = j / (count - 1)
        out.append(root + (middle - root) * min(1.0, s / 0.35) if s < 0.35 else middle + (tip - middle) * (s - 0.35) / 0.65)
    return out


def lying_locks(m, ctx, lift, count, reach, sweep, lod, rng, length=(0.92, 0.10), width=0.010, part=None, jitter=0.0):
    """Short locks lying on the shell from the crown toward the hairline, swept by `sweep` radians.

    With a `part` angle, locks fall away from the part line on either side."""
    for i in range(count):
        angle = (i / count - 0.5) * tau + rng.uniform(-0.05, 0.05)
        start, end = length[0] - rng.uniform(0.0, 0.08), max(0.0, length[1] - reach * rng.uniform(0.0, 1.0))
        bend = (sweep if part is None else (0.35 if angle > part else -0.35)) + rng.uniform(-jitter, jitter)
        points = []
        for j in range(7):
            s = j / 6
            a = angle + bend * s ** 1.3 + 0.04 * sin(i * 1.7 + s * 3)
            t = start + (end - start) * s
            point, _ = ctx.scalp(a, t, lift(a, t) + 0.0012 + 0.0016 * sin(pi * s))
            points.append(point)
        _lock(m, points, _taper(7, width * 0.5, width, width * 0.35), 0.0016, horizontal(angle), lod, "head")


def _root(ctx, lift, angle, t):
    point, normal = ctx.scalp(angle, t, lift(angle, t) + 0.0015)
    below, _ = ctx.scalp(angle, max(0.0, t - 0.08), lift(angle, t) + 0.0015)
    return point, (below - point).normalized(), normal


def hanging_path(ctx, lift, angle, t, length, wave=0.0, curl=0.0, margin=0.007, count=12):
    """A lock from the scalp at (`angle`, `t`) hanging `length` metres, with optional waves or curls."""
    start, heading, _ = _root(ctx, lift, angle, t)
    path = resample(ctx.drape(start, heading, length, margin), count)
    side = horizontal(angle)
    out = []
    for j, point in enumerate(path):
        s = j / (count - 1)
        grow = min(1.0, s * 2.5)
        offset = side * (wave * sin(tau * s * length / 0.07)) * grow
        if curl:
            radial = Vector((point.x, point.y - 0.01, 0.0)).normalized()
            phase = tau * s * length / 0.06
            offset += (side * cos(phase) + radial * sin(phase)) * curl * grow
        out.append(ctx.clear(point + offset, margin * 0.8))
    return out


def hanging_locks(m, ctx, lift, count, length, lod, rng, front=0.85, width=0.016, wave=0.0, curl=0.0, t=(0.25, 0.75),
                  stations=12):
    """Locks around the sides and back (head angles beyond `front` radians) hanging to `length` metres."""
    for i in range(count):
        angle = front + (tau - 2 * front) * (i + rng.uniform(0.2, 0.8)) / count
        angle = (angle + pi) % tau - pi
        start_t = rng.uniform(*t)
        reach = length * rng.uniform(0.85, 1.05) * (1.0 - 0.25 * max(0.0, cos(angle)))
        path = hanging_path(ctx, lift, angle, start_t, reach, wave, curl, count=stations)
        widths = _taper(len(path), width * 0.6, width, width * 0.35)
        _lock(m, path, widths, 0.0022, horizontal(angle), lod)


def _inward(point):
    """Horizontal unit vector from `point` toward the head's vertical axis."""
    toward = Vector((-point.x, 0.016 - point.y, 0.0))
    return toward.normalized() if toward.length > 1e-6 else Vector((0.0, 0.0, 0.0))


def _spread(row, gap=0.0015):
    """Move a sheet row's point off its neighbour where clearing the body pushed both onto one spot (in the
    hollow between neck and shoulder), which would weld into a zero-area triangle."""
    for i in range(1, len(row)):
        if (row[i] - row[i - 1]).length >= gap:
            continue
        ahead = row[i + 1] if i + 1 < len(row) else row[i - 1] + (row[i - 1] - row[i - 2])
        row[i].xyz = row[i - 1].lerp(ahead, 0.5)


def curtain(m, ctx, lift, length, lod, front=0.85, wave=0.0, columns=19, rows=9, thickness=0.004):
    """LOD 0: a closed sheet of hair under the hanging locks round the sides and back, so long hair reads as
    a mass instead of strings over skin; its bottom samples the strand tips, so it ends ragged."""
    if lod:
        return
    # Behind the shoulders only: hair over the front of a shoulder is the hanging locks' job, a sheet there
    # lies on it like a collar.
    front = max(front, CURTAIN_FRONT)
    span = tau - 2 * front
    # From the right side round the back to the left, so the outer sheet faces away from the head.
    angles = [((front + span * (columns - 1 - i) / (columns - 1)) + pi) % tau - pi for i in range(columns)]
    paths = []
    for angle in angles:
        back = max(0.0, -cos(angle))
        reach = length * 0.88 * (CURTAIN_SIDE_LENGTH + (1.0 - CURTAIN_SIDE_LENGTH) * back)
        # Clear of the shoulder blades, which move with the arms and would poke through a closer sheet.
        paths.append(hanging_path(ctx, lift, angle, 0.30, reach, wave, 0.0, margin=0.012, count=rows))
    for j in range(rows):
        _spread([path[j] for path in paths])
    outer = [[m.point(path[j], carried(path[j].z)) for path in paths] for j in range(rows)]
    inner = [[m.point(path[j] + _inward(path[j]) * thickness, carried(path[j].z)) for path in paths]
             for j in range(rows)]
    m.grid(outer, (0.5, 1.0), (0.88, 0.0), wrap=False, repeat=3)
    m.grid(inner, (0.5, 1.0), (0.88, 0.0), wrap=False, reverse=True, repeat=3)
    _rim(m, inner[0], outer[0], False)
    _rim(m, outer[-1], inner[-1], False)
    _rim(m, [row[0] for row in outer], [row[0] for row in inner], False)
    _rim(m, [row[-1] for row in inner], [row[-1] for row in outer], False)


def masses(m, ctx, lift, length, lod, sectors=3, front=0.85, wave=0.0):
    """LOD 1 stand-ins for hanging locks: one solid flat mass per sector of the back and sides."""
    if not lod:
        return
    for k in range(sectors):
        angle = front + (tau - 2 * front) * (k + 0.5) / sectors
        angle = (angle + pi) % tau - pi
        path = hanging_path(ctx, lift, angle, 0.35, length * 0.95, wave, 0.0, margin=0.012, count=6)
        width = 0.75 * (tau - 2 * front) / sectors * 0.085
        stations = [(p, width * (1 - 0.45 * j / 5), 0.010 * (1 - 0.4 * j / 5), carried(p.z)) for j, p in enumerate(path)]
        m.tube(stations, 6, axis=horizontal(angle))


def gathered_locks(m, ctx, lift, count, target, lod, rng, width=0.011):
    """Locks combed from the hairline to a gathering point (`target` angle, t) over the shell."""
    goal_angle, goal_t = target
    for i in range(count):
        angle = (i / count - 0.5) * tau + rng.uniform(-0.04, 0.04)
        if abs(((angle - goal_angle) + pi) % tau - pi) < 0.35:
            continue
        points = []
        delta = ((goal_angle - angle) + pi) % tau - pi
        for j in range(7):
            s = j / 6
            a = angle + delta * s ** 1.6
            tt = 0.02 + (goal_t - 0.02) * s
            point, _ = ctx.scalp(a, tt, lift(a, tt) + 0.0012 + 0.0012 * sin(pi * s))
            points.append(point)
        _lock(m, points, _taper(7, width * 0.7, width, width * 0.5), 0.0014, horizontal(angle), lod, "head")


# --- Solid parts ----------------------------------------------------------------------------------------


def braid(m, path, width, lod, tie=True):
    """A three-strand braid along `path`: crossing strands swell it on alternate sides; a tie and tuft end it."""
    count = len(path)
    stations = []
    for j, point in enumerate(path):
        s = j / (count - 1)
        phase = pi * j / 2
        taper = 1 - 0.35 * s
        stations.append((point, width * taper * (0.84 + 0.16 * abs(cos(phase))),
                         width * 0.72 * taper * (0.86 + 0.14 * abs(sin(phase))), carried(point.z)))
    sides = 4 if lod else 6
    if lod:
        stations = stations[::3] + ([stations[-1]] if (count - 1) % 3 else [])
    m.tube(stations, sides)
    if tie:
        end, before = path[-1], path[-2]
        ahead = (end - before).normalized()
        w = width * 0.6
        m.tube([(end - ahead * 0.004, w, w * 0.8, carried(end.z)), (end + ahead * 0.006, w, w * 0.8, carried(end.z))],
               sides, v_span=TIE)
        tip = end + ahead * 0.008
        m.tube([(tip, w * 0.8, w * 0.6, carried(end.z)), (tip + ahead * 0.02, w * 1.1, w * 0.8, carried(end.z)),
                (tip + ahead * 0.04, w * 0.3, w * 0.25, carried(end.z))], sides)


def coil(m, centre, axis, radius, section, turns, lod, skin="head"):
    """A coiled bun or knot around `axis` at `centre`."""
    axis = Vector(axis).normalized()
    u = axis.orthogonal().normalized()
    v = axis.cross(u)
    steps = 14 if lod else 40
    stations = []
    for j in range(steps):
        s = j / (steps - 1)
        a = tau * turns * s
        r = radius * (1 - 0.55 * s)
        point = centre + (u * cos(a) + v * sin(a)) * r + axis * (0.010 * s)
        size = section * (1 - 0.3 * s)
        stations.append((point, size, size * 0.92, skin))
    m.tube(stations, 4 if lod else 6, axis=tuple(axis))
    core = [(centre - axis * 0.004, radius * 0.75, radius * 0.75, skin), (centre + axis * 0.010, radius * 0.8, radius * 0.8, skin),
            (centre + axis * 0.020, radius * 0.35, radius * 0.35, skin)]
    m.tube(core, 5 if lod else 8, axis=tuple(u))


def blobs(m, ctx, lift, count, size, lod, rng, t_range=(0.05, 0.97), clear_ears=True):
    """Coil clumps over the shell: small solid lumps that break its silhouette."""
    total = count // 8 if lod else count
    for i in range(total):
        angle = rng.uniform(-pi, pi)
        t = rng.uniform(*t_range)
        point, normal = ctx.scalp(angle, t, lift(angle, t), clear_ears)
        r = size * rng.uniform(0.7, 1.2)
        side = horizontal(angle)
        stations = [(point - normal * r * 0.5, r * 0.55, r * 0.55, "head"), (point + normal * r * 0.15, r, r * 0.9, "head"),
                    (point + normal * r * 0.7, r * 0.45, r * 0.4, "head")]
        m.tube(stations, 3 if lod else 5, axis=tuple(side))


def strip(m, ctx, lift, rows, columns, elevations, half_width):
    """A closed slab along the head's midline, front hairline to the back, `half_width` radians wide."""
    outer, inner = [], []
    for j in range(rows):
        phi = elevations[0] + (elevations[1] - elevations[0]) * j / (rows - 1)
        o_row, i_row = [], []
        for i in range(columns + 1):
            psi = -half_width + 2 * half_width * i / columns
            direction = (sin(psi), -cos(phi) * cos(psi), sin(phi) * cos(psi))
            base, normal = ctx.cast(direction)
            edge = 1 - abs(2 * i / columns - 1) ** 4
            o_row.append(m.point(base + normal * lift(0.0, 0.25 + 0.75 * edge), "head"))
            i_row.append(m.point(base - normal * INSET_M, "head"))
        outer.append(o_row)
        inner.append(i_row)
    m.grid(outer, (0.5, 1.0), (0.0, 0.88), wrap=False)
    m.grid(inner, (0.5, 1.0), (0.0, 0.88), wrap=False, reverse=True)
    _rim(m, inner[0], outer[0], False)
    _rim(m, outer[-1], inner[-1], False)
    _rim(m, [row[0] for row in outer], [row[0] for row in inner], False)
    _rim(m, [row[-1] for row in inner], [row[-1] for row in outer], False)
    return outer


def tail(m, ctx, root, length, width, lod, wraps=(), wave=0.0, sheath=10):
    """A gathered tail from `root` at the back of the head, lying on the occiput and the nape (`hug`) instead
    of hanging clear of them; at LOD 0 strand cards round it break its outline and split its end into tips."""
    start = Vector(root)
    margin = width * 0.8 + TAIL_CLEARANCE_M
    path = resample(ctx.drape(start, Vector((0.0, 0.6, -1.0)), length, margin, hug=TAIL_HUG, spine=True),
                    6 if lod else 14)
    count = len(path)
    stations = []
    for j, point in enumerate(path):
        s = j / (count - 1)
        sway = Vector((wave * sin(tau * s * 2.2), 0.0, 0.0)) * min(1.0, s * 3)
        size = width * (0.75 + 0.45 * sin(pi * min(1.0, s * 1.4))) * (1 - 0.55 * s ** 2)
        stations.append((point + sway, size, size * 0.8, carried(point.z)))
    m.tube(stations, 5 if lod else 7)
    tie_at = [0.0] + list(wraps)
    for s in tie_at:
        j = min(count - 2, int(round(s * (count - 1))))
        a, b = Vector(stations[j][0]), Vector(stations[j + 1][0])
        ahead = (b - a).normalized()
        w = stations[j][1] * 1.08
        m.tube([(a - ahead * 0.004, w, w * 0.82, stations[j][3]), (a + ahead * 0.007, w, w * 0.82, stations[j][3])],
               5 if lod else 7, v_span=TIE)
    if not lod:
        _sheath(m, stations, sheath)
    return path


def _sheath(m, stations, count):
    """Strand-card locks running along a tail's surface from just below its tie, past its end into tips."""
    frames = []
    for j, (centre, width, depth, skin) in enumerate(stations):
        centre = Vector(centre)
        ahead = Vector(stations[min(j + 1, len(stations) - 1)][0]) - Vector(stations[max(j - 1, 0)][0])
        tangent = ahead.normalized()
        broad = Vector((1.0, 0.0, 0.0)) - tangent * tangent.x
        broad = broad.normalized() if broad.length > 1e-6 else tangent.orthogonal().normalized()
        frames.append((centre, tangent, broad, tangent.cross(broad).normalized(), width, depth, skin))
    for k in range(count):
        angle = tau * (k + 0.5) / count
        path, skins = [], []
        for centre, tangent, broad, normal, width, depth, skin in frames[1:]:
            path.append(centre + broad * (width * 0.92 * cos(angle)) + normal * (depth * 0.92 * sin(angle)))
            skins.append(skin)
        tangent = frames[-1][1]
        path.append(path[-1] + tangent * (0.018 + 0.012 * ((k * 7) % 5) / 4))
        widths = _taper(len(path), 0.006, 0.009, 0.004)
        stations = [(point, w, 0.0016, skins[min(j, len(skins) - 1)]) for j, (point, w) in enumerate(zip(path, widths))]
        m.tube(stations, 3, axis=tuple(frames[0][2]), card=True)


def back_point(ctx, t, lift, offset=0.003):
    point, _ = ctx.scalp(pi, t, lift(pi, t) + offset)
    return point
