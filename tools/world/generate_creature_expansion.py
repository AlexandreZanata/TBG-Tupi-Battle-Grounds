#!/usr/bin/env python3
"""Deterministic Creature Lab expansion content generator (ADR-0071).

The only writer of the thirty Creature Lab species, their territories, their `herd_home` spawn
pads and their map places in `content/regions/*.json`, and of their rows in
`content/genetics/genetics.json`, `content/physics/bodies.json`, `content/ground-loot.json`,
`content/backend/creatures/creatures.json` and `content/backend/loot_tables/loot_tables.json`.
It removes its own entries by id and inserts them again, so it is idempotent and never touches
entries it does not own. Its entries go before the ones `generate_frontier_fauna.py` owns
(ADR-0069 appends last), so the two generators can be replayed in either order.

Hold (same rule as ADR-0069): a species ships only when its model is published in
`assets/registry.json` and binds its content id. A held species gets no row anywhere.
The Asset Factory in turn publishes a model only when its content definition exists
(C014-I06), so the first release of a species passes `--stage <key,...|all>`: the named
species are written as if published, the factory can then publish their models, and every
later replay needs no flag.

Placement rules, checked here and again by
`crates/tbg-world-core/tests/adr0071_creature_expansion_contract.rs`:

- herds (passive and defensive species) sit at least 18 m from the main routes;
- predators (territorial species) sit at least 35 m from the main routes with an aggro radius
  of at most 11 m, and their habitat plus aggro plus 3 m never reaches another home. In the two
  older hunting grounds (River Basin, Ancient Highlands), whose roads already pass 20 m from
  predators, the route rule is instead that habitat plus aggro plus 3 m never reaches the
  route, and never less than the 18 m of a herd;
- no home sits inside the habitat plus aggro plus 3 m of a predator that already lives there;
- no habitat overlaps another one, including the held ADR-0069 habitats.

Bodies come from `creature_expansion_bodies.json`, measured on the published models with
`tools/assets/previews/body_extents.py` and `fit_body_capsules.py` (see ADR-0071).

Run `python3 tools/world/generate_creature_expansion.py [--stage ...]` (writes) or `--check`
(exit 1 when stale). Afterwards refresh hashes with `scripts/refresh-content-catalog.py` and
`scripts/refresh-backend-manifest.py`. All gameplay numbers are proposed.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import generate_frontier_fauna as frontier  # noqa: E402
import worn_trails as trails  # noqa: E402

ROOT, CONTENT, REGIONS = frontier.ROOT, frontier.CONTENT, frontier.REGIONS
MEASURED = Path(__file__).resolve().parent / "creature_expansion_bodies.json"
HERD_MIN_CM = frontier.ROADSIDE_MIN_CM
PREDATOR_MIN_CM, PREDATOR_MAX_AGGRO_CM = frontier.PREDATOR_MIN_CM, frontier.PREDATOR_MAX_AGGRO_CM
CLEARANCE_CM = frontier.CLEARANCE_CM
HUNTING_GROUNDS = ("river-basin", "ancient-highlands")
INK = {"herd": frontier.INK["roadside"], "predator": frontier.INK["predator"]}

# Tuning archetypes; a species row may override single fields.
_HERD_FLEE = {"flee_together": True, "alert_together": True, "defend_kin": False, "assist_companions": False}
_HERD_STAND = {"flee_together": False, "alert_together": True, "defend_kin": True, "assist_companions": False}
_SOLITARY = {"flee_together": False, "alert_together": False, "defend_kin": False, "assist_companions": False}
TUNING = {
    "grazer": {"leash_margin_cm": 0, "flee_distance_cm": 800, "threat_memory_ticks": 45, "home_recovery_ticks": 60,
               "herd": _HERD_FLEE, "graze_ticks": 80, "wander_ticks": 45, "flee_ticks": 90, "alarm_cm": 900,
               "pursue_ticks": 0, "aggro_cm": 0, "corpse_ticks": 70},
    "slow_grazer": {"leash_margin_cm": 0, "flee_distance_cm": 500, "threat_memory_ticks": 45,
                    "home_recovery_ticks": 60, "herd": _HERD_FLEE, "graze_ticks": 130, "wander_ticks": 60,
                    "flee_ticks": 70, "alarm_cm": 700, "pursue_ticks": 0, "aggro_cm": 0, "corpse_ticks": 100},
    "defender": {"leash_margin_cm": 400, "flee_distance_cm": 700, "threat_memory_ticks": 45,
                 "home_recovery_ticks": 60, "herd": _HERD_STAND, "graze_ticks": 110, "wander_ticks": 60,
                 "flee_ticks": 0, "alarm_cm": 900, "pursue_ticks": 80, "aggro_cm": 0, "corpse_ticks": 100},
    "pack": {"leash_margin_cm": 500, "flee_distance_cm": 700, "threat_memory_ticks": 50, "home_recovery_ticks": 60,
             "herd": _HERD_STAND, "graze_ticks": 45, "wander_ticks": 45, "flee_ticks": 0, "alarm_cm": 800,
             "pursue_ticks": 70, "aggro_cm": 600, "corpse_ticks": 80},
    "ambusher": {"leash_margin_cm": 400, "flee_distance_cm": 700, "threat_memory_ticks": 50,
                 "home_recovery_ticks": 70, "herd": _SOLITARY, "graze_ticks": 110, "wander_ticks": 45,
                 "flee_ticks": 0, "alarm_cm": 0, "pursue_ticks": 80, "aggro_cm": 700, "corpse_ticks": 100},
    "apex": {"leash_margin_cm": 500, "flee_distance_cm": 700, "threat_memory_ticks": 60, "home_recovery_ticks": 80,
             "herd": _SOLITARY, "graze_ticks": 60, "wander_ticks": 60, "flee_ticks": 0, "alarm_cm": 0,
             "pursue_ticks": 120, "aggro_cm": 900, "corpse_ticks": 120},
}
_TUNING_ORDER = ["leash_margin_cm", "flee_distance_cm", "threat_memory_ticks", "home_recovery_ticks", "herd",
                 "graze_ticks", "wander_ticks", "flee_ticks", "alarm_cm", "pursue_ticks", "aggro_cm", "corpse_ticks"]


def row(key, name, region, territory, pad, pt, en, icon, at, count, respawn, habitat, levels, temperament,
        steps, hp, xp, tuning, defense, mass, ground, loot, attack=None, charge=None, **tune):
    """One species with its single habitat. `steps` are walk and run in cm per tick (the model's
    locomotion speeds / 200); `attack` is (range cm, damage, cooldown ticks); `charge` is
    (windup ticks, charge ticks, step cm, damage, cooldown ticks, min cm, max cm)."""
    return {
        "key": key, "id": key.replace("_", "-"), "name": name, "region": region, "territory": territory, "pad": pad,
        "pt_br": pt, "en_us": en, "icon": icon, "at": at, "count": count, "respawn": respawn, "habitat": habitat,
        "levels": levels, "temperament": temperament, "steps": steps, "hp": hp, "xp": xp,
        "tuning": {**TUNING[tuning], **tune}, "defense": defense, "mass": mass, "ground": ground, "loot": loot,
        "attack": attack, "charge": charge,
    }


def e(item, weight, low, high, min_level=None):
    return frontier.entry(item, weight, low, high, min_level)


def common(*entries, bonus=()):
    return ("WeightedSingle", 1, list(entries), list(bonus))


def spoils(*entries, bonus=()):
    return ("WeightedMulti", 2, list(entries), list(bonus))


_FEATHERS = common(e("theropod_feather", 55, 1, 2), e("dinosaur_hide", 25, 1, 1), e("animal_bone", 20, 1, 2))
_HIDE = common(e("dinosaur_hide", 60, 1, 2), e("animal_bone", 40, 1, 2))
_PELT = common(e("capybara_pelt", 60, 1, 2), e("animal_bone", 40, 1, 2))
_FANGS = common(e("predator_tooth", 40, 1, 2), e("capybara_pelt", 35, 1, 2), e("animal_bone", 25, 1, 2))
_CLAWS = common(e("predator_tooth", 40, 1, 2), e("dinosaur_hide", 40, 1, 2), e("animal_bone", 20, 1, 2))
_BIG_HIDE = spoils(e("megatherium_hide", 60, 1, 3), e("animal_bone", 40, 1, 3), bonus=[e("rare_fossil", 4, 1, 1)])
_BIG_SCALES = spoils(e("dinosaur_hide", 60, 1, 3), e("animal_bone", 40, 1, 3), bonus=[e("rare_fossil", 4, 1, 1)])
_ARMOR = spoils(e("osteoderm_fragment", 55, 1, 3), e("dinosaur_hide", 25, 1, 2), e("animal_bone", 20, 1, 2),
                bonus=[e("rare_fossil", 4, 1, 1)])
_SHELL = spoils(e("shell_fragment", 60, 1, 3), e("animal_bone", 40, 1, 2))
_APEX = spoils(e("predator_tooth", 40, 1, 3), e("dinosaur_hide", 40, 1, 3), e("animal_bone", 20, 2, 3),
               bonus=[e("rare_fossil", 8, 1, 1)])

# Thirty species, one habitat each, grouped by region in rising level order.
SPECIES = [
    # Trail Forest 1 (levels 3-6)
    row("protypotherium", "Protypotherium", "trail-forest-1", "tf1-burrow-flats", "tf1-burrow-pad",
        "Planície das Tocas", "Burrow Flats", "meadow", (-4100, -2700), 5, 300, 600, (3, 5), "passive", (5, 14),
        26, 20, "grazer", 0, 8, 25, _PELT),
    row("ubirajara", "Ubirajara", "trail-forest-1", "tf1-ribbon-thicket", "tf1-ribbon-pad",
        "Moita das Fitas", "Ribbon Thicket", "roost", (4700, 2900), 4, 300, 600, (3, 5), "passive", (6, 17),
        24, 22, "grazer", 0, 4, 25, _FEATHERS),
    row("chilesaurus", "Chilesaurus", "trail-forest-1", "tf1-fern-hollow", "tf1-fern-pad",
        "Baixada das Samambaias", "Fern Hollow", "meadow", (4050, -2650), 4, 340, 650, (3, 5), "passive", (8, 17),
        62, 32, "grazer", 2, 90, 30, _HIDE),
    row("noasaurus", "Noasaurus", "trail-forest-1", "tf1-claw-scrub", "tf1-claw-pad",
        "Capoeira das Garras", "Claw Scrub", "den", (1650, -4500), 3, 400, 600, (4, 6), "territorial", (7, 18),
        88, 52, "pack", 3, 18, 35, _FEATHERS, attack=(40, 12, 22), aggro_cm=550),
    # Trail Forest 2 (levels 6-9)
    row("talenkauen", "Talenkauen", "trail-forest-2", "tf2-talenkauen-glade", "tf2-talenkauen-pad",
        "Clareira dos Talenkauen", "Talenkauen Glade", "meadow", (-4300, 2650), 4, 360, 650, (6, 8), "defensive", (8, 18),
        175, 82, "defender", 6, 300, 35, _HIDE, attack=(50, 14, 30)),
    row("protocyon", "Protocyon", "trail-forest-2", "tf2-pack-run", "tf2-pack-pad",
        "Corredor da Matilha", "Pack Run", "den", (4700, -4100), 3, 420, 600, (7, 9), "territorial", (9, 26),
        120, 76, "pack", 4, 30, 40, _FANGS, attack=(42, 15, 22), aggro_cm=700, pursue_ticks=110),
    row("borhyaena", "Borhyaena", "trail-forest-2", "tf2-bone-hollow", "tf2-bone-pad",
        "Grota dos Ossos", "Bone Hollow", "den", (-4700, -4100), 2, 480, 600, (7, 9), "territorial", (7, 19),
        170, 90, "ambusher", 5, 30, 40, _FANGS, attack=(45, 19, 28), aggro_cm=600),
    # Trail Forest 3 (levels 9-13)
    row("hippidion", "Hippidion", "trail-forest-3", "tf3-horse-plain", "tf3-horse-pad",
        "Várzea dos Cavalos", "Horse Plain", "meadow", (-4300, -2600), 5, 340, 700, (9, 11), "passive", (9, 26),
        160, 72, "grazer", 4, 350, 35, _PELT, flee_distance_cm=1000),
    row("macrauchenia", "Macrauchenia", "trail-forest-3", "tf3-longneck-browse", "tf3-longneck-pad",
        "Pasto dos Pescoçudos", "Longneck Browse", "meadow", (3750, -2550), 3, 380, 700, (9, 12), "passive", (9, 20),
        300, 125, "grazer", 6, 1000, 40, _BIG_HIDE),
    row("unenlagia", "Unenlagia", "trail-forest-3", "tf3-halfbird-rise", "tf3-halfbird-pad",
        "Alto dos Meio-Pássaros", "Half-Bird Rise", "den", (1450, -4500), 3, 440, 600, (9, 12), "territorial", (8, 21),
        230, 112, "pack", 5, 45, 40, _FEATHERS, attack=(45, 21, 22), aggro_cm=650),
    row("thylacosmilus", "Thylacosmilus", "trail-forest-3", "tf3-sabre-thicket", "tf3-sabre-pad",
        "Moita dos Sabres", "Sabre Thicket", "den", (5100, 4500), 2, 520, 600, (10, 13), "territorial", (8, 22),
        255, 128, "ambusher", 6, 100, 45, _FANGS, attack=(45, 27, 26), aggro_cm=650),
    # Trail Forest 4 (levels 13-18)
    row("dinodontosaurus", "Dinodontosaurus", "trail-forest-4", "tf4-tusk-wallow", "tf4-tusk-pad",
        "Lamaçal das Presas", "Tusk Wallow", "wallow", (4800, 2900), 4, 380, 650, (13, 15), "defensive", (5, 11),
        430, 165, "defender", 14, 250, 40, _BIG_HIDE, attack=(55, 23, 36)),
    row("herrerasaurus", "Herrerasaurus", "trail-forest-4", "tf4-dawn-hunters", "tf4-dawn-pad",
        "Caçadores da Aurora", "Dawn Hunters", "den", (4700, -4200), 3, 460, 600, (13, 16), "territorial", (9, 20),
        380, 172, "pack", 8, 250, 45, _CLAWS, attack=(55, 30, 26), aggro_cm=700),
    row("pampaphoneus", "Pampaphoneus", "trail-forest-4", "tf4-pampa-lair", "tf4-pampa-pad",
        "Covil do Pampa", "Pampa Lair", "den", (-450, -4500), 2, 540, 600, (14, 17), "territorial", (7, 17),
        480, 198, "ambusher", 10, 400, 45, _CLAWS, attack=(55, 34, 32), aggro_cm=700),
    row("prestosuchus", "Prestosuchus", "trail-forest-4", "tf4-ruler-ridge", "tf4-ruler-pad",
        "Crista do Soberano", "Ruler's Ridge", "den", (-4800, 4400), 2, 600, 650, (15, 18), "territorial", (8, 20),
        570, 228, "ambusher", 12, 700, 50, _ARMOR, attack=(65, 39, 34), aggro_cm=800),
    # Trail Forest 5 (levels 18-21)
    row("saltasaurus", "Saltasaurus", "trail-forest-5", "tf5-armored-grove", "tf5-armored-pad",
        "Bosque dos Couraçados", "Armored Grove", "meadow", (3750, -2400), 2, 560, 800, (18, 21), "defensive", (7, 13),
        1300, 420, "defender", 22, 2500, 55, _ARMOR, attack=(110, 42, 50), pursue_ticks=70),
    row("skorpiovenator", "Skorpiovenator", "trail-forest-5", "tf5-scorpion-gully", "tf5-scorpion-pad",
        "Grota do Escorpião", "Scorpion Gully", "den", (1450, -4350), 2, 600, 700, (18, 21), "territorial", (10, 24),
        900, 335, "apex", 12, 1000, 55, _APEX, attack=(80, 48, 40), charge=(22, 14, 36, 58, 150, 400, 800)),
    # Sand Desert (levels 18-23)
    row("glyptodon", "Glyptodon", "sand-desert", "sand-shell-flats", "sd-shell-pad",
        "Planície das Carapaças", "Shell Flats", "meadow", (-4850, -2800), 3, 480, 650, (18, 21), "passive", (4, 8),
        950, 300, "slow_grazer", 30, 2000, 50, _ARMOR),
    row("doedicurus", "Doedicurus", "sand-desert", "sand-mace-hollow", "sd-mace-pad",
        "Baixada da Clava", "Mace Hollow", "meadow", (-4950, 4350), 2, 560, 650, (20, 23), "defensive", (4, 8),
        1050, 345, "defender", 30, 1400, 55, _ARMOR, attack=(110, 48, 50), pursue_ticks=60),
    # River Basin (levels 5-18)
    row("tupandactylus", "Tupandactylus", "river-basin", "river-crest-bank", "rb-crest-pad",
        "Barranco das Cristas", "Crest Bank", "roost", (4050, 3250), 4, 320, 450, (5, 8), "passive", (8, 16),
        60, 45, "grazer", 0, 20, 30, _FEATHERS),
    row("stupendemys", "Stupendemys", "river-basin", "river-giant-shallows", "rb-shallows-pad",
        "Raso das Gigantes", "Giant Shallows", "lagoon", (3800, -1900), 2, 480, 350, (6, 9), "passive", (3, 5),
        280, 72, "slow_grazer", 24, 1100, 40, _SHELL, flee_distance_cm=400),
    row("prionosuchus", "Prionosuchus", "river-basin", "river-sawsnout-reach", "rb-sawsnout-pad",
        "Remanso do Focinho-de-Serra", "Sawsnout Reach", "den", (-550, -3750), 2, 520, 400, (10, 14), "territorial",
        (5, 11), 300, 122, "ambusher", 8, 500, 45, _CLAWS, attack=(70, 28, 40), aggro_cm=500, pursue_ticks=60),
    row("purussaurus", "Purussaurus", "river-basin", "river-caiman-deep", "rb-caiman-pad",
        "Poço do Grande Jacaré", "Great Caiman Deep", "den", (-2400, -3550), 1, 1400, 500, (14, 18), "territorial",
        (6, 13), 1100, 320, "apex", 20, 5000, 70, _APEX, attack=(120, 55, 46), aggro_cm=700, pursue_ticks=80),
    # Ancient Highlands (levels 12-21)
    row("brachytrachelopan", "Brachytrachelopan", "ancient-highlands", "highland-low-browse", "ah-browse-pad",
        "Pasto Baixo", "Low Browse", "meadow", (1750, 3600), 2, 520, 650, (12, 16), "passive", (7, 13),
        720, 185, "slow_grazer", 12, 5000, 50, _BIG_SCALES),
    row("amargasaurus", "Amargasaurus", "ancient-highlands", "highland-spine-vale", "ah-spine-pad",
        "Vale dos Espinhos", "Spine Vale", "meadow", (-700, -3450), 2, 540, 650, (14, 18), "defensive", (7, 13),
        780, 205, "defender", 14, 3000, 55, _BIG_SCALES, attack=(120, 34, 52), pursue_ticks=70),
    row("maip", "Maip", "ancient-highlands", "highland-shadow-ridge", "ah-shadow-pad",
        "Crista da Sombra", "Shadow Ridge", "den", (4000, -1550), 1, 1500, 650, (17, 21), "territorial", (11, 26),
        1000, 305, "apex", 12, 5000, 70, _APEX, attack=(100, 50, 44), aggro_cm=800,
        charge=(26, 16, 38, 62, 170, 500, 900)),
    # Frozen Desert (levels 24-27)
    row("arctotherium", "Short-faced Bear", "frozen-desert", "frozen-bear-ledge", "fd-bear-pad",
        "Lapa do Urso", "Bear Ledge", "den", (4950, 4350), 2, 640, 650, (24, 27), "territorial", (8, 20),
        1150, 435, "ambusher", 16, 1600, 60, _BIG_HIDE, attack=(75, 62, 38), aggro_cm=800, pursue_ticks=110,
        charge=(18, 14, 30, 78, 140, 350, 800)),
    # Scorched Lands (levels 22-27)
    row("notiomastodon", "Notiomastodon", "scorched-lands", "scorched-mastodon-wash", "sc-mastodon-pad",
        "Várzea dos Mastodontes", "Mastodon Wash", "wallow", (2350, -3150), 3, 520, 750, (22, 25), "defensive", (7, 14),
        1500, 470, "defender", 20, 4400, 55, _BIG_HIDE, attack=(120, 55, 50), alarm_cm=1200),
    row("smilodon_populator", "Sabertooth Cat", "scorched-lands", "scorched-sabre-rocks", "sc-sabre-pad",
        "Rochedo dos Dentes-de-Sabre", "Sabertooth Rocks", "den", (-4750, 4450), 2, 640, 650, (22, 25), "territorial",
        (9, 24), 830, 332, "ambusher", 10, 300, 55, _FANGS, attack=(60, 58, 30), aggro_cm=900, pursue_ticks=120,
        charge=(14, 10, 34, 70, 120, 300, 700)),
    row("giganotosaurus", "Giganotosaurus", "scorched-lands", "scorched-giant-reach", "sc-giant-pad",
        "Domínio do Gigante", "Giant's Reach", "den", (-600, 4200), 1, 1800, 800, (24, 27), "territorial", (11, 25),
        1900, 720, "apex", 14, 7000, 80, _APEX, attack=(140, 90, 54), charge=(30, 18, 36, 110, 180, 600, 1000)),
]
ORDER = [sp["id"] for sp in SPECIES]


def physics(mass):
    """Mobility, resistance, friction (permille) and the push cap for a body of `mass` kg."""
    for limit, values in ((50, (1000, 120, 220, 8)), (200, (1000, 220, 280, 6)), (1500, (900, 450, 300, 5)),
                          (4500, (800, 550, 320, 4))):
        if mass <= limit:
            return values
    return (600, 650, 380, 3)


def measured():
    return frontier.load(MEASURED) if MEASURED.is_file() else {}


def staged(argv):
    """The species keys named after `--stage`: `all`, or a comma separated list."""
    if "--stage" not in argv:
        return set()
    names = argv[argv.index("--stage") + 1].split(",")
    keys = {sp["key"] for sp in SPECIES}
    if names == ["all"]:
        return keys
    unknown = sorted(set(names) - keys)
    if unknown:
        raise SystemExit(f"--stage: unknown species {', '.join(unknown)}")
    return set(names)


def held_species(registry, stage=()):
    assets = registry["assets"]

    def published(sp):
        entry = assets.get(sp["key"])
        return entry is not None and {"kind": "creature", "id": sp["id"]} in entry.get("definitions", [])

    return {sp["id"] for sp in SPECIES if sp["key"] not in stage and not published(sp)}


def species_row(sp, body):
    out = {
        "id": sp["id"],
        "temperament": sp["temperament"],
        "step_cm": sp["steps"][0],
        "run_step_cm": sp["steps"][1],
        "footprint_half_extent_cm": body["footprint_half_extent_cm"],
        "body_half_length_cm": body["body_half_length_cm"],
        "body_half_width_cm": body["body_half_width_cm"],
        "max_hp": sp["hp"],
        "experience": sp["xp"],
    }
    if sp["attack"]:
        out["attack"] = dict(zip(("range_cm", "damage_hp", "cooldown_ticks"), sp["attack"]))
    if sp["charge"]:
        keys = ("windup_ticks", "charge_ticks", "step_cm", "damage_hp", "cooldown_ticks", "min_cm", "max_cm")
        out["charge"] = dict(zip(keys, sp["charge"]))
    out["tuning"] = {key: sp["tuning"][key] for key in _TUNING_ORDER}
    out["companions"] = []
    return out


def role(sp):
    return "predator" if sp["temperament"] == "territorial" else "herd"


def route_min_cm(sp):
    """How far from the main routes the home of `sp` must be."""
    if role(sp) == "herd":
        return HERD_MIN_CM
    if sp["region"] in HUNTING_GROUNDS:
        return max(HERD_MIN_CM, sp["habitat"] + sp["tuning"]["aggro_cm"] + CLEARANCE_CM)
    return PREDATOR_MIN_CM


# --- Insertion before the ADR-0069 entries ---------------------------------------------------

def _frontier_ids():
    """Every id `generate_frontier_fauna.py` owns, in any of the shared files."""
    ids = set(frontier.GENETICS) | set(frontier.GROUND_LOOT)
    ids |= {body[0] for body in frontier.BODIES} | {creature[0] for creature in frontier.CREATURES}
    ids |= {table["id"] for table in frontier.loot_tables()}
    for placement in frontier.PLACEMENTS:
        ids |= {placement[1], placement[2]}
    return ids


def _frontier_species(region):
    return set(frontier.OWNED_SPECIES.get(region, []))


def splice(items, mine, own, theirs, key):
    """`items` without the generator's `own` ids, with `mine` before the first of `theirs`."""
    kept = [item for item in items if key(item) not in own]
    at = next((index for index, item in enumerate(kept) if key(item) in theirs), len(kept))
    return kept[:at] + mine + kept[at:]


