"""Prehistoric Wildlife UV regions for the shared region-seamed unwrap (ART-009).

Seams follow the anatomy as for the SR theropods (`theropod_sr.uv`), extended
to quadruped forelimbs (`upperarm/forearm/hand/finger`).
"""

from mathutils import Vector

from generators.sculpt import unwrap as unwrapping

REGIONS = {
    "head": "head", "jaw": "head",
    "neck_01": "neck", "neck_02": "neck",
    "spine_01": "torso", "spine_02": "torso", "pelvis": "torso",
    "tail_01": "tail_root", "tail_02": "tail_root", "tail_03": "tail_root",
    "tail_04": "tail_tip", "tail_05": "tail_tip", "tail_06": "tail_tip",
}
BILATERAL = {"head", "neck", "torso", "tail_root", "tail_tip"}
LIMB_PREFIXES = (("thigh", "thigh"), ("shin", "shin"), ("foot", "foot"), ("toe", "foot"),
                 ("upperarm", "arm"), ("arm", "arm"), ("forearm", "arm"), ("hand", "hand"), ("finger", "hand"))


def _region(influences):
    bone = max(influences, key=lambda item: item[1])[0]
    if bone in REGIONS:
        return REGIONS[bone]
    side = bone[-1]
    for prefix, name in LIMB_PREFIXES:
        if bone.startswith(prefix + "_"):
            return f"{name}_{side}"
    return "torso"


def _sail_region(landmarks):
    origin = Vector(landmarks["skull_base"])
    forward = (Vector(landmarks["snout"]) - origin).normalized()
    up = forward.cross(Vector((1, 0, 0))).normalized()
    crest_starts = landmarks["head_depth"] * 0.43

    def region(center, _normal, label):
        if label == "head" and (center - origin).dot(up) > crest_starts:
            return "crest"
        return label

    return region


def unwrap(obj, skin, rigid, bones, plan, sail_landmarks=None):
    """Seam, unwrap and pack `obj`; `rigid` holds vertex indices that get automatic islands."""
    upper = "arm" if plan == "biped" else "upperarm"
    limb_bone = {"thigh": "thigh", "shin": "shin", "foot": "foot", "arm": upper, "hand": "hand"}
    bilateral = BILATERAL
    classify_face = None
    if sail_landmarks is not None:
        bilateral = BILATERAL | {"crest"}
        classify_face = _sail_region(sail_landmarks)
    unwrapping.unwrap(obj, skin, rigid, bones, _region, bilateral, limb_bone, classify_face)
