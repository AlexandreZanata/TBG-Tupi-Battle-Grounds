"""The heavy South American abelisaurid (Carnotaurus sastrei) mount rig and clip contract."""

from generators.theropod_family import (
    ATTACK_LOW_CONTACT_FRAME,
    ATTACK_LOW_FRAMES,
    BITE_CONTACT_FRAME,
    CLIP_FRAMES,
    PARENTS,
    SR_CLIPS,
    SR_LOOPS,
    UPPER_BODY,
)

FAMILY = "carnotaurus_heavy_v1"
TEMPLATE = "carnotaurus_heavy_v1"

# Heavy bruiser speeds: slightly steadier than the light raptor (1400/3000 mm/s),
# trading peak top speed for bulk, ramming impact, and durability.
WALK_SPEED_MM_PER_S = 1300
RUN_SPEED_MM_PER_S = 2750

# Measured rest cross-section at the saddle & girth stations (height_m = 2.25 m):
# Clears the deep muscular ribcage cleanly with zero girth clipping while
# keeping the human rider's thighs & boots centered on the stirrups.
SADDLE_BARREL_HALF_WIDTH_M = 0.285
SADDLE_BARREL_UPPER_M = 0.46
SADDLE_BARREL_LOWER_M = 0.24
SADDLE_GIRTH_Y = -0.15

CLIPS = dict(SR_CLIPS)
LOOPS = tuple(SR_LOOPS)

__all__ = [
    "ATTACK_LOW_CONTACT_FRAME",
    "ATTACK_LOW_FRAMES",
    "BITE_CONTACT_FRAME",
    "CLIP_FRAMES",
    "CLIPS",
    "FAMILY",
    "LOOPS",
    "PARENTS",
    "RUN_SPEED_MM_PER_S",
    "SADDLE_BARREL_HALF_WIDTH_M",
    "SADDLE_BARREL_LOWER_M",
    "SADDLE_BARREL_UPPER_M",
    "TEMPLATE",
    "UPPER_BODY",
    "WALK_SPEED_MM_PER_S",
]
