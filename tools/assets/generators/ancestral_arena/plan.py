"""Ancestral Arena plan geometry shared by the coliseum generator and the layout helper.

Pure Python, no Blender. Lengths are metres relative to the coliseum centre with
x east and z north (the region frame; the region puts the centre at (0, 400) cm).
The numbers follow docs/phases/SEAMLESS-FRONTIER-02-PLAN.md:

- combat field: ellipse 44 x 36 m; a 1.0 m barrier centred on its edge with four
  6 m gates on the axes;
- spectator walkway: from the field edge to 48 x 40 m;
- stands: 48 x 40 to 56 x 48 m rising to 8 m; outer wall to 57.5 x 49.5 m, 11 m;
- N/S monumental gates: 8 m tunnels (|x| <= 4); E/W preparation halls: 12 m cuts (|z| <= 6).

Ring points use the plan's equal-offset parametrisation P(theta, s) =
((A + s) cos theta, (B + s) sin theta): the stand, wall and barrier bands keep the
same depth on both axes. Quadrant NE is authored; SW is the same pieces turned
180 degrees, NW and SE use mirrored pieces (`_m`) because the ellipse is symmetric.
"""

from math import acos, asin, atan2, cos, degrees, hypot, radians, sin, sqrt

FIELD = (44.0, 36.0)
WALKWAY = (48.0, 40.0)
RING = WALKWAY  # ring offsets s are measured from the walkway's outer edge
# Walkable zones stay clear of every obstacle by the largest mount half-extent (ARENA rule 3),
# so the solid architecture starts this far beyond them and the visible walls follow it.
CLEAR = 0.6
STANDS_FRONT = CLEAR  # the plinth face stands 0.6 m beyond the 48 x 40 m walkway edge
STANDS_DEPTH = 8.0
RING_DEPTH = 9.5
FACADE_RECESS = 9.0  # outer face behind the arcade; piers and cornices stand proud to 9.5
STANDS_TOP = 8.0
WALL_TOP = 11.0
PLINTH_DEPTH = 1.7  # spectators' stone terrace at the foot of the podium
PLINTH_TOP = 0.45
PODIUM_TOP = 2.6
BARRIER_HALF = 0.5  # 1.0 m thick barrier centred on the field edge
BARRIER_TOP = 1.2
GRADE = -0.6  # footings reach this far below the pivot to absorb terrain relief

# Physical half-openings: the plan's clear openings (6, 8 and 12 m) plus CLEAR on each side.
FIELD_GATE_HALF = 3.0 + CLEAR
FIELD_POST = 1.4  # field gate post blocks: 1.4 m square, inner face on the half-opening
FIELD_POST_CENTRE = FIELD_GATE_HALF + 0.5 * FIELD_POST
BARRIER_START = FIELD_GATE_HALF + 0.3  # the barrier wall runs from inside each post
GREAT_GATE_HALF = 4.0 + CLEAR
HALL_GATE_HALF = 6.0 + CLEAR
GREAT_PYLON = {"width": 7.0, "inner": 42.0, "outer": 50.0}  # gate towers, |x| from 4.6 to 11.6
HALL_PIER = {"width": 3.6, "inner": 53.0, "outer": 58.5}  # hall piers, |z| from 6.6 to 10.2
OUTER_LIMIT = 10.0  # obstacles end 0.5 m beyond the wall line (|z| <= 50 m on the south axis)

TOWER_ANGLES = (45.0, 135.0, 225.0, 315.0)  # with the four gate towers, eight in all
TOWER_S = 9.0
TOWER_RADIUS = 4.2
STANDARD_S = 8.3  # wall-top standards stand on the outer wall's inner half
TOTEM_S = -0.1  # barrier totems ride the barrier just inside its centre line
SECTOR_SPLITS = (30.0, 60.0)


def ex(axes, z):
    a, b = axes
    return a * sqrt(max(0.0, 1.0 - (z / b) ** 2))


def ez(axes, x):
    a, b = axes
    return b * sqrt(max(0.0, 1.0 - (x / a) ** 2))


def grown(axes, s):
    return (axes[0] + s, axes[1] + s)


def point(axes, theta_deg, s=0.0):
    t = radians(theta_deg)
    return ((axes[0] + s) * cos(t), (axes[1] + s) * sin(t))


def normal_yaw(axes, theta_deg, s=0.0):
    """Yaw in degrees (Bevy Y rotation) that turns local +Z outward across the ellipse at theta."""
    t = radians(theta_deg)
    a, b = grown(axes, s)
    return degrees(atan2(cos(t) / a, sin(t) / b))


def cut_theta(axes, s, cut):
    """Parametric angle in Q1 where offset ellipse s meets a cut line or a fixed angle."""
    kind, value = cut
    a, b = grown(axes, s)
    if kind == "theta":
        return value
    if kind == "cut_z":
        return degrees(asin(min(1.0, value / b)))
    return degrees(acos(min(1.0, value / a)))


