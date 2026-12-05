"""Hair modules: a closed scalp shell plus each style's locks, braids, buns, coils and tails (ART-016).

Every style starts from the scalp shell fitted to the canonical head by ray casts and stops at the same
hairline (`identity.hairline`: down the nape, a sideburn, a tight arc over the ear) as the `scalp.*` overlay
layer under it; the shell's edge samples the texture's strand tips, so it breaks up into hair. At LOD 0 the
shell is a shadowed base under thin layers of fur (the beard's technique, `beard.fur`) combed toward the
hairline or, for tied styles, back from it, so the scalp reads as hair growing out of it instead of a
helmet; hanging locks and tails are fur locks, lying locks strand cards, all alpha-clipped. LOD 1 keeps the bare shell and the solid parts
and turns hanging locks into a few solid masses. Hanging hair is draped from the scalp under gravity and pushed out of
the canonical body (`Canonical.drape`), so long hair clears the shoulders and the back; long styles add a
sheet behind the shoulders under their locks, and tied tails and braids lie on the nape and the back.
"""

from math import atan2, copysign, cos, pi, sin, tau

import numpy as np
from mathutils import Vector

from generators.humanoid.survivor.hair import _carried as carried

from .context import SKULL_CENTRE, resample, smooth
from .mesh import FUR, WHITE, ModuleMesh, seam_rounds
from .texture import FRINGE_V, TIE_V

# The shell's inner surface sits this far inside the scalp so no skin shows at its edge.
INSET_M = 0.0015
EDGE_M = 0.0010
TIE = (TIE_V[0] + 0.01, TIE_V[1] - 0.01)
# Shells run the opaque hair this many times round the head: its strands about a third of a millimetre wide
# and its locks a few centimetres, its strand tips breaking the hairline.
SHELL_REPEAT = 3
# The rim under a shell's edge samples the bare bottom of the fringe: the edge shows strand tips, not a wall.
RIM_V = (0.0, 0.002)
# The shell's first band, from the hairline (t = 0) to here, holds the strand tips.
HAIRLINE_BAND = 0.025
# Fur over the shell: hairs combed toward the hairline or away from it (tied styles).
DOWN, BACK = 1.0, -1.0
SCALP_FUR_LAYERS = 4
SCALP_BASE_SHADE = 0.78
SCALP_FUR_ROOT_M = 0.0005
SCALP_FUR_GAP_M = 0.0004
SCALP_FUR_DEPTH_M = 0.0045
SCALP_FUR_SHADE = (0.78, 1.0)
SCALP_FUR_OUTER_DENSITY = 0.72
# Metres one repeat of the fur tile covers on the scalp: longer combed hairs than a beard's.
SCALP_TILE_M = 0.08
# Toward the hairline (shell t below this) the layers sink onto the shell.
SCALP_FUR_RAMP_T = 0.10
# Below the hairline (this far at the front, a quarter of it at the nape) the fur thins out onto the skin,
# keeping only its strongest hairs there (density times `SCALP_FUR_FRINGE_ALPHA`), just over the skin. The
# fringe counts as `SCALP_FUR_FRINGE_T` below the hairline for the fade.
SCALP_FUR_FRINGE_M = 0.003
SCALP_FUR_FRINGE_T = 0.02
SCALP_FUR_FRINGE_ALPHA = 0.5
SCALP_FUR_FRINGE_LIFT_M = 0.0004
# Locks and tails: a core in the solid hair's shadowed shade wrapped in fur tubes whose hairs run down them,
# the tile stretched along (across, along metres) so they run long.
LOCK_TILE_M = (0.04, 0.20)
LOCK_SHADE = (0.66, 1.0)
LOCK_CORE_SHADE = 0.70
LOCK_OUTER_DENSITY = 0.74
LOCK_LAYERS = 2
# A hanging lock's section: half-width and half-depth as shares of its width (a broad, flat lock), its fur
# this deep.
LOCK_BROAD = 0.85
LOCK_DEEP = 0.25
LOCK_FUR_M = 0.0035
# Waved and curled locks keep a station at least every this many metres, so waves stay round.
LOCK_STEP_M = 0.016
# The long-hair sheet under the locks, in shadow; strand cards lying on the scalp's fur.
CURTAIN_SHADE = 0.80
LYING_SHADE = 0.90
# Layers each a closed slab this thin; outer layers show hairs rooted further back (tile shift per metre).
SKIN_M = 0.00006
COMB = 0.9
# A tied tail or braid rests on the hair and the nape: this far beyond its own radius, settling a share of the
# way back toward that distance at each step of its drape.
TAIL_CLEARANCE_M = 0.005
TAIL_HUG = 0.35
# A tail's fur reaches past its solid tube's size, so the tail stays as full as its old strand-card sheath.
TAIL_FUR_LAYERS = 3
TAIL_FUR_M = 0.006
TAIL_FUR_SPREAD = 1.3
# Head angle (radians from the front) where the long-hair curtain starts on either side: behind the ears, so
# the sheet falls down the back and not over the shoulders like a cape.
CURTAIN_FRONT = 1.75
# Hanging hair keeps out of the face: this many radians either side of the front (the eyes and the cheeks'
# front), from the chin to the brow, fading over FACE_FADE metres above and below.
FACE_GUARD = 0.96
FACE_TOP, FACE_BOTTOM, FACE_FADE = 1.76, 1.47, 0.05
# Share of its full length the curtain keeps at its sides: its hem curves up from the spine like hair parting
# over the shoulder blades instead of ending in a level cut.
CURTAIN_SIDE_LENGTH = 0.70