def splice_map(mapping, mine, own, theirs):
    pairs = splice(list(mapping.items()), list(mine.items()), own, theirs, lambda pair: pair[0])
    mapping.clear()
    mapping.update(pairs)


# --- Region documents ------------------------------------------------------------------------

def region_docs():
    return {rid: frontier.load(REGIONS / f"{rid}.json") for rid in sorted({sp["region"] for sp in SPECIES})}


def apply_regions(docs, held, bodies):
    theirs = _frontier_ids()
    for rid, doc in docs.items():
        mine = [sp for sp in SPECIES if sp["region"] == rid]
        live = [sp for sp in mine if sp["id"] not in held]
        ids = {sp["id"] for sp in mine}
        territories = {sp["territory"] for sp in mine}
        pads = {sp["pad"] for sp in mine}
        doc["species"] = splice(doc["species"], [species_row(sp, bodies[sp["key"]]) for sp in live], ids,
                                _frontier_species(rid), lambda item: item["id"])
        doc["spawn_pads"] = splice(doc["spawn_pads"], [
            {"id": sp["pad"], "role": "herd_home",
             "bounds": frontier.rect(sp["at"][0] - 180, sp["at"][1] - 180, sp["at"][0] + 180, sp["at"][1] + 180)}
            for sp in live], pads, theirs, lambda item: item["id"])
        doc["territories"] = splice(doc["territories"], [
            {"id": sp["territory"], "home_pad": sp["pad"], "habitat_half_extent_cm": sp["habitat"],
             "spread_cm": round(sp["habitat"] * 0.64 / 10) * 10, "spawn_interval_ticks": 55, "exclusive": True,
             "residents": [{"species": sp["id"], "count": sp["count"], "respawn_ticks": sp["respawn"]}]}
            for sp in live], territories, theirs, lambda item: item["id"])
        doc["map_places"] = splice(doc["map_places"], [
            {"id": sp["territory"], "icon": sp["icon"], "pt_br": sp["pt_br"], "en_us": sp["en_us"],
             "x_cm": sp["at"][0], "z_cm": sp["at"][1], "radius_cm": sp["habitat"] + 50, "ink": INK[role(sp)]}
            for sp in live], territories, theirs, lambda item: item["id"])


