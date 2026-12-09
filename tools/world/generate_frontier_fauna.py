#!/usr/bin/env python3
"""Deterministic Frontier Fauna Library content generator (ADR-0069, Seamless Frontier stage 2).

The only writer of the new fauna species, their territories, their `herd_home` spawn pads and
their map places in `content/regions/*.json`. It removes its own entries by id and inserts them
again, so it is idempotent and can be replayed after other streams change region files; it
never touches entries it does not own. It also upserts, by key, the matching rows of
`content/genetics/genetics.json`, `content/physics/bodies.json`, `content/ground-loot.json`,
`content/backend/creatures/creatures.json` and `content/backend/loot_tables/loot_tables.json`,
and writes `content/backend/quests/side_seamless_fauna.json` from `frontier_fauna_quests.json`.

Hold (ADR-0069): a new species ships only when every one of its forms has a published model in
`assets/registry.json`. A held species gets no row in any of those files, and the side quests
that need it (or need a held quest) are left out; a replay after its model is published releases
it with no hand edits.

New species (docs/fauna/SEAMLESS-FAUNA.md): protoceratops and oviraptor (Sand Desert),
woolly-mammoth with its alpha, woolly-rhino and dire-wolf (Frozen Desert), megalania (Scorched
Lands and Bandit City). Trail forests 1-5 gain roadside herds of existing passive and defensive
species. Placement rules, checked here with a port of the client's worn-trail routes
(`worn_trails.py`) and again by `crates/tbg-world-core/tests/adr0069_frontier_fauna_contract.rs`:

- roadside herds sit 18-30 m from the main routes (default spawn to every passage), and any
  territorial form (an alpha) keeps its habitat plus aggro radius plus 3 m off those routes;
- predators sit at least 35 m from the main routes with an aggro radius of at most 11 m, and
  their habitat plus aggro plus 3 m never reaches another territory's home.

Run `python3 tools/world/generate_frontier_fauna.py` (writes) or `--check` (exit 1 when stale).
Afterwards refresh hashes with `scripts/refresh-content-catalog.py` and
`scripts/refresh-backend-manifest.py` (no revision change). All numbers are proposed.
"""

import copy
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worn_trails as trails  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
CONTENT = ROOT / "content"
REGIONS = CONTENT / "regions"
STRIKE_RANGE_CM = 180  # content/attacks/contact-strike.json, the validator's minimum reach
ROADSIDE_MIN_CM, ROADSIDE_MAX_CM = 1800, 3000
PREDATOR_MIN_CM, PREDATOR_MAX_AGGRO_CM = 3500, 1100
CLEARANCE_CM = 300


def tuning(**kw):
    herd = kw.pop("herd")
    base = {
        "leash_margin_cm": 600,
        "flee_distance_cm": 700,
        "threat_memory_ticks": 45,
        "home_recovery_ticks": 60,
        "herd": {
            "flee_together": False,
            "alert_together": herd,
            "defend_kin": herd,
            "assist_companions": False,
        },
        "flee_ticks": 0,
    }
    base.update(kw)
    order = ["leash_margin_cm", "flee_distance_cm", "threat_memory_ticks", "home_recovery_ticks",
             "herd", "graze_ticks", "wander_ticks", "flee_ticks", "alarm_cm", "pursue_ticks",
             "aggro_cm", "corpse_ticks"]
    return {key: base[key] for key in order}


def species(sid, temperament, step, run, footprint, half_length, half_width, hp, xp, attack,
            tune, charge=None):
    out = {
        "id": sid,
        "temperament": temperament,
        "step_cm": step,
        "run_step_cm": run,
        "footprint_half_extent_cm": footprint,
        "body_half_length_cm": half_length,
        "body_half_width_cm": half_width,
        "max_hp": hp,
        "experience": xp,
        "attack": {"range_cm": attack[0], "damage_hp": attack[1], "cooldown_ticks": attack[2]},
    }
    if charge:
        keys = ["windup_ticks", "charge_ticks", "step_cm", "damage_hp", "cooldown_ticks", "min_cm", "max_cm"]
        out["charge"] = dict(zip(keys, charge))
    out["tuning"] = tune
    out["companions"] = []
    return out