# Q1 sectors of the stands ring, east hall to north gate.
SECTORS = {
    "flank": (("cut_z", HALL_GATE_HALF), ("theta", SECTOR_SPLITS[0])),
    "curve": (("theta", SECTOR_SPLITS[0]), ("theta", SECTOR_SPLITS[1])),
    "axis": (("theta", SECTOR_SPLITS[1]), ("cut_x", GREAT_GATE_HALF)),
}
BARRIER_QUARTER = (("cut_z", BARRIER_START), ("cut_x", BARRIER_START))


def span_theta(span, s, t, axes=RING):
    """Angle at fraction t of a span (pair of cuts) on offset s."""
    a0, a1 = cut_theta(axes, s, span[0]), cut_theta(axes, s, span[1])
    return a0 + (a1 - a0) * t


def sector_pivot(sector):
    """Pivot of a stand sector in Q1: mid-depth of the ring at its middle angle (always solid)."""
    x, z = point(RING, span_theta(SECTORS[sector], 4.75, 0.5), 4.75)
    return (round(x, 2), round(z, 2))


def barrier_pivot():
    x, z = point(FIELD, span_theta(BARRIER_QUARTER, 0.0, 0.5, FIELD), TOTEM_S)
    return (round(x, 2), round(z, 2))


def field_gate_frame(axis):
    """(centre, yaw) of a Q1 field gate, 'e' or 'n'; its post centres sit on the field ellipse."""
    if axis == "e":
        return (ex(FIELD, FIELD_POST_CENTRE), 0.0), 90.0
    return (0.0, ez(FIELD, FIELD_POST_CENTRE)), 0.0


def great_gate_frame():
    """(centre, yaw) of the north gate; its towers stand at x = +-8.1 m."""
    return (0.0, 0.5 * (GREAT_PYLON["inner"] + GREAT_PYLON["outer"])), 0.0


def hall_gate_frame():
    """(centre, yaw) of the east hall gate; its piers stand at z = +-8.4 m."""
    return (0.5 * (HALL_PIER["inner"] + HALL_PIER["outer"]), 0.0), 90.0


GREAT_TOWER_OFFSET = GREAT_GATE_HALF + 0.5 * GREAT_PYLON["width"]
HALL_PIER_OFFSET = HALL_GATE_HALF + 0.5 * HALL_PIER["width"]


# --- Obstacle staircases --------------------------------------------------------------------

# Offsets (s) bounding each chain. Rectangle corners stay between `inner` and `outer`;
# the concave corners between neighbours sit exactly on `notch_in` and `notch_out`, so
# the band between those offsets is always solid. `inner` keeps the walkway clear by
# CLEAR. Two barrier modes share the ring budget of 90 obstacles:
#   open   - the barrier is visual (ARENA-I13 walks non-entrants off the sand); only its
#            gate posts and the quarter pivots are solid, so field and walkway stay clear.
#            The ring is dense: its notches reach the podium walk (2.2 m), never the tiers.
#   sealed - the barrier is a continuous staircase in a +-2 m band around the field edge
#            (it reaches into the field and walkway); the ring notches reach 4 m deep.
MODES = {
    "open": {"ring": {"inner": CLEAR, "notch_in": 2.2, "notch_out": 8.5, "outer": OUTER_LIMIT}, "barrier": None},
    "sealed": {"ring": {"inner": CLEAR, "notch_in": 4.0, "notch_out": 6.5, "outer": OUTER_LIMIT},
               "barrier": {"inner": -2.0, "notch_in": 0.0, "notch_out": 0.0, "outer": 2.0}},
}
CHAIN_OVERLAP = 0.3
POST_BAND = 0.75  # gate post blocks: the post's own footprint across the field edge


def _inside(axes, x, z, slack=0.0):
    return (x / axes[0]) ** 2 + (z / axes[1]) ** 2 <= 1.0 + slack


def staircase(axes, band, phi0, phi1):
    """Q1 rectangles (x0, z0, x1, z1) covering the band (notch_in, notch_out) from phi0 to phi1.

    Each rectangle bounds the band between two parametric angles and grows greedily while
    its inner corner stays outside `inner` and its outer corner inside `outer`. Neighbours
    share the band's cross-section at their common angle, so they overlap, the union
    separates inside from outside and every concave corner lies on a notch offset.
    """
    oi, oo = grown(axes, band["inner"]), grown(axes, band["outer"])
    ni, no = grown(axes, band["notch_in"]), grown(axes, band["notch_out"])

    def box(p, q):
        p, q = radians(p), radians(q)
        return (ni[0] * cos(q), ni[1] * sin(p), no[0] * cos(p), no[1] * sin(q))

    def fits(r):
        return not _inside(oi, r[0], r[1], -1e-9) and _inside(oo, r[2], r[3], 1e-9)

    rects, p = [], phi0
    while p < phi1 - 1e-6:
        q = phi1
        if not fits(box(p, q)):
            lo, hi = p, phi1
            for _ in range(48):
                mid = 0.5 * (lo + hi)
                lo, hi = (mid, hi) if fits(box(p, mid)) else (lo, mid)
            q = lo
        if q - p < 0.05:
            raise ValueError("staircase band too thin for the requested margins")
        rects.append(box(p, q))
        p = q
    return rects