# --- Checks (a Python mirror of validate_fauna plus the ADR-0071 placement rules) ------------

def reserved(rid, docs):
    """Movement areas of the held ADR-0069 habitats of one region: (territory, area, home)."""
    fauna = frontier.new_species()
    known = {t["id"] for t in docs[rid]["territories"]}
    out = []
    for placement in frontier.PLACEMENTS:
        if placement[0] != rid or placement[1] in known or placement[3] not in fauna:
            continue
        home = (placement[6], placement[7])
        extent = frontier.extent_and_reach(fauna[placement[3]])[0]
        out.append((placement[1], frontier.grow(frontier.square(home, placement[8]), extent), home))
    return out


def check_region(rid, doc, problems, report, held, docs):
    region = trails.Region(doc)
    by_id = {s["id"]: s for s in doc["species"]}
    pads = {p["id"]: p for p in doc["spawn_pads"]}
    if len(doc["species"]) > 8 or len(doc["territories"]) > 8 or len(doc["spawn_pads"]) > 24 \
            or len(doc["map_places"]) > 48:
        problems.append(f"{rid}: region caps exceeded")
    movement = reserved(rid, docs)
    if len(doc["species"]) + len({p[3] for p in frontier.PLACEMENTS if p[0] == rid} - set(by_id)) > 8 \
            or len(doc["territories"]) + len(movement) > 8:
        problems.append(f"{rid}: no room left for the held ADR-0069 species")
    threats = []  # (territory, home, habitat plus the widest aggro of its residents)
    for t in doc["territories"]:
        residents = [by_id[r["species"]] for r in t["residents"]]
        extent = max(frontier.extent_and_reach(resident)[0] for resident in residents)
        home = trails.center(pads[t["home_pad"]]["bounds"])
        movement.append((t["id"], frontier.grow(frontier.square(home, t["habitat_half_extent_cm"]), extent), home))
        aggro = max(form["tuning"]["aggro_cm"] for resident in residents for form in frontier.forms(resident))
        if aggro:
            threats.append((t["id"], home, t["habitat_half_extent_cm"] + aggro))
    for index, (tid, area, _) in enumerate(movement):
        for other, oarea, _ in movement[index + 1:]:
            if trails.intersects(area, oarea):
                problems.append(f"{rid}: habitats {tid} and {other} overlap")
    routes = trails.main_routes(doc)
    arrivals = [trails.rect_tuple(p["bounds"]) for p in doc["spawn_pads"] if p["role"] == "arrival"]
    triggers = [trails.rect_tuple(p["trigger"]) for p in doc["passages"]]
    for sp in [sp for sp in SPECIES if sp["region"] == rid and sp["id"] not in held]:
        tid, form = sp["territory"], by_id[sp["id"]]
        extent, reach = frontier.extent_and_reach(form)
        home, habitat = tuple(sp["at"]), sp["habitat"]
        area = frontier.grow(frontier.square(home, habitat), extent)
        threat = frontier.grow(frontier.square(home, habitat), reach)
        if not trails.contains(region.bounds, area) or any(trails.intersects(s, area) for s in region.solids):
            problems.append(f"{rid}: {tid} movement area leaves the bounds or meets an obstacle")
        if any(trails.intersects(a, threat) for a in arrivals + triggers):
            problems.append(f"{rid}: {tid} threat area reaches an arrival pad or a passage")
        distance = trails.route_distance_cm(home, routes)
        aggro = form["tuning"]["aggro_cm"]
        if distance < route_min_cm(sp) or aggro > PREDATOR_MAX_AGGRO_CM:
            problems.append(f"{rid}: {role(sp)} {tid} is {distance:.0f} cm from the route (aggro {aggro})")
        if role(sp) == "predator":
            for other, _, other_home in movement:
                gap = ((other_home[0] - home[0]) ** 2 + (other_home[1] - home[1]) ** 2) ** 0.5
                if other != tid and gap < habitat + aggro + CLEARANCE_CM:
                    problems.append(f"{rid}: predator {tid} reaches the home of {other}")
        for other, other_home, threat_cm in threats:
            gap = ((other_home[0] - home[0]) ** 2 + (other_home[1] - home[1]) ** 2) ** 0.5
            if other != tid and gap < threat_cm + CLEARANCE_CM:
                problems.append(f"{rid}: {tid} sits inside the threat of {other}")
        report.append(f"{rid:17} {tid:24} {sp['id']:18} route {distance / 100:5.1f} m  aggro {aggro / 100:4.1f} m")


