#!/usr/bin/env python3
"""Deterministic Stage 6 World Expansion generator (ADR-0065).

Generates and updates:
- Square Explorer City (`capital.json`, 180 m x 180 m, >2.5x area, 100% safe, plantations,
  small city mobs, 6 icon-only district signposts, young capybara pen moved out, direct road
  to Beginners' City, and Eastern Frontier Portal Terrace).
- `outer-forest.json` trailhead portal to Trail Forest 1 (`trail-1-gate`).
- 9 new regions: `beginners-city` (no portals, direct road to capital, young capybara pen),
  `trail-forest-1..5` (5 progressive trail forests), `scorched-lands`, `sand-desert`
  (portal-only), and `frozen-desert` (portal-only).
- `content/genetics/genetics.json` (per-territory escalating level overrides).
- `content/climate/world.json` (regional climates for all 13 regions).
- `assets/presentation/gateways.json` (biome gateway monument on every portal passage).
"""

import copy
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REGIONS = ROOT / "content" / "regions"


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def save_json(path: Path, data):
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def rect(x0, z0, x1, z1):
    return {"min_x_cm": x0, "min_z_cm": z0, "max_x_cm": x1, "max_z_cm": z1}


def pad(pid, role, x, z, hx=200, hz=200):
    return {"id": pid, "role": role, "bounds": rect(x - hx, z - hz, x + hx, z + hz)}


def struct(sid, asset_id, kind, x, z, yaw=0, scale=100, footprint=None):
    out = {
        "id": sid,
        "asset_id": asset_id,
        "kind": kind,
        "x_cm": x,
        "z_cm": z,
        "yaw_deg": yaw,
        "scale_pct": scale,
    }
    if footprint is not None:
        out["footprint"] = footprint
    return out


def place(pid, icon, pt, en, x, z, radius=380, ink=None):
    return {
        "id": pid,
        "icon": icon,
        "pt_br": pt,
        "en_us": en,
        "x_cm": x,
        "z_cm": z,
        "radius_cm": radius,
        "ink": ink or [196, 174, 118],
    }


def collect_species_templates():
    templates = {}
    for name in ("capital.json", "beginners-city.json", "outer-forest.json", "river-basin.json", "ancient-highlands.json"):
        p = REGIONS / name
        if not p.exists():
            continue
        data = load_json(p)
        for sp in data.get("species", []):
            templates[sp["id"]] = copy.deepcopy(sp)
    return templates


def scaled_species(templates, sid, hp_mult=1.0, dmg_mult=1.0, xp_mult=1.0, passive=False):
    sp = copy.deepcopy(templates[sid])
    sp["max_hp"] = max(8, min(9500, int(round(sp["max_hp"] * hp_mult))))
    sp["experience"] = max(4, min(9500, int(round(sp["experience"] * xp_mult))))
    sp["companions"] = []
    if passive:
        sp["temperament"] = "passive"
        sp.pop("attack", None)
        sp.pop("charge", None)
        sp["tuning"]["aggro_cm"] = 0
        sp["tuning"]["pursue_ticks"] = 0
        sp["tuning"]["flee_ticks"] = max(sp["tuning"].get("flee_ticks", 60), 60)
        sp["tuning"]["herd"] = {
            "flee_together": True,
            "alert_together": True,
            "defend_kin": False,
            "assist_companions": False,
        }
        sp.pop("elite", None)
        sp.pop("elite_every_spawns", None)
    else:
        if "attack" in sp and sp["attack"]:
            sp["attack"]["damage_hp"] = max(2, int(round(sp["attack"]["damage_hp"] * dmg_mult)))
        if "charge" in sp and sp["charge"]:
            sp["charge"]["damage_hp"] = max(4, int(round(sp["charge"]["damage_hp"] * dmg_mult)))
        if "elite" in sp and sp["elite"]:
            el = sp["elite"]
            el["max_hp"] = max(sp["max_hp"], min(9800, int(round(el["max_hp"] * hp_mult))))
            el["experience"] = max(sp["experience"], min(9800, int(round(el["experience"] * xp_mult))))
            el["companions"] = []
            if "attack" in el and el["attack"]:
                el["attack"]["damage_hp"] = max(4, int(round(el["attack"]["damage_hp"] * dmg_mult)))
            if "charge" in el and el["charge"]:
                el["charge"]["damage_hp"] = max(6, int(round(el["charge"]["damage_hp"] * dmg_mult)))
    return sp


