"""Creature Lab clip sets, speeds, palettes and lengths (Expansion 01); importable without Blender.

Mirrors `generators.paleo_family`: every lab species reuses the shared joint
naming `pelvis/spine_01/spine_02`, `neck_01/neck_02`, `head/jaw`, a `tail_NN`
chain and planted-foot locomotion, plus this lab's own `Rest` clip. Speeds are
the registry locomotion speeds in mm/s (step cm at 20 ticks/s x 200).
"""

from generators import paleo_family as _production

CORE_CLIPS = {**_production.CORE_CLIPS, "rest": "Rest"}
CORE_LOOPS = ("Idle", "Walk", "Run", "Rest")


def _speeds(step_cm, run_cm, charge_cm=None):
    return _production._speeds(step_cm, run_cm, charge_cm)


def _entry(plan, tail, walk, run, extra=None, contact=None, charge=None):
    return {"plan": plan, "tail": tail, "speeds": _speeds(walk, run, charge),
            "extra": extra or {}, "contact": contact or {}}


_ATK = {"attack": "Attack", "attack_low": "AttackLow", "windup": "Windup", "charge": "Charge"}
_BITE = {"attack": "Attack", "heavy_bite": "HeavyBite", "windup": "Windup", "charge": "Charge"}
# The game plays the `attack` state for a plain strike, so a species whose only offensive clip
# is a tail sweep or a planted bite binds that clip to `attack`.
_SWEEP = {"attack": "TailSweep"}
_JAWS = {"attack": "HeavyBite"}

SPECIES = {
    "unenlagia": _entry("biped", 6, 8, 21, {"attack": "Attack", "attack_low": "AttackLow"},
                         {"Attack": 7, "AttackLow": 9}),
    "noasaurus": _entry("biped", 6, 7, 18, {"attack": "Attack"}, {"Attack": 8}),
    "herrerasaurus": _entry("biped", 6, 9, 20, {"attack": "Attack"}, {"Attack": 9}),
    "chilesaurus": _entry("biped", 6, 8, 17),
    "talenkauen": _entry("biped", 6, 8, 18, {"attack": "Attack"}, {"Attack": 12}),
    "skorpiovenator": _entry("biped", 6, 10, 24, _BITE | {"tail_sweep": "TailSweep"},
                              {"HeavyBite": 16, "TailSweep": 15}, charge=36),
    "maip": _entry("biped", 6, 11, 26, _BITE, {"HeavyBite": 17}, charge=38),
    "amargasaurus": _entry("quadruped", 6, 7, 13, _SWEEP, {"TailSweep": 24}),
    "saltasaurus": _entry("quadruped", 6, 7, 13, _SWEEP, {"TailSweep": 22}),
    "brachytrachelopan": _entry("quadruped", 6, 7, 13),
    "smilodon_populator": _entry("quadruped", 3, 9, 24, _ATK, {"Attack": 9, "AttackLow": 11}, charge=34),
    "thylacosmilus": _entry("quadruped", 6, 8, 22, {"attack": "Attack", "attack_low": "AttackLow"},
                             {"Attack": 8, "AttackLow": 10}),
    "macrauchenia": _entry("quadruped", 4, 9, 20),
    "glyptodon": _entry("quadruped", 6, 4, 8),
    "doedicurus": _entry("quadruped", 6, 4, 8, _SWEEP, {"TailSweep": 22}),
    "purussaurus": _entry("quadruped", 6, 6, 13, _JAWS, {"HeavyBite": 18}),
    "stupendemys": _entry("chelonian", 2, 3, 5),
    "tupandactylus": _entry("quadruped", 2, 8, 16),
    "protypotherium": _entry("quadruped", 6, 5, 14),
    "borhyaena": _entry("quadruped", 6, 7, 19, {"attack": "Attack", "heavy_bite": "HeavyBite"},
                         {"Attack": 9, "HeavyBite": 14}),
    "notiomastodon": _entry("quadruped", 3, 7, 14, {"attack": "Attack", "windup": "Windup", "charge": "Charge"},
                             {"Attack": 13}, charge=22),
    "arctotherium": _entry("quadruped", 3, 8, 20, _ATK, {"Attack": 10, "AttackLow": 12}, charge=30),
    "hippidion": _entry("quadruped", 4, 9, 26),
    "protocyon": _entry("quadruped", 5, 9, 26, {"attack": "Attack", "attack_low": "AttackLow"},
                         {"Attack": 7, "AttackLow": 9}),
    "giganotosaurus": _entry("biped", 6, 11, 25, _BITE, {"HeavyBite": 18}, charge=36),
    "ubirajara": _entry("biped", 6, 6, 17),
    "prestosuchus": _entry("quadruped", 6, 8, 20, {"attack": "Attack", "heavy_bite": "HeavyBite"},
                            {"Attack": 10, "HeavyBite": 15}),
    "dinodontosaurus": _entry("quadruped", 3, 5, 11, {"attack": "Attack"}, {"Attack": 12}),
    "prionosuchus": _entry("quadruped", 6, 5, 11, _JAWS, {"HeavyBite": 16}),
    "pampaphoneus": _entry("quadruped", 6, 7, 17, {"attack": "Attack", "heavy_bite": "HeavyBite"},
                            {"Attack": 10, "HeavyBite": 15}),
}

