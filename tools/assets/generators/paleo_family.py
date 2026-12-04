"""Prehistoric Wildlife Game Rigs, clip sets and speeds (ADR-0042); importable without Blender.

Every species shares one joint naming so the client's AnimalChain, Living World
and ground contact work unchanged: trunk `pelvis/spine_01/spine_02`, `neck_01/neck_02`,
`head/jaw`, a `tail_NN` chain, hind limbs `thigh/shin/foot/toe` and either biped arms
`arm/forearm/hand` (never planted) or quadruped forelimbs
`upperarm/forearm/hand/finger` (planted). Speeds match the authoritative step sizes
in `content/regions/*.json` at 20 ticks per second, so stance feet never slide.
"""

CORE_CLIPS = {
    "idle": "Idle",
    "walk": "Walk",
    "run": "Run",
    "look_around": "LookAround",
    "alert": "Alert",
    "feed": "Feed",
    "hit": "Hit",
    "death": "Death",
}
CORE_LOOPS = ("Idle", "Walk", "Run")


def parents(plan, tail):
    """Joint hierarchy for a body plan with `tail` tail joints."""
    table = {
        "root": None,
        "pelvis": "root",
        "spine_01": "pelvis",
        "spine_02": "spine_01",
        "neck_01": "spine_02",
        "neck_02": "neck_01",
        "head": "neck_02",
        "jaw": "head",
    }
    for index in range(1, tail + 1):
        table[f"tail_{index:02d}"] = "pelvis" if index == 1 else f"tail_{index - 1:02d}"
    fore = ("arm", "forearm", "hand") if plan == "biped" else ("upperarm", "forearm", "hand", "finger")
    for side in ("l", "r"):
        for chain, top in ((("thigh", "shin", "foot", "toe"), "pelvis"), (fore, "spine_02")):
            table[f"{chain[0]}_{side}"] = top
            for first, second in zip(chain, chain[1:]):
                table[f"{second}_{side}"] = f"{first}_{side}"
    return table


def _speeds(step_cm, run_cm, charge_cm=None):
    speeds = {"walk": step_cm * 200, "run": run_cm * 200}
    if charge_cm:
        speeds["charge"] = charge_cm * 200
    return speeds


# extra: authored offensive clips; contact frames are at 30 Hz (authority ticks x 1.5).
SPECIES = {
    "gasparinisaura": {"plan": "biped", "tail": 6, "speeds": _speeds(7, 18), "extra": {}},
    "jakapil": {"plan": "biped", "tail": 6, "speeds": _speeds(5, 12),
                "extra": {"attack": "Attack"}, "contact": {"Attack": 8}},
    "buitreraptor": {"plan": "biped", "tail": 6, "speeds": _speeds(8, 20),
                     "extra": {"attack": "Attack", "attack_low": "AttackLow"},
                     "contact": {"Attack": 7, "AttackLow": 9}},
    "mussaurus": {"plan": "biped", "tail": 6, "speeds": _speeds(5, 12),
                  "extra": {"attack": "Attack"}, "contact": {"Attack": 11}},
    "bauruemys": {"plan": "chelonian", "tail": 2, "speeds": _speeds(3, 6), "extra": {}},
    "campinasuchus": {"plan": "quadruped", "tail": 6, "speeds": _speeds(5, 16, 26),
                      "extra": {"attack": "Attack", "windup": "Windup", "charge": "Charge"},
                      "contact": {"Attack": 8}},
    "austroraptor": {"plan": "biped", "tail": 6, "speeds": _speeds(9, 23, 34),
                     "extra": {"attack": "Attack", "attack_low": "AttackLow", "windup": "Windup",
                               "charge": "Charge"},
                     "contact": {"Attack": 8, "AttackLow": 10}},
    "stegouros": {"plan": "quadruped", "tail": 6, "speeds": _speeds(4, 10),
                  "extra": {"heavy_bite": "HeavyBite", "tail_sweep": "TailSweep"},
                  "contact": {"HeavyBite": 15, "TailSweep": 24}},
    "secernosaurus": {"plan": "quadruped", "tail": 6, "speeds": _speeds(6, 15),
                      "extra": {"attack": "Attack"}, "contact": {"Attack": 12}},
    "aucasaurus": {"plan": "biped", "tail": 6, "speeds": _speeds(10, 25, 38),
                   "extra": {"heavy_bite": "HeavyBite", "tail_sweep": "TailSweep", "windup": "Windup",
                             "charge": "Charge"},
                   "contact": {"HeavyBite": 15, "TailSweep": 14}},
    "aucasaurus_alpha": {"plan": "biped", "tail": 6, "speeds": _speeds(10, 26, 40),
                         "extra": {"heavy_bite": "HeavyBite", "tail_sweep": "TailSweep", "windup": "Windup",
                                   "charge": "Charge"},
                         "contact": {"HeavyBite": 17, "TailSweep": 15}},
}
# Windup and Charge loop while the authority holds those actions.
OFFENSIVE_LOOPS = ("Windup", "Charge")