# --- Supporting catalogs ---------------------------------------------------------------------

def apply_genetics(gen, held):
    theirs = _frontier_ids()
    live = [sp for sp in SPECIES if sp["id"] not in held]
    wildlife = {}
    for sp in live:
        low, high = sp["levels"]
        wildlife[sp["id"]] = {"reference_level": low, "levels": {"kind": "uniform", "minimum": low, "maximum": high}}
        if sp["defense"]:
            wildlife[sp["id"]]["defense"] = sp["defense"]
    splice_map(gen["wildlife"], wildlife, set(ORDER), theirs)
    territories = {sp["territory"]: {sp["id"]: {"kind": "uniform", "minimum": sp["levels"][0],
                                                "maximum": sp["levels"][1]}} for sp in live}
    splice_map(gen["territories"], territories, {sp["territory"] for sp in SPECIES}, theirs)


def apply_bodies(phys, held, bodies):
    rows = []
    for sp in SPECIES:
        if sp["id"] in held:
            continue
        mobility, resistance, friction, push = physics(sp["mass"])
        rows.append({"key": sp["id"], "mass_kg": sp["mass"], "mobility_permille": mobility,
                     "resistance_permille": resistance, "friction_permille": friction, "max_push_cm_per_tick": push,
                     "body": bodies[sp["key"]]["capsules"]})
    phys["bodies"] = splice(phys["bodies"], rows, set(ORDER), _frontier_ids(), lambda item: item["key"])


