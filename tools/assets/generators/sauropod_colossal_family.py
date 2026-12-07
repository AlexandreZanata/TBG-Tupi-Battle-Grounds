"""Colossal sauropod skeleton, template parameters and animation contract (TITAN01 + Playable Mount).

Defines the 40-joint `sauropod_colossal_v1` deform rig (ART-005 <= 40 bones),
all 18 procedural/keyframed animations for the 30.0 m wild boss `ancestral_brontosaurus`,
AND the derived playable mount contract `brontosaurus_mount_v1` (12.60 m majestic
playable sauropod mount with `Attack`/`AttackLow` combat clips, saddle/rider sockets,
and fitted American Old West frontier saddle).
"""

FAMILY = "sauropod_colossal_v1"
TEMPLATE = "sauropod_colossal_v1"

# Playable Brontosaurus mount family sharing the exact 40-bone skeleton & Creature Realism pipeline.
MOUNT_FAMILY = "brontosaurus_mount_v1"
MOUNT_TEMPLATE = "brontosaurus_mount_v1"
MOUNT_LENGTH_M = 12.60

# 40 deform-only joints strictly within the 40-bone ART-010 budget.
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

MOUNT_CLIPS = {
    **CLIPS,
    "attack": "Attack",
    "attack_low": "AttackLow",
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
MOUNT_SOCKETS = {"saddle": "spine_02", "rider": "spine_02"}

# Slow, Earth-shaking locomotion speeds matching a ~30 m adult sauropod.
WALK_SPEED_MM_PER_S = 1400
FAST_WALK_SPEED_MM_PER_S = 2600

# Playable 12.60 m sauropod mount stride speeds (foot-locked to leg scale).
MOUNT_WALK_SPEED_MM_PER_S = 1450
MOUNT_FAST_WALK_SPEED_MM_PER_S = 2700

# Measured saddle barrel geometry at spine_02 withers (y ~ -0.69 m) for 12.60 m Brontosaurus mount (metres).
SADDLE_BARREL_HALF_WIDTH_M = 0.715
SADDLE_BARREL_UPPER_M = 0.560
SADDLE_BARREL_LOWER_M = 0.635
SADDLE_GIRTH_Y = -0.095

# Authored hit/stomp contact frame indices at 30 Hz for VFX/SFX/server timing alignment.
STOMP_CONTACT_FRAME = 17
HEAVY_STOMP_CONTACT_FRAME = 26
TAIL_SWEEP_CONTACT_FRAME = 16
