"""Template declarations for `generators/ambient_fauna` (pure Python, imported outside Blender).

ENV11-ENV12 ambient wildlife: registry type `creature`, no gameplay binding
(`definitions: []`), light rigs within the creature budget. Animation state
names follow the ENV contract; clips are in place (the client moves the root).
"""

BIRD_CLIPS = {"idle": "Idle", "perch": "Perch", "look_around": "LookAround", "takeoff": "Takeoff",
              "fly_flap": "FlyFlap", "fly_glide": "FlyGlide", "land": "Land", "hop": "Hop"}
BIRD_LOOPS = ("Idle", "Perch", "LookAround", "FlyFlap", "FlyGlide", "Hop")
GROUND_CLIPS = {"idle": "Idle", "walk": "Walk", "run": "Run", "look": "Look", "sniff": "Sniff", "hop": "Hop"}
GROUND_LOOPS = ("Idle", "Walk", "Run", "Look", "Sniff", "Hop")
INSECT_CLIPS = {"idle": "Idle", "fly": "Fly"}
INSECT_LOOPS = ("Idle", "Fly")


def bird_parents(extra=()):
    """The light bird rig: 29 joints plus species extras (ribbon rectrices or tail fan)."""
    parents = {
        "root": None,
        "pelvis": "root",
        "spine_01": "pelvis",
        "spine_02": "spine_01",
        "neck_01": "spine_02",
        "neck_02": "neck_01",
        "head": "neck_02",
        "tail_01": "pelvis",
        "tail_02": "tail_01",
    }
    for side in ("l", "r"):
        parents.update({
            f"upperarm_{side}": "spine_02",
            f"forearm_{side}": f"upperarm_{side}",
            f"hand_{side}": f"forearm_{side}",
            f"fan_{side}": f"hand_{side}",
            f"secondaries_{side}": f"forearm_{side}",
            f"thigh_{side}": "pelvis",
            f"shin_{side}": f"thigh_{side}",
            f"tarsus_{side}": f"shin_{side}",
            f"toes_{side}": f"tarsus_{side}",
            f"hallux_{side}": f"tarsus_{side}",
        })
    for name, parent in extra:
        parents[name] = parent
    return parents


CONFUCIUSORNIS_PARENTS = bird_parents((
    ("streamer_l_01", "tail_02"), ("streamer_l_02", "streamer_l_01"),
    ("streamer_r_01", "tail_02"), ("streamer_r_02", "streamer_r_01"),
))
ICHTHYORNIS_PARENTS = bird_parents((("rectrices_l", "tail_02"), ("rectrices_r", "tail_02")))
EOENANTIORNIS_PARENTS = bird_parents()


def tetrapod_parents(neck=True, tail=0, tarsus=False):
    """Small ground fauna: pelvis, two trunk joints, (neck,) head, a tail chain and four limbs."""
    parents = {"root": None, "pelvis": "root", "spine_01": "pelvis", "spine_02": "spine_01"}
    if neck:
        parents["neck"] = "spine_02"
    parents["head"] = "neck" if neck else "spine_02"
    previous = "pelvis"
    for index in range(tail):
        name = f"tail_{index + 1:02d}"
        parents[name] = previous
        previous = name
    for side in ("l", "r"):
        parents.update({f"upperarm_{side}": "spine_02", f"forearm_{side}": f"upperarm_{side}",
                        f"hand_{side}": f"forearm_{side}", f"thigh_{side}": "pelvis", f"shin_{side}": f"thigh_{side}"})
        if tarsus:
            parents[f"tarsus_{side}"] = f"shin_{side}"
        parents[f"foot_{side}"] = f"tarsus_{side}" if tarsus else f"shin_{side}"
    return parents


