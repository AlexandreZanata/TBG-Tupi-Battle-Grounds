#!/usr/bin/env python3
"""Ancestral Arena coliseum layout from the `arena_*` kit: structures and obstacle rectangles.

Pure Python (no Blender). Shares its geometry with the kit generator through
`tools/assets/generators/ancestral_arena/plan.py`, so every piece lands exactly where the
generator built it. The region frame is centimetres, x east, z north; yaw is the Bevy Y
rotation in degrees.

API (called by `tools/world/generate_arena.py`):

    coliseum(center=(0, 400), mode="open", footprints="box") -> {"structures": [...], "obstacles": [...]}
    forecourt_pieces() -> [(asset_id, footprint_w_cm, footprint_d_cm), ...]
    check(center=(0, 400), mode="open", footprints="box") -> list of passed check names (raises on failure)

Every obstacle box holds the pivot of the piece drawn on it (stand sectors, towers and gate
halves on theirs, wall-crown standards and braziers or barrier totems on the rest), so the
client never fills a box with rocks or trees. Ring and barrier pieces carry a `footprint`:
    box  - (default) the obstacle box holding the pivot; the map and pick occluders then
           follow the stepped ring exactly.
    span - the bounding box of every box the piece draws (a whole stand sector or barrier
           quarter); multi-box barrier quarters become kind "building". These rectangles
           overlap the walkway and field, so the map roofs and pick walls cover them too.

Modes (both use 88 obstacles):
    open   - the field barrier is visual; only its gate posts and quarter pivots are solid,
             so the field and walkway stay clear (ARENA-I13 walks non-entrants off the sand).
    sealed - the barrier is a continuous staircase in a +-2 m band around the field edge;
             it reaches into the field and walkway, so rule 3 holds only outside that band.

CLI: python3 tools/world/arena_kit_layout.py [--mode open|sealed] [--footprints box|span]
     [--center X Z] [--json out.json] [--svg out.svg] [--check]
"""

import argparse
import json
import sys
from math import atan2, ceil, degrees, floor, hypot
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "assets"))

from generators.ancestral_arena import plan  # noqa: E402

CENTER = (0, 400)
REGION_HALF_CM = 7000
MAX_OBSTACLES = 90
MOUNT_CLEAR = 0.6  # largest mount half-extent (m)
RIDER_HALF = 0.22  # smallest walker half-extent (m) for the sealing flood fill
BARRIER_RING = 0.75  # field-edge band the barrier itself occupies (m)
FORECOURT_Z = -46.0  # region z (m) south of which the forecourt belongs to the arena generator
PREP_POINTS = ((52.0, 0.0), (-52.0, 0.0))  # local metres
KINDS = ("building", "fence", "gate", "prop")


# --- Placement helpers ------------------------------------------------------------------------

def _structure(sid, asset, kind, local, yaw, center):
    return {"id": sid, "asset_id": asset, "kind": kind,
            "x_cm": int(round(center[0] + local[0] * 100)), "z_cm": int(round(center[1] + local[1] * 100)),
            "yaw_deg": int(round(((yaw + 180.0) % 360.0) - 180.0)), "scale_pct": 100}


def _rect_cm(rect, center):
    x0, z0, x1, z1 = rect
    return {"min_x_cm": int(floor(center[0] + x0 * 100 + 1e-6)), "min_z_cm": int(floor(center[1] + z0 * 100 + 1e-6)),
            "max_x_cm": int(ceil(center[0] + x1 * 100 - 1e-6)), "max_z_cm": int(ceil(center[1] + z1 * 100 - 1e-6))}


def _inside_rect(rect, x, z):
    return rect[0] <= x <= rect[2] and rect[1] <= z <= rect[3]


