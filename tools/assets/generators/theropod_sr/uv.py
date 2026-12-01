"""Theropod UV regions for the shared region-seamed unwrap (ART-009).

Seams follow the anatomy: region borders from the skin's dominant joint, the
dorsal and ventral midline of the trunk, and one medial cut down each limb
(`generators.sculpt.unwrap`). Keratin shells get small automatic islands.
"""

from generators.sculpt import unwrap as unwrapping

REGIONS = {
    "head": "head", "jaw": "head",
    "neck_01": "neck", "neck_02": "neck",
    "spine_01": "torso", "spine_02": "torso", "pelvis": "torso",
    "tail_01": "tail_root", "tail_02": "tail_root", "tail_03": "tail_root",
    "tail_04": "tail_tip", "tail_05": "tail_tip", "tail_06": "tail_tip",
}
BILATERAL = {"head", "neck", "torso", "tail_root", "tail_tip"}
LIMB_BONE = {"thigh": "thigh", "shin": "shin", "foot": "foot", "arm": "arm", "hand": "forearm"}


def _region(influences):
    bone = max(influences, key=lambda item: item[1])[0]
    if bone in REGIONS:
        return REGIONS[bone]
    side = bone[-1]
    for prefix, name in (("thigh", "thigh"), ("shin", "shin"), ("foot", "foot"), ("toe", "foot"),
                         ("arm", "arm"), ("forearm", "arm"), ("hand", "hand")):
        if bone.startswith(prefix + "_"):
            return f"{name}_{side}"
    return "torso"


def unwrap(obj, skin, keratin, bones):
    """Seam, unwrap and pack `obj`; `keratin` holds the rigid shell vertex indices."""
    unwrapping.unwrap(obj, skin, keratin, bones, _region, BILATERAL, LIMB_BONE)