def expand_capital(templates):
    cap_path = REGIONS / "capital.json"
    cap = load_json(cap_path)

    # 1. Exact 180 m x 180 m square (32,400 m^2 = 2.52x original 12,877 m^2),
    # strictly containing the full previous bounds (-5350..3500 x -9350..5200) and Rev 13 (-3500..3500).
    bounds = rect(-8000, -10000, 10000, 8000)
    cap["bounds"] = bounds
    cap["biome"] = "frontier"
    cap["default_risk"] = "green"
    cap["safe_zones"] = [copy.deepcopy(bounds)]
    cap["arrival_sanctuaries"] = []
    cap["red_zones"] = []

    # 2. Remove young capybara pen & species from Explorer City (moved to Beginners' City).
    cap["spawn_pads"] = [p for p in cap["spawn_pads"] if p["id"] != "outpost-farm-home"]
    cap["map_places"] = [m for m in cap["map_places"] if m["id"] not in ("outpost-capybara-pen", "forest-gate")]

    # Add arrival pads for the direct Beginners' City road and the Eastern Frontier Portal Terrace.
    extra_pads = [
        pad("beginners-road-arrival", "arrival", -6650, 0, 200, 200),
        pad("sand-return-arrival", "arrival", 8650, -3800, 200, 200),
        pad("frozen-return-arrival", "arrival", 8650, 3800, 200, 200),
        # Small city mobs roaming the new plantations & western parklands (strictly outside Rev 13)
        pad("city-plantation-meadow", "herd_home", 6000, 2200, 180, 180),
        pad("city-pond-garden", "herd_home", 5200, 6200, 180, 180),
        pad("city-west-orchard", "herd_home", -6400, 2800, 180, 180),
    ]
    existing_pad_ids = {p["id"] for p in cap["spawn_pads"]}
    for p in extra_pads:
        if p["id"] not in existing_pad_ids:
            cap["spawn_pads"].append(p)

    # 3. Four passages:
    #    - 3 Portals along the Eastern Frontier Wall (x = 9250..9550)
    #    - 1 Direct Non-Portal Road exit on the Western Wall (x = -7650..-7350) -> Beginners' City
    cap["passages"] = [
        {
            "id": "forest-gate",
            "kind": "portal",
            "preserve_arrival_lane": True,
            "trigger": rect(9250, -350, 9550, 350),
            "destination_region": "outer-forest",
            "destination_pad": "forest-arrival",
        },
        {
            "id": "sand-desert-gate",
            "kind": "portal",
            "preserve_arrival_lane": True,
            "trigger": rect(9250, -4150, 9550, -3450),
            "destination_region": "sand-desert",
            "destination_pad": "desert-arrival",
        },
        {
            "id": "frozen-desert-gate",
            "kind": "portal",
            "preserve_arrival_lane": True,
            "trigger": rect(9250, 3450, 9550, 4150),
            "destination_region": "frozen-desert",
            "destination_pad": "glacier-arrival",
        },
        {
            "id": "beginners-road",
            "kind": "road",
            "preserve_arrival_lane": True,
            "trigger": rect(-7650, -350, -7350, 350),
            "destination_region": "beginners-city",
            "destination_pad": "explorer-road-arrival",
        },
    ]

    # 4. Small peaceful mobs in Explorer City plantations & parklands (zero young capybaras here!).
    cap["species"] = [
        scaled_species(templates, "gasparinisaura", hp_mult=0.65, xp_mult=0.5, passive=True),
        scaled_species(templates, "bauruemys", hp_mult=0.70, xp_mult=0.5, passive=True),
        scaled_species(templates, "jakapil", hp_mult=0.70, xp_mult=0.5, passive=True),
    ]
    cap["territories"] = [
        {
            "id": "city-plantation-grazers",
            "home_pad": "city-plantation-meadow",
            "habitat_half_extent_cm": 900,
            "spread_cm": 560,
            "spawn_interval_ticks": 50,
            "exclusive": True,
            "residents": [{"species": "gasparinisaura", "count": 4, "respawn_ticks": 260}],
        },
        {
            "id": "city-pond-turtles",
            "home_pad": "city-pond-garden",
            "habitat_half_extent_cm": 820,
            "spread_cm": 520,
            "spawn_interval_ticks": 50,
            "exclusive": True,
            "residents": [{"species": "bauruemys", "count": 4, "respawn_ticks": 260}],
        },
        {
            "id": "city-west-scuttlers",
            "home_pad": "city-west-orchard",
            "habitat_half_extent_cm": 820,
            "spread_cm": 520,
            "spawn_interval_ticks": 50,
            "exclusive": True,
            "residents": [{"species": "jakapil", "count": 4, "respawn_ticks": 260}],
        },
    ]

    # 5. Irrigation pond in the new Southeast Agricultural Quarter (strictly outside Rev 13 [-3500, 3500]).
    cap["water"] = [rect(6850, 5400, 8150, 6650)]

    # 6. Strip previously added Stage 6 structures/obstacles if re-running idempotently.
    existing_struct_ids = {s["id"] for s in cap["structures"]}
    add_obs = []
    add_structs = []

    def add_placed(sid, asset_id, kind, x, z, hx, hz, yaw=0, scale=100, is_building=False):
        if sid in existing_struct_ids:
            return
        fp = rect(x - hx, z - hz, x + hx, z + hz)
        add_obs.append(fp)
        add_structs.append(
            struct(sid, asset_id, kind, x, z, yaw=yaw, scale=scale, footprint=fp if is_building else None)
        )

    # --- Plantations & Farms Quarter (East & Southeast wings, strictly outside Rev 13) ---
    add_placed("plantation_north_a", "city_resource_farm_a", "building", 5500, -1850, 420, 320, yaw=0, is_building=True)
    add_placed("plantation_north_b", "city_resource_farm_a", "building", 7200, -1850, 420, 320, yaw=0, is_building=True)
    add_placed("plantation_south_a", "city_resource_farm_a", "building", 4600, 4150, 420, 320, yaw=180, is_building=True)
    add_placed("plantation_south_b", "city_resource_farm_a", "building", 6900, 3950, 420, 320, yaw=180, is_building=True)
    add_placed("plantation_west_a", "city_resource_farm_a", "building", -6400, 4700, 420, 320, yaw=90, is_building=True)
    add_placed("plantation_crates_a", "outpost_crates_a", "prop", 4650, -900, 120, 100, yaw=15)
    add_placed("plantation_crates_b", "outpost_crates_a", "prop", 7900, 2900, 120, 100, yaw=-25)
    add_placed("plantation_planter_a", "city_plaza_planter_a", "prop", 4800, 750, 130, 130, yaw=0)
    add_placed("plantation_planter_b", "city_plaza_planter_a", "prop", 7400, 750, 130, 130, yaw=90)
    add_placed("plantation_bench_a", "city_plaza_bench_a", "prop", 6200, 4950, 130, 75, yaw=0)
    add_placed("west_park_planter_a", "city_plaza_planter_a", "prop", -6300, 1250, 130, 130, yaw=0)
    add_placed("west_park_bench_a", "city_plaza_bench_a", "prop", -5600, 1250, 130, 75, yaw=90)

    # --- Open Timber Road Gate Posts framing the direct road to Beginners' City (NO portal!) ---
    add_placed("beginners_road_post_n", "outpost_gate_post_a", "gate", -7200, -560, 75, 75, yaw=90)
    add_placed("beginners_road_post_s", "outpost_gate_post_a", "gate", -7200, 560, 75, 75, yaw=90)

    # --- 6 Icon-Only District Signposts (ZERO TEXT, pure 3D emblems!) ---
    add_placed("sign_plaza_east", "city_sign_plaza_a", "prop", 4100, -760, 55, 55, yaw=-90, scale=115)
    add_placed("sign_market_west", "city_sign_market_a", "prop", -5750, -1100, 55, 55, yaw=90, scale=115)
    add_placed("sign_ranch_north", "city_sign_ranch_a", "prop", 950, -5150, 55, 55, yaw=0, scale=115)
    add_placed("sign_forge_north", "city_sign_forge_a", "prop", -1450, -4750, 55, 55, yaw=0, scale=115)
    add_placed("sign_farm_east", "city_sign_farm_a", "prop", 4250, 2350, 55, 55, yaw=-90, scale=115)
    add_placed("sign_beginners_west", "city_sign_beginners_a", "prop", -6600, -780, 55, 55, yaw=90, scale=115)

    cap["obstacles"].extend(add_obs)
    cap["structures"].extend(add_structs)

    # Update map_places for the expanded city
    new_places = [
        place("forest-gate", "passage", "Portal da Floresta", "Forest Portal", 9400, 0, 260, [110, 215, 224]),
        place("sand-desert-gate", "passage", "Portal do Deserto de Areia", "Sand Desert Portal", 9400, -3800, 260, [224, 184, 96]),
        place("frozen-desert-gate", "passage", "Portal do Deserto Congelado", "Frozen Desert Portal", 9400, 3800, 260, [144, 216, 240]),
        place("beginners-road", "trail", "Estrada dos Iniciantes", "Beginners' Road", -7500, 0, 320, [134, 212, 134]),
        place("east-plantations", "farm", "Distrito das Plantações", "Plantation Quarter", 6100, 2200, 750, [156, 206, 118]),
        place("west-gardens", "meadow", "Jardins do Oeste", "Western Gardens", -6400, 2800, 620, [132, 198, 136]),
    ]
    existing_place_ids = {m["id"] for m in cap["map_places"]}
    for mp in new_places:
        if mp["id"] not in existing_place_ids:
            cap["map_places"].append(mp)

    save_json(cap_path, cap)
    print(f"Updated capital.json: obstacles={len(cap['obstacles'])}, structures={len(cap['structures'])}, places={len(cap['map_places'])}")