def horizontal(angle):
    """The head's horizontal tangent at `angle` (toward increasing angle)."""
    return Vector((cos(angle), sin(angle), 0.0))


def rng_for(style):
    return np.random.default_rng(sum(map(ord, style)))


# --- Shell -------------------------------------------------------------------------------------------


def shell(m, ctx, lift, columns, rings, lod, flow=DOWN, clear_ears=True):
    """Closed slab over the scalp: outer surface `lift(angle, t)` above it, inner surface just inside, both
    closed over the top of the head with fans and joined by a rim along the hairline. Its first band is
    short, so the strand tips at its edge are a few millimetres long. At LOD 0 it is the shadowed base under
    layers of fur combed along `flow` (`scalp_fur`)."""
    fur = 0 if lod else SCALP_FUR_LAYERS
    angles = [(i / columns - 0.5) * tau for i in range(columns)]
    ts = np.concatenate(([0.0, HAIRLINE_BAND], np.linspace(HAIRLINE_BAND * 3, 0.965, rings - 1)))
    rows = np.concatenate(([0.0, FRINGE_V + 0.01], np.linspace(FRINGE_V + 0.03, 0.88, rings - 1)))
    shade = (SCALP_BASE_SHADE,) * 3 + (1.0,) if fur else WHITE
    outer, inner, bases, normals, skins = [], [], [], [], []
    for t in ts:
        o_ring, i_ring, b_ring, n_ring, s_ring = [], [], [], [], []
        for angle in angles:
            base, normal = ctx.scalp(angle, t, 0.0, clear_ears)
            skin = ctx.skin_at(base)
            o_ring.append(m.point(base + normal * lift(angle, t), skin, shade))
            i_ring.append(m.point(base - normal * INSET_M, skin, shade))
            b_ring.append(base + normal * lift(angle, t))
            n_ring.append(normal)
            s_ring.append(skin)
        outer.append(o_ring)
        inner.append(i_ring)
        bases.append(b_ring)
        normals.append(n_ring)
        skins.append(s_ring)
    m.grid(outer, (0.0, 1.0), repeat=SHELL_REPEAT, v_rows=rows)
    m.grid(inner, (0.0, 1.0), reverse=True, repeat=SHELL_REPEAT, v_rows=rows)
    _rim(m, inner[0], outer[0], True)
    top, normal = ctx.cast((0.0, 0.0, 1.0))
    m.fan(outer[-1], top + normal * lift(0.0, 1.0), "head", (0.0, 1.0), 0.88, False, color=shade)
    m.fan(inner[-1], top - normal * INSET_M, "head", (0.0, 1.0), 0.88, True, color=shade)
    if fur:
        below = [_below_hairline(ctx, angle, clear_ears) for angle in angles]
        pre = np.full(columns, -SCALP_FUR_FRINGE_T)
        scalp_fur(m, [[p for p, _ in below]] + bases, [[n for _, n in below]] + normals,
                  [[ctx.skin_at(p) for p, _ in below]] + skins,
                  np.vstack((pre, np.repeat(ts[:, None], columns, axis=1))), flow, fur)
    return outer


