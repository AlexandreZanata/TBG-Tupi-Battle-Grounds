#!/usr/bin/env python3
"""Bandit City organization quarters (Seamless Frontier stage 2, section 11).

Fortifies the four existing outlaw camps of `bandit-city` with the `outlaw_*` kit through
`outlaw_kit_layout.quarter()`: Garra de Cinza (Ash Claw) holds the south-west gate patrol,
Dente de Ferro (Iron Fang) the forge ring and the east camp, Coroa de Geada (Frost Crown)
the citadel. A camp's whole movement area (habitat plus body extent) must stay clear of
obstacles (ADR-0025 territories), so each quarter stands outward of its camp, toward the
region edge, with its gate opening onto the camp ground the bandits patrol. Ruins and carts
dress the streets between the camps, off the passage roads.

The region file is edited by appending to its arrays (other streams edit it too). Run once;
restore `content/regions/bandit-city.json` from Git to regenerate.

    python3 tools/world/generate_outlaw_quarters.py [--check]
"""

import argparse
import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import outlaw_kit_layout as kit  # noqa: E402
from generate_arena import append_items  # noqa: E402

ROOT = HERE.parents[1]
REGION = ROOT / "content" / "regions" / "bandit-city.json"
# Clearance (cm) kept between a camp's movement area and its quarter's front.
FRONT_GAP_CM = 60
# (organization, camp herd pad id, gate yaw toward the camp: 90 opens east, -90 west)
QUARTERS = [
    ("ash_claw", "bc-ashclaw-pad", 90),
    ("iron_fang", "bc-ironfang-w-pad", 90),
    ("iron_fang", "bc-ironfang-e-pad", -90),
    ("frost_crown", "bc-frostcrown-pad", -90),
]
# Street dressing between the quarters: (id, asset, x_cm, z_cm, yaw).
STREETS = [
    ("bc_street_house_nw", "outlaw_ruined_house", -1300, 1700, 0),
    ("bc_street_house_ne", "outlaw_ruined_house", 1300, 1700, 0),
    ("bc_street_ruins_sw", "outlaw_ruins", -1350, -1700, 180),
    ("bc_street_ruins_se", "outlaw_ruins", 1350, -1700, 180),
    ("bc_street_cart_w", "outlaw_cart", -1200, -3000, 0),
    ("bc_street_cart_e", "outlaw_cart", 1200, 3000, 180),
    ("bc_street_house_n", "outlaw_ruined_house", -1400, 3300, 90),
    ("bc_street_ruins_s", "outlaw_ruins", 1250, -3400, 0),
]
# Roads the client draws from each passage to the plaza: keep dressing this far off them (cm).
ROAD_CLEAR_CM = 600
# Gap kept between any two blocking footprints so walkers pass between them (cm).
GAP_CM = 150
MOUNT_CM = 60


def rect_of(o):
    return (o["min_x_cm"], o["min_z_cm"], o["max_x_cm"], o["max_z_cm"])


def overlap(a, b, margin=0):
    return a[0] < b[2] + margin and b[0] < a[2] + margin and a[1] < b[3] + margin and b[1] < a[3] + margin


def street_piece(sid, asset, x, z, yaw):
    x0, z0, x1, z1 = kit.FOOTPRINTS[asset]
    pts = [kit._rotate(a, b, yaw) for a, b in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))]
    obstacle = {
        "min_x_cm": int(math.floor(x + min(p[0] for p in pts) * 100)),
        "min_z_cm": int(math.floor(z + min(p[1] for p in pts) * 100)),
        "max_x_cm": int(math.ceil(x + max(p[0] for p in pts) * 100)),
        "max_z_cm": int(math.ceil(z + max(p[1] for p in pts) * 100)),
    }
    structure = {"id": sid, "asset_id": asset, "kind": kit._kind(asset), "x_cm": x, "z_cm": z,
                 "yaw_deg": yaw, "scale_pct": 100}
    return structure, obstacle


def movement_areas(region):
    """Each territory's obstacle-free square (cm), as the core validates it: the habitat
    around the home pad's centre grown by the residents' largest body extent."""
    species = {s["id"]: s for s in region["species"]}
    pads = pads_of(region)
    areas = {}
    for t in region["territories"]:
        extent = max(max(species[r["species"]].get("footprint_half_extent_cm", 0),
                         species[r["species"]].get("body_half_length_cm", 0)) for r in t["residents"])
        b = pads[t["home_pad"]]
        cx, cz = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
        half = t["habitat_half_extent_cm"] + extent
        areas[t["home_pad"]] = (cx - half, cz - half, cx + half, cz + half)
    return areas


