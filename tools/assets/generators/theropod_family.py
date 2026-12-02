"""The shared light theropod Game Rig and first published clip set."""

FAMILY = "theropod_light_v1"
PILOT_TEMPLATE = "theropod_light_pilot_v1"
# Stylized Realism sculpt-and-bake template; same joints, clips and timing (docs/sr/PIPELINE.md).
SR_TEMPLATE = "theropod_light_pilot_v2"
REALISM_TEMPLATE = "theropod_creature_realism_v1"
CLIPS = {"idle": "Idle", "walk": "Walk", "attack": "Attack"}
LOOPS = ("Idle", "Walk")
WALK_SPEED_MM_PER_S = 1400
CLIP_FRAMES = {"Idle": 72, "Walk": 30, "Attack": 24}
BITE_CONTACT_FRAME = 7

# Stylized Realism clip set (SR12): the v1 clips plus a run and two reactions.
# Walk and Run cycle lengths come from the skeleton (generators/gait.py).
SR_CLIPS = {**CLIPS, "run": "Run", "hit": "Hit", "death": "Death"}
# SR13: a low bite for small prey; both bites key only the upper body
# (spine, neck, head, jaw, arms) so a client can layer them over Walk or Run.
SR_CLIPS["attack_low"] = "AttackLow"
ATTACK_LOW_FRAMES = 21
ATTACK_LOW_CONTACT_FRAME = 9
UPPER_BODY = ("spine_01", "spine_02", "neck_01", "neck_02", "head", "jaw",
              "arm_l", "forearm_l", "hand_l", "arm_r", "forearm_r", "hand_r")
SR_LOOPS = LOOPS + ("Run",)
RUN_SPEED_MM_PER_S = 3000

PARENTS = {
    "root": None,
    "pelvis": "root",
    "spine_01": "pelvis",
    "spine_02": "spine_01",
    "neck_01": "spine_02",
    "neck_02": "neck_01",
    "head": "neck_02",
    "jaw": "head",
}
for side in ("l", "r"):
    PARENTS.update({
        f"arm_{side}": "spine_02",
        f"forearm_{side}": f"arm_{side}",
        f"hand_{side}": f"forearm_{side}",
        f"thigh_{side}": "pelvis",
        f"shin_{side}": f"thigh_{side}",
        f"foot_{side}": f"shin_{side}",
        f"toe_{side}": f"foot_{side}",
    })
for index in range(1, 7):
    PARENTS[f"tail_{index:02}"] = "pelvis" if index == 1 else f"tail_{index - 1:02}"