def _below_hairline(ctx, angle, clear_ears):
    """(point, normal) just over the skin a few millimetres below the hairline at `angle`, down the scalp
    (further at the front than at the nape): where the fur thins out onto the skin. Found on the surface
    nearest a step past the hairline, not by a ray, which below the nape would meet the shoulders."""
    edge, normal = ctx.scalp(angle, 0.0, 0.0, clear_ears)
    above, _ = ctx.scalp(angle, HAIRLINE_BAND, 0.0, clear_ears)
    step = SCALP_FUR_FRINGE_M * (0.25 + 0.75 * max(0.0, cos(angle)))
    location, found, _, _ = ctx.tree.find_nearest(edge + (edge - above).normalized() * step)
    if location is None:
        return edge + normal * SCALP_FUR_FRINGE_LIFT_M, normal
    found = found if found.dot(normal) > 0 else -found
    return location + found * SCALP_FUR_FRINGE_LIFT_M, found


def _smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def scalp_fur(m, bases, normals, skins, ts, flow, layers):
    """Layers of fur over the shell's outer surface, like a beard's (`beard.fur`): hairs combed toward the
    hairline (`DOWN`) or away from it (`BACK`), the outer layers sparser, lighter and combed further, all of
    them sinking toward the shell near the hairline and thinning out past it onto the skin (`ts`, each
    point's place from the hairline, negative below it). Each layer is a closed slab open at the crown
    (where the shell's own hair shows) and at its lower edge, joined there by rims."""
    bases = np.array([[tuple(p) for p in ring] for ring in bases])
    normals = np.array([[tuple(n) for n in ring] for ring in normals])
    rows, count = bases.shape[:2]
    closed = np.concatenate((bases, bases[:, :1]), axis=1)
    perimeters = np.linalg.norm(np.diff(closed, axis=1), axis=2).sum(axis=1)
    rounds = seam_rounds(perimeters, SCALP_TILE_M)
    along = np.concatenate((np.zeros((1, count)), np.cumsum(np.linalg.norm(np.diff(bases, axis=0), axis=2), axis=0)))
    grow = _smooth(ts / SCALP_FUR_RAMP_T)
    fade = _smooth((ts + SCALP_FUR_FRINGE_T) / (2 * SCALP_FUR_FRINGE_T))
    for k in range(layers):
        level = k / max(layers - 1, 1)
        lowest = SCALP_FUR_ROOT_M + k * SCALP_FUR_GAP_M
        heights = lowest + (SCALP_FUR_DEPTH_M - lowest) * level * grow
        shade = SCALP_FUR_SHADE[0] + (SCALP_FUR_SHADE[1] - SCALP_FUR_SHADE[0]) * level ** 0.8
        density = 1.0 - (1.0 - SCALP_FUR_OUTER_DENSITY) * level
        alpha = density * (SCALP_FUR_FRINGE_ALPHA + (1 - SCALP_FUR_FRINGE_ALPHA) * fade)
        rings = {}
        for side, drop in (("outer", 0.0), ("inner", SKIN_M)):
            rings[side] = [[m.point(Vector(bases[j, i] + normals[j, i] * (heights[j, i] - drop)), skins[j][i],
                                    (shade, shade, shade, float(alpha[j, i])))
                            for i in range(count)] for j in range(rows)]

        def uv(j, i):
            return (rounds[j] * i / count,
                    (flow * along[j, i % count] + COMB * heights[j, i % count]) / SCALP_TILE_M)

        o, d = rings["outer"], rings["inner"]
        for j in range(rows - 1):
            for i in range(count):
                n = (i + 1) % count
                coords = [uv(j, i), uv(j, i + 1), uv(j + 1, i + 1), uv(j + 1, i)]
                m.face([o[j][i], o[j][n], o[j + 1][n], o[j + 1][i]], coords, material=FUR)
                m.face([d[j + 1][i], d[j + 1][n], d[j][n], d[j][i]], coords[::-1], material=FUR)
        for j, outward in ((0, True), (rows - 1, False)):
            for i in range(count):
                n = (i + 1) % count
                ids = [d[j][i], d[j][n], o[j][n], o[j][i]] if outward else [o[j][i], o[j][n], d[j][n], d[j][i]]
                m.face(ids, [uv(j, i), uv(j, i + 1), uv(j, i + 1), uv(j, i)], material=FUR)


