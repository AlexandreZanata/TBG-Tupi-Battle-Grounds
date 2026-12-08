#!/usr/bin/env python3
"""Outlaw organization quarter from the `outlaw_*` kit: structures and obstacle rectangles.

Pure Python (no Blender). A quarter is a fortified front (palisade or, for Coroa de Geada,
dressed stone) with a 6 m gate between two gate towers, corner bastions and short side
returns; inside stand a watchtower, banners, a hearth, a tent cluster, a depot, a stable
and one org piece (Garra de Cinza lean-to, Dente de Ferro forge, Coroa de Geada command
barricade); two org barricades flank the approach outside the gate.

Local frame: anchor at the quarter's yard centre, local +z toward the gate (outside),
x to the right. `yaw_deg` turns the whole quarter (Bevy Y rotation; multiples of 90 keep
the obstacles tight). Region frame: centimetres, x east, z north.

API:
    quarter(org, anchor=(0, 0), yaw_deg=0, prefix=None, approach=True)
        -> {"structures": [...], "obstacles": [...]}
    FOOTPRINTS: asset_id -> local solid rect (x0, z0, x1, z1) in metres at yaw 0
    check(org, anchor, yaw_deg) -> list of passed checks (raises on failure)

CLI: python3 tools/world/outlaw_kit_layout.py --org ash_claw [--anchor X Z] [--yaw DEG]
     [--json out.json] [--svg out.svg] [--check]
"""

import argparse
import json
from math import ceil, cos, floor, radians, sin
from pathlib import Path

ORGS = {"ash_claw": "ashclaw", "iron_fang": "ironfang", "frost_crown": "frostcrown"}
GATE_OFFSET = 4.5  # gate tower centre to opening centre (kit fort.GATE_OFFSET)
GATE_CLEAR = 5.6  # clear between the gate footprints at the plinths (6 m between the plank faces)
MOUNT_CLEAR = 0.6

# Solid footprints of the kit pieces at yaw 0, local metres (x0, z0, x1, z1); fronts face +z.
FOOTPRINTS = {
    "outlaw_wall": (-3.05, -1.5, 3.05, 0.75),
    "outlaw_wall_stone": (-3.15, -0.95, 3.15, 0.95),
    "outlaw_wall_corner": (-1.3, -1.3, 1.3, 1.3),
    "outlaw_watchtower": (-2.2, -2.2, 2.2, 2.2),
    "outlaw_gate": (-1.7, -1.75, 1.7, 1.75),  # tower plinth and platform overhang
    "outlaw_gate_m": (-1.7, -1.75, 1.7, 1.75),
    "outlaw_barricade_ashclaw": (-2.0, -0.85, 2.0, 0.85),
    "outlaw_barricade_ironfang": (-2.0, -0.95, 2.0, 0.5),
    "outlaw_barricade_frostcrown": (-2.1, -0.5, 2.1, 0.5),
    "outlaw_shelter": (-2.15, -1.4, 2.15, 1.4),
    "outlaw_tent_ashclaw": (-2.2, -2.2, 2.2, 2.2),
    "outlaw_tent_ironfang": (-1.7, -2.5, 1.7, 2.5),
    "outlaw_tent_frostcrown": (-2.0, -2.0, 2.0, 2.05),
    "outlaw_depot": (-3.15, -2.15, 3.15, 2.95),
    "outlaw_stable": (-4.4, -2.6, 4.4, 2.6),
    "outlaw_ruined_house": (-3.15, -2.65, 3.15, 2.65),
    "outlaw_ruins": (-3.6, -3.6, 3.4, 2.6),
    "outlaw_cart": (-1.8, -2.2, 3.4, 1.4),
    "outlaw_banner_ashclaw": (-0.45, -0.45, 0.45, 0.45),
    "outlaw_banner_ironfang": (-0.45, -0.45, 0.45, 0.45),
    "outlaw_banner_frostcrown": (-0.45, -0.45, 0.45, 0.45),
    "outlaw_hearth": (-1.85, -1.85, 1.85, 1.85),
    "outlaw_forge": (-1.9, -1.5, 1.9, 1.5),
}
KINDS = {"wall": "fence", "wall_stone": "fence", "wall_corner": "fence", "gate": "gate", "gate_m": "gate",
         "barricade": "fence", "watchtower": "building", "depot": "building", "stable": "building",
         "ruined_house": "building", "ruins": "prop", "tent": "building", "shelter": "building"}


