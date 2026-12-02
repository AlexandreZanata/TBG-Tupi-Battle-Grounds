"""The Brazilian river spinosaurid (Irritator challengeri) Game Rig and clip contract."""

from generators.theropod_family import (
    ATTACK_LOW_CONTACT_FRAME,
    ATTACK_LOW_FRAMES,
    CLIP_FRAMES,
    PARENTS,
    UPPER_BODY,
)

FAMILY = "irritator_spinosaur_v1"
RIG = FAMILY
TEMPLATE = "irritator_spinosaur_v1"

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

# Agile semi-aquatic river hunter: brisk stalk walk and darting ambush sprint.
WALK_SPEED_MM_PER_S = 1500
RUN_SPEED_MM_PER_S = 3400

BITE_SLASH_CONTACT_FRAME = 8
WINDUP_FRAMES = 24

__all__ = [
    "ATTACK_LOW_CONTACT_FRAME",
    "ATTACK_LOW_FRAMES",
    "BITE_SLASH_CONTACT_FRAME",
    "CLIP_FRAMES",
    "CLIPS",
    "FAMILY",
    "LOOPS",
    "PARENTS",
    "RIG",
    "RUN_SPEED_MM_PER_S",
    "TEMPLATE",
    "UPPER_BODY",
    "WALK_SPEED_MM_PER_S",
    "WINDUP_FRAMES",
]