def update_outer_forest():
    of_path = REGIONS / "outer-forest.json"
    of = load_json(of_path)
    of["biome"] = "frontier"
    # Ensure passage kinds are explicit
    for p in of["passages"]:
        p["kind"] = "portal"
    of["passages"] = [p for p in of["passages"] if p["id"] != "trail-1-gate"]
    of["spawn_pads"] = [p for p in of["spawn_pads"] if p["id"] != "trail-1-arrival"]
    of["map_places"] = [m for m in of["map_places"] if m["id"] != "trail-1-gate"]
    of["passages"].append(
        {
            "id": "trail-1-gate",
            "kind": "portal",
            "preserve_arrival_lane": True,
            "trigger": rect(8400, -350, 8700, 350),
            "destination_region": "trail-forest-1",
            "destination_pad": "west-arrival",
        }
    )
    of["spawn_pads"].append(pad("trail-1-arrival", "arrival", 7850, 0, 200, 200))
    of["map_places"].append(
        place("trail-1-gate", "passage", "Trilha da Mata do Broto", "Sproutwood Trailhead", 8550, 0, 260, [118, 214, 174])
    )
    save_json(of_path, of)
    print("Updated outer-forest.json with trail-1-gate")


def build_beginners_city(templates):
    bounds = rect(-5200, -5200, 5200, 5200)  # 104 m x 104 m, 100% Green Safe, NO PORTALS!
    obstacles = [
        # Timber road gate posts on East border leading directly to Explorer City
        rect(4300, -580, 4460, -420),
        rect(4300, 420, 4460, 580),
        # Welcome lodge & training buildings
        rect(-1400, -2900, -600, -2100),  # starter lodge
        rect(1200, -2900, 2050, -2150),   # beginner stable
        rect(-3600, -1600, -2600, -700),  # training ground
        rect(1100, 1800, 2200, 2900),     # ranch training ring
        rect(-3400, 1700, -2550, 2350),   # starter resource farm
        # Young capybara pen fence perimeter (around (-800, 2300), leaving wide openings!)
        rect(-2000, 1200, -900, 1300),
        rect(-200, 1200, 900, 1300),
        rect(-2000, 3300, 900, 3400),
        # Signposts & props
        rect(3200, -760, 3310, -650),
        rect(1400, 620, 1510, 730),
        rect(-2100, -1950, -1990, -1840),
    ]
    structures = [
        struct("bc_gate_post_n", "outpost_gate_post_a", "gate", 4380, -500, yaw=-90),
        struct("bc_gate_post_s", "outpost_gate_post_a", "gate", 4380, 500, yaw=-90),
        struct("bc_lodge", "outpost_lodge_a", "building", -1000, -2500, yaw=0, footprint=obstacles[2]),
        struct("bc_stable", "outpost_stable_a", "building", 1625, -2525, yaw=0, footprint=obstacles[3]),
        struct("bc_training", "city_training_ground_a", "building", -3100, -1150, yaw=90, footprint=obstacles[4]),
        struct("bc_ring", "city_ranch_training_ring_a", "enclosure", 1650, 2350, yaw=0, footprint=obstacles[5]),
        struct("bc_farm", "city_resource_farm_a", "building", -2975, 2025, yaw=90, footprint=obstacles[6]),
        struct("bc_pen_fence_nw", "outpost_fence_a", "fence", -1450, 1250, yaw=0),
        struct("bc_pen_fence_ne", "outpost_fence_a", "fence", 350, 1250, yaw=0),
        struct("bc_pen_fence_s", "outpost_fence_a", "fence", -550, 3350, yaw=0),
        struct("bc_sign_road", "city_sign_plaza_a", "prop", 3255, -705, yaw=-90, scale=115),
        struct("bc_sign_ranch", "city_sign_ranch_a", "prop", 1455, 675, yaw=180, scale=115),
        struct("bc_sign_farm", "city_sign_farm_a", "prop", -2045, -1895, yaw=0, scale=115),
    ]
    capy_juv = copy.deepcopy(templates["capybara-juvenile"])
    region = {
        "schema_version": 1,
        "id": "beginners-city",
        "online_id": 5,
        "biome": "frontier",
        "pt_br": "Cidade dos Iniciantes",
        "en_us": "Beginners' City",
        "bounds": bounds,
        "default_risk": "green",
        "safe_zones": [copy.deepcopy(bounds)],
        "arrival_sanctuaries": [],
        "red_zones": [],
        "map_palette": {
            "safe": [108, 184, 134],
            "pvp": [177, 79, 73],
            "frontier": [208, 162, 74],
            "lawless": [176, 56, 54],
        },
        "map_places": [
            place("beginners-plaza", "trail", "Praça dos Aprendizes", "Apprentice Plaza", 0, 0, 420, [212, 186, 120]),
            place("beginners-capybara-pen", "farm", "Cercado de Capivaras Jovens", "Young Capybara Pen", -550, 2300, 680, [160, 214, 132]),
            place("beginners-training", "training_ground", "Pátio de Treino", "Training Yard", -3100, -1150, 500, [198, 174, 118]),
            place("explorer-road", "trail", "Estrada para a Cidade", "Road to Explorer City", 4700, 0, 300, [142, 216, 146]),
        ],
        "default_spawn_pad": "beginners-plaza",
        "plaza": {"x_cm": 0, "z_cm": 0, "radius_cm": 750},
        "obstacles": obstacles,
        "water": [rect(-4400, -4400, -3300, -3400)],
        "spawn_pads": [
            pad("beginners-plaza", "arrival", 0, 0, 220, 220),
            pad("explorer-road-arrival", "arrival", 3850, 0, 200, 200),
            pad("beginners-capybara-home", "herd_home", -550, 2300, 180, 180),
        ],
        "passages": [
            {
                "id": "explorer-road",
                "kind": "road",
                "preserve_arrival_lane": True,
                "trigger": rect(4550, -350, 4850, 350),
                "destination_region": "capital",
                "destination_pad": "beginners-road-arrival",
            }
        ],
        "species": [capy_juv],
        "territories": [
            {
                "id": "beginners-capybara-pen",
                "home_pad": "beginners-capybara-home",
                "habitat_half_extent_cm": 820,
                "spread_cm": 540,
                "spawn_interval_ticks": 40,
                "exclusive": True,
                "residents": [{"species": "capybara-juvenile", "count": 6, "respawn_ticks": 240}],
            }
        ],
        "structures": structures,
    }
    save_json(REGIONS / "beginners-city.json", region)
    print("Generated beginners-city.json (NO portals, direct road, young capybara pen)")


