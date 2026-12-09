"""Frontier Fauna Library rigs, clip sets, speeds and palettes (ADR-0069); importable without Blender.

The species share the Prehistoric Wildlife joint naming (`paleo_family.parents`), so the
client's AnimalChain, Living World and ground contact drive them unchanged. Speeds equal
the authoritative step sizes in `content/regions/*.json` at 20 ticks per second
(mm/s = step cm x 200), so stance feet never slide. Contact frames are at 30 Hz
(authority ticks x 1.5).
"""

from generators.paleo_family import CORE_CLIPS, CORE_LOOPS, OFFENSIVE_LOOPS, parents


def _speeds(step_cm, run_cm, charge_cm=None):
    speeds = {"walk": step_cm * 200, "run": run_cm * 200}
    if charge_cm:
        speeds["charge"] = charge_cm * 200
    return speeds


ATTACK = {"attack": "Attack"}
LOW = {"attack_low": "AttackLow"}
CHARGE = {"windup": "Windup", "charge": "Charge"}

# plan: biped (arm/forearm/hand) or quadruped (upperarm/forearm/hand/finger); tail joints.
SPECIES = {
    "protoceratops": {"plan": "quadruped", "tail": 6, "speeds": _speeds(5, 13),
                      "extra": ATTACK, "contact": {"Attack": 9}, "cover": "scale"},
    "oviraptor": {"plan": "biped", "tail": 6, "speeds": _speeds(7, 19),
                  "extra": {**ATTACK, **LOW}, "contact": {"Attack": 7, "AttackLow": 9}, "cover": "feather"},
    "woolly_mammoth": {"plan": "quadruped", "tail": 6, "speeds": _speeds(6, 14),
                       "extra": ATTACK, "contact": {"Attack": 12}, "cover": "fur", "style": "tusk"},
    "woolly_mammoth_alpha": {"plan": "quadruped", "tail": 6, "speeds": _speeds(6, 15, 30),
                             "extra": {**ATTACK, **CHARGE}, "contact": {"Attack": 13}, "cover": "fur",
                             "style": "tusk"},
    "woolly_rhino": {"plan": "quadruped", "tail": 6, "speeds": _speeds(6, 16, 32),
                     "extra": {**ATTACK, **CHARGE}, "contact": {"Attack": 10}, "cover": "fur",
                     "style": "horn"},
    "dire_wolf": {"plan": "quadruped", "tail": 6, "speeds": _speeds(9, 25, 36),
                  "extra": {**ATTACK, **LOW, **CHARGE}, "contact": {"Attack": 7, "AttackLow": 8}, "cover": "fur"},
    "megalania": {"plan": "quadruped", "tail": 6, "speeds": _speeds(5, 15, 28),
                  "extra": {**ATTACK, **CHARGE}, "contact": {"Attack": 8}, "cover": "scale",
                  "style": "shake", "sprawl": True},
}

# Nominal snout-to-tail length in meters (min, max, default); the recipe may scale it.
LENGTHS = {
    "protoceratops": (1.6, 2.4, 2.0),
    "oviraptor": (1.5, 2.2, 1.9),
    "woolly_mammoth": (4.6, 6.2, 5.4),
    "woolly_mammoth_alpha": (5.2, 6.8, 6.0),
    "woolly_rhino": (3.2, 4.4, 3.8),
    "dire_wolf": (1.5, 2.2, 1.85),
    "megalania": (4.4, 6.4, 5.5),
}