def new_species():
    """The seven new authoritative forms; walk/run/charge steps follow the species plan.

    TODO(p06 protoceratops, oviraptor, woolly_mammoth, woolly_mammoth_alpha, woolly_rhino,
    dire_wolf, megalania): footprint and body half length/width are proposed from the species
    plan; replace them with the measured extents of each published asset.
    """
    alpha = species(
        "woolly-mammoth-alpha", "territorial", 6, 15, 160, 310, 125, 2600, 980, (145, 78, 50),
        tuning(herd=True, leash_margin_cm=700, flee_distance_cm=800, threat_memory_ticks=55,
               home_recovery_ticks=70, graze_ticks=120, wander_ticks=70, alarm_cm=1400,
               pursue_ticks=140, aggro_cm=600, corpse_ticks=130),
        charge=(22, 16, 30, 105, 140, 350, 800),
    )
    mammoth = species(
        "woolly-mammoth", "defensive", 6, 14, 140, 270, 110, 1500, 480, (130, 58, 52),
        tuning(herd=True, leash_margin_cm=800, flee_distance_cm=800, threat_memory_ticks=50,
               home_recovery_ticks=70, graze_ticks=120, wander_ticks=70, alarm_cm=1400,
               pursue_ticks=110, aggro_cm=0, corpse_ticks=110),
    )
    del mammoth["companions"]
    mammoth["elite"] = alpha
    # Every tenth spawn of the herd is the bull: nine regular spawns, then the alpha.
    mammoth["elite_every_spawns"] = 9
    mammoth["companions"] = []
    return {
        "protoceratops": species(
            "protoceratops", "defensive", 5, 13, 50, 100, 34, 420, 190, (55, 28, 38),
            tuning(herd=True, graze_ticks=110, wander_ticks=60, alarm_cm=900, pursue_ticks=90,
                   aggro_cm=0, corpse_ticks=90),
        ),
        "oviraptor": species(
            "oviraptor", "defensive", 7, 19, 34, 90, 24, 260, 165, (45, 24, 26),
            tuning(herd=True, leash_margin_cm=300, threat_memory_ticks=40, home_recovery_ticks=50,
                   graze_ticks=80, wander_ticks=50, alarm_cm=800, pursue_ticks=50, aggro_cm=0,
                   corpse_ticks=80),
        ),
        "woolly-mammoth": mammoth,
        "woolly-rhino": species(
            "woolly-rhino", "territorial", 6, 16, 95, 185, 70, 950, 400, (85, 52, 40),
            tuning(herd=True, leash_margin_cm=500, threat_memory_ticks=50, home_recovery_ticks=70,
                   graze_ticks=100, wander_ticks=60, alarm_cm=900, pursue_ticks=110, aggro_cm=800,
                   corpse_ticks=110),
            charge=(18, 14, 32, 80, 130, 350, 900),
        ),
        "dire-wolf": species(
            "dire-wolf", "territorial", 9, 25, 36, 85, 24, 320, 180, (50, 27, 22),
            tuning(herd=True, leash_margin_cm=700, threat_memory_ticks=60, graze_ticks=50,
                   wander_ticks=50, alarm_cm=1000, pursue_ticks=140, aggro_cm=1000, corpse_ticks=80),
            charge=(10, 8, 36, 36, 80, 220, 600),
        ),
        "megalania": species(
            "megalania", "territorial", 5, 15, 90, 260, 55, 760, 320, (70, 50, 34),
            tuning(herd=False, leash_margin_cm=350, home_recovery_ticks=70, graze_ticks=120,
                   wander_ticks=40, alarm_cm=0, pursue_ticks=90, aggro_cm=800, corpse_ticks=110),
            charge=(12, 10, 28, 72, 110, 220, 560),
        ),
    }