def template_name(key):
    return f"paleo_{key}_v1"


def clips(key):
    return {**CORE_CLIPS, **SPECIES[key]["extra"]}


def loops(key):
    return CORE_LOOPS + tuple(clip for clip in OFFENSIVE_LOOPS if clip in clips(key).values())


def _rgb(prefix, red, green, blue):
    return {f"{prefix}_{channel}": (0.0, 1.0, value) for channel, value in zip("rgb", (red, green, blue))}


# Recipe palettes: dorsal, flank, belly, pattern and accent colors (display sRGB).
PALETTES = {
    "gasparinisaura": ((0.36, 0.38, 0.22), (0.52, 0.50, 0.32), (0.86, 0.80, 0.62), (0.20, 0.22, 0.13), (0.78, 0.56, 0.28)),
    "jakapil": ((0.34, 0.27, 0.19), (0.50, 0.40, 0.27), (0.80, 0.72, 0.56), (0.18, 0.14, 0.10), (0.62, 0.46, 0.30)),
    "buitreraptor": ((0.30, 0.22, 0.16), (0.52, 0.40, 0.28), (0.88, 0.82, 0.70), (0.12, 0.10, 0.09), (0.86, 0.64, 0.30)),
    "mussaurus": ((0.38, 0.33, 0.22), (0.55, 0.49, 0.34), (0.84, 0.78, 0.62), (0.24, 0.20, 0.13), (0.70, 0.52, 0.32)),
    "bauruemys": ((0.27, 0.25, 0.17), (0.40, 0.37, 0.25), (0.82, 0.76, 0.54), (0.14, 0.13, 0.09), (0.58, 0.50, 0.30)),
    "campinasuchus": ((0.34, 0.28, 0.20), (0.56, 0.46, 0.32), (0.84, 0.76, 0.58), (0.16, 0.12, 0.09), (0.70, 0.40, 0.22)),
    "austroraptor": ((0.20, 0.21, 0.20), (0.38, 0.37, 0.33), (0.84, 0.80, 0.70), (0.08, 0.08, 0.08), (0.80, 0.30, 0.16)),
    "stegouros": ((0.36, 0.31, 0.24), (0.52, 0.45, 0.33), (0.78, 0.70, 0.54), (0.20, 0.16, 0.12), (0.66, 0.52, 0.34)),
    "secernosaurus": ((0.30, 0.34, 0.26), (0.48, 0.50, 0.36), (0.84, 0.80, 0.64), (0.18, 0.20, 0.15), (0.74, 0.56, 0.30)),
    "aucasaurus": ((0.33, 0.20, 0.14), (0.52, 0.34, 0.22), (0.80, 0.68, 0.52), (0.14, 0.09, 0.07), (0.80, 0.34, 0.16)),
    "aucasaurus_alpha": ((0.16, 0.10, 0.08), (0.32, 0.18, 0.12), (0.68, 0.56, 0.42), (0.06, 0.05, 0.04), (0.86, 0.22, 0.10)),
}
# Nominal snout-to-tail length in meters at template default; the recipe may scale it.
LENGTHS = {
    "gasparinisaura": (1.4, 2.0, 1.7),
    "jakapil": (1.3, 1.9, 1.6),
    "buitreraptor": (1.5, 2.1, 1.8),
    "mussaurus": (4.8, 6.4, 5.6),
    "bauruemys": (0.9, 1.3, 1.1),
    "campinasuchus": (1.8, 2.6, 2.2),
    "austroraptor": (4.2, 5.6, 5.0),
    "stegouros": (2.0, 2.8, 2.4),
    "secernosaurus": (3.4, 4.6, 4.0),
    "aucasaurus": (5.2, 6.8, 6.0),
    "aucasaurus_alpha": (5.8, 7.4, 6.6),
}


def template(key):
    palette = PALETTES[key]
    appearance = {}
    for name, rgb in zip(("dorsal", "flank", "belly", "pattern", "accent"), palette):
        appearance.update(_rgb(name, *rgb))
    appearance.update({
        "pattern_strength": (0.0, 1.0, 0.7),
        "scale_size_mm": (3.0, 30.0, 10.0),
        "scale_relief": (0.1, 1.5, 0.9),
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


TEMPLATES = {template_name(key): template(key) for key in SPECIES}