LOTS = {
    1: ["unenlagia", "noasaurus", "herrerasaurus", "chilesaurus", "talenkauen"],
    2: ["skorpiovenator", "maip", "amargasaurus", "saltasaurus", "brachytrachelopan"],
    3: ["smilodon_populator", "thylacosmilus", "macrauchenia", "glyptodon", "doedicurus"],
    4: ["purussaurus", "stupendemys", "tupandactylus", "protypotherium", "borhyaena"],
    5: ["notiomastodon", "arctotherium", "hippidion", "protocyon", "giganotosaurus"],
    6: ["ubirajara", "prestosuchus", "dinodontosaurus", "prionosuchus", "pampaphoneus"],
}
ALL_KEYS = [key for lot in LOTS.values() for key in lot]

# Recipe palettes: dorsal, flank, belly, pattern and accent colors (display sRGB).
PALETTES = {
    "unenlagia": ((0.34, 0.36, 0.26), (0.54, 0.52, 0.38), (0.88, 0.83, 0.70), (0.18, 0.19, 0.15), (0.62, 0.52, 0.32)),
    "noasaurus": ((0.36, 0.28, 0.18), (0.54, 0.42, 0.27), (0.84, 0.75, 0.58), (0.18, 0.13, 0.10), (0.72, 0.46, 0.24)),
    "herrerasaurus": ((0.30, 0.29, 0.20), (0.48, 0.44, 0.31), (0.82, 0.76, 0.60), (0.16, 0.15, 0.11), (0.60, 0.46, 0.26)),
    "chilesaurus": ((0.34, 0.37, 0.24), (0.52, 0.51, 0.35), (0.85, 0.79, 0.62), (0.19, 0.21, 0.13), (0.68, 0.52, 0.29)),
    "talenkauen": ((0.34, 0.40, 0.28), (0.54, 0.56, 0.38), (0.86, 0.80, 0.62), (0.18, 0.22, 0.15), (0.72, 0.56, 0.30)),
    "skorpiovenator": ((0.30, 0.20, 0.13), (0.50, 0.33, 0.21), (0.82, 0.68, 0.50), (0.13, 0.08, 0.06), (0.82, 0.38, 0.16)),
    "maip": ((0.30, 0.29, 0.24), (0.50, 0.48, 0.40), (0.84, 0.80, 0.70), (0.15, 0.14, 0.12), (0.58, 0.52, 0.40)),
    "amargasaurus": ((0.40, 0.38, 0.28), (0.60, 0.56, 0.42), (0.88, 0.82, 0.66), (0.24, 0.22, 0.16), (0.70, 0.54, 0.30)),
    "saltasaurus": ((0.38, 0.34, 0.24), (0.58, 0.52, 0.36), (0.86, 0.79, 0.60), (0.20, 0.18, 0.13), (0.68, 0.50, 0.28)),
    "brachytrachelopan": ((0.36, 0.40, 0.30), (0.56, 0.58, 0.42), (0.88, 0.83, 0.68), (0.20, 0.24, 0.17), (0.72, 0.58, 0.34)),
    "smilodon_populator": ((0.52, 0.40, 0.26), (0.68, 0.54, 0.36), (0.90, 0.82, 0.68), (0.30, 0.22, 0.14), (0.80, 0.64, 0.40)),
    "thylacosmilus": ((0.48, 0.38, 0.26), (0.66, 0.54, 0.38), (0.88, 0.80, 0.66), (0.26, 0.20, 0.14), (0.76, 0.60, 0.38)),
    "macrauchenia": ((0.50, 0.40, 0.28), (0.68, 0.56, 0.40), (0.88, 0.81, 0.68), (0.28, 0.21, 0.15), (0.78, 0.60, 0.36)),
    "glyptodon": ((0.34, 0.29, 0.20), (0.46, 0.40, 0.28), (0.78, 0.70, 0.54), (0.16, 0.14, 0.11), (0.62, 0.48, 0.28)),
    "doedicurus": ((0.36, 0.30, 0.21), (0.48, 0.41, 0.29), (0.80, 0.72, 0.56), (0.17, 0.15, 0.12), (0.66, 0.50, 0.28)),
    "purussaurus": ((0.28, 0.28, 0.18), (0.44, 0.43, 0.28), (0.80, 0.76, 0.58), (0.13, 0.13, 0.10), (0.66, 0.54, 0.30)),
    "stupendemys": ((0.30, 0.32, 0.20), (0.46, 0.47, 0.30), (0.82, 0.77, 0.58), (0.15, 0.17, 0.12), (0.64, 0.52, 0.30)),
    "tupandactylus": ((0.46, 0.34, 0.24), (0.64, 0.50, 0.36), (0.88, 0.82, 0.70), (0.24, 0.17, 0.13), (0.62, 0.50, 0.38)),
    "protypotherium": ((0.54, 0.44, 0.32), (0.70, 0.60, 0.46), (0.90, 0.84, 0.72), (0.32, 0.26, 0.20), (0.76, 0.60, 0.38)),
    "borhyaena": ((0.40, 0.32, 0.22), (0.58, 0.47, 0.32), (0.85, 0.77, 0.60), (0.20, 0.16, 0.12), (0.72, 0.52, 0.28)),
    "notiomastodon": ((0.36, 0.31, 0.27), (0.46, 0.40, 0.35), (0.60, 0.54, 0.47), (0.24, 0.20, 0.18), (0.52, 0.44, 0.36)),
    "arctotherium": ((0.24, 0.17, 0.12), (0.34, 0.25, 0.17), (0.50, 0.39, 0.28), (0.14, 0.10, 0.08), (0.62, 0.50, 0.36)),
    "hippidion": ((0.50, 0.40, 0.27), (0.64, 0.53, 0.37), (0.86, 0.79, 0.66), (0.22, 0.17, 0.13), (0.30, 0.23, 0.17)),
    "protocyon": ((0.42, 0.30, 0.20), (0.62, 0.45, 0.28), (0.88, 0.80, 0.66), (0.16, 0.12, 0.10), (0.74, 0.52, 0.30)),
    "giganotosaurus": ((0.34, 0.27, 0.18), (0.52, 0.42, 0.28), (0.84, 0.76, 0.58), (0.15, 0.11, 0.08), (0.74, 0.40, 0.20)),
    "ubirajara": ((0.36, 0.24, 0.16), (0.56, 0.38, 0.24), (0.88, 0.80, 0.66), (0.14, 0.10, 0.08), (0.80, 0.50, 0.22)),
    "prestosuchus": ((0.30, 0.26, 0.17), (0.48, 0.42, 0.28), (0.82, 0.76, 0.58), (0.13, 0.11, 0.08), (0.66, 0.48, 0.26)),
    "dinodontosaurus": ((0.40, 0.33, 0.26), (0.54, 0.46, 0.36), (0.78, 0.70, 0.58), (0.22, 0.18, 0.14), (0.62, 0.50, 0.36)),
    "prionosuchus": ((0.22, 0.27, 0.20), (0.36, 0.42, 0.28), (0.80, 0.78, 0.60), (0.11, 0.14, 0.10), (0.58, 0.56, 0.34)),
    "pampaphoneus": ((0.38, 0.28, 0.20), (0.56, 0.43, 0.30), (0.82, 0.74, 0.60), (0.17, 0.12, 0.09), (0.70, 0.44, 0.26)),
}