def trail_mussaurus():
    """Mussaurus joins Trail Forest 2, scaled from the Outer Forest like that trail's residents."""
    forest = load(REGIONS / "outer-forest.json")
    sp = copy.deepcopy(next(s for s in forest["species"] if s["id"] == "mussaurus"))
    sp["max_hp"] = int(round(sp["max_hp"] * 1.25))
    sp["experience"] = int(round(sp["experience"] * 1.3))
    sp["attack"]["damage_hp"] = max(2, int(round(sp["attack"]["damage_hp"] * 1.1)))
    sp["companions"] = []
    return sp


# region, territory, pad, species, count, respawn ticks, x, z, habitat, spread, levels,
# role, icon, pt_br, en_us
PLACEMENTS = [
    ("sand-desert", "sand-dune-flats", "sd-dune-flats-pad", "protoceratops", 4, 360, -3600, 2300, 650, 420,
     (18, 21), "roadside", "meadow", "Planície das Dunas", "Dune Flats"),
    ("sand-desert", "sand-oviraptor-nests", "sd-nest-pad", "oviraptor", 3, 400, -1750, -350, 600, 380,
     (19, 22), "nest", "roost", "Ninhal do Oásis", "Oasis Nesting Ground"),
    ("frozen-desert", "frozen-mammoth-steppe", "fd-steppe-pad", "woolly-mammoth", 3, 480, -3700, 2450, 650, 420,
     (23, 26), "roadside", "meadow", "Estepe dos Mamutes", "Mammoth Steppe"),
    ("frozen-desert", "frozen-frost-moraine", "fd-moraine-pad", "woolly-rhino", 2, 600, -800, 3900, 600, 380,
     (24, 27), "predator", "den", "Morena Gelada", "Frost Moraine"),
    ("frozen-desert", "frozen-wolf-hollow", "fd-hollow-pad", "dire-wolf", 3, 480, -200, -4500, 600, 380,
     (22, 25), "predator", "den", "Baixada dos Lobos", "Wolf Hollow"),
    ("scorched-lands", "scorched-basalt-ledges", "sc-ledges-pad", "megalania", 2, 600, -1300, -4350, 600, 360,
     (22, 25), "predator", "den", "Lajes de Basalto", "Basalt Ledges"),
    ("bandit-city", "bandit-outskirt-rocks", "bc-outskirt-pad", "megalania", 2, 600, 5300, 4300, 600, 360,
     (21, 24), "predator", "den", "Rochedos do Arrabalde", "Outskirt Rocks"),
    ("trail-forest-1", "tf1-roadside-meadow", "tf1-roadside-pad", "gasparinisaura", 4, 360, -2800, 2350, 650, 420,
     (3, 5), "roadside", "meadow", "Campina da Trilha", "Trailside Meadow"),
    ("trail-forest-2", "tf2-roadside-browse", "tf2-roadside-pad", "mussaurus", 3, 360, 2900, 2350, 650, 420,
     (6, 8), "roadside", "meadow", "Pastagem da Trilha", "Trailside Browse"),
    ("trail-forest-3", "tf3-roadside-scrub", "tf3-roadside-pad", "stegouros", 3, 360, -2900, 2350, 600, 380,
     (9, 11), "roadside", "meadow", "Cerrado da Trilha", "Trailside Scrub"),
    ("trail-forest-4", "tf4-roadside-ferns", "tf4-roadside-pad", "secernosaurus", 3, 360, -2900, -2400, 650, 420,
     (13, 15), "roadside", "meadow", "Samambaial da Trilha", "Trailside Ferns"),
    ("trail-forest-5", "tf5-roadside-grove", "tf5-roadside-pad", "megatherium", 3, 360, -2950, 2650, 550, 360,
     (17, 19), "roadside", "meadow", "Bosque da Trilha", "Trailside Grove"),
]

# Species rows this generator owns per region (the trail herds reuse each trail's own rows,
# except Trail Forest 2, which gains Mussaurus).
OWNED_SPECIES = {
    "sand-desert": ["protoceratops", "oviraptor"],
    "frozen-desert": ["woolly-mammoth", "woolly-rhino", "dire-wolf"],
    "scorched-lands": ["megalania"],
    "bandit-city": ["megalania"],
    "trail-forest-2": ["mussaurus"],
}