def quarter_front_cm(org):
    """How far the quarter's obstacles reach in front of its yard centre (no approach)."""
    return max(o["max_z_cm"] for o in kit.quarter(org, approach=False)["obstacles"])


def quarter_anchor(region, org, pad_id, yaw):
    """Yard centre that puts the quarter's front FRONT_GAP_CM beyond the camp's movement area."""
    area = movement_areas(region)[pad_id]
    cx, cz = (area[0] + area[2]) / 2, (area[1] + area[3]) / 2
    half = (area[2] - area[0]) / 2
    d = (half + FRONT_GAP_CM + quarter_front_cm(org)) / 100
    dx, dz = kit._rotate(0.0, d, yaw)
    return (round(cx - dx * 100), round(cz - dz * 100))


def build(region):
    structures, obstacles = [], []
    for org, pad_id, yaw in QUARTERS:
        anchor = quarter_anchor(region, org, pad_id, yaw)
        side = "w" if anchor[0] < 0 else "e"
        q = kit.quarter(org, anchor=anchor, yaw_deg=yaw, prefix=f"bc_{org}_{side}", approach=False)
        structures += q["structures"]
        obstacles += q["obstacles"]
    for sid, asset, x, z, yaw in STREETS:
        s, o = street_piece(sid, asset, x, z, yaw)
        structures.append(s)
        obstacles.append(o)
    return structures, obstacles


def check(region, structures, obstacles):
    """Fail loudly before writing: the content validator's rules plus walkable gaps."""
    bounds = region["bounds"]
    old = [rect_of(o) for o in region["obstacles"]]
    new = [rect_of(o) for o in obstacles]
    for r in new:
        assert bounds["min_x_cm"] < r[0] and r[2] < bounds["max_x_cm"], r
        assert bounds["min_z_cm"] < r[1] and r[3] < bounds["max_z_cm"], r
        for other in old:
            assert not overlap(r, other, GAP_CM), (r, other)
    for pad in region["spawn_pads"]:
        p = rect_of(pad["bounds"])
        for r in new:
            assert not overlap(p, r, MOUNT_CM), (pad["id"], r)
    for passage in region["passages"]:
        t = rect_of(passage["trigger"])
        for r in new:
            assert not overlap(t, r, MOUNT_CM), (passage["id"], r)
    for pad_id, area in movement_areas(region).items():
        for r in new:
            assert not overlap(area, r, 1), (pad_id, r)
    plaza = region["plaza"]
    for r in new:
        nx = min(max(plaza["x_cm"], r[0]), r[2])
        nz = min(max(plaza["z_cm"], r[1]), r[3])
        assert math.hypot(nx - plaza["x_cm"], nz - plaza["z_cm"]) > plaza["radius_cm"] + GAP_CM, r
    # Street pieces stay off the two passage roads: the west road runs along z = 0 for x < 0,
    # the south road along x = 0 for z < 0.
    for s in structures:
        if s["id"].startswith("bc_street_"):
            west = s["x_cm"] < 0 and abs(s["z_cm"]) <= ROAD_CLEAR_CM + 400
            south = s["z_cm"] < 0 and abs(s["x_cm"]) <= ROAD_CLEAR_CM + 400
            assert not (west or south), s["id"]
    for s in structures:
        assert any(r[0] <= s["x_cm"] <= r[2] and r[1] <= s["z_cm"] <= r[3] for r in new), s["id"]
    for i, a in enumerate(new):
        for b in new[i + 1:]:
            assert not overlap(a, b), (a, b)
    ids = [s["id"] for s in structures] + [s["id"] for s in region["structures"]]
    assert len(ids) == len(set(ids)), "duplicate structure ids"
    for org, pad_id, yaw in QUARTERS:
        anchor = quarter_anchor(region, org, pad_id, yaw)
        side = "w" if anchor[0] < 0 else "e"
        kit.check(org, anchor=anchor, yaw_deg=yaw)
        assert any(s["id"] == f"bc_{org}_{side}_gate_a" for s in structures)
    return len(region["obstacles"]) + len(new)


def pads_of(region):
    return {p["id"]: rect_of(p["bounds"]) for p in region["spawn_pads"]}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="validate without writing")
    args = ap.parse_args()
    text = REGION.read_text(encoding="utf-8")
    region = json.loads(text)
    if any(s["id"].startswith("bc_ash_claw_") for s in region["structures"]):
        print("bandit-city already has its quarters; restore it from Git to regenerate")
        return
    structures, obstacles = build(region)
    total = check(region, structures, obstacles)
    print(f"bandit-city: +{len(structures)} structures, +{len(obstacles)} obstacles ({total} in all)")
    if args.check:
        return
    text = append_items(text, "obstacles", obstacles)
    text = append_items(text, "structures", structures)
    json.loads(text)
    REGION.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
