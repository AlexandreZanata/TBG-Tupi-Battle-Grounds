"""The toxodon Game Rig and clip set, importable without Blender (SR13).

`ungulate_quadruped_v1` follows the rodent rig's limb naming (thigh, shin,
foot, toe; upperarm, forearm, hand, finger) and adds a two-joint tail.
"""

RIG = "ungulate_quadruped_v1"
TEMPLATE = "ungulate_toxodon_v1"
CLIPS = {"idle": "Idle", "graze": "Graze", "walk": "Walk", "run": "Run", "attack": "Attack",
         "windup": "Windup", "charge": "Charge", "hit": "Hit", "death": "Death"}
LOOPS = ("Idle", "Graze", "Walk", "Run", "Windup", "Charge")
WALK_SPEED_MM_PER_S = 900
RUN_SPEED_MM_PER_S = 2600
CHARGE_SPEED_MM_PER_S = 4200
SEGMENTS = {"hind": ("thigh", "shin", "foot", "toe"), "fore": ("upperarm", "forearm", "hand", "finger")}

PARENTS = {
    "root": None,
    "pelvis": "root",
    "spine_01": "pelvis",
    "spine_02": "spine_01",
    "neck": "spine_02",
    "head": "neck",
    "jaw": "head",
    "ear_l": "head",
    "ear_r": "head",
    "tail_01": "pelvis",
    "tail_02": "tail_01",
}
for _side in ("l", "r"):
    for _limb, _parent in (("hind", "pelvis"), ("fore", "spine_02")):
        _names = SEGMENTS[_limb]
        PARENTS[f"{_names[0]}_{_side}"] = _parent
        for _first, _second in zip(_names, _names[1:]):
            PARENTS[f"{_second}_{_side}"] = f"{_first}_{_side}"
