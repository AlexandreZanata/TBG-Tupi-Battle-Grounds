"""Colossal sauropod skeleton, template parameters and animation contract (TITAN01).

Defines the 40-joint `sauropod_colossal_v1` deform rig (ART-005 <= 40 bones),
all 18 procedural/keyframed animations, loop set and walking speeds for
`Brontosaurus excelsus` (`ancestral_brontosaurus` and its variants).
"""

FAMILY = "sauropod_colossal_v1"
TEMPLATE = "sauropod_colossal_v1"

# 40 deform-only joints strictly within the 40-bone ART-010 budget.
# Joint names preserve AnimalChain conventions (`spine_*`, `neck_*`, `head`,
# `jaw`, `tail_01..08`, `forearm_*/hand_*/finger_*`, `shin_*/foot_*/toe_*`).
PARENTS = {
    "root": None,
    "pelvis": "root",
    "spine_01": "pelvis",
    "spine_02": "spine_01",
    "spine_03": "spine_02",
    "neck_01": "spine_03",
    "neck_02": "neck_01",
    "neck_03": "neck_02",
    "neck_04": "neck_03",
    "neck_05": "neck_04",
    "neck_06": "neck_05",
    "head": "neck_06",
    "jaw": "head",
    "eye_l": "head",
    "eye_r": "head",
    "lids": "head",
    "tail_01": "pelvis",
    "tail_02": "tail_01",
    "tail_03": "tail_02",
    "tail_04": "tail_03",
    "tail_05": "tail_04",
    "tail_06": "tail_05",
    "tail_07": "tail_06",
    "tail_08": "tail_07",
    "arm_l": "spine_03",
    "forearm_l": "arm_l",
    "hand_l": "forearm_l",
    "finger_l": "hand_l",
    "arm_r": "spine_03",
    "forearm_r": "arm_r",
    "hand_r": "forearm_r",
    "finger_r": "hand_r",
    "thigh_l": "pelvis",
    "shin_l": "thigh_l",
    "foot_l": "shin_l",
    "toe_l": "foot_l",
    "thigh_r": "pelvis",
    "shin_r": "thigh_r",
    "foot_r": "shin_r",
    "toe_r": "foot_r",
}

CLIPS = {
    "idle": "Idle",
    "breathe": "Breathe",
    "walk": "Walk",
    "fast_walk": "FastWalk",
    "turn_left": "TurnLeft",
    "turn_right": "TurnRight",
    "graze": "Graze",
    "look_around": "LookAround",
    "drink": "Drink",
    "neck_stretch": "NeckStretch",
    "tail_adjust": "TailAdjust",
    "alert": "Alert",
    "call": "Call",
    "stomp": "Stomp",
    "tail_sweep": "TailSweep",
    "heavy_stomp": "HeavyStomp",
    "hit": "Hit",
    "death": "Death",
}

LOOPS = [
    "Idle",
    "Breathe",
    "Walk",
    "FastWalk",
    "TurnLeft",
    "TurnRight",
    "Graze",
    "LookAround",
    "Drink",
    "NeckStretch",
    "TailAdjust",
    "Alert",
]

SOCKETS = {}

# Slow, Earth-shaking locomotion speeds matching a ~30 m adult sauropod.
WALK_SPEED_MM_PER_S = 1400
FAST_WALK_SPEED_MM_PER_S = 2600

# Authored hit/stomp contact frame indices at 30 Hz for VFX/SFX/server timing alignment.
STOMP_CONTACT_FRAME = 17
HEAVY_STOMP_CONTACT_FRAME = 26
TAIL_SWEEP_CONTACT_FRAME = 16