def _rim(m, low, high, wrap):
    """Quads joining two matching rows of points (inner to outer), facing away from the shell."""
    n = len(low)
    for i in range(n if wrap else n - 1):
        k = (i + 1) % n
        m.face([low[i], low[k], high[k], high[i]],
               [(0.2, RIM_V[0]), (0.24, RIM_V[0]), (0.24, RIM_V[1]), (0.2, RIM_V[1])])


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
    """A strand-card tube along `path` (root first), in the fur's mid shade so it lies in the hair instead
    of striping it; LOD 1 keeps no strand cards."""
    if lod:
        return
    stations = []
    for point, width in zip(path, widths):
        stations.append((point, width, depth, skin or carried(point.z)))
    m.tube(stations, sides, axis=axis, card=True, color=(LYING_SHADE,) * 3 + (1.0,))


def fur_lock(m, outline, sides, layers, inset, tile=LOCK_TILE_M, axis=(1.0, 0.0, 0.0), core=LOCK_CORE_SHADE,
             shade=LOCK_SHADE, outer_density=LOCK_OUTER_DENSITY):
    """A lock, tail or hanging mass that reads as hair: a core of solid hair in shadow, `inset` inside its
    `outline` (centre, half-width, half-depth, skin per station), wrapped in `layers` fur tubes out to the
    outline, the outer ones sparser and lighter, their hairs running down it from the first station."""
    def stations(cut, floor):
        # Each tube keeps its own least size, so tubes never meet at the tip (they would weld).
        return [(c, max(w - cut, floor), max(d - cut, floor), skin) for c, w, d, skin in outline]

    m.tube(stations(inset, 0.0008), sides, v_span=(0.88, 0.0), axis=axis, color=(core,) * 3 + (1.0,))
    for k in range(layers):
        level = (k + 1) / layers
        tone = shade[0] + (shade[1] - shade[0]) * level ** 0.8
        alpha = 1.0 - (1.0 - outer_density) * level
        m.fur_tube(stations(inset * (1 - level), 0.0012 + 0.0005 * k), sides, tile, (tone, tone, tone, alpha), axis)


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


def _off_face(ctx, point, margin):
    """`point` turned about the head's vertical axis out of the face's sector, back onto the skin beside it:
    a lock frames the face instead of hanging over the eyes and the mouth."""
    guard = FACE_GUARD * max(0.0, min(1.0, (FACE_TOP - point.z) / FACE_FADE, (point.z - FACE_BOTTOM) / FACE_FADE))
    azimuth = atan2(point.x - SKULL_CENTRE.x, SKULL_CENTRE.y - point.y)
    if abs(azimuth) >= guard:
        return point
    turned = copysign(guard, azimuth or 1.0)
    axis = Vector((SKULL_CENTRE.x, SKULL_CENTRE.y, point.z))
    out = Vector((sin(turned), -cos(turned), 0.0))
    hit, _, _, _ = ctx.tree.ray_cast(axis, out)
    return point if hit is None else hit + out * margin