INK = {"roadside": [214, 196, 128], "nest": [232, 188, 112], "predator": [222, 104, 72]}

GENETICS = {
    # species: reference level, global band, natural defense
    "protoceratops": (18, 18, 21, 14),
    "oviraptor": (19, 19, 22, 5),
    "woolly-mammoth": (23, 23, 26, 20),
    "woolly-mammoth-alpha": (26, 26, 28, 30),
    "woolly-rhino": (24, 24, 27, 24),
    "dire-wolf": (22, 22, 25, 6),
    "megalania": (21, 21, 25, 16),
}

# TODO(p06 protoceratops, oviraptor, woolly_mammoth, woolly_mammoth_alpha, woolly_rhino,
# dire_wolf, megalania): proposed capsules; refit each with
# tools/assets/previews/fit_body_capsules.py once its asset is in assets/registry.json.
BODIES = [
    # key, mass kg, mobility, resistance, friction, max push, capsules (radius, from, to)
    ("protoceratops", 180, 950, 350, 300, 6, [(34, -40, 30), (20, 30, 98)]),
    ("oviraptor", 35, 1000, 150, 220, 8, [(22, -10, 20), (9, 20, 86)]),
    ("woolly-mammoth", 6000, 600, 650, 380, 3, [(110, -120, 80), (55, 80, 250)]),
    ("woolly-mammoth-alpha", 8000, 550, 700, 400, 3, [(125, -135, 90), (62, 90, 290)]),
    ("woolly-rhino", 2600, 800, 550, 320, 4, [(70, -90, 60), (38, 60, 180)]),
    ("dire-wolf", 70, 1000, 200, 250, 7, [(24, -45, 30), (13, 30, 82)]),
    ("megalania", 1200, 850, 450, 320, 5, [(50, -60, 80), (24, 80, 200)]),
]

GROUND_LOOT = {
    "protoceratops": 40,
    "oviraptor": 40,
    "woolly_mammoth": 50,
    "woolly_mammoth_alpha": 85,
    "woolly_rhino": 55,
    "dire_wolf": 45,
    "megalania": 55,
}

# id, name, region, spawn group, loot table, mini boss, visual asset (respawn from the territory)
CREATURES = [
    ("protoceratops", "Protoceratops", "sand-desert", "sand-dune-flats", "protoceratops_common", False, "protoceratops"),
    ("oviraptor", "Oviraptor", "sand-desert", "sand-oviraptor-nests", "oviraptor_common", False, "oviraptor"),
    ("woolly_mammoth", "Woolly Mammoth", "frozen-desert", "frozen-mammoth-steppe", "woolly_mammoth_spoils", False, "woolly_mammoth"),
    ("woolly_mammoth_alpha", "Alpha Woolly Mammoth", "frozen-desert", "frozen-mammoth-steppe", "woolly_mammoth_alpha_spoils", True, "woolly_mammoth_alpha"),
    ("woolly_rhino", "Woolly Rhino", "frozen-desert", "frozen-frost-moraine", "woolly_rhino_spoils", False, "woolly_rhino"),
    ("dire_wolf", "Dire Wolf", "frozen-desert", "frozen-wolf-hollow", "dire_wolf_common", False, "dire_wolf"),
    ("megalania", "Megalania", "scorched-lands", "scorched-basalt-ledges", "megalania_spoils", False, "megalania"),
]

# --- Hold (ADR-0069): a species ships only with a published model ----------------------------
# A release unit lists the model asset of each of its forms. Until every one is in
# assets/registry.json and binds its content id, the unit is held: no species row, territory,
# spawn pad, map place, genetics, body, ground-loot chance, backend creature row, loot table or
# side quest that needs it. Everything stays parked in this file and in
# frontier_fauna_quests.json (the model recipes in frontier_fauna_family.PARKED_RECIPES), so a
# replay after a model is published releases its species with no hand edits.
RELEASE_UNITS = {
    "protoceratops": ("protoceratops",),
    "oviraptor": ("oviraptor",),
    "woolly-mammoth": ("woolly_mammoth", "woolly_mammoth_alpha"),
    "woolly-rhino": ("woolly_rhino",),
    "dire-wolf": ("dire_wolf",),
    "megalania": ("megalania",),
}
QUESTS_SOURCE = Path(__file__).resolve().parent / "frontier_fauna_quests.json"
QUESTS_OUT = CONTENT / "backend" / "quests" / "side_seamless_fauna.json"