def _theta_in(rect, axes, s):
    """Middle of the Q1 parametric angles whose offset-s point lies inside `rect`, or None."""
    hits = [k / 20 for k in range(0, 1801) if _inside_rect(rect, *plan.point(axes, k / 20, s))]
    return hits[len(hits) // 2] if hits else None


# --- Layout -----------------------------------------------------------------------------------

def _local_layout(mode):
    """Structures as (id, asset, kind, (x, z), yaw) and obstacle rects, metres from the centre."""
    rects = plan.quadrant_rects(mode)
    structures, obstacles, roles = [], [], []
    for q, (sx, sz, mirrored, yaw_off) in plan.QUADRANTS.items():
        m = "_m" if mirrored else ""
        for name in plan.SECTORS:
            structures.append((f"arena_{q}_stands_{name}", f"arena_stands_{name}{m}", "building",
                               plan.to_quadrant(q, *plan.sector_pivot(name)), yaw_off))
        structures.append((f"arena_{q}_barrier", f"arena_barrier_quarter{m}", "fence",
                           plan.to_quadrant(q, *plan.barrier_pivot()), yaw_off))
        for theta in plan.TOWER_ANGLES:
            if theta < 90.0:
                yaw = plan.yaw_to_quadrant(q, plan.normal_yaw(plan.RING, theta, plan.TOWER_S))
                structures.append((f"arena_{q}_tower", "arena_tower", "building",
                                   plan.to_quadrant(q, *plan.tower_centre(theta)), yaw))
        for role, items in rects.items():
            for rect in items:
                obstacles.append(plan.rect_to_quadrant(q, rect))
                roles.append((q, role, rect))
    gates = []
    for tag, yaw in (("n", 0.0), ("s", 180.0)):
        (cx, cz), _ = plan.great_gate_frame()
        centre = plan.rotate(cx, cz, yaw)
        gates += [("great", tag, "arena_great_gate", "building", centre, yaw, plan.GREAT_TOWER_OFFSET)]
    for tag, yaw in (("e", 90.0), ("w", -90.0)):
        (cx, cz), _ = plan.hall_gate_frame()
        centre = (cx if tag == "e" else -cx, cz)
        gates += [("hall", tag, "arena_hall_gate", "building", centre, yaw, plan.HALL_PIER_OFFSET)]
    for tag, yaw in (("n", 0.0), ("s", 180.0), ("e", 90.0), ("w", -90.0)):
        (cx, cz), _ = plan.field_gate_frame("n" if tag in "ns" else "e")
        centre = {"n": (cx, cz), "s": (cx, -cz), "e": (cx, cz), "w": (-cx, cz)}[tag]
        gates += [("field", tag, "arena_field_gate", "gate", centre, yaw, plan.FIELD_POST_CENTRE)]
    for family, tag, asset, kind, centre, yaw, offset in gates:
        for sign, half, suffix in ((-1.0, "a", ""), (1.0, "b", "_m")):
            dx, dz = plan.rotate(sign * offset, 0.0, yaw)
            structures.append((f"arena_{tag}_{family}_gate_{half}", f"{asset}{suffix}", kind,
                               (centre[0] + dx, centre[1] + dz), yaw))
    # Fill every solid block that carries no pivot: wall-top standards and braziers on the
    # ring, carved totems on a sealed barrier.
    fill = 0
    for (q, role, rect), world in zip(roles, obstacles):
        if any(_inside_rect(world, x, z) for _, _, _, (x, z), _ in structures):
            continue
        if role == "ring":
            axes, s, asset, kind = plan.RING, plan.STANDARD_S, ("arena_wall_standard", "arena_wall_brazier")[fill % 2], \
                "building"
        elif role == "barrier":
            axes, s, asset, kind = plan.FIELD, plan.TOTEM_S, "arena_barrier_totem", "fence"
        else:
            continue
        theta = _theta_in(rect, axes, s)
        if theta is None:
            continue
        yaw = plan.yaw_to_quadrant(q, plan.normal_yaw(axes, theta, s))
        fill += 1
        structures.append((f"arena_{q}_{role}_{fill:02d}", asset, kind,
                           plan.to_quadrant(q, *plan.point(axes, theta, s)), yaw))
    _local_layout.quadrants = [(q, rect) for q, _, rect in roles]
    return structures, obstacles, [role for _, role, _ in roles]


def _sector_of(rect):
    """Stand sector drawn on a Q1 ring box, from the plan angle of its centre."""
    a, b = plan.grown(plan.RING, 0.5 * plan.RING_DEPTH)
    theta = degrees(atan2(0.5 * (rect[1] + rect[3]) / b, 0.5 * (rect[0] + rect[2]) / a))
    low, high = plan.SECTOR_SPLITS
    return "flank" if theta < low else "curve" if theta < high else "axis"


def _union(rects):
    return (min(r[0] for r in rects), min(r[1] for r in rects), max(r[2] for r in rects), max(r[3] for r in rects))


def coliseum(center=CENTER, mode="open", footprints="box"):
    """Region-ready coliseum: `{"structures": [...], "obstacles": [...]}` in centimetres."""
    if footprints not in ("box", "span"):
        raise ValueError(f"footprints must be 'box' or 'span', not {footprints!r}")
    structures, obstacles, roles = _local_layout(mode)
    quads = _local_layout.quadrants
    spans = {}
    if footprints == "span":
        for (q, rect), role, world in zip(quads, roles, obstacles):
            key = f"arena_{q}_stands_{_sector_of(rect)}" if role == "ring" else \
                f"arena_{q}_barrier" if role == "barrier" else None
            if key:
                spans.setdefault(key, []).append(world)
    out = []
    for sid, asset, kind, local, yaw in structures:
        item = _structure(sid, asset, kind, local, yaw, center)
        if kind in ("building", "fence") and not asset.startswith("arena_barrier_totem"):
            boxes = spans.get(sid)
            if boxes and len(boxes) > 1:
                item["kind"] = "building"
                item["footprint"] = _rect_cm(_union(boxes), center)
            elif kind == "building" or footprints == "box":
                home = next(r for r in obstacles if _inside_rect(r, *local))
                item["footprint"] = _rect_cm(home, center)
        out.append(item)
    return {"structures": out, "obstacles": [_rect_cm(rect, center) for rect in obstacles]}


def forecourt_pieces():
    """(asset_id, footprint_w_cm, footprint_d_cm) of the free-standing pieces at yaw 0.

    Width runs along local x, depth along local z, both centred on the pivot and wide enough
    for everything below 3 m (sculpture tails included; only roofs and banner cloth overhang
    higher). Fronts face +z.
    """
    return [
        ("arena_master_booth", 690, 680),
        ("arena_prep_pavilion", 860, 660),
        ("arena_statue_rex", 890, 370),
        ("arena_statue_titan", 1370, 410),
        ("arena_statue_horned", 920, 380),
        ("arena_brazier_great", 340, 340),
        ("arena_banner_standard", 120, 120),
        ("arena_weapon_rack", 300, 170),
        ("arena_mount_post", 260, 240),
        ("arena_column", 230, 230),
        ("arena_brazier", 110, 110),
        ("arena_skull_trophy", 210, 190),
        ("arena_bone_arch", 140, 140),  # each half: one footing; the halves' pivots stand 800 cm apart
    ]


# --- Self-test --------------------------------------------------------------------------------

def _rect_distance(r, x, z):
    dx = max(r[0] - x, 0.0, x - r[2])
    dz = max(r[1] - z, 0.0, z - r[3])
    return hypot(dx, dz)


def _offset(axes, x, z):
    """Plan offset s of (x, z): the s whose grown ellipse (A + s, B + s) passes through it."""
    lo, hi = -min(axes) + 1e-3, 200.0
    for _ in range(60):
        mid = 0.5 * (lo + hi)
        if (x / (axes[0] + mid)) ** 2 + (z / (axes[1] + mid)) ** 2 > 1.0:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def _field_s(x, z):
    return _offset(plan.FIELD, x, z)


def _grid(x0, z0, x1, z1, step=0.25):
    nx, nz = int((x1 - x0) / step), int((z1 - z0) / step)
    for i in range(nx + 1):
        for j in range(nz + 1):
            yield x0 + i * step, z0 + j * step


def _clear(points, rects, margin):
    for x, z in points:
        for r in rects:
            if _rect_distance(r, x, z) < margin - 1e-6:
                return (round(x, 2), round(z, 2)), r
    return None


def _flood(rects, plugs, start, goal_test, step=0.5, half=70.0):
    """Walkable raster flood from `start`; True when a cell passes `goal_test`."""
    n = int(2 * half / step)
    blocked = bytearray(n * n)
    grown = [(r[0] - RIDER_HALF, r[1] - RIDER_HALF, r[2] + RIDER_HALF, r[3] + RIDER_HALF) for r in rects] + plugs
    for r in grown:
        i0, i1 = max(0, int((r[0] + half) / step)), min(n - 1, int((r[2] + half) / step))
        j0, j1 = max(0, int((r[1] + half) / step)), min(n - 1, int((r[3] + half) / step))
        for i in range(i0, i1 + 1):
            row = i * n
            for j in range(j0, j1 + 1):
                blocked[row + j] = 1
    si, sj = int((start[0] + half) / step), int((start[1] + half) / step)
    seen = bytearray(n * n)
    stack = [(si, sj)]
    seen[si * n + sj] = 1
    while stack:
        i, j = stack.pop()
        x, z = i * step - half, j * step - half
        if goal_test(x, z):
            return True
        for a, b in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
            if 0 <= a < n and 0 <= b < n and not seen[a * n + b] and not blocked[a * n + b]:
                seen[a * n + b] = 1
                stack.append((a, b))
    return False


def check(center=CENTER, mode="open", footprints="box"):
    """Validate the layout against the region rules and the arena clearances; return passes."""
    layout = coliseum(center, mode, footprints)
    s, o = layout["structures"], layout["obstacles"]
    ok = []

    def need(cond, name, detail=""):
        if not cond:
            raise AssertionError(f"{name} failed {detail}".strip())
        ok.append(name)

    need(len(o) <= MAX_OBSTACLES, "obstacle budget", f"{len(o)} > {MAX_OBSTACLES}")
    need(len(s) <= 150, "structure budget (<= 150, leaving the forecourt 42)", f"{len(s)}")
    ids = [x["id"] for x in s]
    need(len(set(ids)) == len(ids) and all(i.startswith("arena_") for i in ids), "unique arena_ ids")
    need(all(x["kind"] in KINDS for x in s), "kinds")
    need(all(-360 <= x["yaw_deg"] <= 360 and 25 <= x["scale_pct"] <= 400 for x in s), "yaw and scale ranges")
    need(all(-REGION_HALF_CM <= r[k] <= REGION_HALF_CM for r in o for k in r), "obstacles inside region")
    need(all(r["min_x_cm"] < r["max_x_cm"] and r["min_z_cm"] < r["max_z_cm"] for r in o), "ordered rects")

    def inside(r, x, z):
        return r["min_x_cm"] <= x <= r["max_x_cm"] and r["min_z_cm"] <= z <= r["max_z_cm"]

    loose = [x["id"] for x in s if not any(inside(r, x["x_cm"], x["z_cm"]) for r in o)]
    need(not loose, "every pivot inside an obstacle", str(loose))
    empty = [r for r in o if not any(inside(r, x["x_cm"], x["z_cm"]) for x in s)]
    need(not empty, "every obstacle holds a pivot", str(empty))
    thin = [r for r in o if min(r["max_x_cm"] - r["min_x_cm"], r["max_z_cm"] - r["min_z_cm"]) < 60]
    need(not thin, "no obstacle thinner than 60 cm", str(thin))

    def overlaps(f, r):
        return f["min_x_cm"] < r["max_x_cm"] and r["min_x_cm"] < f["max_x_cm"] and \
            f["min_z_cm"] < r["max_z_cm"] and r["min_z_cm"] < f["max_z_cm"]

    prints = [x["footprint"] for x in s if "footprint" in x]
    need(all(inside(x["footprint"], x["x_cm"], x["z_cm"]) for x in s if "footprint" in x),
         "every footprint holds its pivot")
    natural = [r for r in o if not any(inside(r, x["x_cm"], x["z_cm"]) for x in s)
               and not any(overlaps(f, r) for f in prints)]
    need(not natural, "no box left to the client's rocks and trees", str(natural))
    need(all(x["kind"] in ("building", "fence") for x in s if "footprint" in x), "footprints only on ring pieces")
    # Local metres for the geometric checks.
    rects = [((r["min_x_cm"] - center[0]) / 100, (r["min_z_cm"] - center[1]) / 100,
              (r["max_x_cm"] - center[0]) / 100, (r["max_z_cm"] - center[1]) / 100) for r in o]
    need(all(r[1] >= FORECOURT_Z - center[1] / 100 for r in rects), "south forecourt left free (z >= -4600 cm)")
    roles = _local_layout(mode)[2]
    barrier = [r for r, role in zip(rects, roles) if role == "barrier"]
    ring = [r for r, role in zip(rects, roles) if role != "barrier"]
    band = BARRIER_RING if mode == "open" else 2.0
    walk_a, walk_b = plan.WALKWAY
    field_pts = [(x, z) for x, z in _grid(-46, -38, 46, 38, 0.5)
                 if _field_s(x, z) < -(band + MOUNT_CLEAR)]
    walk_pts = [(x, z) for x, z in _grid(-50, -42, 50, 42, 0.5)
                if (x / walk_a) ** 2 + (z / walk_b) ** 2 <= 1.0 and _field_s(x, z) > band + MOUNT_CLEAR]
    need(_clear(field_pts, rects, MOUNT_CLEAR) is None, f"field clear by 60 cm outside the +-{band} m barrier ring",
         str(_clear(field_pts, rects, MOUNT_CLEAR)))
    need(_clear(walk_pts, ring, MOUNT_CLEAR) is None, "walkway clear of the stands by 60 cm",
         str(_clear(walk_pts, ring, MOUNT_CLEAR)))
    need(_clear(walk_pts, barrier, MOUNT_CLEAR) is None, f"walkway clear of the barrier outside its +-{band} m ring",
         str(_clear(walk_pts, barrier, MOUNT_CLEAR)))
    fx, fz = plan.FIELD
    gates = [(x, z) for x, z in _grid(-3.0, fz - 3.0, 3.0, fz + 3.0)] + \
        [(x, z) for x, z in _grid(-3.0, -fz - 3.0, 3.0, -fz + 3.0)] + \
        [(x, z) for x, z in _grid(fx - 3.0, -3.0, fx + 3.0, 3.0)] + \
        [(x, z) for x, z in _grid(-fx - 3.0, -3.0, -fx + 3.0, 3.0)]
    need(_clear(gates, rects, MOUNT_CLEAR) is None, "four 6 m field gates clear by 60 cm", str(_clear(gates, rects, 0.6)))
    tunnels = [(x, z) for x, z in _grid(-4.0, 38.0, 4.0, 51.0)] + [(x, z) for x, z in _grid(-4.0, -51.0, 4.0, -38.0)]
    need(_clear(tunnels, rects, MOUNT_CLEAR) is None, "N/S tunnels |x| <= 4 m clear by 60 cm")
    halls = [(x, z) for x, z in _grid(46.0, -6.0, 59.5, 6.0)] + [(x, z) for x, z in _grid(-59.5, -6.0, -46.0, 6.0)]
    need(_clear(halls, rects, MOUNT_CLEAR) is None, "E/W hall cuts |z| <= 6 m clear by 60 cm")
    need(all(_rect_distance(r, x, z) >= 3.0 for r in rects for x, z in PREP_POINTS), "3 m around preparation points")

    # Sealing: with the four ring openings plugged nothing inside escapes; each opens alone.
    def outside(x, z):
        return abs(x) > 66 or abs(z) > 66

    plugs = {"n": (-4.6, 40.0, 4.6, 51.0), "s": (-4.6, -51.0, 4.6, -40.0),
             "e": (47.0, -6.6, 59.0, 6.6), "w": (-59.0, -6.6, -47.0, 6.6)}
    need(not _flood(rects, list(plugs.values()), (0.0, 0.0), outside), "ring sealed when the four openings are plugged")
    for name in plugs:
        others = [p for k, p in plugs.items() if k != name]
        need(_flood(rects, others, (0.0, 0.0), outside), f"opening {name} leads out")
    if mode == "sealed":
        field_plugs = [(-3.6, fz - 3, 3.6, fz + 3), (-3.6, -fz - 3, 3.6, -fz + 3), (fx - 3, -3.6, fx + 3, 3.6),
                       (-fx - 3, -3.6, -fx + 3, 3.6)]

        def walkway(x, z):
            return _field_s(x, z) > 2.5 and (x / walk_a) ** 2 + (z / walk_b) ** 2 < 1.0

        need(not _flood(rects, field_plugs, (0.0, 0.0), walkway), "barrier sealed when the field gates are plugged")
        need(_flood(rects, field_plugs[1:], (0.0, 0.0), walkway), "field gate leads to the walkway")
    return ok


# --- Debug drawing ----------------------------------------------------------------------------

def svg(layout, center=CENTER, scale=5.0):
    """Top-down SVG (north up): ellipses, clear zones, obstacles and yawed structure pivots."""
    half = REGION_HALF_CM / 100

    def px(x_cm, z_cm):
        return ((x_cm - center[0]) / 100 + half) * scale, (half - (z_cm - center[1]) / 100) * scale

    size = 2 * half * scale
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{size:.0f}" height="{size:.0f}" '
           f'viewBox="0 0 {size:.0f} {size:.0f}" font-family="monospace" font-size="7">',
           f'<rect width="{size:.0f}" height="{size:.0f}" fill="#f4efe4"/>']
    cx, cz = px(*center)
    for (a, b), fill in ((plan.grown(plan.RING, plan.RING_DEPTH), "#d9c7a3"), (plan.WALKWAY, "#efe3c8"),
                         (plan.FIELD, "#e8cf96")):
        out.append(f'<ellipse cx="{cx:.1f}" cy="{cz:.1f}" rx="{a * scale:.1f}" ry="{b * scale:.1f}" fill="{fill}" '
                   f'stroke="#8a7350" stroke-width="0.6"/>')
    for x0, z0, x1, z1 in ((-4, 38, 4, 51), (-4, -51, 4, -38), (46, -6, 59.5, 6), (-59.5, -6, -46, 6)):
        a, b = px(center[0] + x0 * 100, center[1] + z1 * 100)
        out.append(f'<rect x="{a:.1f}" y="{b:.1f}" width="{(x1 - x0) * scale:.1f}" height="{(z1 - z0) * scale:.1f}" '
                   f'fill="#7fbf7f" fill-opacity="0.35"/>')
    for r in layout["obstacles"]:
        a, b = px(r["min_x_cm"], r["max_z_cm"])
        w = (r["max_x_cm"] - r["min_x_cm"]) / 100 * scale
        h = (r["max_z_cm"] - r["min_z_cm"]) / 100 * scale
        out.append(f'<rect x="{a:.1f}" y="{b:.1f}" width="{w:.1f}" height="{h:.1f}" fill="#5a4632" '
                   f'fill-opacity="0.35" stroke="#3b2a1a" stroke-width="0.5"/>')
    colors = {"building": "#9c2f1f", "fence": "#2f5f9c", "gate": "#1f8f4f", "prop": "#6f2f8f"}
    from math import cos, radians, sin
    for st in layout["structures"]:
        a, b = px(st["x_cm"], st["z_cm"])
        t = radians(st["yaw_deg"])
        # Local +z (the piece's front) in the region frame is (sin yaw, cos yaw); north is up.
        fx, fz = sin(t), cos(t)
        out.append(f'<circle cx="{a:.1f}" cy="{b:.1f}" r="1.8" fill="{colors[st["kind"]]}"/>')
        out.append(f'<line x1="{a:.1f}" y1="{b:.1f}" x2="{a + fx * 7:.1f}" y2="{b - fz * 7:.1f}" '
                   f'stroke="{colors[st["kind"]]}" stroke-width="0.8"/>')
        label = st["asset_id"].replace("arena_", "")
        out.append(f'<text x="{a + 2.5:.1f}" y="{b - 2:.1f}" fill="#222">{label}</text>')
    out.append("</svg>")
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--mode", choices=tuple(plan.MODES), default="open")
    parser.add_argument("--center", nargs=2, type=int, default=CENTER, metavar=("X_CM", "Z_CM"))
    parser.add_argument("--json", type=Path)
    parser.add_argument("--svg", type=Path)
    parser.add_argument("--footprints", choices=("box", "span"), default="box")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    center = tuple(args.center)
    layout = coliseum(center, args.mode, args.footprints)
    if args.json:
        args.json.write_text(json.dumps(layout, indent=2) + "\n", encoding="utf-8")
    if args.svg:
        args.svg.write_text(svg(layout, center), encoding="utf-8")
    if args.check:
        for name in check(center, args.mode, args.footprints):
            print(f"ok  {name}")
    print(json.dumps({"mode": args.mode, "structures": len(layout["structures"]),
                      "obstacles": len(layout["obstacles"])}))


if __name__ == "__main__":
    main()
