"""Colossal theropod skeleton, template parameters and animation contract (TITAN01 + Playable Mount).

Defines the 34-joint `theropod_colossal_v1` deform rig (ART-005 <= 40 bones),
all 20 apex predator animations for the 13.13 m wild boss `tyrannosaurus_rex`,
AND the derived playable mount contract `tyrannosaurus_mount_v1` (7.40 m heroic
apex mount with `Attack`/`AttackLow` combat clips and fitted Old West saddle).
"""

FAMILY = "theropod_colossal_v1"
TEMPLATE = "theropod_colossal_v1"

# Playable Tyrannosaurus Rex mount family sharing the exact 34-bone skeleton & Creature Realism pipeline.
MOUNT_FAMILY = "tyrannosaurus_mount_v1"
MOUNT_TEMPLATE = "tyrannosaurus_mount_v1"
MOUNT_LENGTH_M = 7.40

# 34 deform-only joints strictly within the 40-bone ART-010 budget.
# Includes individual binocular eyes and structural compatibility sockets on spine_01.
PARENTS = {
    "root": None,
    "pelvis": "root",
    "spine_01": "pelvis",
    "spine_02": "spine_01",
    "spine_03": "spine_02",
    "neck_01": "spine_03",
    "neck_02": "neck_01",
    "neck_03": "neck_02",
    "head": "neck_03",
    "jaw": "head",
    "eye_l": "head",
    "eye_r": "head",
    "lid_l": "head",
    "lid_r": "head",
    "tail_01": "pelvis",
    "tail_02": "tail_01",
    "tail_03": "tail_02",
    "tail_04": "tail_03",
    "tail_05": "tail_04",
    "tail_06": "tail_05",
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
    "run": "Run",
    "start": "Start",
    "stop": "Stop",
    "turn_left": "TurnLeft",
    "turn_right": "TurnRight",
    "sniff_ground": "SniffGround",
    "look_around": "LookAround",
    "head_shake": "HeadShake",
    "roar": "Roar",
    "alert": "Alert",
    "bite": "Bite",
    "heavy_bite": "HeavyBite",
    "charge": "Charge",
    "tail_sweep": "TailSweep",
    "feed": "Feed",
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
    "Run",
    "TurnLeft",
    "TurnRight",
    "SniffGround",
    "LookAround",
    "HeadShake",
    "Alert",
    "Charge",
    "Feed",
]

# Mount socket compatibility on spine_01 (used by tyrannosaurus_mount & fitted Western saddle).
SOCKETS = {"saddle": "spine_01", "rider": "spine_01"}

WALK_SPEED_MM_PER_S = 1800
RUN_SPEED_MM_PER_S = 4600
CHARGE_SPEED_MM_PER_S = 5600

# Playable 7.40 m apex mount stride speeds (foot-locked to leg scale).
MOUNT_WALK_SPEED_MM_PER_S = 1550
MOUNT_RUN_SPEED_MM_PER_S = 3950
MOUNT_CHARGE_SPEED_MM_PER_S = 4800

# Measured saddle barrel geometry at spine_01 for the 7.40 m Tyrannosaurus mount (metres).
SADDLE_BARREL_HALF_WIDTH_M = 0.455
SADDLE_BARREL_UPPER_M = 0.440
SADDLE_BARREL_LOWER_M = 0.560
SADDLE_GIRTH_Y = -0.105

BITE_CONTACT_FRAME = 10
HEAVY_BITE_CONTACT_FRAME = 18
TAIL_SWEEP_CONTACT_FRAME = 14
ROAR_PEAK_FRAME = 15