def unit_of(form):
    """The release unit of a content (`woolly-mammoth-alpha`) or backend (`dire_wolf`) form id."""
    return form.replace("_", "-").removesuffix("-alpha")


def held_species(registry):
    assets = registry["assets"]

    def published(asset_id):
        entry = assets.get(asset_id)
        binding = {"kind": "creature", "id": asset_id.replace("_", "-")}
        return entry is not None and binding in entry.get("definitions", [])

    return {sid for sid, models in RELEASE_UNITS.items() if not all(published(m) for m in models)}


def held_tokens(held):
    """Every id a held unit owns: content and backend form ids, territories, pads, loot tables."""
    tokens = set()
    for sid in held:
        tokens.update(RELEASE_UNITS[sid])
        tokens.update(model.replace("_", "-") for model in RELEASE_UNITS[sid])
    tokens.update(p[1] for p in PLACEMENTS if p[3] in held)
    tokens.update(p[2] for p in PLACEMENTS if p[3] in held)
    tokens.update(row[4] for row in CREATURES if unit_of(row[0]) in held)
    return tokens


def entry(item, weight, low, high, min_level=None):
    out = {"item_id": item, "weight": weight, "min_qty": low, "max_qty": high}
    if min_level is not None:
        out["min_creature_level"] = min_level
    return out


def loot_tables():
    def table(tid, mode, rolls, entries, guaranteed=(), bonus=()):
        out = {"id": tid, "mode": mode, "rolls": rolls, "guaranteed": list(guaranteed), "entries": entries}
        if bonus:
            out["bonus"] = list(bonus)
        return out

    return [
        table("protoceratops_common", "WeightedSingle", 1,
              [entry("dinosaur_hide", 45, 1, 2), entry("osteoderm_fragment", 35, 1, 2), entry("animal_bone", 20, 1, 2)],
              bonus=[entry("rare_fossil", 3, 1, 1, 20)]),
        table("oviraptor_common", "WeightedSingle", 1,
              [entry("theropod_feather", 55, 1, 3), entry("shell_fragment", 30, 1, 2), entry("animal_bone", 15, 1, 2)]),
        table("woolly_mammoth_spoils", "WeightedMulti", 2,
              [entry("megatherium_hide", 60, 1, 3), entry("animal_bone", 40, 1, 3)],
              bonus=[entry("rare_fossil", 6, 1, 1)]),
        table("woolly_mammoth_alpha_spoils", "WeightedMulti", 2,
              [entry("megatherium_hide", 50, 1, 3), entry("animal_bone", 30, 2, 3), entry("rare_fossil", 20, 1, 1)],
              guaranteed=[entry("megatherium_hide", 100, 2, 3)],
              bonus=[entry("ancestral_relic", 5, 1, 1)]),
        table("woolly_rhino_spoils", "WeightedMulti", 2,
              [entry("megatherium_hide", 45, 1, 2), entry("osteoderm_fragment", 35, 1, 2), entry("animal_bone", 20, 1, 2)]),
        table("dire_wolf_common", "WeightedSingle", 1,
              [entry("predator_tooth", 40, 1, 2), entry("capybara_pelt", 40, 1, 2), entry("animal_bone", 20, 1, 2)]),
        table("megalania_spoils", "WeightedMulti", 2,
              [entry("dinosaur_hide", 40, 1, 3), entry("osteoderm_fragment", 30, 1, 2), entry("predator_tooth", 30, 1, 2)]),
    ]


# --- I/O -------------------------------------------------------------------------------------

def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def dump(data):
    return json.dumps(data, indent=2, ensure_ascii=False) + "\n"


def rect(x0, z0, x1, z1):
    return {"min_x_cm": x0, "min_z_cm": z0, "max_x_cm": x1, "max_z_cm": z1}


