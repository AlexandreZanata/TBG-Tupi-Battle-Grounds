#!/usr/bin/env python3
"""Deterministic Ancestral Arena generator (ADR-0070, Seamless Frontier stage 2).

Authors:
- region 15 `ancestral-arena` (Arena dos Ancestrais / Ancestral Arena): a Green coliseum
  region reached by road from River Basin, with the competitive field, preparation halls,
  duel lanes, the south forecourt, its residents and map places;
- the River Basin road `arena-road`, its arrival pad and arrival sanctuary;
- the arena climate entry and the catalog entry.

The coliseum pieces and the obstacles that approximate stands, walls, towers and the field
barrier come from `arena_kit_layout.coliseum()` (Stream A) when it exists; otherwise a
provisional staircase of the same rings is used so the region validates on its own.
Idempotent: every write replaces its own ids and keeps everything else.
"""

import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REGIONS = ROOT / "content" / "regions"
sys.path.insert(0, str(Path(__file__).resolve().parent))

REGION = "ancestral-arena"
ONLINE_ID = 15
HALF = 7000
CENTER = (0, 400)
FIELD = (4400, 3600)
BARRIER = ((4400, 3600), (4480, 3680))
STANDS = ((4800, 4000), (5750, 4950))
PREPARATION = [(-5200, 400), (5200, 400)]
# Gate half-widths: barrier gates 6 m, N/S tunnels 8 m, E/W preparation-hall cuts 12 m.
BARRIER_GATE = 300
TUNNEL = 400
HALL = 600
INK = [226, 184, 112]
# Largest step of the provisional staircase: the barrier may reach this far into the walkway
# (a 3.2 m ring), the stands leave notches this deep into their first tier.
BARRIER_TOLERANCE = 120
STANDS_TOLERANCE = 220


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def save_json(path: Path, data):
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def rect(x0, z0, x1, z1):
    return {"min_x_cm": int(x0), "min_z_cm": int(z0), "max_x_cm": int(x1), "max_z_cm": int(z1)}


