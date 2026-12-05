"""Shared rig, clips and template shapes of the ridden ornithischian mounts (importable without Blender).

Parasaurolophus and Triceratops are ridden on four legs. Both use the Prehistoric
Wildlife quadruped joint naming (ADR-0042): `pelvis/spine_01/spine_02`,
`neck_01/neck_02`, `head/jaw`, `tail_01..06`, hind `thigh/shin/foot/toe` and planted
fore `upperarm/forearm/hand/finger`, so the client's AnimalChain, Living World and
ground contact work unchanged. Each Evolution form (young, adult, alpha) is its own
export at in-game size, selected by the recipe's `anatomy.stage`.
"""

from generators import paleo_family

TAIL_JOINTS = 6
PARENTS = paleo_family.parents("quadruped", TAIL_JOINTS)
# Exactly the mount states the client plays (locomotion::drive, attack_style).
CLIPS = {
    "idle": "Idle",
    "walk": "Walk",
    "run": "Run",
    "attack": "Attack",
    "attack_low": "AttackLow",
    "hit": "Hit",
    "death": "Death",
}
LOOPS = ("Idle", "Walk", "Run")
# Strikes key the upper body only: the client masks leg joints out of them and keeps the
# locomotion pelvis, so a strike layers over Walk and Run without moving the feet.
STRIKE_JOINTS = ("spine_01", "spine_02", "neck_01", "neck_02", "head", "jaw",
                 *(f"tail_{index:02d}" for index in range(1, TAIL_JOINTS + 1)))
STAGES = ("young", "adult", "alpha")
SOCKETS = {"rider": "spine_01", "saddle": "spine_01"}
SADDLE_SOCKETS = {"seat": "asset_root", "stirrup_left": "asset_root", "stirrup_right": "asset_root",
                  "saddle_horn": "asset_root"}
TICKS_PER_SECOND = 20
FPS = 30


def speeds(run_cm_per_tick, walk_mm_per_s):
    """Registry speeds: the run matches the authoritative top step at 20 Hz (no foot slide)."""
    return {"walk": walk_mm_per_s, "run": run_cm_per_tick * 10 * TICKS_PER_SECOND}


def stage(recipe):
    """The Evolution form index a resolved recipe selects (0 young, 1 adult, 2 alpha)."""
    value = recipe["sections"]["anatomy" if "anatomy" in recipe["sections"] else "fit"]["stage"]
    if int(value) != value:
        raise ValueError("stage must be 0 (young), 1 (adult) or 2 (alpha)")
    return int(value)


def strike_frames(contact):
    """30 Hz frame count of a strike clip: contact, then a recovery a little longer than the reach."""
    return contact + max(12, round(contact * 1.1))


def _rgb(prefix, red, green, blue):
    return {f"{prefix}_{channel}": (0.0, 1.0, value) for channel, value in zip("rgb", (red, green, blue))}


def creature_template(family, lengths, palette, locomotion):
    """Template of one mount family; `palette` holds display sRGB defaults per hide region."""
    appearance = {}
    for name, rgb in palette.items():
        appearance.update(_rgb(name, *rgb))
    appearance.update({
        "pattern_strength": (0.0, 1.0, 0.6),
        "band_strength": (0.0, 1.0, 0.4),
        "rim_strength": (0.0, 1.0, 0.4),
        "scar_strength": (0.0, 1.0, 0.0),
        "scale_size_mm": (4.0, 30.0, 12.0),
        "scale_relief": (0.1, 1.5, 0.9),
    })
    low = min(length[0] for length in lengths)
    high = max(length[1] for length in lengths)
    return {
        "type": "creature",
        "rig": family,
        "sections": {"anatomy": {"stage": (0.0, 2.0, 0.0), "length_m": (low, high, lengths[0][2])},
                     "appearance": appearance},
        "bones": list(PARENTS),
        "animations": dict(CLIPS),
        "loops": list(LOOPS),
        "locomotion_mm_per_s": dict(locomotion),
        "sockets": dict(SOCKETS),
        "markers": {},
        "aabb": None,
    }


def saddle_template(family, leather):
    """Template of one family's fitted saddle; `fit.stage` picks the form it is shaped to."""
    appearance = {}
    for name, rgb in leather.items():
        appearance.update(_rgb(name, *rgb))
    return {
        "type": "equipment",
        "rig": None,
        "sections": {"fit": {"stage": (0.0, 2.0, 0.0)}, "appearance": appearance},
        "bones": [],
        "animations": {},
        "loops": [],
        "sockets": dict(SADDLE_SOCKETS),
        "markers": {},
        "aabb": None,
        "attach": {"mode": "socket", "rigs": [family], "socket": "saddle"},
    }