EOMAIA_PARENTS = tetrapod_parents(neck=True, tail=4)
YABEINOSAURUS_PARENTS = tetrapod_parents(neck=True, tail=6)
CALLOBATRACHUS_PARENTS = tetrapod_parents(neck=False, tail=0, tarsus=True)
# Dragonfly: one joint per wing (fore and hind beat with a phase offset), three abdomen joints and one
# joint per leg pair (gripping when perched, folded under the thorax in flight).
SINAESCHNIDIA_PARENTS = {
    "root": None, "thorax": "root", "head": "thorax",
    "abdomen_01": "thorax", "abdomen_02": "abdomen_01", "abdomen_03": "abdomen_02",
    "wing_fore_l": "thorax", "wing_fore_r": "thorax", "wing_hind_l": "thorax", "wing_hind_r": "thorax",
    "legs_1": "thorax", "legs_2": "thorax", "legs_3": "thorax",
}


def _template(rig, parents, clips, loops, anatomy, locomotion=None):
    entry = {
        "type": "creature",
        "rig": rig,
        "sections": {"anatomy": anatomy},
        "bones": list(parents),
        "animations": dict(clips),
        "loops": list(loops),
        "sockets": {},
        "markers": {},
        "aabb": None,
    }
    if locomotion:
        entry["locomotion_mm_per_s"] = dict(locomotion)
    return entry


# Hop speeds: one in-place hop per loop; the client advances the root by the hop distance per cycle.
BIRD_HOP_MM_PER_S = {"confuciusornis": 300, "ichthyornis": 260, "eoenantiornis": 240}

# Ground speeds per state (walk and run stride-matched, hop = one hop per loop at this mean speed).
GROUND_MM_PER_S = {
    "eomaia": {"walk": 100, "run": 550, "hop": 250},
    "yabeinosaurus": {"walk": 70, "run": 500, "hop": 250},
    "callobatrachus": {"walk": 30, "run": 450, "hop": 300},
}

TEMPLATES = {
    "fauna_confuciusornis_v1": _template(
        "fauna_confuciusornis_v1", CONFUCIUSORNIS_PARENTS, BIRD_CLIPS, BIRD_LOOPS,
        {"wingspan_m": (0.60, 0.75, 0.70)}, {"hop": BIRD_HOP_MM_PER_S["confuciusornis"]}),
    "fauna_ichthyornis_v1": _template(
        "fauna_ichthyornis_v1", ICHTHYORNIS_PARENTS, BIRD_CLIPS, BIRD_LOOPS,
        {"wingspan_m": (0.50, 0.65, 0.60)}, {"hop": BIRD_HOP_MM_PER_S["ichthyornis"]}),
    "fauna_eoenantiornis_v1": _template(
        "fauna_eoenantiornis_v1", EOENANTIORNIS_PARENTS, BIRD_CLIPS, BIRD_LOOPS,
        {"wingspan_m": (0.24, 0.32, 0.28)}, {"hop": BIRD_HOP_MM_PER_S["eoenantiornis"]}),
    "fauna_eomaia_v1": _template(
        "fauna_eomaia_v1", EOMAIA_PARENTS, GROUND_CLIPS, GROUND_LOOPS,
        {"length_m": (0.16, 0.22, 0.20)}, GROUND_MM_PER_S["eomaia"]),
    "fauna_yabeinosaurus_v1": _template(
        "fauna_yabeinosaurus_v1", YABEINOSAURUS_PARENTS, GROUND_CLIPS, GROUND_LOOPS,
        {"length_m": (0.24, 0.35, 0.30)}, GROUND_MM_PER_S["yabeinosaurus"]),
    "fauna_callobatrachus_v1": _template(
        "fauna_callobatrachus_v1", CALLOBATRACHUS_PARENTS, GROUND_CLIPS, GROUND_LOOPS,
        {"length_m": (0.08, 0.10, 0.095)}, GROUND_MM_PER_S["callobatrachus"]),
    "fauna_sinaeschnidia_v1": _template(
        "fauna_sinaeschnidia_v1", SINAESCHNIDIA_PARENTS, INSECT_CLIPS, INSECT_LOOPS,
        {"wingspan_m": (0.10, 0.13, 0.12)}),
}
