"""Ankylosaurus Tank Mount Game Rig, clip set and saddle profile (importable without Blender).

`ankylosaurus_tank_v1` is TBG Origins' third playable mount (Living Fortress / AoE Tank),
built on the shared quadruped limb naming (`thigh/shin/foot/toe`, `upperarm/forearm/hand/finger`)
with a 3-joint articulated club tail (`tail_01..tail_03`) and calibrated `socket_saddle`/`socket_rider`
nested cleanly between the armored shoulder and pelvic carapaces.
"""

FAMILY = "ankylosaurus_tank_v1"
RIG = FAMILY
TEMPLATE = "ankylosaurus_tank_v1"

CLIPS = {
    "idle": "Idle",
    "walk": "Walk",
    "run": "Run",
    "windup": "Windup",
    "attack": "Attack",
    "attack_low": "AttackLow",
    "hit": "Hit",
    "death": "Death",
}
LOOPS = ("Idle", "Walk", "Run", "Windup")

# Heavy armored tank pace: ponderous march and steady charge trot (slower than Raptor/Carnotaurus).
WALK_SPEED_MM_PER_S = 1000
RUN_SPEED_MM_PER_S = 2000

TAIL_SWEEP_CONTACT_FRAME = 12
HEAD_SHOVE_CONTACT_FRAME = 9

# Fitted dorsal saddle cradle dimensions on `spine_01` in final meters (at length_m = 3.70 m).
SADDLE_BARREL_HALF_WIDTH_M = 0.275
SADDLE_BARREL_UPPER_M = 0.29
SADDLE_BARREL_LOWER_M = 0.30
SADDLE_GIRTH_Y = -0.02

SEGMENTS = {
    "hind": ("thigh", "shin", "foot", "toe"),
    "fore": ("upperarm", "forearm", "hand", "finger"),
}

PARENTS = {
    "root": None,
    "pelvis": "root",
    "spine_01": "pelvis",
    "spine_02": "spine_01",
    "neck": "spine_02",
    "head": "neck",
    "jaw": "head",
    "tail_01": "pelvis",
    "tail_02": "tail_01",
    "tail_03": "tail_02",
}
for _side in ("l", "r"):
    for _limb, _parent in (("hind", "pelvis"), ("fore", "spine_02")):
        _names = SEGMENTS[_limb]
        PARENTS[f"{_names[0]}_{_side}"] = _parent
        for _first, _second in zip(_names, _names[1:]):
            PARENTS[f"{_second}_{_side}"] = f"{_first}_{_side}"