# --- Region documents ------------------------------------------------------------------------

def region_docs():
    regions = sorted({p[0] for p in PLACEMENTS} | set(OWNED_SPECIES))
    return {rid: load(REGIONS / f"{rid}.json") for rid in regions}


def apply_regions(docs, held):
    defs = new_species()
    defs_by_region = {
        rid: [trail_mussaurus() if sid == "mussaurus" else copy.deepcopy(defs[sid]) for sid in ids if sid not in held]
        for rid, ids in OWNED_SPECIES.items()
    }
    for rid, doc in docs.items():
        mine = [p for p in PLACEMENTS if p[0] == rid]
        territories = {p[1] for p in mine}
        pads = {p[2] for p in mine}
        owned = set(OWNED_SPECIES.get(rid, []))
        doc["species"] = [s for s in doc["species"] if s["id"] not in owned]
        doc["territories"] = [t for t in doc["territories"] if t["id"] not in territories]
        doc["spawn_pads"] = [p for p in doc["spawn_pads"] if p["id"] not in pads]
        doc["map_places"] = [m for m in doc["map_places"] if m["id"] not in territories]
        doc["species"].extend(defs_by_region.get(rid, []))
        known = {s["id"] for s in doc["species"]}
        for (_, tid, pid, sid, count, respawn, x, z, habitat, spread, _levels, role, icon, pt, en) in [
                p for p in mine if p[3] not in held]:
            if sid not in known:
                raise SystemExit(f"{rid}: {tid} needs species {sid}, which the region does not define")
            doc["spawn_pads"].append({"id": pid, "role": "herd_home", "bounds": rect(x - 180, z - 180, x + 180, z + 180)})
            doc["territories"].append({
                "id": tid,
                "home_pad": pid,
                "habitat_half_extent_cm": habitat,
                "spread_cm": spread,
                "spawn_interval_ticks": 55,
                "exclusive": True,
                "residents": [{"species": sid, "count": count, "respawn_ticks": respawn}],
            })
            radius = habitat + 50
            doc["map_places"].append({
                "id": tid, "icon": icon, "pt_br": pt, "en_us": en, "x_cm": x, "z_cm": z,
                "radius_cm": radius, "ink": INK[role],
            })


# --- Checks (a Python mirror of validate_fauna plus the ADR-0069 placement rules) ------------

def forms(sp):
    return [sp] + ([sp["elite"]] if sp.get("elite") else [])


def extent_and_reach(sp):
    extent, reach = 0, STRIKE_RANGE_CM
    for f in forms(sp):
        extent = max(extent, f["footprint_half_extent_cm"])
        attack = f.get("attack") or {}
        reach = max(reach, attack.get("range_cm", 0))
        contact = attack.get("contact")
        if contact:
            reach = max(reach, contact["primary_radius_cm"], contact["sweep_radius_cm"])
            extent = max(extent, f["body_half_length_cm"])
        if f.get("charge"):
            reach = max(reach, f["charge"]["max_cm"])
    return extent, reach


def square(c, half):
    return (c[0] - half, c[1] - half, c[0] + half, c[1] + half)


def grow(area, by):
    return (area[0] - by, area[1] - by, area[2] + by, area[3] + by)