def build_wild_region(
    templates,
    *,
    rid,
    online_id,
    biome,
    pt_br,
    en_us,
    default_risk,
    red_zones,
    passages,
    arrival_pads,
    species_specs,
    territories_spec,
    water_rects,
    obstacle_rects,
    structures_list,
    extra_places,
    palette,
    bounds_half=(5800, 5200),
):
    hx, hz = bounds_half
    bounds = rect(-hx, -hz, hx, hz)
    sanctuaries = []
    for ap in arrival_pads:
        cx = (ap["bounds"]["min_x_cm"] + ap["bounds"]["max_x_cm"]) // 2
        cz = (ap["bounds"]["min_z_cm"] + ap["bounds"]["max_z_cm"]) // 2
        sanctuaries.append(
            rect(
                max(-hx + 100, cx - 520),
                max(-hz + 100, cz - 520),
                min(hx - 100, cx + 520),
                min(hz - 100, cz + 520),
            )
        )

    spawn_pads = list(arrival_pads)
    territories = []
    map_places = list(extra_places)
    for t in territories_spec:
        pid = t["pad_id"]
        spawn_pads.append(pad(pid, "herd_home", t["x"], t["z"], 180, 180))
        territories.append(
            {
                "id": t["id"],
                "home_pad": pid,
                "habitat_half_extent_cm": t.get("radius", 900),
                "spread_cm": t.get("spread", 580),
                "spawn_interval_ticks": 55,
                "exclusive": len(t["residents"]) == 1,
                "residents": [
                    {"species": s, "count": cnt, "respawn_ticks": t.get("respawn", 360)}
                    for s, cnt in t["residents"]
                ],
            }
        )
        map_places.append(
            place(t["id"], t.get("icon", "den"), t["pt"], t["en"], t["x"], t["z"], t.get("radius", 700), t.get("ink"))
        )

    species_list = [
        scaled_species(templates, sid, hp_mult=hp, dmg_mult=dmg, xp_mult=xp)
        for sid, hp, dmg, xp in species_specs
    ]
    by_id = {sp["id"]: sp for sp in species_list}
    for t in territories_spec:
        rids = [s for s, _ in t["residents"]]
        if len(rids) > 1:
            for a in rids:
                for b in rids:
                    if a != b and b not in by_id[a]["companions"]:
                        by_id[a]["companions"].append(b)

    region = {
        "schema_version": 1,
        "id": rid,
        "online_id": online_id,
        "biome": biome,
        "pt_br": pt_br,
        "en_us": en_us,
        "bounds": bounds,
        "default_risk": default_risk,
        "safe_zones": [],
        "arrival_sanctuaries": sanctuaries,
        "red_zones": red_zones,
        "map_palette": palette,
        "map_places": map_places,
        "default_spawn_pad": arrival_pads[0]["id"],
        "obstacles": obstacle_rects,
        "water": water_rects,
        "spawn_pads": spawn_pads,
        "passages": passages,
        "species": species_list,
        "territories": territories,
        "structures": structures_list,
    }
    save_json(REGIONS / f"{rid}.json", region)
    print(f"Generated {rid}.json (online_id={online_id}, biome={biome}, risk={default_risk})")