def _kind(asset):
    key = asset.replace("outlaw_", "")
    for prefix, kind in KINDS.items():
        if key == prefix or key.startswith(prefix + "_"):
            return kind
    return "prop"


def _rotate(x, z, yaw):
    t = radians(yaw)
    return (x * cos(t) + z * sin(t), -x * sin(t) + z * cos(t))


def _rect_at(asset, x, z, yaw):
    """Region-frame AABB (metres) of a piece's footprint placed at (x, z) with `yaw`."""
    x0, z0, x1, z1 = FOOTPRINTS[asset]
    pts = [_rotate(a, b, yaw) for a, b in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))]
    return (x + min(p[0] for p in pts), z + min(p[1] for p in pts), x + max(p[0] for p in pts),
            z + max(p[1] for p in pts))


def _plan(org):
    """Local placements (name, asset, x, z, yaw) and merged-obstacle groups for one quarter."""
    tag = ORGS[org]
    wall = "outlaw_wall_stone" if tag == "frostcrown" else "outlaw_wall"
    tent = f"outlaw_tent_{tag}"
    front = 10.0
    p = [
        ("gate_a", "outlaw_gate", -GATE_OFFSET, front, 0),
        ("gate_b", "outlaw_gate_m", GATE_OFFSET, front, 0),
        ("wall_l", wall, -9.0, front, 0),
        ("wall_r", wall, 9.0, front, 0),
        ("corner_l", "outlaw_wall_corner", -13.3, front, 0),
        ("corner_r", "outlaw_wall_corner", 13.3, front, 0),
        ("side_l", wall, -13.3, front - 4.36, -90),
        ("side_r", wall, 13.3, front - 4.36, 90),
        ("tower", "outlaw_watchtower", -9.55, 6.0, 0),
        ("hearth", "outlaw_hearth", 0.0, 1.0, 0),
        ("tent_1", tent, -9.3, 0.0, 90),
        ("tent_2", tent, -9.3, -6.0, 90),
        ("tent_3", tent, -3.6, -6.4, 0),
        ("depot", "outlaw_depot", 9.6, 3.3, -90),
        ("stable", "outlaw_stable", 7.3, -5.0, 0),
        ("org", {"ashclaw": "outlaw_shelter", "ironfang": "outlaw_forge",
                 "frostcrown": "outlaw_barricade_frostcrown"}[tag], 0.6, -10.4, 0),
    ]
    approach = [
        ("banner_l", f"outlaw_banner_{tag}", -3.6, front + 3.2, 0),
        ("banner_r", f"outlaw_banner_{tag}", 3.6, front + 3.2, 0),
        ("barricade_l", f"outlaw_barricade_{tag}", -7.6, front + 5.0, 0),
        ("barricade_r", f"outlaw_barricade_{tag}", 7.6, front + 5.0, 0),
    ]
    # Merged obstacles (members, local clip rect): per side, the bastion with its side return,
    # and the front run with its gate tower, cut where they meet so they do not overlap.
    groups = [(("corner_l", "side_l"), None), (("wall_l", "gate_a"), (-11.8, -99, 99, 99)),
              (("corner_r", "side_r"), None), (("wall_r", "gate_b"), (-99, -99, 11.8, 99))]
    return p, approach, groups