def _chain(axes, band, east, north):
    """The band's chain between the east block (z cut) and the north block (x cut)."""
    no = grown(axes, band["notch_out"])
    phi0 = degrees(asin((east[3] - CHAIN_OVERLAP) / no[1]))
    phi1 = degrees(acos((north[2] - CHAIN_OVERLAP) / no[0]))
    return [east, *staircase(axes, band, phi0, phi1), north]


def ring_cheeks(band):
    """Solid blocks beside the Q1 cuts: the east hall pier and the north gate tower."""
    oi = grown(RING, band["inner"])
    z0, z1 = HALL_GATE_HALF, HALL_GATE_HALF + HALL_PIER["width"]
    east = (ex(oi, z0), z0, HALL_PIER["outer"], z1)
    x0, x1 = GREAT_GATE_HALF, GREAT_GATE_HALF + GREAT_PYLON["width"]
    north = (x0, ez(oi, x0), x1, GREAT_PYLON["outer"])
    return east, north


def post_blocks(reach=None):
    """Field gate post blocks beside the Q1 cuts; `reach` extends them along the barrier."""
    lo, hi = FIELD_GATE_HALF, FIELD_GATE_HALF + (reach or FIELD_POST)
    oi, oo = grown(FIELD, -POST_BAND), grown(FIELD, POST_BAND)
    if reach:
        # A sealed chain's end block reaches the band's full depth across its length.
        return (ex(oi, hi), lo, ex(oo, lo), hi), (lo, ez(oi, hi), hi, ez(oo, lo))
    # A post block stays inside the barrier ring: its field side follows the ring at the opening.
    return (ex(oi, lo), lo, ex(oo, hi), hi), (lo, ez(oi, lo), hi, ez(oo, hi))


def quarter_block():
    """Small block around the barrier quarter's pivot (open mode), inside the barrier band."""
    x, z = barrier_pivot()
    h = 0.35
    return (x - h, z - h, x + h, z + h)


def tower_centre(theta):
    return point(RING, theta, TOWER_S)


def tower_rect(theta):
    x, z = tower_centre(theta)
    h = TOWER_RADIUS * 0.8
    return (x - h, z - h, x + h, z + h)


def quadrant_rects(mode="open"):
    """Q1 obstacle rectangles by role, metres relative to the centre."""
    bands = MODES[mode]
    ring = _chain(RING, bands["ring"], *ring_cheeks(bands["ring"]))
    if bands["barrier"]:
        barrier = _chain(FIELD, bands["barrier"], *post_blocks(2.0))
    else:
        east, north = post_blocks()
        barrier = [east, quarter_block(), north]
    towers = [tower_rect(t) for t in TOWER_ANGLES if t < 90.0]
    return {"ring": ring, "barrier": barrier, "towers": towers}


# --- Quadrant symmetry ----------------------------------------------------------------------

QUADRANTS = {
    # name: (sign_x, sign_z, mirrored asset, yaw offset)
    "ne": (1, 1, False, 0),
    "nw": (-1, 1, True, 0),
    "sw": (-1, -1, False, 180),
    "se": (1, -1, True, 180),
}


def to_quadrant(quadrant, x, z):
    sx, sz, _, _ = QUADRANTS[quadrant]
    return (sx * x, sz * z)


def rect_to_quadrant(quadrant, rect):
    x0, z0, x1, z1 = rect
    ax, az = to_quadrant(quadrant, x0, z0)
    bx, bz = to_quadrant(quadrant, x1, z1)
    return (min(ax, bx), min(az, bz), max(ax, bx), max(az, bz))


def yaw_to_quadrant(quadrant, yaw_deg):
    """Yaw of a Q1 heading after reflecting it into another quadrant."""
    sx, sz, _, _ = QUADRANTS[quadrant]
    t = radians(yaw_deg)
    return degrees(atan2(sx * sin(t), sz * cos(t)))


def rotate(x, z, yaw_deg):
    """Local (x, z) to the region frame for a structure yawed by `yaw_deg` (Bevy Y rotation)."""
    t = radians(yaw_deg)
    return (x * cos(t) + z * sin(t), -x * sin(t) + z * cos(t))


def arc_length(axes, s, theta0, theta1, steps=64):
    total, last = 0.0, point(axes, theta0, s)
    for i in range(1, steps + 1):
        p = point(axes, theta0 + (theta1 - theta0) * i / steps, s)
        total += hypot(p[0] - last[0], p[1] - last[1])
        last = p
    return total