# Adopted snout-to-tail length in meters (recipe target); see SPECIES.md for
# the documented range behind each number.
LENGTHS = {
    "unenlagia": 2.5, "noasaurus": 1.85, "herrerasaurus": 4.5, "chilesaurus": 3.3,
    "talenkauen": 4.0, "skorpiovenator": 6.0, "maip": 9.5, "amargasaurus": 9.8,
    "saltasaurus": 8.0, "brachytrachelopan": 10.5, "smilodon_populator": 2.0,
    "thylacosmilus": 1.55, "macrauchenia": 2.55, "glyptodon": 3.3, "doedicurus": 3.2,
    "purussaurus": 10.0, "stupendemys": 3.3, "tupandactylus": 0.95,
    "protypotherium": 0.80, "borhyaena": 1.65,
    "notiomastodon": 3.5, "arctotherium": 2.6, "hippidion": 2.3, "protocyon": 1.3,
    "giganotosaurus": 12.4, "ubirajara": 1.0, "prestosuchus": 6.0, "dinodontosaurus": 1.8,
    "prionosuchus": 5.6, "pampaphoneus": 3.1,
}

# Fine-grained hide for mammals (pelage read) vs coarse scales for reptiles.
SCALE_MM = {key: 10.0 for key in ALL_KEYS}
SCALE_MM.update({key: 3.0 for key in (
    "smilodon_populator", "thylacosmilus", "macrauchenia", "protypotherium", "borhyaena",
    "notiomastodon", "arctotherium", "hippidion", "protocyon", "dinodontosaurus", "prionosuchus",
    "pampaphoneus")})