def check_region(rid, doc, problems, report, held):
    region = trails.Region(doc)
    by_id = {s["id"]: s for s in doc["species"]}
    pads = {p["id"]: p for p in doc["spawn_pads"]}
    if len(doc["species"]) > 8 or len(doc["territories"]) > 8 or len(doc["spawn_pads"]) > 24 or len(doc["map_places"]) > 48:
        problems.append(f"{rid}: region caps exceeded")
    movement = []
    for t in doc["territories"]:
        extent = max(extent_and_reach(by_id[r["species"]])[0] for r in t["residents"])
        home = trails.center(pads[t["home_pad"]]["bounds"])
        movement.append((t["id"], grow(square(home, t["habitat_half_extent_cm"]), extent), home))
    for i, (tid, area, _) in enumerate(movement):
        for other, oarea, _ in movement[i + 1:]:
            if trails.intersects(area, oarea):
                problems.append(f"{rid}: habitats {tid} and {other} overlap")
    routes = trails.main_routes(doc)
    arrivals = [trails.rect_tuple(p["bounds"]) for p in doc["spawn_pads"] if p["role"] == "arrival"]
    triggers = [trails.rect_tuple(p["trigger"]) for p in doc["passages"]]
    for (_, tid, pid, sid, *_rest) in [p for p in PLACEMENTS if p[0] == rid and p[3] not in held]:
        role = _rest[-4]
        t = next(t for t in doc["territories"] if t["id"] == tid)
        sp = by_id[sid]
        extent, reach = extent_and_reach(sp)
        home = trails.center(pads[pid]["bounds"])
        habitat = t["habitat_half_extent_cm"]
        area = grow(square(home, habitat), extent)
        threat = grow(square(home, habitat), reach)
        if not trails.contains(region.bounds, area) or any(trails.intersects(s, area) for s in region.solids):
            problems.append(f"{rid}: {tid} movement area leaves the bounds or meets an obstacle")
        if any(trails.intersects(a, threat) for a in arrivals + triggers):
            problems.append(f"{rid}: {tid} threat area reaches an arrival pad or a passage")
        distance = trails.route_distance_cm(home, routes)
        aggro = max(f["tuning"]["aggro_cm"] for f in forms(sp))
        if role == "roadside":
            if not ROADSIDE_MIN_CM <= distance <= ROADSIDE_MAX_CM:
                problems.append(f"{rid}: roadside {tid} is {distance:.0f} cm from the route")
            if aggro and distance < habitat + aggro + CLEARANCE_CM:
                problems.append(f"{rid}: {tid} territorial form reaches the route")
        if role == "predator":
            if distance < PREDATOR_MIN_CM or aggro > PREDATOR_MAX_AGGRO_CM:
                problems.append(f"{rid}: predator {tid} is {distance:.0f} cm from the route (aggro {aggro})")
            for other, _, other_home in movement:
                gap = ((other_home[0] - home[0]) ** 2 + (other_home[1] - home[1]) ** 2) ** 0.5
                if other != tid and gap < habitat + aggro + CLEARANCE_CM:
                    problems.append(f"{rid}: predator {tid} reaches the home of {other}")
        report.append(f"{rid:15} {tid:24} {sid:15} route {distance / 100:5.1f} m  aggro {aggro / 100:4.1f} m")


# --- Supporting catalogs ---------------------------------------------------------------------

def apply_genetics(gen, held):
    for sid, (ref, low, high, defense) in GENETICS.items():
        gen["wildlife"].pop(sid, None)
        if unit_of(sid) not in held:
            gen["wildlife"][sid] = {
                "reference_level": ref,
                "levels": {"kind": "uniform", "minimum": low, "maximum": high},
                "defense": defense,
            }
    for p in PLACEMENTS:
        gen["territories"].pop(p[1], None)
        if p[3] not in held:
            low, high = p[10]
            gen["territories"][p[1]] = {p[3]: {"kind": "uniform", "minimum": low, "maximum": high}}


def apply_bodies(phys, held):
    keys = {row[0] for row in BODIES}
    rows = [
        {
            "key": key, "mass_kg": mass, "mobility_permille": mobility, "resistance_permille": resistance,
            "friction_permille": friction, "max_push_cm_per_tick": push,
            "body": [{"radius_cm": r, "from_cm": a, "to_cm": b} for r, a, b in capsules],
        }
        for key, mass, mobility, resistance, friction, push, capsules in BODIES
        if unit_of(key) not in held
    ]
    phys["bodies"] = [b for b in phys["bodies"] if b["key"] not in keys] + rows


