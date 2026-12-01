"""Terror Bird UV regions for region-seamed unwrap."""

from generators.sculpt import unwrap as unwrapping

REGIONS = {
    "head": "head",
    "jaw": "head",
    "neck_01": "neck",
    "neck_02": "neck",
    "spine_01": "torso",
    "spine_02": "torso",
    "pelvis": "torso",
    "tail_01": "tail",
    "tail_02": "tail",
    "tail_03": "tail",
}
BILATERAL = {"head", "neck", "torso", "tail"}
LIMB_BONE = {"thigh": "thigh", "shin": "shin", "foot": "foot", "wing": "wing"}


def _region(influences):
    bone = max(influences, key=lambda item: item[1])[0]
    if bone in REGIONS:
        return REGIONS[bone]
    side = bone[-1]
    for prefix, name in (
        ("thigh", "thigh"),
        ("shin", "shin"),
        ("foot", "foot"),
        ("toe", "foot"),
        ("wing", "wing"),
        ("forewing", "wing"),
    ):
        if bone.startswith(prefix + "_"):
            return f"{name}_{side}"
    return "torso"


def unwrap(obj, skin, keratin, bones):
    unwrapping.unwrap(obj, skin, keratin, bones, _region, BILATERAL, LIMB_BONE)