def loot_table(sp):
    mode, rolls, entries, bonus = sp["loot"]
    out = {"id": f"{sp['key']}_spoils", "mode": mode, "rolls": rolls, "guaranteed": [], "entries": entries}
    if bonus:
        out["bonus"] = bonus
    return out


def apply_backend(creatures, loot, held):
    theirs = _frontier_ids()
    live = [sp for sp in SPECIES if sp["id"] not in held]
    rows = [{
        "id": sp["key"], "name": sp["name"], "region_id": sp["region"], "spawn_group": sp["territory"],
        "max_hp": sp["hp"], "attack": sp["attack"][1] if sp["attack"] else 0, "defense": sp["defense"],
        "xp_reward": sp["xp"], "token_reward": 0, "loot_table_id": f"{sp['key']}_spoils", "is_mini_boss": False,
        "respawn_seconds": sp["respawn"] // 20, "visual_asset_id": sp["key"],
    } for sp in live]
    creatures["creatures"] = splice(creatures["creatures"], rows, {sp["key"] for sp in SPECIES}, theirs,
                                    lambda item: item["id"])
    loot["loot_tables"] = splice(loot["loot_tables"], [loot_table(sp) for sp in live],
                                 {f"{sp['key']}_spoils" for sp in SPECIES}, theirs, lambda item: item["id"])