def apply_backend(creatures_doc, loot_doc, held):
    defs = new_species()
    flat = {f["id"]: f for sp in defs.values() for f in forms(sp)}
    respawn = {p[3]: p[5] for p in PLACEMENTS}
    rows = []
    for cid, name, rid, group, table, boss, visual in CREATURES:
        if unit_of(cid) in held:
            continue
        form = flat[cid.replace("_", "-")]
        base = cid.replace("_alpha", "").replace("_", "-")
        rows.append({
            "id": cid, "name": name, "region_id": rid, "spawn_group": group,
            "max_hp": form["max_hp"], "attack": form["attack"]["damage_hp"],
            "defense": GENETICS[form["id"]][3], "xp_reward": form["experience"], "token_reward": 0,
            "loot_table_id": table, "is_mini_boss": boss,
            "respawn_seconds": respawn[base] // 20, "visual_asset_id": visual,
        })
    ids = {row[0] for row in CREATURES}
    creatures_doc["creatures"] = [c for c in creatures_doc["creatures"] if c["id"] not in ids] + rows
    tables = loot_tables()
    tids = {t["id"] for t in tables}
    held_tables = held_tokens(held)
    loot_doc["loot_tables"] = [t for t in loot_doc["loot_tables"] if t["id"] not in tids] + [
        t for t in tables if t["id"] not in held_tables]


def strings(node):
    if isinstance(node, str):
        yield node
    elif isinstance(node, dict):
        for value in node.values():
            yield from strings(value)
    elif isinstance(node, list):
        for value in node:
            yield from strings(value)


def apply_quests(held):
    """The side quests whose objectives, waypoints and prerequisites need no held id."""
    quests = load(QUESTS_SOURCE)["quests"]
    tokens = held_tokens(held)
    dropped = {q["id"] for q in quests if any(text in tokens for text in strings(q))}
    while True:
        more = {q["id"] for q in quests if q["id"] not in dropped and set(q.get("requires", [])) & dropped}
        if not more:
            break
        dropped |= more
    return {"quests": [q for q in quests if q["id"] not in dropped]}, sorted(dropped)


def main():
    check_only = "--check" in sys.argv
    held = held_species(load(ROOT / "assets" / "registry.json"))
    docs = region_docs()
    apply_regions(docs, held)
    problems, report = [], []
    for rid, doc in docs.items():
        check_region(rid, doc, problems, report, held)
    print("\n".join(report))
    if problems:
        print("\n".join(problems), file=sys.stderr)
        sys.exit(1)

    outputs = {REGIONS / f"{rid}.json": doc for rid, doc in docs.items()}
    gen = load(CONTENT / "genetics" / "genetics.json")
    apply_genetics(gen, held)
    outputs[CONTENT / "genetics" / "genetics.json"] = gen
    phys = load(CONTENT / "physics" / "bodies.json")
    apply_bodies(phys, held)
    outputs[CONTENT / "physics" / "bodies.json"] = phys
    ground = load(CONTENT / "ground-loot.json")
    for key, chance in GROUND_LOOT.items():
        ground["chance_percent"].pop(key, None)
        if unit_of(key) not in held:
            ground["chance_percent"][key] = chance
    outputs[CONTENT / "ground-loot.json"] = ground
    creatures = load(CONTENT / "backend" / "creatures" / "creatures.json")
    loot = load(CONTENT / "backend" / "loot_tables" / "loot_tables.json")
    apply_backend(creatures, loot, held)
    outputs[CONTENT / "backend" / "creatures" / "creatures.json"] = creatures
    outputs[CONTENT / "backend" / "loot_tables" / "loot_tables.json"] = loot
    quests, held_quests = apply_quests(held)
    outputs[QUESTS_OUT] = quests
    print(f"held until their models are published: {', '.join(sorted(held)) or 'none'}")
    print(f"held side quests: {', '.join(held_quests) or 'none'}")

    stale = [path for path, data in outputs.items() if path.read_text(encoding="utf-8") != dump(data)]
    if check_only:
        for path in stale:
            print(f"stale: {path.relative_to(ROOT)}")
        sys.exit(1 if stale else 0)
    for path in stale:
        path.write_text(dump(outputs[path]), encoding="utf-8")
        print(f"wrote {path.relative_to(ROOT)}")
    if not stale:
        print("frontier fauna content already current")


if __name__ == "__main__":
    main()