def quarter(org, anchor=(0, 0), yaw_deg=0, prefix=None, approach=True):
    """Region-ready quarter for `org` at `anchor` (cm) turned by `yaw_deg`."""
    prefix = prefix or f"outlaw_{org}"
    places, outside, groups = _plan(org)
    if approach:
        places = places + outside
    ax, az = anchor[0] / 100, anchor[1] / 100
    structures, local = [], {}
    for name, asset, x, z, yaw in places:
        dx, dz = _rotate(x, z, yaw_deg)
        wyaw = yaw + yaw_deg
        structures.append({"id": f"{prefix}_{name}", "asset_id": asset, "kind": _kind(asset),
                           "x_cm": int(round((ax + dx) * 100)), "z_cm": int(round((az + dz) * 100)),
                           "yaw_deg": int(round(((wyaw + 180) % 360) - 180)), "scale_pct": 100})
        local[name] = _rect_at(asset, x, z, yaw)
    rects, used = [], set()
    for members, clip in groups:
        boxes = [local[n] for n in members if n in local]
        r = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
        if clip:
            r = (max(r[0], clip[0]), max(r[1], clip[1]), min(r[2], clip[2]), min(r[3], clip[3]))
        rects.append(r)
        used.update(members)
    rects += [r for n, r in local.items() if n not in used]
    obstacles = []
    for x0, z0, x1, z1 in rects:  # local rect -> region AABB (exact for yaw multiples of 90)
        pts = [_rotate(a, b, yaw_deg) for a, b in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))]
        obstacles.append((ax + min(q[0] for q in pts), az + min(q[1] for q in pts),
                          ax + max(q[0] for q in pts), az + max(q[1] for q in pts)))
    cm = [{"min_x_cm": int(floor(r[0] * 100 + 1e-6)), "min_z_cm": int(floor(r[1] * 100 + 1e-6)),
           "max_x_cm": int(ceil(r[2] * 100 - 1e-6)), "max_z_cm": int(ceil(r[3] * 100 - 1e-6))} for r in obstacles]
    return {"structures": structures, "obstacles": cm}


def _overlap(a, b, margin=0.0):
    return a["min_x_cm"] < b["max_x_cm"] + margin and b["min_x_cm"] < a["max_x_cm"] + margin and \
        a["min_z_cm"] < b["max_z_cm"] + margin and b["min_z_cm"] < a["max_z_cm"] + margin


def check(org, anchor=(0, 0), yaw_deg=0):
    layout = quarter(org, anchor, yaw_deg)
    s, o = layout["structures"], layout["obstacles"]
    ok = []

    def need(cond, name, detail=""):
        if not cond:
            raise AssertionError(f"{name} failed {detail}".strip())
        ok.append(name)

    def inside(r, x, z):
        return r["min_x_cm"] <= x <= r["max_x_cm"] and r["min_z_cm"] <= z <= r["max_z_cm"]

    need(all(any(inside(r, x["x_cm"], x["z_cm"]) for r in o) for x in s), "every pivot inside an obstacle")
    need(all(any(inside(r, x["x_cm"], x["z_cm"]) for x in s) for r in o), "every obstacle holds a pivot")
    ids = [x["id"] for x in s]
    need(len(ids) == len(set(ids)), "unique ids")
    need(all(x["asset_id"] in FOOTPRINTS for x in s), "known kit assets")
    clash = [(i, j) for i in range(len(o)) for j in range(i + 1, len(o)) if _overlap(o[i], o[j])]
    need(not clash, "obstacles do not overlap", str(clash))
    # The gate opening (6 m between the tower faces, through the wall depth) stays clear, with
    # the mount clearance on its approach and yard sides.
    ax, az = anchor[0] / 100, anchor[1] / 100
    corners = [_rotate(x, z, yaw_deg) for x, z in ((-GATE_CLEAR / 2, 6.5), (GATE_CLEAR / 2, 14.0))]
    lo = (ax + min(c[0] for c in corners), az + min(c[1] for c in corners))
    hi = (ax + max(c[0] for c in corners), az + max(c[1] for c in corners))
    opening = {"min_x_cm": int(lo[0] * 100) + 1, "min_z_cm": int(lo[1] * 100) + 1,
               "max_x_cm": int(hi[0] * 100) - 1, "max_z_cm": int(hi[1] * 100) - 1}
    need(not any(_overlap(opening, r) for r in o), "gate passage clear (5.6 m at the plinths, 6 m between the plank faces)")
    need(_reachable(o, (ax, az), yaw_deg), "mounts reach the hearth, depot and stable fronts through the gate")
    gates = [x for x in s if x["asset_id"] in ("outlaw_gate", "outlaw_gate_m")]
    span = ((gates[0]["x_cm"] - gates[1]["x_cm"]) ** 2 + (gates[0]["z_cm"] - gates[1]["z_cm"]) ** 2) ** 0.5
    need(abs(span - 2 * GATE_OFFSET * 100) <= 2, "gate halves 9 m apart (they meet at the opening centre)")
    return ok


