#!/usr/bin/env python3
"""Deterministic Stage 7 Bandit NPCs & Bandit City generator (ADR-0066).

Authors:
- 6 mounted aggressive Bandit NPC species (3 organizations + Alpha leaders):
  - Ashclaw Raiders (`ash_claw` / Garra de Cinza): `bandit-raider` & `bandit-raider-alpha`
  - Ironfang Syndicate (`iron_fang` / Dente de Ferro): `bandit-pillager` & `bandit-pillager-alpha`
  - Frost Crown Cartel (`frost_crown` / Coroa de Geada): `bandit-marauder` & `bandit-marauder-alpha`
- New 14th region `bandit-city.json` (Cidade dos Bandidos / Bandit City, fortified Red-zone stronghold)
  connected to both `scorched-lands` and `ancient-highlands`.
- Roaming mounted bandit packs placed in `trail-forest-2`, `trail-forest-4`, `sand-desert`, `frozen-desert`.
- Updates `content/physics/bodies.json`, `content/genetics/genetics.json`, `content/ground-loot.json`,
  `content/climate/world.json`, `content/catalog.json`, and `assets/presentation/gateways.json`.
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
        "ink": ink or [218, 92, 74],
    }


def make_bandit_species():
    """Return canonical definitions for the 3 bandit organizations + their Alpha leaders."""
    raider_alpha = {
        "id": "bandit-raider-alpha",
        "temperament": "territorial",
        "step_cm": 13,
        "run_step_cm": 21,
        "footprint_half_extent_cm": 52,
        "body_half_length_cm": 118,
        "body_half_width_cm": 46,
        "max_hp": 135,
        "experience": 115,
        "bandit": {"org": "ash_claw", "weapon_id": 2, "armored": True},
        "attack": {"range_cm": 180, "damage_hp": 14, "cooldown_ticks": 18},
        "charge": {
            "windup_ticks": 16,
            "charge_ticks": 14,
            "step_cm": 28,
            "damage_hp": 22,
            "cooldown_ticks": 85,
            "min_cm": 320,
            "max_cm": 1050,
        },
        "tuning": {
            "leash_margin_cm": 700,
            "flee_distance_cm": 500,
            "threat_memory_ticks": 70,
            "home_recovery_ticks": 50,
            "herd": {"flee_together": False, "alert_together": True, "defend_kin": True, "assist_companions": True},
            "graze_ticks": 50,
            "wander_ticks": 70,
            "flee_ticks": 0,
            "alarm_cm": 1100,
            "pursue_ticks": 160,
            "aggro_cm": 1050,
            "corpse_ticks": 80,
        },
    }
    raider = {
        "id": "bandit-raider",
        "temperament": "territorial",
        "step_cm": 12,
        "run_step_cm": 20,
        "footprint_half_extent_cm": 45,
        "body_half_length_cm": 102,
        "body_half_width_cm": 40,
        "max_hp": 72,
        "experience": 55,
        "bandit": {"org": "ash_claw", "weapon_id": 1, "armored": False},
        "attack": {"range_cm": 160, "damage_hp": 9, "cooldown_ticks": 20},
        "charge": {
            "windup_ticks": 18,
            "charge_ticks": 12,
            "step_cm": 26,
            "damage_hp": 15,
            "cooldown_ticks": 95,
            "min_cm": 320,
            "max_cm": 950,
        },
        "tuning": {
            "leash_margin_cm": 650,
            "flee_distance_cm": 500,
            "threat_memory_ticks": 65,
            "home_recovery_ticks": 50,
            "herd": {"flee_together": False, "alert_together": True, "defend_kin": True, "assist_companions": True},
            "graze_ticks": 55,
            "wander_ticks": 70,
            "flee_ticks": 0,
            "alarm_cm": 1000,
            "pursue_ticks": 140,
            "aggro_cm": 950,
            "corpse_ticks": 70,
        },
        "elite": raider_alpha,
        "elite_every_spawns": 3,
    }

    pillager_alpha = {
        "id": "bandit-pillager-alpha",
        "temperament": "territorial",
        "step_cm": 14,
        "run_step_cm": 22,
        "footprint_half_extent_cm": 66,
        "body_half_length_cm": 154,
        "body_half_width_cm": 58,
        "max_hp": 250,
        "experience": 220,
        "bandit": {"org": "iron_fang", "weapon_id": 3, "armored": True},
        "attack": {"range_cm": 210, "damage_hp": 22, "cooldown_ticks": 18},
        "charge": {
            "windup_ticks": 18,
            "charge_ticks": 14,
            "step_cm": 30,
            "damage_hp": 34,
            "cooldown_ticks": 85,
            "min_cm": 350,
            "max_cm": 1150,
        },
        "tuning": {
            "leash_margin_cm": 750,
            "flee_distance_cm": 500,
            "threat_memory_ticks": 75,
            "home_recovery_ticks": 50,
            "herd": {"flee_together": False, "alert_together": True, "defend_kin": True, "assist_companions": True},
            "graze_ticks": 45,
            "wander_ticks": 75,
            "flee_ticks": 0,
            "alarm_cm": 1200,
            "pursue_ticks": 180,
            "aggro_cm": 1100,
            "corpse_ticks": 90,
        },
    }
    pillager = {
        "id": "bandit-pillager",
        "temperament": "territorial",
        "step_cm": 13,
        "run_step_cm": 21,
        "footprint_half_extent_cm": 58,
        "body_half_length_cm": 138,
        "body_half_width_cm": 52,
        "max_hp": 145,
        "experience": 115,
        "bandit": {"org": "iron_fang", "weapon_id": 2, "armored": False},
        "attack": {"range_cm": 190, "damage_hp": 15, "cooldown_ticks": 20},
        "charge": {
            "windup_ticks": 18,
            "charge_ticks": 13,
            "step_cm": 28,
            "damage_hp": 24,
            "cooldown_ticks": 95,
            "min_cm": 350,
            "max_cm": 1050,
        },
        "tuning": {
            "leash_margin_cm": 700,
            "flee_distance_cm": 500,
            "threat_memory_ticks": 70,
            "home_recovery_ticks": 50,
            "herd": {"flee_together": False, "alert_together": True, "defend_kin": True, "assist_companions": True},
            "graze_ticks": 50,
            "wander_ticks": 70,
            "flee_ticks": 0,
            "alarm_cm": 1100,
            "pursue_ticks": 160,
            "aggro_cm": 1050,
            "corpse_ticks": 75,
        },
        "elite": pillager_alpha,
        "elite_every_spawns": 3,
    }

    marauder_alpha = {
        "id": "bandit-marauder-alpha",
        "temperament": "territorial",
        "step_cm": 14,
        "run_step_cm": 23,
        "footprint_half_extent_cm": 68,
        "body_half_length_cm": 160,
        "body_half_width_cm": 60,
        "max_hp": 380,
        "experience": 340,
        "bandit": {"org": "frost_crown", "weapon_id": 5, "armored": True},
        "attack": {"range_cm": 220, "damage_hp": 30, "cooldown_ticks": 17},
        "charge": {
            "windup_ticks": 16,
            "charge_ticks": 15,
            "step_cm": 32,
            "damage_hp": 46,
            "cooldown_ticks": 80,
            "min_cm": 350,
            "max_cm": 1200,
        },
        "tuning": {
            "leash_margin_cm": 800,
            "flee_distance_cm": 500,
            "threat_memory_ticks": 80,
            "home_recovery_ticks": 50,
            "herd": {"flee_together": False, "alert_together": True, "defend_kin": True, "assist_companions": True},
            "graze_ticks": 45,
            "wander_ticks": 75,
            "flee_ticks": 0,
            "alarm_cm": 1250,
            "pursue_ticks": 200,
            "aggro_cm": 1150,
            "corpse_ticks": 100,
        },
    }
    marauder = {
        "id": "bandit-marauder",
        "temperament": "territorial",
        "step_cm": 13,
        "run_step_cm": 22,
        "footprint_half_extent_cm": 60,
        "body_half_length_cm": 144,
        "body_half_width_cm": 54,
        "max_hp": 225,
        "experience": 185,
        "bandit": {"org": "frost_crown", "weapon_id": 4, "armored": True},
        "attack": {"range_cm": 200, "damage_hp": 21, "cooldown_ticks": 19},
        "charge": {
            "windup_ticks": 18,
            "charge_ticks": 14,
            "step_cm": 30,
            "damage_hp": 32,
            "cooldown_ticks": 90,
            "min_cm": 350,
            "max_cm": 1100,
        },
        "tuning": {
            "leash_margin_cm": 750,
            "flee_distance_cm": 500,
            "threat_memory_ticks": 75,
            "home_recovery_ticks": 50,
            "herd": {"flee_together": False, "alert_together": True, "defend_kin": True, "assist_companions": True},
            "graze_ticks": 45,
            "wander_ticks": 70,
            "flee_ticks": 0,
            "alarm_cm": 1150,
            "pursue_ticks": 175,
            "aggro_cm": 1100,
            "corpse_ticks": 85,
        },
        "elite": marauder_alpha,
        "elite_every_spawns": 2,
    }
    return {"bandit-raider": raider, "bandit-pillager": pillager, "bandit-marauder": marauder}


def build_bandit_city(bandits):
    bounds = rect(-6500, -6500, 6500, 6500)  # 130 m x 130 m fortified Lawless Red Stronghold
    obstacles = [
        # Fortified palisade walls framing the outlaw compound (clear of all pads, passages & territories)
        rect(-4800, -5600, -3600, -5300),
        rect(-2600, -5600, -1400, -5300),
        rect(1400, -5600, 2600, -5300),
        rect(3600, -5600, 4800, -5300),
        rect(-4800, 5300, -3600, 5600),
        rect(3600, 5300, 4800, 5600),
        # Outlaw stronghold buildings (tavern, forge, armory, stolen cargo crates, camp hearths)
        rect(-1050, -5000, -250, -4300),   # Outlaw tavern
        rect(250, -5000, 1050, -4300),     # Outlaw forge
        rect(-450, 4200, 450, 4950),       # Outlaw armory
        rect(-1900, -350, -1650, -100),    # Central hearth W
        rect(1650, -350, 1900, -100),      # Central hearth E
        rect(-1600, 4350, -1350, 4600),    # Stolen crates SW
        rect(1350, 4350, 1600, 4600),      # Stolen crates SE
    ]
    structures = [
        struct("bc_wall_nw1", "city_ranch_palisade_a", "fence", -4200, -5450, yaw=0),
        struct("bc_wall_nw2", "city_ranch_palisade_a", "fence", -2000, -5450, yaw=0),
        struct("bc_wall_ne1", "city_ranch_palisade_a", "fence", 2000, -5450, yaw=0),
        struct("bc_wall_ne2", "city_ranch_palisade_a", "fence", 4200, -5450, yaw=0),
        struct("bc_wall_sw", "city_ranch_palisade_a", "fence", -4200, 5450, yaw=180),
        struct("bc_wall_se", "city_ranch_palisade_a", "fence", 4200, 5450, yaw=180),
        struct("bc_tavern", "city_explorer_tavern_a", "building", -650, -4650, yaw=0, footprint=obstacles[6]),
        struct("bc_forge", "city_frontier_forge_a", "building", 650, -4650, yaw=0, footprint=obstacles[7]),
        struct("bc_armory", "city_ancestral_armory_a", "building", 0, 4575, yaw=180, footprint=obstacles[8]),
        struct("bc_hearth_w", "outpost_camp_hearth_a", "prop", -1775, -225, yaw=0),
        struct("bc_hearth_e", "outpost_camp_hearth_a", "prop", 1775, -225, yaw=0),
        struct("bc_crates_sw", "outpost_crates_a", "prop", -1475, 4475, yaw=20),
        struct("bc_crates_se", "outpost_crates_a", "prop", 1475, 4475, yaw=-15),
    ]

    region = {
        "schema_version": 1,
        "id": "bandit-city",
        "online_id": 14,
        "biome": "scorched",
        "pt_br": "Cidade dos Bandidos",
        "en_us": "Bandit City",
        "bounds": bounds,
        "default_risk": "red",
        "safe_zones": [],
        "arrival_sanctuaries": [
            rect(-5600, -520, -4550, 520),
            rect(-520, -5600, 520, -4550),
        ],
        "red_zones": [],
        "map_palette": {
            "safe": [126, 172, 146],
            "pvp": [204, 72, 58],
            "frontier": [196, 108, 56],
            "lawless": [184, 44, 42],
        },
        "map_places": [
            place("scorched-gate", "passage", "Portal da Terra Arrasada", "Scorched Badlands Portal", -5950, 0, 260, [224, 124, 68]),
            place("highlands-gate", "passage", "Portal das Terras Altas", "Ancient Highlands Portal", 0, -5950, 260, [224, 124, 68]),
            place("bandit-gate-patrol", "den", "Patrulha Garra de Cinza", "Ashclaw Gate Patrol", -2900, -2500, 820, [226, 112, 74]),
            place("bandit-forge-ring", "den", "Bando Dente de Ferro (Oeste)", "Ironfang West Pack", -2900, 2500, 820, [218, 92, 68]),
            place("bandit-east-camp", "den", "Bando Dente de Ferro (Leste)", "Ironfang East Pack", 2900, -2500, 820, [218, 92, 68]),
            place("bandit-citadel-crown", "den", "Cidadela Coroa de Geada", "Frost Crown Citadel", 2900, 2500, 880, [196, 76, 126]),
        ],
        "default_spawn_pad": "scorched-arrival",
        "plaza": {"x_cm": 0, "z_cm": 0, "radius_cm": 900},
        "obstacles": obstacles,
        "water": [],
        "spawn_pads": [
            pad("scorched-arrival", "arrival", -5050, 0, 200, 200),
            pad("highlands-arrival", "arrival", 0, -5050, 200, 200),
            pad("bc-ashclaw-pad", "herd_home", -2900, -2500, 180, 180),
            pad("bc-ironfang-w-pad", "herd_home", -2900, 2500, 180, 180),
            pad("bc-ironfang-e-pad", "herd_home", 2900, -2500, 180, 180),
            pad("bc-frostcrown-pad", "herd_home", 2900, 2500, 180, 180),
        ],
        "passages": [
            {
                "id": "scorched-gate",
                "kind": "portal",
                "preserve_arrival_lane": True,
                "trigger": rect(-6100, -350, -5800, 350),
                "destination_region": "scorched-lands",
                "destination_pad": "bandit-arrival",
            },
            {
                "id": "highlands-gate",
                "kind": "portal",
                "preserve_arrival_lane": True,
                "trigger": rect(-350, -6100, 350, -5800),
                "destination_region": "ancient-highlands",
                "destination_pad": "bandit-arrival",
            },
        ],
        "species": [
            copy.deepcopy(bandits["bandit-raider"]),
            copy.deepcopy(bandits["bandit-pillager"]),
            copy.deepcopy(bandits["bandit-marauder"]),
        ],
        "territories": [
            {
                "id": "bandit-gate-patrol",
                "home_pad": "bc-ashclaw-pad",
                "habitat_half_extent_cm": 950,
                "spread_cm": 620,
                "spawn_interval_ticks": 45,
                "exclusive": True,
                "residents": [{"species": "bandit-raider", "count": 4, "respawn_ticks": 320}],
            },
            {
                "id": "bandit-forge-ring",
                "home_pad": "bc-ironfang-w-pad",
                "habitat_half_extent_cm": 950,
                "spread_cm": 620,
                "spawn_interval_ticks": 45,
                "exclusive": True,
                "residents": [{"species": "bandit-pillager", "count": 4, "respawn_ticks": 340}],
            },
            {
                "id": "bandit-east-camp",
                "home_pad": "bc-ironfang-e-pad",
                "habitat_half_extent_cm": 950,
                "spread_cm": 620,
                "spawn_interval_ticks": 45,
                "exclusive": True,
                "residents": [{"species": "bandit-pillager", "count": 4, "respawn_ticks": 340}],
            },
            {
                "id": "bandit-citadel-crown",
                "home_pad": "bc-frostcrown-pad",
                "habitat_half_extent_cm": 980,
                "spread_cm": 640,
                "spawn_interval_ticks": 45,
                "exclusive": True,
                "residents": [{"species": "bandit-marauder", "count": 4, "respawn_ticks": 380}],
            },
        ],
        "structures": structures,
    }
    save_json(REGIONS / "bandit-city.json", region)
    print("Generated bandit-city.json (online_id=14, 3 organizations, 4 mounted packs + alphas)")


def add_bandit_portals_and_roamers(bandits):
    # 1. Connect scorched-lands -> bandit-city
    sc_path = REGIONS / "scorched-lands.json"
    sc = load_json(sc_path)
    sc["passages"] = [p for p in sc["passages"] if p["id"] != "bandit-city-gate"]
    sc["spawn_pads"] = [p for p in sc["spawn_pads"] if p["id"] != "bandit-arrival"]
    sc["map_places"] = [m for m in sc["map_places"] if m["id"] != "bandit-city-gate"]
    sc["passages"].append(
        {
            "id": "bandit-city-gate",
            "kind": "portal",
            "preserve_arrival_lane": True,
            "trigger": rect(5050, -350, 5350, 350),
            "destination_region": "bandit-city",
            "destination_pad": "scorched-arrival",
        }
    )
    sc["spawn_pads"].append(pad("bandit-arrival", "arrival", 4350, 0, 200, 200))
    sc["map_places"].append(
        place("bandit-city-gate", "passage", "Portal da Cidade dos Bandidos", "Bandit City Portal", 5200, 0, 260, [224, 92, 68])
    )
    save_json(sc_path, sc)

    # 2. Connect ancient-highlands -> bandit-city (South clear border)
    ah_path = REGIONS / "ancient-highlands.json"
    ah = load_json(ah_path)
    for p in ah["passages"]:
        p["kind"] = "portal"
    ah["passages"] = [p for p in ah["passages"] if p["id"] != "bandit-city-gate"]
    ah["spawn_pads"] = [p for p in ah["spawn_pads"] if p["id"] != "bandit-arrival"]
    ah["map_places"] = [m for m in ah["map_places"] if m["id"] != "bandit-city-gate"]
    ah["passages"].append(
        {
            "id": "bandit-city-gate",
            "kind": "portal",
            "preserve_arrival_lane": True,
            "trigger": rect(-2350, 3950, -1750, 4250),
            "destination_region": "bandit-city",
            "destination_pad": "highlands-arrival",
        }
    )
    ah["spawn_pads"].append(pad("bandit-arrival", "arrival", -2050, 3400, 200, 200))
    ah["map_places"].append(
        place("bandit-city-gate", "passage", "Portal da Cidade dos Bandidos", "Bandit City Portal", -2050, 4100, 260, [224, 92, 68])
    )
    save_json(ah_path, ah)

    # 3. Place roaming mounted bandit packs across frontier regions (clear corners)
    roamers = [
        ("trail-forest-2", "bandit-raider", "tf2-ashclaw-ambush", "tf2-ashclaw-pad", -1400, -2300, "Emboscada Garra de Cinza", "Ashclaw Ambush", 3),
        ("trail-forest-4", "bandit-pillager", "tf4-ironfang-camp", "tf4-ironfang-pad", 1800, 2200, "Acampamento Dente de Ferro", "Ironfang Camp", 3),
        ("sand-desert", "bandit-pillager", "sand-ironfang-raiders", "sd-ironfang-pad", -1400, -2300, "Saqueadores das Dunas", "Dune Ironfang Raiders", 3),
        ("frozen-desert", "bandit-marauder", "frozen-frostcrown-pack", "fd-frostcrown-pad", 2100, -2300, "Bando Coroa de Geada", "Frost Crown Warband", 3),
    ]
    for rkey, sp_id, tid, pid, x, z, pt, en, count in roamers:
        rp = REGIONS / f"{rkey}.json"
        reg = load_json(rp)
        if not any(s["id"] == sp_id for s in reg["species"]):
            reg["species"].append(copy.deepcopy(bandits[sp_id]))
        reg["spawn_pads"] = [p for p in reg["spawn_pads"] if p["id"] != pid]
        reg["territories"] = [t for t in reg["territories"] if t["id"] != tid]
        reg["map_places"] = [m for m in reg["map_places"] if m["id"] != tid]
        reg["spawn_pads"].append(pad(pid, "herd_home", x, z, 180, 180))
        reg["territories"].append(
            {
                "id": tid,
                "home_pad": pid,
                "habitat_half_extent_cm": 850,
                "spread_cm": 560,
                "spawn_interval_ticks": 50,
                "exclusive": True,
                "residents": [{"species": sp_id, "count": count, "respawn_ticks": 360}],
            }
        )
        reg["map_places"].append(place(tid, "den", pt, en, x, z, 650, [224, 96, 72]))
        save_json(rp, reg)
        print(f"Added mounted bandit pack {tid} ({sp_id}) to {rkey}.json")


def update_supporting_catalogs():
    # 1. Physics bodies for all 6 mounted bandit forms (mass alpha >= base!)
    phys_path = ROOT / "content" / "physics" / "bodies.json"
    phys = load_json(phys_path)
    bandit_bodies = [
        {"key": "bandit-raider", "mass_kg": 330, "mobility_permille": 1000, "resistance_permille": 320, "friction_permille": 250, "max_push_cm_per_tick": 6, "body": [{"radius_cm": 28, "from_cm": -54, "to_cm": 46}, {"radius_cm": 14, "from_cm": 46, "to_cm": 130}]},
        {"key": "bandit-raider-alpha", "mass_kg": 440, "mobility_permille": 980, "resistance_permille": 380, "friction_permille": 250, "max_push_cm_per_tick": 6, "body": [{"radius_cm": 33, "from_cm": -62, "to_cm": 54}, {"radius_cm": 17, "from_cm": 54, "to_cm": 148}]},
        {"key": "bandit-pillager", "mass_kg": 980, "mobility_permille": 960, "resistance_permille": 440, "friction_permille": 280, "max_push_cm_per_tick": 5, "body": [{"radius_cm": 44, "from_cm": -76, "to_cm": 68}, {"radius_cm": 22, "from_cm": 68, "to_cm": 174}]},
        {"key": "bandit-pillager-alpha", "mass_kg": 1350, "mobility_permille": 920, "resistance_permille": 500, "friction_permille": 280, "max_push_cm_per_tick": 5, "body": [{"radius_cm": 50, "from_cm": -86, "to_cm": 78}, {"radius_cm": 25, "from_cm": 78, "to_cm": 196}]},
        {"key": "bandit-marauder", "mass_kg": 1150, "mobility_permille": 950, "resistance_permille": 480, "friction_permille": 280, "max_push_cm_per_tick": 5, "body": [{"radius_cm": 46, "from_cm": -78, "to_cm": 72}, {"radius_cm": 23, "from_cm": 72, "to_cm": 182}]},
        {"key": "bandit-marauder-alpha", "mass_kg": 1620, "mobility_permille": 900, "resistance_permille": 540, "friction_permille": 280, "max_push_cm_per_tick": 5, "body": [{"radius_cm": 52, "from_cm": -88, "to_cm": 82}, {"radius_cm": 26, "from_cm": 82, "to_cm": 204}]},
    ]
    bkeys = {b["key"] for b in bandit_bodies}
    phys["bodies"] = [b for b in phys["bodies"] if b["key"] not in bkeys] + bandit_bodies
    save_json(phys_path, phys)

    # 2. Genetics wildlife entries + multi-level territory overrides
    gen_path = ROOT / "content" / "genetics" / "genetics.json"
    gen = load_json(gen_path)
    gen["wildlife"].update(
        {
            "bandit-raider": {"reference_level": 8, "levels": {"kind": "uniform", "minimum": 6, "maximum": 12}, "defense": 8},
            "bandit-raider-alpha": {"reference_level": 13, "levels": {"kind": "uniform", "minimum": 12, "maximum": 16}, "defense": 14},
            "bandit-pillager": {"reference_level": 16, "levels": {"kind": "uniform", "minimum": 14, "maximum": 21}, "defense": 14},
            "bandit-pillager-alpha": {"reference_level": 22, "levels": {"kind": "uniform", "minimum": 20, "maximum": 25}, "defense": 22},
            "bandit-marauder": {"reference_level": 24, "levels": {"kind": "uniform", "minimum": 22, "maximum": 28}, "defense": 20},
            "bandit-marauder-alpha": {"reference_level": 29, "levels": {"kind": "uniform", "minimum": 27, "maximum": 32}, "defense": 28},
        }
    )
    gen["territories"].update(
        {
            "tf2-ashclaw-ambush": {"bandit-raider": {"kind": "uniform", "minimum": 7, "maximum": 10}},
            "tf4-ironfang-camp": {"bandit-pillager": {"kind": "uniform", "minimum": 14, "maximum": 18}},
            "sand-ironfang-raiders": {"bandit-pillager": {"kind": "uniform", "minimum": 19, "maximum": 23}},
            "frozen-frostcrown-pack": {"bandit-marauder": {"kind": "uniform", "minimum": 24, "maximum": 28}},
            "bandit-gate-patrol": {"bandit-raider": {"kind": "uniform", "minimum": 12, "maximum": 15}},
            "bandit-forge-ring": {"bandit-pillager": {"kind": "uniform", "minimum": 18, "maximum": 21}},
            "bandit-east-camp": {"bandit-pillager": {"kind": "uniform", "minimum": 21, "maximum": 24}},
            "bandit-citadel-crown": {"bandit-marauder": {"kind": "uniform", "minimum": 26, "maximum": 30}},
        }
    )
    save_json(gen_path, gen)

    # 3. Ground loot chances for mounted bandits
    loot_path = ROOT / "content" / "ground-loot.json"
    loot = load_json(loot_path)
    loot["chance_percent"].update(
        {
            "bandit_raider": 55,
            "bandit_raider_alpha": 85,
            "bandit_pillager": 65,
            "bandit_pillager_alpha": 90,
            "bandit_marauder": 75,
            "bandit_marauder_alpha": 95,
        }
    )
    save_json(loot_path, loot)

    # 4. Climate for bandit-city
    clim_path = ROOT / "content" / "climate" / "world.json"
    clim = load_json(clim_path)
    clim["regions"] = [r for r in clim["regions"] if r["region"] != "bandit-city"]
    clim["regions"].append(
        {
            "region": "bandit-city",
            "position": [2280, 620],
            "temperature_deci_celsius": 335,
            "diurnal_swing_deci_celsius": 70,
            "humidity_permille": 210,
            "morning_mist_permille": 140,
            "wind_speed_cm_s": 440,
            "prevailing_wind_turns": 24576,
            "weights": [48, 28, 12, 8, 4],
        }
    )
    save_json(clim_path, clim)

    # 5. Add bandit-city to content/catalog.json
    cat_path = ROOT / "content" / "catalog.json"
    cat = load_json(cat_path)
    if not any(e["kind"] == "region" and e["id"] == "bandit-city" for e in cat["entries"]):
        cat["entries"].append(
            {"path": "regions/bandit-city.json", "kind": "region", "id": "bandit-city", "sha256": "0" * 64}
        )
    save_json(cat_path, cat)

    # 6. Add the 4 new Bandit City portal gateways to assets/presentation/gateways.json
    gw_path = ROOT / "assets" / "presentation" / "gateways.json"
    gws = load_json(gw_path)
    new_gws = [
        ("scorched-lands", "bandit-city-gate", "gateway_scorched_obsidian", -90.0, -90.0),
        ("ancient-highlands", "bandit-city-gate", "gateway_scorched_obsidian", 180.0, 180.0),
        ("bandit-city", "scorched-gate", "gateway_scorched_obsidian", 90.0, 90.0),
        ("bandit-city", "highlands-gate", "gateway_scorched_obsidian", 0.0, 0.0),
    ]
    drop_keys = {(r, p) for r, p, *_ in new_gws}
    gws = [g for g in gws if (g["region"], g["passage"]) not in drop_keys]
    for r, p, asset, ey, fy in new_gws:
        gws.append(
            {
                "region": r,
                "passage": p,
                "asset": asset,
                "road_entry_yaw_degrees": ey,
                "front_yaw_degrees": fy,
                "before_trigger_m": 1.45,
                "scale": [1.0, 1.0, 1.0],
            }
        )
    save_json(gw_path, gws)
    print(f"Updated supporting catalogs & gateways.json ({len(gws)} portal gateways)")


def main():
    bandits = make_bandit_species()
    build_bandit_city(bandits)
    add_bandit_portals_and_roamers(bandits)
    update_supporting_catalogs()


if __name__ == "__main__":
    main()