def hanging_path(ctx, lift, angle, t, length, wave=0.0, curl=0.0, margin=0.007, count=12):
    """A lock from the scalp at (`angle`, `t`) hanging `length` metres, with optional waves or curls."""
    start, heading, _ = _root(ctx, lift, angle, t)
    # Down the side of the head, never forward: rooted near the crown in the front sector, the scalp's
    # downhill heading points at the brow, and the lock fell over the face.
    heading.y = max(heading.y, 0.0)
    path = resample(ctx.drape(start, heading, length, margin), count)
    path = [ctx.clear(p, margin * 0.8) for p in smooth([_off_face(ctx, p, margin) for p in path], 2)]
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
        if lod:
            continue
        count = max(stations, int(reach / LOCK_STEP_M) + 1) if wave or curl else stations
        path = hanging_path(ctx, lift, angle, start_t, reach, wave, curl, count=count)
        # Thin at the root, so the lock grows out of the scalp's fur instead of standing on it.
        widths = _taper(len(path), width * 0.4, width, width * 0.35)
        outline = [(p, w * LOCK_BROAD, max(w * LOCK_DEEP, 0.0022), carried(p.z)) for p, w in zip(path, widths)]
        fur_lock(m, outline, 6, LOCK_LAYERS, LOCK_FUR_M, axis=horizontal(angle))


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
        path = hanging_path(ctx, lift, angle, 0.30, reach, wave, 0.0, margin=0.012, count=rows)
        # Its top edge tucked into the shell, so the sheet comes out from under the hair, not over it.
        path[0] = ctx.scalp(angle, 0.30, lift(angle, 0.30) * 0.5)[0]
        paths.append(path)
    for j in range(rows):
        _spread([path[j] for path in paths])
    shade = (CURTAIN_SHADE,) * 3 + (1.0,)
    outer = [[m.point(path[j], carried(path[j].z), shade) for path in paths] for j in range(rows)]
    inner = [[m.point(path[j] + _inward(path[j]) * thickness, carried(path[j].z), shade) for path in paths]
             for j in range(rows)]
    m.grid(outer, (0.0, 1.0), (0.88, 0.0), wrap=False, repeat=3)
    m.grid(inner, (0.0, 1.0), (0.88, 0.0), wrap=False, reverse=True, repeat=3)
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
    m.grid(outer, (0.0, 1.0), (0.0, 0.88), wrap=False)
    m.grid(inner, (0.0, 1.0), (0.0, 0.88), wrap=False, reverse=True)
    _rim(m, inner[0], outer[0], False)
    _rim(m, outer[-1], inner[-1], False)
    _rim(m, [row[0] for row in outer], [row[0] for row in inner], False)
    _rim(m, [row[-1] for row in inner], [row[-1] for row in outer], False)
    return outer


def tail(m, ctx, root, length, width, lod, wraps=(), wave=0.0):
    """A gathered tail from `root` at the back of the head, lying on the occiput and the nape (`hug`) instead
    of hanging clear of them; at LOD 0 it is a fur lock (`fur_lock`), its hairs running down it to its end."""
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
    if lod:
        m.tube(stations, 5)
    else:
        fur_lock(m, [(c, w * TAIL_FUR_SPREAD, d * TAIL_FUR_SPREAD, skin) for c, w, d, skin in stations], 8,
                 TAIL_FUR_LAYERS, TAIL_FUR_M)
    tie_at = [0.0] + list(wraps)
    for s in tie_at:
        j = min(count - 2, int(round(s * (count - 1))))
        a, b = Vector(stations[j][0]), Vector(stations[j + 1][0])
        ahead = (b - a).normalized()
        w = stations[j][1] * 1.08
        m.tube([(a - ahead * 0.004, w, w * 0.82, stations[j][3]), (a + ahead * 0.007, w, w * 0.82, stations[j][3])],
               5 if lod else 7, v_span=TIE)
    return path


def back_point(ctx, t, lift, offset=0.003):
    point, _ = ctx.scalp(pi, t, lift(pi, t) + offset)
    return point