def _reachable(obstacles, anchor, yaw, step=0.2):
    """Flood a 0.2 m grid from the approach road with obstacles grown by the mount clearance."""
    ax, az = anchor

    def world(x, z):
        dx, dz = _rotate(x, z, yaw)
        return ax + dx, az + dz

    grown = [(r["min_x_cm"] / 100 - MOUNT_CLEAR, r["min_z_cm"] / 100 - MOUNT_CLEAR,
              r["max_x_cm"] / 100 + MOUNT_CLEAR, r["max_z_cm"] / 100 + MOUNT_CLEAR) for r in obstacles]
    x0, z0 = min(r[0] for r in grown) - 3, min(r[1] for r in grown) - 3
    nx = int((max(r[2] for r in grown) + 3 - x0) / step) + 1
    nz = int((max(r[3] for r in grown) + 3 - z0) / step) + 1

    def free(i, j):
        x, z = x0 + i * step, z0 + j * step
        return not any(r[0] < x < r[2] and r[1] < z < r[3] for r in grown)

    def cell(p):
        return int(round((p[0] - x0) / step)), int(round((p[1] - z0) / step))

    start = cell(world(0.0, 18.5))  # on the approach road, past the barricades
    seen, todo = {start}, [start]
    while todo:
        i, j = todo.pop()
        for c in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
            if 0 <= c[0] < nx and 0 <= c[1] < nz and c not in seen and free(*c):
                seen.add(c)
                todo.append(c)
    # Yard spots: in front of the hearth, the depot door and the open stable front.
    targets = [world(0.0, 4.4), world(5.2, 3.3), world(7.3, -1.2)]
    return all(cell(t) in seen for t in targets)


def svg(layout, scale=12.0, pad=4.0):
    xs = [r["min_x_cm"] for r in layout["obstacles"]] + [r["max_x_cm"] for r in layout["obstacles"]]
    zs = [r["min_z_cm"] for r in layout["obstacles"]] + [r["max_z_cm"] for r in layout["obstacles"]]
    x0, x1, z0, z1 = min(xs) / 100 - pad, max(xs) / 100 + pad, min(zs) / 100 - pad, max(zs) / 100 + pad
    w, h = (x1 - x0) * scale, (z1 - z0) * scale

    def px(xc, zc):
        return (xc / 100 - x0) * scale, (z1 - zc / 100) * scale

    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0f}" height="{h:.0f}" font-family="monospace" '
           f'font-size="9"><rect width="{w:.0f}" height="{h:.0f}" fill="#efe6d4"/>']
    for r in layout["obstacles"]:
        a, b = px(r["min_x_cm"], r["max_z_cm"])
        out.append(f'<rect x="{a:.1f}" y="{b:.1f}" width="{(r["max_x_cm"] - r["min_x_cm"]) / 100 * scale:.1f}" '
                   f'height="{(r["max_z_cm"] - r["min_z_cm"]) / 100 * scale:.1f}" fill="#5a4632" fill-opacity="0.3" '
                   f'stroke="#3b2a1a"/>')
    for st in layout["structures"]:
        a, b = px(st["x_cm"], st["z_cm"])
        t = radians(st["yaw_deg"])
        out.append(f'<circle cx="{a:.1f}" cy="{b:.1f}" r="2.5" fill="#9c2f1f"/><line x1="{a:.1f}" y1="{b:.1f}" '
                   f'x2="{a + sin(t) * 12:.1f}" y2="{b - cos(t) * 12:.1f}" stroke="#9c2f1f"/>')
        out.append(f'<text x="{a + 3:.1f}" y="{b - 3:.1f}">{st["asset_id"].replace("outlaw_", "")}</text>')
    out.append("</svg>")
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--org", choices=tuple(ORGS), default="ash_claw")
    parser.add_argument("--anchor", nargs=2, type=int, default=(0, 0), metavar=("X_CM", "Z_CM"))
    parser.add_argument("--yaw", type=int, default=0)
    parser.add_argument("--json", type=Path)
    parser.add_argument("--svg", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    layout = quarter(args.org, tuple(args.anchor), args.yaw)
    if args.json:
        args.json.write_text(json.dumps(layout, indent=2) + "\n", encoding="utf-8")
    if args.svg:
        args.svg.write_text(svg(layout), encoding="utf-8")
    if args.check:
        for org in ORGS:
            for yaw in (0, 90, 180, -90):
                passed = check(org, tuple(args.anchor), yaw)
            print(f"ok  {org} (yaw 0/90/180/-90): {', '.join(passed)}")
    print(json.dumps({"org": args.org, "structures": len(layout["structures"]),
                      "obstacles": len(layout["obstacles"])}))


if __name__ == "__main__":
    main()
