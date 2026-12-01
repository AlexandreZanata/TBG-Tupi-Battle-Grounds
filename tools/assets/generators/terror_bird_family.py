"""The South American Terror Bird (Phorusrhacos / Kelenken) agile forest predator rig and clip contract."""

FAMILY = "terror_bird_v1"
TEMPLATE = "terror_bird_v1"

# Agile cursorial hunter: faster than the raptor mount to pressure ranged kiting & Bruiser defense.
WALK_SPEED_MM_PER_S = 1600
RUN_SPEED_MM_PER_S = 3800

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
LOOPS = ("Idle", "Walk", "Run")

CLIP_FRAMES = {
    "Idle": 66,
    "Windup": 18,
    "Attack": 22,
    "AttackLow": 20,
    "Hit": 11,
    "Death": 36,
}
STRIKE_CONTACT_FRAME = 7
ATTACK_LOW_CONTACT_FRAME = 8

UPPER_BODY = (
    "spine_01",
    "spine_02",
    "neck_01",
    "neck_02",
    "head",
    "jaw",
    "wing_l",
    "forewing_l",
    "wing_r",
    "forewing_r",
)

PARENTS = {
    "root": None,
    "pelvis": "root",
    "spine_01": "pelvis",
    "spine_02": "spine_01",
    "neck_01": "spine_02",
    "neck_02": "neck_01",
    "head": "neck_02",
    "jaw": "head",
    "tail_01": "pelvis",
    "tail_02": "tail_01",
    "tail_03": "tail_02",
}
for _side in ("l", "r"):
    PARENTS.update(
        {
            f"wing_{_side}": "spine_02",
            f"forewing_{_side}": f"wing_{_side}",
            f"thigh_{_side}": "pelvis",
            f"shin_{_side}": f"thigh_{_side}",
            f"foot_{_side}": f"shin_{_side}",
            f"toe_{_side}": f"foot_{_side}",
        }
    )