SCALE_RELIEF = {key: 0.9 for key in ALL_KEYS}
SCALE_RELIEF.update({key: 0.35 for key in SCALE_MM if SCALE_MM[key] < 10.0})


def template_name(key):
    return f"paleo_{key}_v1"


def definition(key):
    """The content id a published species binds (`content/regions/*.json` species key)."""
    return key.replace("_", "-")


def clips(key):
    return {**CORE_CLIPS, **SPECIES[key]["extra"]}


def loops(key):
    return CORE_LOOPS + tuple(c for c in _production.OFFENSIVE_LOOPS if c in clips(key).values())


def parents(key):
    spec = SPECIES[key]
    return _production.parents(spec["plan"], spec["tail"])


def _rgb(prefix, red, green, blue):
    return {f"{prefix}_{channel}": value for channel, value in zip("rgb", (red, green, blue))}


def seed_for(key):
    return 1701 + 137 * ALL_KEYS.index(key)


def recipe_for(key, seed=None):
    """The resolved recipe `paleo.build` consumes, in factory recipe shape."""
    appearance = {}
    for name, rgb in zip(("dorsal", "flank", "belly", "pattern", "accent"), PALETTES[key]):
        appearance.update(_rgb(name, *rgb))
    appearance.update({"pattern_strength": 0.7, "scale_size_mm": SCALE_MM[key],
                       "scale_relief": SCALE_RELIEF[key]})
    return {
        "schema_version": 1,
        "id": key,
        "type": "creature",
        "template": template_name(key),
        "seed": seed_for(key) if seed is None else seed,
        "placeholder": False,
        "definitions": [],
        "sections": {"anatomy": {"length_m": LENGTHS[key]}, "appearance": appearance},
    }


def expectation(key):
    """Validator expectation in the factory template shape (ART-012)."""
    return {
        "bones": list(parents(key)),
        "clips": sorted(clips(key).values()),
        "loops": list(loops(key)),
        "sockets": {},
        "markers": {},
        "aabb": None,
    }


def variant_palettes(key):
    """Two paint-only lifetime palettes derived deterministically from the hide."""
    dorsal, flank, belly, pattern, accent = PALETTES[key]

    dusk = (tuple(c * 0.35 for c in pattern), tuple(c * 0.55 for c in dorsal), tuple(c * 0.8 for c in flank))
    ochre = (tuple(c * 0.5 for c in pattern), tuple(min(1.0, c * 1.15 + 0.04) for c in accent),
             tuple(min(1.0, c * 1.05 + 0.06) for c in belly))
    return {"dusk_hide": dusk, "ochre_hide": ochre}


def template(key):
    """The Asset Factory template of one species, in the shape of `paleo_family.template`."""
    appearance = {}
    for name, rgb in zip(("dorsal", "flank", "belly", "pattern", "accent"), PALETTES[key]):
        appearance.update(_production._rgb(name, *rgb))
    appearance.update({
        "pattern_strength": (0.0, 1.0, 0.7),
        "scale_size_mm": (3.0, 30.0, SCALE_MM[key]),
        "scale_relief": (0.1, 1.5, SCALE_RELIEF[key]),
    })
    length = LENGTHS[key]
    return {
        "type": "creature",
        "rig": template_name(key),
        "sections": {"anatomy": {"length_m": (length, length, length)}, "appearance": appearance},
        "bones": list(parents(key)),
        "animations": clips(key),
        "loops": list(loops(key)),
        "locomotion_mm_per_s": dict(SPECIES[key]["speeds"]),
        "sockets": {},
        "markers": {},
        "aabb": None,
    }


def published_recipe(key):
    """The `asset_source/creatures/<key>.json` document that publishes one species (ADR-0071)."""
    return {"schema_version": 1, "id": key, "template": template_name(key), "seed": seed_for(key), "anatomy": {},
            "appearance": {"pattern_strength": 0.7}, "placeholder": False,
            "definitions": [{"kind": "creature", "id": definition(key)}]}


TEMPLATES = {template_name(key): template(key) for key in ALL_KEYS}