def box(x, z, w, d):
    return rect(x - w // 2, z - d // 2, x + w // 2, z + d // 2)


def pad(pid, role, x, z, hx=200, hz=200):
    return {"id": pid, "role": role, "bounds": rect(x - hx, z - hz, x + hx, z + hz)}


def struct(sid, asset_id, kind, x, z, yaw=0, scale=100, footprint=None):
    out = {
        "id": sid,
        "asset_id": asset_id,
        "kind": kind,
        "x_cm": int(x),
        "z_cm": int(z),
        "yaw_deg": int(yaw),
        "scale_pct": int(scale),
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
        "x_cm": int(x),
        "z_cm": int(z),
        "radius_cm": int(radius),
        "ink": ink or INK,
    }


def label(pt, en):
    return {"pt_br": pt, "en_us": en}


# ---------------------------------------------------------------------------
# Provisional coliseum collision (replaced by Stream A's layout helper).
# ---------------------------------------------------------------------------


def _x_at(a, b, z):
    return a * math.sqrt(max(0.0, 1.0 - (z / b) ** 2))


def _z_at(a, b, x):
    return b * math.sqrt(max(0.0, 1.0 - (x / a) ** 2))


MIN_SLICE = 60


def _slices(lo, hi, value, tolerance):
    """Split [lo, hi] so `value` changes by at most `tolerance` across each slice. A last slice
    thinner than MIN_SLICE joins the one before it (no sliver obstacles)."""
    cuts = [lo]
    start = at = lo
    while at < hi:
        at = min(hi, at + 10)
        if abs(value(start) - value(at)) > tolerance or at == hi:
            cuts.append(at)
            start = at
    if len(cuts) > 2 and cuts[-1] - cuts[-2] < MIN_SLICE:
        del cuts[-2]
    return list(zip(cuts, cuts[1:]))


def ring(inner, outer, gap_x, gap_z, tolerance, flush_inner):
    """Axis-aligned rectangles (centre-relative quadrant mirrored four times) that block an
    elliptical ring, leaving the N/S opening |x| <= gap_x and the E/W opening |z| <= gap_z.

    Rows (near the E/W axis) cover z up to the inner ring's 45-degree height; columns cover
    every ring point above it, so the two families meet without a hole at the diagonals.
    `flush_inner` keeps each rectangle off the space inside the ring (a shallow notch into
    the ring instead), which is safe only for a ring thicker than `tolerance`; otherwise each
    slice covers the ring fully across its span and neighbours overlap."""
    (ai, bi), (ao, bo) = inner, outer
    top = bi / math.sqrt(2.0)
    reach = _x_at(ao, bo, top)
    pieces = []
    for z0, z1 in _slices(gap_z, top, lambda z: _x_at(ai, bi, z), tolerance):
        lo = _x_at(ai, bi, z0) if flush_inner else _x_at(ai, bi, z1)
        pieces.append((lo, z0, _x_at(ao, bo, z0), z1))
    for x0, x1 in _slices(gap_x, reach, lambda x: _z_at(ao, bo, x), tolerance):
        inner_z = _z_at(ai, bi, x0) if flush_inner else _z_at(ai, bi, x1)
        pieces.append((x0, max(top, inner_z) if x1 <= ai else top, x1, _z_at(ao, bo, x0)))
    out = []
    cx, cz = CENTER
    for x0, z0, x1, z1 in pieces:
        for sx in (-1, 1):
            for sz in (-1, 1):
                xs = sorted((cx + sx * x0, cx + sx * x1))
                zs = sorted((cz + sz * z0, cz + sz * z1))
                out.append(rect(math.floor(xs[0]), math.floor(zs[0]), math.ceil(xs[1]), math.ceil(zs[1])))
    return out


def tower_spots():
    """Eight towers flank the four gates on the outer wall."""
    (_, _), (ao, bo) = STANDS
    cx, cz = CENTER
    spots = []
    for sx in (-1, 1):
        x = TUNNEL + 400
        z = _z_at(ao, bo, x)
        spots.append((cx + sx * x, cz + z, 0))
        spots.append((cx + sx * x, cz - z, 180))
    for sz in (-1, 1):
        z = HALL + 400
        x = _x_at(ao, bo, z)
        spots.append((cx + x, cz + sz * z, 90))
        spots.append((cx - x, cz + sz * z, -90))
    return spots


def provisional_coliseum():
    obstacles = ring(BARRIER[0], BARRIER[1], BARRIER_GATE, BARRIER_GATE, BARRIER_TOLERANCE, False)
    obstacles += ring(STANDS[0], STANDS[1], TUNNEL, HALL, STANDS_TOLERANCE, True)
    structures = []
    for i, (x, z, yaw) in enumerate(tower_spots()):
        footprint = box(round(x), round(z), 600, 600)
        obstacles.append(footprint)
        structures.append(struct(f"arena_tower_{i}", "arena_tower", "building", x, z, yaw, footprint=footprint))
    return {"structures": structures, "obstacles": obstacles}


def coliseum():
    try:
        import arena_kit_layout  # noqa: PLC0415 - Stream A's helper, optional until merged
    except ImportError:
        return provisional_coliseum(), "provisional"
    return arena_kit_layout.coliseum(center=CENTER), "arena_kit_layout"


# ---------------------------------------------------------------------------
# Forecourt, halls and residents (owned here).
# ---------------------------------------------------------------------------

# (id, asset, kind, x, z, yaw, footprint w, d)
FORECOURT = [
    ("arena_master_booth", "arena_master_booth", "building", -2000, -5600, 90, 640, 480),
    ("arena_west_pavilion", "arena_prep_pavilion", "building", -6300, -1500, 90, 640, 820),
    ("arena_east_pavilion", "arena_prep_pavilion", "building", 6300, -1500, -90, 640, 820),
    ("arena_west_rack", "arena_weapon_rack", "prop", -6300, 2300, 90, 220, 100),
    ("arena_east_rack", "arena_weapon_rack", "prop", 6300, 2300, -90, 220, 100),
    ("arena_post_a", "arena_mount_post", "prop", 2300, -5700, 0, 140, 140),
    ("arena_post_b", "arena_mount_post", "prop", 3000, -5700, 0, 140, 140),
    ("arena_post_c", "arena_mount_post", "prop", 3700, -5700, 0, 140, 140),
    ("arena_statue_rex_court", "arena_statue_rex", "prop", -1500, -6400, 30, 520, 520),
    ("arena_statue_horned_court", "arena_statue_horned", "prop", 1500, -6400, -30, 520, 520),
    ("arena_statue_titan_court", "arena_statue_titan", "prop", -4200, -6000, 45, 700, 700),
    ("arena_brazier_great_sw", "arena_brazier_great", "prop", -950, -5050, 0, 180, 180),
    ("arena_brazier_great_se", "arena_brazier_great", "prop", 950, -5050, 0, 180, 180),
    ("arena_banner_road_w", "arena_banner_standard", "prop", -750, -6000, 0, 80, 80),
    ("arena_banner_road_e", "arena_banner_standard", "prop", 750, -6000, 0, 80, 80),
    ("arena_banner_court_w", "arena_banner_standard", "prop", -1700, -5000, 0, 80, 80),
    ("arena_banner_court_e", "arena_banner_standard", "prop", 1700, -5000, 0, 80, 80),
]

SAFE_ZONES = [
    rect(-3000, -6500, -1100, -4700),
    rect(-6950, -2400, -5450, -500),
    rect(5450, -2400, 6950, -500),
]

RESIDENTS = [
    {
        "service": "arena_master",
        "structure": "arena_master_booth",
        "marker": ("arena-master", "Mestre da Arena", "Arena Master", -1500, -5600),
        "sector": "arena",
        "description": label(
            "Ubiratã guarda as regras da arena: duelos de honra, sem perda de bens e sem crime.",
            "Ubiratã keeps the arena's rules: honour duels, no lost goods and no crime.",
        ),
        "npc": ("resident-arena-master", "Ubiratã", label("Mestre da Arena", "Arena Master"), -1550, -5600, 90),
        "capabilities": [("arena", label("Arena", "Arena")), ("quests", label("Missões", "Quests"))],
    },
    {
        "service": "arena_instructor",
        "structure": "arena_west_pavilion",
        "marker": ("arena-instructor", "Instrutora de Combate", "Combat Instructor", -5800, -1500),
        "sector": "arena",
        "description": label(
            "Jacira prepara os combatentes no salão oeste: postura, alcance e respeito ao adversário.",
            "Jacira readies fighters in the west hall: stance, reach and respect for the opponent.",
        ),
        "npc": ("resident-arena-instructor", "Jacira", label("Instrutora de Combate", "Combat Instructor"), -5850, -1500, 90),
        "capabilities": [("quests", label("Missões", "Quests"))],
    },
    {
        "service": "arena_duels",
        "structure": "arena_east_pavilion",
        "marker": ("arena-duels", "Organizador de Duelos", "Duel Organizer", 5800, -1500),
        "sector": "arena",
        "description": label(
            "Caiubi registra desafios e anuncia os duelos e combates em grupo no salão leste.",
            "Caiubi records challenges and announces duels and group fights in the east hall.",
        ),
        "npc": ("resident-arena-duels", "Caiubi", label("Organizador de Duelos", "Duel Organizer"), 5850, -1500, -90),
        "capabilities": [("arena", label("Arena", "Arena")), ("quests", label("Missões", "Quests"))],
    },
]


def arena_block():
    cx, cz = CENTER
    lane = 700
    lanes = []
    for dx, dz in ((-2200, 1600), (2200, 1600), (-2200, -1600), (2200, -1600)):
        lanes.append(
            {
                "a": {"x_cm": cx + dx - lane, "z_cm": cz + dz},
                "b": {"x_cm": cx + dx + lane, "z_cm": cz + dz},
            }
        )
    return {
        "field": {"center_x_cm": cx, "center_z_cm": cz, "radius_x_cm": FIELD[0], "radius_z_cm": FIELD[1]},
        "preparation": [{"x_cm": x, "z_cm": z} for x, z in PREPARATION],
        "duel_marks": lanes,
        "team_marks": [{"x_cm": cx - 1400, "z_cm": cz}, {"x_cm": cx + 1400, "z_cm": cz}],
        "tuning": {
            "countdown_ticks": 100,
            "bout_limit_ticks": 3600,
            "rejoin_ticks": 200,
            "invite_ticks": 600,
            "clearance_ticks": 400,
            "entry_margin_cm": 600,
            "max_group_side": 5,
        },
    }


def residents():
    services = []
    for r in RESIDENTS:
        npc_id, name, role, x, z, yaw = r["npc"]
        services.append(
            {
                "id": r["service"],
                "structure_id": r["structure"],
                "marker_id": r["marker"][0],
                "sector": r["sector"],
                "description": r["description"],
                "npc": {
                    "id": npc_id,
                    "name": name,
                    "role": role,
                    "model": "frontier_soldier",
                    "animation": "idle",
                    "x_cm": x,
                    "z_cm": z,
                    "yaw_deg": yaw,
                },
                "capabilities": [
                    {"id": cid, "label": text, "availability": "available"} for cid, text in r["capabilities"]
                ],
            }
        )
    return services


def forecourt_sizes():
    """Kit footprints (width along local x, depth along local z) by asset, when Stream A's
    helper is present; FORECOURT keeps region-frame fallbacks for the provisional build."""
    try:
        import arena_kit_layout  # noqa: PLC0415
    except ImportError:
        return {}
    return {asset: (w, d) for asset, w, d in arena_kit_layout.forecourt_pieces()}


def rotated_extent(w, d, yaw):
    """Axis-aligned extent of a w x d rectangle turned by `yaw` degrees."""
    c, s = abs(math.cos(math.radians(yaw))), abs(math.sin(math.radians(yaw)))
    return math.ceil(w * c + d * s), math.ceil(w * s + d * c)


def build_arena_region():
    kit, source = coliseum()
    obstacles = list(kit["obstacles"])
    structures = list(kit["structures"])
    sizes = forecourt_sizes()
    for sid, asset, kind, x, z, yaw, w, d in FORECOURT:
        if asset in sizes:
            w, d = rotated_extent(*sizes[asset], yaw)
        footprint = box(x, z, w, d)
        obstacles.append(footprint)
        structures.append(struct(sid, asset, kind, x, z, yaw, footprint=footprint if kind == "building" else None))
    cx, cz = CENTER
    map_places = [
        place("basin-road", "passage", "Estrada da Bacia Ribeirinha", "River Basin Road", 0, -6500, 260, [120, 218, 233]),
        place("arena-field", "training_ground", "Campo dos Ancestrais", "Field of the Ancestors", cx, cz, 2000),
        place("west-hall", "training_ground", "Salão de Preparação Oeste", "West Preparation Hall", -5200, 400, 420),
        place("east-hall", "training_ground", "Salão de Preparação Leste", "East Preparation Hall", 5200, 400, 420),
        place("great-gate", "passage", "Grande Portão", "Great Gate", 0, -4300, 300),
        place("arena-stables", "mount_stable", "Tratadores de Montarias", "Mount Handlers", 3000, -5400, 420),
    ]
    for r in RESIDENTS:
        pid, pt, en, x, z = r["marker"]
        map_places.append(place(pid, "lodge", pt, en, x, z, 320))
    region = {
        "schema_version": 1,
        "id": REGION,
        "online_id": ONLINE_ID,
        "biome": "frontier",
        "pt_br": "Arena dos Ancestrais",
        "en_us": "Ancestral Arena",
        "bounds": rect(-HALF, -HALF, HALF, HALF),
        "default_risk": "green",
        "safe_zones": SAFE_ZONES,
        "arrival_sanctuaries": [rect(-800, -6800, 800, -5300)],
        "red_zones": [],
        "map_palette": {
            "safe": [118, 178, 140],
            "pvp": [214, 148, 72],
            "frontier": [208, 162, 74],
            "lawless": [176, 56, 54],
        },
        "map_places": map_places,
        "default_spawn_pad": "basin-arrival",
        "plaza": {"x_cm": 0, "z_cm": -5600, "radius_cm": 700},
        "obstacles": obstacles,
        "water": [],
        "spawn_pads": [pad("basin-arrival", "arrival", 0, -5850)],
        "passages": [
            {
                "id": "basin-road",
                "kind": "road",
                "preserve_arrival_lane": True,
                "trigger": rect(-350, -6650, 350, -6350),
                "destination_region": "river-basin",
                "destination_pad": "arena-arrival",
            }
        ],
        "species": [],
        "territories": [],
        "structures": structures,
        "settlement_services": residents(),
        "arena": arena_block(),
    }
    save_json(REGIONS / f"{REGION}.json", region)
    print(
        f"Generated {REGION}.json from {source}: {len(obstacles)} obstacles, "
        f"{len(structures)} structures, {len(map_places)} map places"
    )


def append_items(text, key, items, compact=False):
    """Append `items` to the top-level array `key` of a hand-formatted region file without
    reformatting the rest of it (other streams edit the same files)."""
    head = f'\n  "{key}": ['
    at = text.index(head) + len(head)
    close = text.index("\n  ]", at)
    empty = text[at:close].strip() == ""
    chunks = []
    for item in items:
        body = json.dumps(item, ensure_ascii=False, separators=(", ", ": ")) if compact else json.dumps(item, indent=2, ensure_ascii=False)
        chunks.append("\n".join("    " + line for line in body.splitlines()))
    joined = ",\n".join(chunks)
    insert = ("\n" + joined) if empty else (",\n" + joined)
    return text[:close] + insert + text[close:]


def connect_river_basin():
    path = REGIONS / "river-basin.json"
    text = path.read_text(encoding="utf-8")
    if '"arena-road"' in text:
        print("river-basin already has arena-road; restore it from Git to regenerate")
        return
    # The road leaves over the head of the river (its water ends at z 4150): the west bank is
    # Riparian Woods raptor ground (habitat plus charge reach) and the east bank keeps the
    # arrival pad clear of the Caiman Oxbow.
    x, trigger_z = -1000, 4375
    arrival_x, arrival_z = -300, 3950
    text = append_items(
        text,
        "passages",
        [
            {
                "id": "arena-road",
                "kind": "road",
                "preserve_arrival_lane": True,
                "trigger": rect(x - 350, trigger_z - 125, x + 350, trigger_z + 125),
                "destination_region": REGION,
                "destination_pad": "basin-arrival",
            }
        ],
    )
    text = append_items(text, "spawn_pads", [pad("arena-arrival", "arrival", arrival_x, arrival_z)])
    text = append_items(
        text, "arrival_sanctuaries", [rect(x - 450, arrival_z - 450, arrival_x + 450, 4600)], compact=True
    )
    text = append_items(
        text,
        "map_places",
        [place("arena-road", "passage", "Estrada da Arena dos Ancestrais", "Ancestral Arena Road", x, trigger_z, 220, INK)],
    )
    json.loads(text)
    path.write_text(text, encoding="utf-8")
    print("Connected river-basin/arena-road <-> ancestral-arena/basin-road")


def update_climate_and_catalog():
    clim_path = ROOT / "content" / "climate" / "world.json"
    clim = load_json(clim_path)
    clim["regions"] = [r for r in clim["regions"] if r["region"] != REGION]
    clim["regions"].append(
        {
            "region": REGION,
            "position": [660, 260],
            "temperature_deci_celsius": 235,
            "diurnal_swing_deci_celsius": 85,
            "humidity_permille": 520,
            "morning_mist_permille": 240,
            "wind_speed_cm_s": 320,
            "prevailing_wind_turns": 16384,
            "weights": [30, 30, 20, 15, 5],
        }
    )
    save_json(clim_path, clim)
    cat_path = ROOT / "content" / "catalog.json"
    cat = load_json(cat_path)
    if not any(e["kind"] == "region" and e["id"] == REGION for e in cat["entries"]):
        cat["entries"].append({"path": f"regions/{REGION}.json", "kind": "region", "id": REGION, "sha256": "0" * 64})
    save_json(cat_path, cat)
    print("Updated climate and catalog entries")


# ---------------------------------------------------------------------------
# Arena Chronicles: an optional chain; PvP is never required by the main campaign.
# Rewards are paid once per explorer (`repeat: once`); the server counts a bout only after
# a real live exchange and against fresh rivals (ADR-0070), so arranged fights pay nothing.
# ---------------------------------------------------------------------------

MASTER = "resident-arena-master"
INSTRUCTOR = "resident-arena-instructor"
ORGANIZER = "resident-arena-duels"


def objective(oid, kind, target, pt, en, region=REGION, at=None, count=1, group=None):
    out = {"id": oid, "kind": kind, "target": target, "count": count, "text": label(pt, en), "region": region}
    if at is not None:
        out["waypoint"] = {"region": region, "at": at}
    if group is not None:
        out["group"] = group
    return out


def step(sid, pt, en, objectives):
    return {"id": sid, "mode": "all", "title": label(pt, en), "objectives": objectives}


def quest(qid, title, summary, giver, turn_in, requires, steps, dialogue, rewards, level, category="side",
          risk="safe", region=REGION):
    return {
        "id": qid,
        "category": category,
        "title": label(*title),
        "summary": label(*summary),
        "giver": giver,
        "turn_in": turn_in,
        "region": region,
        "difficulty": "normal",
        "recommended_level": level,
        "risk": risk,
        "requires": requires,
        "abandonable": True,
        "steps": steps,
        "dialogue": {k: label(*v) for k, v in dialogue.items()},
        "rewards": rewards,
    }


def arena_quests():
    q1 = quest(
        "side_arena_q1_call",
        ("O Chamado da Arena", "The Call of the Arena"),
        (
            "Bruna ouviu os tambores do coliseu ao norte do rio. O Mestre da Arena procura novos combatentes.",
            "Bruna heard the coliseum drums north of the river. The Arena Master is looking for new fighters.",
        ),
        "resident-basalt-quarry",
        MASTER,
        ["ch05_q05_basalt_ford"],
        [
            step(
                "s1",
                "Siga a estrada da arena",
                "Follow the arena road",
                [
                    objective(
                        "o_road",
                        "use_passage",
                        "arena-road",
                        "Siga a estrada ao norte da cabeceira do rio",
                        "Take the road north of the river's head",
                        region="river-basin",
                        at={"passage": "arena-road"},
                    )
                ],
            ),
            step(
                "s2",
                "Apresente-se ao Mestre da Arena",
                "Report to the Arena Master",
                [
                    objective(
                        "o_master",
                        "interact_with_npc",
                        MASTER,
                        "Fale com Ubiratã no átrio do coliseu",
                        "Speak with Ubiratã in the coliseum forecourt",
                        at={"npc": MASTER},
                    )
                ],
            ),
        ],
        {
            "offer": (
                "Escute: tambores ao norte. Dizem que Ubiratã reabriu a Arena dos Ancestrais.",
                "Listen: drums to the north. They say Ubiratã has reopened the Ancestral Arena.",
            ),
            "active": (
                "A estrada sai acima da cabeceira do rio. Não tem erro.",
                "The road leaves above the head of the river. You can't miss it.",
            ),
            "ready": (
                "Bem-vindo à Arena dos Ancestrais. Aqui se luta por honra, não por saque.",
                "Welcome to the Ancestral Arena. Here we fight for honour, not for loot.",
            ),
            "done": (
                "Na arena ninguém perde bens, moedas nem montaria. Só o orgulho.",
                "In the arena nobody loses goods, coins or mounts. Only pride.",
            ),
        },
        {"coins": 30, "trust": [{"npc": MASTER, "points": 5}]},
        5,
        region="river-basin",
    )
    q2 = quest(
        "side_arena_q2_coliseum",
        ("Conhecendo o Coliseu", "Knowing the Coliseum"),
        (
            "Ubiratã quer que você conheça os salões de preparação e as pessoas que cuidam dos combates.",
            "Ubiratã wants you to know the preparation halls and the people who look after the fights.",
        ),
        MASTER,
        MASTER,
        ["side_arena_q1_call"],
        [
            step(
                "s1",
                "Percorra o coliseu",
                "Walk the coliseum",
                [
                    objective(
                        "o_west",
                        "reach_location",
                        "west-hall",
                        "Visite o Salão de Preparação Oeste",
                        "Visit the West Preparation Hall",
                        at={"place": "west-hall"},
                    ),
                    objective(
                        "o_east",
                        "reach_location",
                        "east-hall",
                        "Visite o Salão de Preparação Leste",
                        "Visit the East Preparation Hall",
                        at={"place": "east-hall"},
                    ),
                    objective(
                        "o_instructor",
                        "interact_with_npc",
                        INSTRUCTOR,
                        "Conheça Jacira, a Instrutora de Combate",
                        "Meet Jacira, the Combat Instructor",
                        at={"npc": INSTRUCTOR},
                    ),
                    objective(
                        "o_organizer",
                        "interact_with_npc",
                        ORGANIZER,
                        "Conheça Caiubi, o Organizador de Duelos",
                        "Meet Caiubi, the Duel Organizer",
                        at={"npc": ORGANIZER},
                    ),
                ],
            )
        ],
        {
            "offer": (
                "Antes de lutar, conheça a casa. Os salões ficam a leste e a oeste do campo.",
                "Before you fight, know the house. The halls lie east and west of the field.",
            ),
            "active": (
                "Jacira treina no salão oeste; Caiubi anota desafios no leste.",
                "Jacira trains in the west hall; Caiubi records challenges in the east.",
            ),
            "ready": (
                "Agora você conhece o coliseu. Os guardiões tiram da areia quem não luta.",
                "Now you know the coliseum. The guardians walk anyone who is not fighting off the sand.",
            ),
            "done": (
                "Quando estiver pronto, Jacira vai lhe ensinar o primeiro duelo.",
                "When you are ready, Jacira will teach you your first duel.",
            ),
        },
        {"coins": 40, "trust": [{"npc": MASTER, "points": 5}]},
        5,
    )
    q3 = quest(
        "side_arena_q3_first_duel",
        ("Seu Primeiro Duelo", "Your First Duel"),
        (
            "Jacira explica o ritual: desafio, aceite, preparação, contagem e combate. Lute um duelo até o fim.",
            "Jacira explains the ritual: challenge, acceptance, preparation, countdown and fight. Fight one duel to the end.",
        ),
        INSTRUCTOR,
        INSTRUCTOR,
        ["side_arena_q2_coliseum"],
        [
            step(
                "s1",
                "Entre no campo",
                "Step onto the field",
                [
                    objective(
                        "o_enter",
                        "arena_enter",
                        "field",
                        "Peça para entrar e pise na areia do campo",
                        "Ask to enter and step onto the sand",
                        at={"place": "arena-field"},
                    )
                ],
            ),
            step(
                "s2",
                "Lute um duelo",
                "Fight a duel",
                [
                    objective(
                        "o_duel",
                        "arena_bout",
                        "duel",
                        "Desafie outro explorador e lute um duelo até o fim",
                        "Challenge another explorer and fight a duel to the end",
                        at={"place": "arena-field"},
                    )
                ],
            ),
        ],
        {
            "offer": (
                "Um duelo começa com respeito. Desafie, espere o aceite e só ataque depois do gongo.",
                "A duel begins with respect. Challenge, wait for the acceptance and only strike after the gong.",
            ),
            "active": (
                "Vencer não importa hoje. Lute até o fim, com honra.",
                "Winning does not matter today. Fight to the end, with honour.",
            ),
            "ready": (
                "Você lutou de verdade. É assim que se aprende.",
                "You fought for real. That is how one learns.",
            ),
            "done": (
                "Volte sempre que quiser treinar. A areia não guarda rancor.",
                "Come back whenever you want to train. The sand holds no grudge.",
            ),
        },
        {"coins": 60, "trust": [{"npc": INSTRUCTOR, "points": 5}]},
        6,
        category="competitive",
        risk="competitive",
    )
    q4 = quest(
        "side_arena_q4_honor",
        ("Honra na Batalha", "Honour in Battle"),
        (
            "Ubiratã quer ver você vencer um combate justo na arena.",
            "Ubiratã wants to see you win a fair fight in the arena.",
        ),
        MASTER,
        MASTER,
        ["side_arena_q3_first_duel"],
        [
            step(
                "s1",
                "Vença um combate",
                "Win a bout",
                [
                    objective(
                        "o_win",
                        "arena_win",
                        "*",
                        "Vença um duelo ou um combate em grupo",
                        "Win a duel or a group bout",
                        at={"place": "arena-field"},
                    )
                ],
            )
        ],
        {
            "offer": (
                "Vitórias combinadas não contam aqui. Quero ver uma luta de verdade.",
                "Arranged victories do not count here. I want to see a real fight.",
            ),
            "active": (
                "Escolha um adversário à altura e vença com honra.",
                "Choose a worthy opponent and win with honour.",
            ),
            "ready": (
                "Uma vitória honesta. O coliseu reconhece você.",
                "An honest victory. The coliseum recognises you.",
            ),
            "done": (
                "Que os ancestrais testemunhem suas próximas lutas.",
                "May the ancestors witness your next fights.",
            ),
        },
        {"coins": 80, "titles": ["title_arena_contender"], "trust": [{"npc": MASTER, "points": 10}]},
        7,
        category="competitive",
        risk="competitive",
    )
    q5 = quest(
        "side_arena_q5_companions",
        ("Companheiros de Combate", "Companions in Combat"),
        (
            "Caiubi organiza combates em grupo. Forme um grupo e lute ao lado dos seus companheiros.",
            "Caiubi organises group fights. Form a party and fight beside your companions.",
        ),
        ORGANIZER,
        ORGANIZER,
        ["side_arena_q3_first_duel"],
        [
            step(
                "s1",
                "Lute em grupo",
                "Fight as a group",
                [
                    objective(
                        "o_group",
                        "arena_bout",
                        "group",
                        "Lute um combate em grupo até o fim",
                        "Fight a group bout to the end",
                        at={"place": "arena-field"},
                    )
                ],
            )
        ],
        {
            "offer": (
                "Um grupo luta como um só corpo. Reúna o seu e desafie outro grupo.",
                "A party fights as one body. Gather yours and challenge another party.",
            ),
            "active": (
                "Os dois líderes se desafiam; cada lado traz até cinco combatentes.",
                "The two challengers face off; each side brings up to five fighters.",
            ),
            "ready": (
                "Vocês lutaram juntos até o fim. Isso vale mais que a vitória.",
                "You fought together to the end. That is worth more than victory.",
            ),
            "done": (
                "Quando quiserem outro desafio, me procurem no salão leste.",
                "Whenever you want another challenge, find me in the east hall.",
            ),
        },
        {"coins": 80, "trust": [{"npc": ORGANIZER, "points": 10}]},
        7,
        category="competitive",
        risk="competitive",
    )
    return [q1, q2, q3, q4, q5]


def write_arena_quests():
    backend = ROOT / "content" / "backend" / "quests"
    save_json(backend / "side_arena.json", {"quests": arena_quests()})
    meta_path = backend / "meta.json"
    meta = load_json(meta_path)
    title = {"id": "title_arena_contender", "name": label("Combatente da Arena", "Arena Contender")}
    meta["titles"] = [t for t in meta["titles"] if t["id"] != title["id"]] + [title]
    save_json(meta_path, meta)
    print("Wrote 5 arena quests and the Arena Contender title")


def main():
    build_arena_region()
    connect_river_basin()
    update_climate_and_catalog()
    write_arena_quests()


if __name__ == "__main__":
    main()