def outputs(registry, bodies, stage=()):
    """Every file this generator owns rows in, as (path, document), plus the check report."""
    held = held_species(registry, stage)
    missing = sorted(sp["key"] for sp in SPECIES if sp["id"] not in held and sp["key"] not in bodies)
    if missing:
        raise SystemExit(f"no measured body in {MEASURED.name} for: {', '.join(missing)}")
    docs = region_docs()
    apply_regions(docs, held, bodies)
    problems, report = [], []
    for rid, doc in docs.items():
        check_region(rid, doc, problems, report, held, docs)
    out = {REGIONS / f"{rid}.json": doc for rid, doc in docs.items()}
    gen = frontier.load(CONTENT / "genetics" / "genetics.json")
    apply_genetics(gen, held)
    out[CONTENT / "genetics" / "genetics.json"] = gen
    phys = frontier.load(CONTENT / "physics" / "bodies.json")
    apply_bodies(phys, held, bodies)
    out[CONTENT / "physics" / "bodies.json"] = phys
    ground = frontier.load(CONTENT / "ground-loot.json")
    splice_map(ground["chance_percent"], {sp["key"]: sp["ground"] for sp in SPECIES if sp["id"] not in held},
               {sp["key"] for sp in SPECIES}, _frontier_ids())
    out[CONTENT / "ground-loot.json"] = ground
    creatures = frontier.load(CONTENT / "backend" / "creatures" / "creatures.json")
    loot = frontier.load(CONTENT / "backend" / "loot_tables" / "loot_tables.json")
    apply_backend(creatures, loot, held)
    out[CONTENT / "backend" / "creatures" / "creatures.json"] = creatures
    out[CONTENT / "backend" / "loot_tables" / "loot_tables.json"] = loot
    return out, held, problems, report


def main():
    check_only = "--check" in sys.argv
    out, held, problems, report = outputs(frontier.load(ROOT / "assets" / "registry.json"), measured(),
                                          staged(sys.argv))
    print("\n".join(report))
    if problems:
        print("\n".join(problems), file=sys.stderr)
        sys.exit(1)
    print(f"held until their models are published: {', '.join(sorted(held)) or 'none'}")
    # Compared as documents: a file this run adds nothing to keeps its hand formatting.
    stale = [path for path, data in out.items() if frontier.load(path) != data]
    if check_only:
        for path in stale:
            print(f"stale: {path.relative_to(ROOT)}")
        sys.exit(1 if stale else 0)
    for path in stale:
        path.write_text(frontier.dump(out[path]), encoding="utf-8")
        print(f"wrote {path.relative_to(ROOT)}")
    if not stale:
        print("creature expansion content already current")


if __name__ == "__main__":
    main()
