"""The Brazilian Giant Ground Sloth (Megatherium americanum) Game Rig and clip contract.

Built on the shared quadruped limb naming (`thigh/shin/foot/toe`,
`upperarm/forearm/hand/finger`) with a thick three-joint tripod tail
(`tail_01..tail_03`) supporting bipedal rearing in `Windup` and `Attack`.
"""

FAMILY = "megatherium_sloth_v1"
RIG = FAMILY
TEMPLATE = "megatherium_sloth_v1"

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

# Heavy colossal ground-sloth gait: ponderous knuckle-walk and lumbering charge.
WALK_SPEED_MM_PER_S = 950
RUN_SPEED_MM_PER_S = 2100

REAR_SLAM_CONTACT_FRAME = 14
RAKE_LOW_CONTACT_FRAME = 10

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
    "ear_l": "head",
    "ear_r": "head",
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
