"""The `humanoid_v2` Game Rig, clip set and sockets, importable without Blender (AF06, ART-004).

`humanoid_v2` replaces v1's merged `fingers` and `thumb` joints with three joints per digit so every
knuckle of a grip closes on its own (ART-004 0.2.0, ART-015). Body joints, sockets and clips are v1's.
"""

from generators import humanoid_digits as digits

RIG = "humanoid_v2"
TEMPLATE = "humanoid_base_v1"

# On-foot clips in ground space; mounted clips in seat space (ART-007-I07):
# the rider's rest-pose `socket_seat` sits on the mount's `socket_rider`.
# ADR-0028 adds Aim, Shoot and Reload clips for both on-foot and mounted play.
CLIPS = {
    "idle": "Idle", "walk": "Walk", "run": "Run", "hit": "Hit", "death": "Death",
    "mount": "Mount", "dismount": "Dismount",
    "ride_idle": "RideIdle", "ride_walk": "RideWalk", "ride_run": "RideRun",
    "aim": "Aim", "shoot": "Shoot", "reload": "Reload",
    "ride_aim": "RideAim", "ride_shoot": "RideShoot", "ride_reload": "RideReload",
}
LOOPS = ("Idle", "Walk", "Run", "RideIdle", "RideWalk", "RideRun", "Aim", "RideAim")
WALK_SPEED_MM_PER_S = 1400
RUN_SPEED_MM_PER_S = 3600
SOCKETS = {"seat": "pelvis", "weapon_right": "hand_r", "weapon_left": "hand_l", "head": "head",
           "back": "spine_03", "hip": "pelvis", "saddle": "pelvis", "grip_left": "hand_l", "grip_right": "hand_r",
           "palm_l": "hand_l", "palm_r": "hand_r"}

PARENTS = {
    "root": None,
    "pelvis": "root",
    "spine_01": "pelvis",
    "spine_02": "spine_01",
    "spine_03": "spine_02",
    "neck": "spine_03",
    "head": "neck",
}
for _side in ("l", "r"):
    PARENTS.update({
        f"clavicle_{_side}": "spine_03",
        f"upperarm_{_side}": f"clavicle_{_side}",
        f"forearm_{_side}": f"upperarm_{_side}",
        f"hand_{_side}": f"forearm_{_side}",
        f"thigh_{_side}": "pelvis",
        f"shin_{_side}": f"thigh_{_side}",
        f"foot_{_side}": f"shin_{_side}",
        f"toe_{_side}": f"foot_{_side}",
    })
    PARENTS.update(digits.parents(_side))