def generate_all():
    templates = collect_species_templates()
    expand_capital(templates)
    update_outer_forest()
    build_beginners_city(templates)

    forest_palette = {
        "safe": [103, 178, 153],
        "pvp": [170, 81, 84],
        "frontier": [208, 162, 74],
        "lawless": [176, 56, 54],
    }
    scorched_palette = {
        "safe": [126, 172, 146],
        "pvp": [196, 86, 58],
        "frontier": [198, 118, 62],
        "lawless": [188, 52, 42],
    }
    sand_palette = {
        "safe": [128, 182, 142],
        "pvp": [194, 114, 62],
        "frontier": [224, 174, 88],
        "lawless": [194, 72, 52],
    }
    frozen_palette = {
        "safe": [124, 198, 212],
        "pvp": [158, 92, 126],
        "frontier": [156, 196, 224],
        "lawless": [178, 68, 92],
    }

    # --- 5 Progressive Trail Forests (IDs 6..10): escalating levels & danger along a frontier trail ---
    trail_defs = [
        {
            "rid": "trail-forest-1",
            "oid": 6,
            "pt": "Mata do Broto",
            "en": "Sproutwood Trail",
            "prev": ("outer-forest", "trail-1-arrival", "Retorno à Floresta Exterior", "Back to Outer Forest"),
            "next": ("trail-forest-2", "west-arrival", "Trilha do Bosque da Neblina", "Mistbark Grove Gate"),
            "risk": "yellow",
            "red": [],
            "species": [("gasparinisaura", 1.1, 1.0, 1.15), ("mussaurus", 1.15, 1.0, 1.2), ("buitreraptor", 1.1, 1.05, 1.2)],
            "terrs": [
                {"id": "tf1-glade", "pad_id": "tf1-glade-pad", "x": -1100, "z": -2300, "pt": "Clareira dos Brotos", "en": "Sprout Glade", "icon": "meadow", "residents": [("gasparinisaura", 3), ("mussaurus", 2)]},
                {"id": "tf1-hollow", "pad_id": "tf1-hollow-pad", "x": 1600, "z": 2100, "pt": "Toca dos Buitreraptores", "en": "Buitreraptor Hollow", "icon": "den", "residents": [("buitreraptor", 3)]},
            ],
            "levels": {"tf1-glade": {"gasparinisaura": (3, 5), "mussaurus": (3, 5)}, "tf1-hollow": {"buitreraptor": (4, 6)}},
        },
        {
            "rid": "trail-forest-2",
            "oid": 7,
            "pt": "Bosque da Neblina",
            "en": "Mistbark Grove",
            "prev": ("trail-forest-1", "east-arrival", "Trilha da Mata do Broto", "Back to Sproutwood"),
            "next": ("trail-forest-3", "west-arrival", "Trilha da Selva dos Cipós", "Vinecanopy Wilds Gate"),
            "risk": "yellow",
            "red": [],
            "species": [("jakapil", 1.25, 1.1, 1.3), ("campinasuchus", 1.15, 1.15, 1.3), ("toxodon", 1.25, 1.15, 1.35)],
            "terrs": [
                {"id": "tf2-mist-bank", "pad_id": "tf2-bank-pad", "x": -1200, "z": 2200, "pt": "Margem Nebulosa", "en": "Misty Bank", "icon": "wallow", "residents": [("campinasuchus", 3), ("jakapil", 2)]},
                {"id": "tf2-moss-ridge", "pad_id": "tf2-ridge-pad", "x": 1700, "z": -2200, "pt": "Crista dos Toxodontes", "en": "Toxodon Ridge", "icon": "den", "residents": [("toxodon", 3)]},
            ],
            "levels": {"tf2-mist-bank": {"campinasuchus": (6, 8), "jakapil": (6, 8)}, "tf2-moss-ridge": {"toxodon": (7, 9)}},
        },
        {
            "rid": "trail-forest-3",
            "oid": 8,
            "pt": "Selva dos Cipós",
            "en": "Vinecanopy Wilds",
            "prev": ("trail-forest-2", "east-arrival", "Trilha do Bosque da Neblina", "Back to Mistbark Grove"),
            "next": ("trail-forest-4", "west-arrival", "Trilha da Mata da Presa", "Fangshade Deepwood Gate"),
            "risk": "yellow",
            "red": [rect(400, -4600, 4400, 4600)],
            "species": [("austroraptor", 1.25, 1.2, 1.4), ("stegouros", 1.25, 1.2, 1.45), ("terror-bird", 1.35, 1.25, 1.5)],
            "terrs": [
                {"id": "tf3-canopy-hunt", "pad_id": "tf3-hunt-pad", "x": -1300, "z": -2300, "pt": "Trilha dos Austroraptores", "en": "Austroraptor Run", "icon": "roost", "residents": [("austroraptor", 3), ("stegouros", 2)]},
                {"id": "tf3-terror-roost", "pad_id": "tf3-roost-pad", "x": 1800, "z": 2100, "pt": "Ninho dos Cipós", "en": "Vinecanopy Roost", "icon": "roost", "residents": [("terror-bird", 3)]},
            ],
            "levels": {"tf3-canopy-hunt": {"austroraptor": (9, 12), "stegouros": (9, 12)}, "tf3-terror-roost": {"terror-bird": (10, 13)}},
        },
        {
            "rid": "trail-forest-4",
            "oid": 9,
            "pt": "Mata da Presa",
            "en": "Fangshade Deepwood",
            "prev": ("trail-forest-3", "east-arrival", "Trilha da Selva dos Cipós", "Back to Vinecanopy"),
            "next": ("trail-forest-5", "west-arrival", "Trilha da Floresta Primordial", "Primeval Canopy Gate"),
            "risk": "yellow",
            "red": [rect(-1200, -4800, 4600, 4800)],
            "species": [("irritator", 1.35, 1.3, 1.6), ("secernosaurus", 1.35, 1.25, 1.55), ("aucasaurus", 1.2, 1.2, 1.5)],
            "terrs": [
                {"id": "tf4-fang-marsh", "pad_id": "tf4-marsh-pad", "x": -1400, "z": 2200, "pt": "Brejo da Presa", "en": "Fang Marsh", "icon": "wallow", "residents": [("irritator", 3), ("secernosaurus", 2)]},
                {"id": "tf4-predator-den", "pad_id": "tf4-den-pad", "x": 1800, "z": -2200, "pt": "Covil Sombrio", "en": "Fangshade Den", "icon": "den", "residents": [("aucasaurus", 3)]},
            ],
            "levels": {"tf4-fang-marsh": {"irritator": (13, 16), "secernosaurus": (13, 15)}, "tf4-predator-den": {"aucasaurus": (14, 17)}},
        },
        {
            "rid": "trail-forest-5",
            "oid": 10,
            "pt": "Floresta Primordial",
            "en": "Primeval Canopy",
            "prev": ("trail-forest-4", "east-arrival", "Trilha da Mata da Presa", "Back to Fangshade"),
            "next": ("scorched-lands", "west-arrival", "Portal da Terra Arrasada", "Scorched Badlands Portal"),
            "risk": "red",
            "red": [],
            "species": [("aucasaurus", 1.45, 1.35, 1.75), ("megatherium", 1.4, 1.35, 1.8), ("tyrannosaurus-rex", 1.2, 1.2, 1.7)],
            "terrs": [
                {"id": "tf5-ancient-den", "pad_id": "tf5-den-pad", "x": -1400, "z": -2300, "pt": "Clareira Ancestral", "en": "Primeval Glade", "icon": "den", "residents": [("megatherium", 3), ("aucasaurus", 2)]},
                {"id": "tf5-apex-ridge", "pad_id": "tf5-apex-pad", "x": 1600, "z": 2200, "pt": "Domínio do Tirano", "en": "Tyrant Domain", "icon": "den", "residents": [("tyrannosaurus-rex", 1)]},
            ],
            "levels": {"tf5-ancient-den": {"megatherium": (17, 20), "aucasaurus": (17, 20)}, "tf5-apex-ridge": {"tyrannosaurus-rex": (19, 22)}},
        },
    ]

    territory_levels = {}
    for td in trail_defs:
        prev_reg, prev_pad, prev_pt, prev_en = td["prev"]
        next_reg, next_pad, next_pt, next_en = td["next"]
        build_wild_region(
            templates,
            rid=td["rid"],
            online_id=td["oid"],
            biome="frontier",
            pt_br=td["pt"],
            en_us=td["en"],
            default_risk=td["risk"],
            red_zones=td["red"],
            passages=[
                {
                    "id": "west-gate",
                    "kind": "portal",
                    "preserve_arrival_lane": True,
                    "trigger": rect(-5350, -350, -5050, 350),
                    "destination_region": prev_reg,
                    "destination_pad": prev_pad,
                },
                {
                    "id": "east-gate",
                    "kind": "portal",
                    "preserve_arrival_lane": True,
                    "trigger": rect(5050, -350, 5350, 350),
                    "destination_region": next_reg,
                    "destination_pad": next_pad,
                },
            ],
            arrival_pads=[
                pad("west-arrival", "arrival", -4350, 0, 200, 200),
                pad("east-arrival", "arrival", 4350, 0, 200, 200),
            ],
            species_specs=td["species"],
            territories_spec=td["terrs"],
            water_rects=[rect(-400, -450, 500, 450)],
            obstacle_rects=[
                rect(-4000, -4000, -3400, -3400),
                rect(3400, -4000, 4000, -3400),
                rect(-4000, 3400, -3400, 4000),
                rect(3400, 3400, 4000, 4000),
            ],
            structures_list=[],
            extra_places=[
                place("west-gate", "passage", prev_pt, prev_en, -5200, 0, 260, [118, 214, 198]),
                place("east-gate", "passage", next_pt, next_en, 5200, 0, 260, [118, 214, 198]),
            ],
            palette=forest_palette,
        )
        territory_levels.update(td["levels"])

    # --- Scorched Badlands (`scorched-lands`, id 11, biome="scorched", end of the 5-forest trail) ---
    build_wild_region(
        templates,
        rid="scorched-lands",
        online_id=11,
        biome="scorched",
        pt_br="Terra Arrasada",
        en_us="Scorched Badlands",
        default_risk="red",
        red_zones=[],
        passages=[
            {
                "id": "primeval-gate",
                "kind": "portal",
                "preserve_arrival_lane": True,
                "trigger": rect(-5350, -350, -5050, 350),
                "destination_region": "trail-forest-5",
                "destination_pad": "east-arrival",
            }
        ],
        arrival_pads=[pad("west-arrival", "arrival", -4350, 0, 200, 200)],
        species_specs=[
            ("aucasaurus", 1.75, 1.55, 2.1),
            ("megatherium", 1.7, 1.5, 2.05),
            ("tyrannosaurus-rex", 1.45, 1.4, 2.0),
        ],
        territories_spec=[
            {"id": "scorched-caldera", "pad_id": "sc-caldera-pad", "x": -600, "z": -2300, "pt": "Caldeira das Cinzas", "en": "Ash Caldera", "icon": "den", "residents": [("aucasaurus", 3), ("megatherium", 2)], "ink": [224, 118, 72]},
            {"id": "scorched-obsidian-maw", "pad_id": "sc-maw-pad", "x": 2200, "z": 2100, "pt": "Fenda de Obsidiana", "en": "Obsidian Maw", "icon": "den", "residents": [("tyrannosaurus-rex", 1), ("aucasaurus", 2)], "ink": [232, 92, 62]},
        ],
        water_rects=[rect(-300, -350, 650, 450)],
        obstacle_rects=[
            rect(-4000, -4000, -3300, -3300),
            rect(3400, -4000, 4100, -3300),
            rect(-4000, 3300, -3300, 4000),
            rect(4100, 3600, 4700, 4200),
        ],
        structures_list=[],
        extra_places=[
            place("primeval-gate", "passage", "Portal da Floresta Primordial", "Primeval Canopy Portal", -5200, 0, 260, [224, 124, 68]),
        ],
        palette=scorched_palette,
    )
    territory_levels["scorched-caldera"] = {"aucasaurus": (21, 24), "megatherium": (21, 24)}
    territory_levels["scorched-obsidian-maw"] = {"tyrannosaurus-rex": (23, 26), "aucasaurus": (22, 25)}

    # --- Sand Desert (`sand-desert`, id 12, biome="sand_desert", PORTAL-ONLY to Explorer City!) ---
    build_wild_region(
        templates,
        rid="sand-desert",
        online_id=12,
        biome="sand_desert",
        pt_br="Deserto de Areia",
        en_us="Sunscorch Dunes",
        default_risk="yellow",
        red_zones=[rect(200, -4800, 5200, 4800)],
        passages=[
            {
                "id": "capital-portal",
                "kind": "portal",
                "preserve_arrival_lane": True,
                "trigger": rect(-5350, -350, -5050, 350),
                "destination_region": "capital",
                "destination_pad": "sand-return-arrival",
            }
        ],
        arrival_pads=[pad("desert-arrival", "arrival", -4350, 0, 200, 200)],
        species_specs=[
            ("terror-bird", 1.6, 1.45, 1.9),
            ("stegouros", 1.65, 1.4, 1.85),
            ("aucasaurus", 1.7, 1.5, 2.0),
        ],
        territories_spec=[
            {"id": "sand-oasis-rim", "pad_id": "sd-oasis-pad", "x": -900, "z": 2300, "pt": "Oásis das Dunas", "en": "Dune Oasis", "icon": "wallow", "residents": [("stegouros", 3), ("terror-bird", 2)], "ink": [232, 194, 108]},
            {"id": "sand-sun-canyon", "pad_id": "sd-canyon-pad", "x": 2300, "z": -2200, "pt": "Cânion Solar", "en": "Sunscorch Canyon", "icon": "den", "residents": [("aucasaurus", 3), ("terror-bird", 2)], "ink": [228, 148, 76]},
        ],
        water_rects=[rect(-600, -450, 500, 450)],  # Central desert oasis pond
        obstacle_rects=[
            rect(-4000, -4000, -3300, -3300),
            rect(3500, 3400, 4200, 4100),
            rect(4100, -400, 4700, 400),
            rect(-4000, 3600, -3300, 4200),
        ],
        structures_list=[],
        extra_places=[
            place("capital-portal", "passage", "Portal da Cidade dos Exploradores", "Explorer City Portal", -5200, 0, 260, [232, 188, 92]),
        ],
        palette=sand_palette,
    )
    territory_levels["sand-oasis-rim"] = {"stegouros": (18, 21), "terror-bird": (19, 22)}
    territory_levels["sand-sun-canyon"] = {"aucasaurus": (21, 24), "terror-bird": (20, 23)}

    # --- Frozen Desert (`frozen-desert`, id 13, biome="frozen_desert", PORTAL-ONLY to Explorer City!) ---
    build_wild_region(
        templates,
        rid="frozen-desert",
        online_id=13,
        biome="frozen_desert",
        pt_br="Deserto Congelado",
        en_us="Frostbite Wastes",
        default_risk="red",
        red_zones=[],
        passages=[
            {
                "id": "capital-portal",
                "kind": "portal",
                "preserve_arrival_lane": True,
                "trigger": rect(-5350, -350, -5050, 350),
                "destination_region": "capital",
                "destination_pad": "frozen-return-arrival",
            }
        ],
        arrival_pads=[pad("glacier-arrival", "arrival", -4350, 0, 200, 200)],
        species_specs=[
            ("megatherium", 1.9, 1.65, 2.3),
            ("toxodon", 1.95, 1.6, 2.2),
            ("tyrannosaurus-rex", 1.65, 1.55, 2.35),
        ],
        territories_spec=[
            {"id": "frozen-glacier-shelf", "pad_id": "fd-shelf-pad", "x": -900, "z": -2300, "pt": "Plataforma Glacial", "en": "Glacier Shelf", "icon": "den", "residents": [("megatherium", 3), ("toxodon", 2)], "ink": [154, 212, 238]},
            {"id": "frozen-frost-crown", "pad_id": "fd-crown-pad", "x": 2200, "z": 2100, "pt": "Coroa do Gelo", "en": "Frost Crown", "icon": "den", "residents": [("tyrannosaurus-rex", 1), ("megatherium", 2)], "ink": [132, 198, 242]},
        ],
        water_rects=[rect(-400, -400, 700, 500)],  # Frozen glacial lake
        obstacle_rects=[
            rect(-4000, 3400, -3300, 4100),
            rect(3500, -4000, 4200, -3300),
            rect(4100, -400, 4700, 400),
            rect(-4000, -4200, -3300, -3500),
        ],
        structures_list=[],
        extra_places=[
            place("capital-portal", "passage", "Portal da Cidade dos Exploradores", "Explorer City Portal", -5200, 0, 260, [142, 214, 242]),
        ],
        palette=frozen_palette,
    )
    territory_levels["frozen-glacier-shelf"] = {"megatherium": (22, 25), "toxodon": (22, 25)}
    territory_levels["frozen-frost-crown"] = {"tyrannosaurus-rex": (25, 28), "megatherium": (24, 27)}

    # --- Update genetics.json with territory overrides ---
    gen_path = ROOT / "content" / "genetics" / "genetics.json"
    gen = load_json(gen_path)
    # City peaceful small mobs stay Lv 1-2; Beginners' City young capybaras Lv 1-2
    territory_levels["city-plantation-grazers"] = {"gasparinisaura": (1, 2)}
    territory_levels["city-pond-turtles"] = {"bauruemys": (1, 2)}
    territory_levels["city-west-scuttlers"] = {"jakapil": (1, 2)}
    territory_levels["beginners-capybara-pen"] = {"capybara-juvenile": (1, 2)}
    for tid, sp_map in territory_levels.items():
        gen["territories"][tid] = {
            sp: {"kind": "uniform", "minimum": lo, "maximum": hi}
            for sp, (lo, hi) in sp_map.items()
        }
    save_json(gen_path, gen)
    print(f"Updated genetics.json ({len(gen['territories'])} territory overrides)")

    # --- Update climate/world.json for all 13 regions ---
    clim_path = ROOT / "content" / "climate" / "world.json"
    clim = load_json(clim_path)
    base_regions = {r["region"]: r for r in clim["regions"] if r["region"] in ("capital", "outer-forest", "river-basin", "ancient-highlands")}
    extra_climates = [
        ("beginners-city", [-280, 0], 255, 40, 480, 200, 210, [55, 30, 8, 5, 2]),
        ("trail-forest-1", [620, 220], 240, 35, 720, 480, 180, [28, 27, 20, 20, 5]),
        ("trail-forest-2", [900, 320], 230, 35, 780, 580, 195, [20, 25, 25, 24, 6]),
        ("trail-forest-3", [1180, 420], 225, 35, 810, 560, 220, [18, 22, 24, 28, 8]),
        ("trail-forest-4", [1460, 520], 215, 40, 800, 540, 250, [15, 20, 25, 30, 10]),
        ("trail-forest-5", [1740, 620], 205, 45, 790, 520, 290, [14, 18, 24, 30, 14]),
        ("scorched-lands", [2050, 740], 385, 75, 140, 60, 520, [55, 25, 10, 5, 5]),
        ("sand-desert", [800, -900], 410, 120, 90, 20, 460, [74, 18, 5, 2, 1]),
        ("frozen-desert", [800, 1100], -65, 65, 320, 180, 720, [35, 35, 20, 8, 2]),
    ]
    clim["regions"] = [
        base_regions["capital"],
        base_regions["outer-forest"],
        base_regions["river-basin"],
        base_regions["ancient-highlands"],
    ]
    for rkey, pos, temp, swing, hum, mist, wind, weights in extra_climates:
        clim["regions"].append(
            {
                "region": rkey,
                "position": pos,
                "temperature_deci_celsius": temp,
                "diurnal_swing_deci_celsius": swing,
                "humidity_permille": hum,
                "morning_mist_permille": mist,
                "wind_speed_cm_s": wind,
                "prevailing_wind_turns": 24576,
                "weights": weights,
            }
        )
    save_json(clim_path, clim)
    print(f"Updated climate/world.json ({len(clim['regions'])} regions)")

    # --- Update content/catalog.json entries for all 9 new regions ---
    cat_path = ROOT / "content" / "catalog.json"
    cat = load_json(cat_path)
    existing_ids = {(e["kind"], e["id"]) for e in cat["entries"]}
    new_region_ids = [
        "beginners-city",
        "trail-forest-1",
        "trail-forest-2",
        "trail-forest-3",
        "trail-forest-4",
        "trail-forest-5",
        "scorched-lands",
        "sand-desert",
        "frozen-desert",
    ]
    for rid in new_region_ids:
        if ("region", rid) not in existing_ids:
            cat["entries"].append(
                {"path": f"regions/{rid}.json", "kind": "region", "id": rid, "sha256": "0" * 64}
            )
    save_json(cat_path, cat)

    # --- Generate complete assets/presentation/gateways.json covering EVERY PassageKind::Portal ---
    gateways = []

    def gw(region, passage, asset, entry_yaw, front_yaw, scale=(1.0, 1.0, 1.0)):
        gateways.append(
            {
                "region": region,
                "passage": passage,
                "asset": asset,
                "road_entry_yaw_degrees": entry_yaw,
                "front_yaw_degrees": front_yaw,
                "before_trigger_m": 1.45,
                "scale": list(scale),
            }
        )

    # Capital's 3 Eastern portals (beginners-road is PassageKind::Road -> NO portal!)
    gw("capital", "forest-gate", "ancestral_gateway_ruin", -90.0, -72.0, (1.15, 1.0, 1.0))
    gw("capital", "sand-desert-gate", "gateway_sand_sandstone", -90.0, -90.0)
    gw("capital", "frozen-desert-gate", "gateway_frozen_glacier", -90.0, -90.0)
    # Outer Forest (3 portals)
    gw("outer-forest", "capital-gate", "ancestral_gateway_ruin", 90.0, 90.0)
    gw("outer-forest", "basin-gate", "ancestral_gateway_ruin", 0.0, 0.0)
    gw("outer-forest", "trail-1-gate", "ancestral_gateway_ruin", -90.0, -90.0)
    # River Basin (2 portals)
    gw("river-basin", "forest-gate", "ancestral_gateway_ruin", 90.0, 90.0)
    gw("river-basin", "highlands-gate", "ancestral_gateway_ruin", -90.0, -90.0)
    # Ancient Highlands (1 portal)
    gw("ancient-highlands", "basin-gate", "ancestral_gateway_ruin", 90.0, 90.0)
    # 5 Trail Forests (10 portals: west + east each, with TF5 east themed obsidian for Scorched!)
    for i in range(1, 6):
        gw(f"trail-forest-{i}", "west-gate", "ancestral_gateway_ruin", 90.0, 90.0)
        east_asset = "gateway_scorched_obsidian" if i == 5 else "ancestral_gateway_ruin"
        gw(f"trail-forest-{i}", "east-gate", east_asset, -90.0, -90.0)
    # Scorched Badlands, Sand Desert, Frozen Desert (biome-themed gateways!)
    gw("scorched-lands", "primeval-gate", "gateway_scorched_obsidian", 90.0, 90.0)
    gw("sand-desert", "capital-portal", "gateway_sand_sandstone", 90.0, 90.0)
    gw("frozen-desert", "capital-portal", "gateway_frozen_glacier", 90.0, 90.0)

    save_json(ROOT / "assets" / "presentation" / "gateways.json", gateways)
    print(f"Generated assets/presentation/gateways.json ({len(gateways)} portal gateways; 0 road portals)")


if __name__ == "__main__":
    generate_all()