# Recipe palettes (display sRGB): dorsal, flank, belly, pattern, accent, eye.
PALETTES = {
    "protoceratops": ((0.52, 0.40, 0.26), (0.68, 0.55, 0.38), (0.86, 0.78, 0.62), (0.30, 0.21, 0.13),
                      (0.70, 0.36, 0.18), (0.62, 0.42, 0.16)),
    "oviraptor": ((0.22, 0.19, 0.16), (0.46, 0.38, 0.28), (0.84, 0.78, 0.66), (0.08, 0.07, 0.06),
                  (0.82, 0.30, 0.12), (0.74, 0.52, 0.18)),
    "woolly_mammoth": ((0.30, 0.19, 0.11), (0.42, 0.28, 0.16), (0.36, 0.25, 0.15), (0.16, 0.10, 0.06),
                       (0.62, 0.46, 0.30), (0.20, 0.12, 0.06)),
    "woolly_mammoth_alpha": ((0.16, 0.11, 0.08), (0.27, 0.19, 0.12), (0.24, 0.17, 0.11), (0.08, 0.06, 0.04),
                             (0.56, 0.48, 0.40), (0.16, 0.10, 0.05)),
    "woolly_rhino": ((0.40, 0.30, 0.20), (0.52, 0.41, 0.28), (0.46, 0.37, 0.26), (0.20, 0.14, 0.09),
                     (0.70, 0.60, 0.46), (0.20, 0.12, 0.06)),
    "dire_wolf": ((0.34, 0.31, 0.27), (0.58, 0.54, 0.47), (0.82, 0.79, 0.72), (0.12, 0.11, 0.10),
                  (0.66, 0.52, 0.34), (0.78, 0.56, 0.20)),
    "megalania": ((0.28, 0.25, 0.19), (0.44, 0.39, 0.29), (0.70, 0.64, 0.50), (0.12, 0.11, 0.09),
                  (0.62, 0.50, 0.30), (0.56, 0.40, 0.16)),
}
CHANNELS = ("dorsal", "flank", "belly", "pattern", "accent", "eye")


def template_name(key):
    return f"frontier_{key}_v1"


def clips(key):
    return {**CORE_CLIPS, **SPECIES[key]["extra"]}


def loops(key):
    return CORE_LOOPS + tuple(clip for clip in OFFENSIVE_LOOPS if clip in clips(key).values())


def template(key):
    appearance = {}
    for name, rgb in zip(CHANNELS, PALETTES[key]):
        appearance.update({f"{name}_{c}": (0.0, 1.0, value) for c, value in zip("rgb", rgb)})
    appearance.update({
        "pattern_strength": (0.0, 1.0, 0.6),
        "scar_strength": (0.0, 1.0, 0.0),
        "coat_length": (0.2, 2.0, 1.0),
    })
    spec = SPECIES[key]
    table = parents(spec["plan"], spec["tail"])
    return {
        "type": "creature",
        "rig": template_name(key),
        "sections": {"anatomy": {"length_m": LENGTHS[key]}, "appearance": appearance},
        "bones": list(table),
        "animations": clips(key),
        "loops": list(loops(key)),
        "locomotion_mm_per_s": dict(spec["speeds"]),
        "sockets": {},
        "markers": {},
        "aabb": None,
    }


# Parked recipes (ADR-0069 "Deferred"): seed and appearance overrides of each species. A species'
# `asset_source/creatures/<id>.json` is written from this table only once its build passes the
# Stage 10 gates and visual review, so `cli.py build --changed` never publishes an unreviewed
# species. Definitions use the content ids (hyphenated).
PARKED_RECIPES = {
    "protoceratops": (6901, "protoceratops", {"pattern_strength": 0.65}),
    "oviraptor": (6902, "oviraptor", {"pattern_strength": 0.7}),
    "woolly_mammoth": (6903, "woolly-mammoth", {"pattern_strength": 0.45}),
    "woolly_mammoth_alpha": (6904, "woolly-mammoth-alpha", {"pattern_strength": 0.4, "scar_strength": 0.55}),
    "woolly_rhino": (6905, "woolly-rhino", {"pattern_strength": 0.45}),
    "dire_wolf": (6906, "dire-wolf", {"pattern_strength": 0.6}),
    "megalania": (6907, "megalania", {"pattern_strength": 0.7}),
}


def parked_recipe(key):
    """The `asset_source/creatures/<key>.json` document of one parked species."""
    seed, definition, appearance = PARKED_RECIPES[key]
    return {"schema_version": 1, "id": key, "template": template_name(key), "seed": seed, "anatomy": {},
            "appearance": dict(appearance), "placeholder": False,
            "definitions": [{"kind": "creature", "id": definition}]}


TEMPLATES = {template_name(key): template(key) for key in SPECIES}
