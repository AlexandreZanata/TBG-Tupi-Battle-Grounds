"""The capybara Game Rig and clip set, importable without Blender (SR12)."""

RIG = "rodent_quadruped_v1"
TEMPLATE = "rodent_capybara_v1"
CLIPS = {"idle": "Idle", "graze": "Graze", "walk": "Walk", "run": "Run", "attack": "Attack",
         "hit": "Hit", "death": "Death"}
LOOPS = ("Idle", "Graze", "Walk", "Run")
WALK_SPEED_MM_PER_S = 1200
RUN_SPEED_MM_PER_S = 2800
# Bone names per limb segment: thigh, shin, foot, toe (hind); upperarm, forearm, hand, finger (fore).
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
}
for _side in ("l", "r"):
    for _limb, _parent in (("hind", "pelvis"), ("fore", "spine_02")):
        _names = SEGMENTS[_limb]
        PARENTS[f"{_names[0]}_{_side}"] = _parent
        for _first, _second in zip(_names, _names[1:]):
            PARENTS[f"{_second}_{_side}"] = f"{_first}_{_side}"
