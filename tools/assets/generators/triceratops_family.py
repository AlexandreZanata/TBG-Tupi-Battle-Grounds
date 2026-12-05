"""Triceratops "Guardiao da Fronteira" mount: rig, forms, clips and saddle fit (importable without Blender).

A horned, frilled ceratopsian ridden on four legs. Three Evolution forms are
separate exports at in-game size: young (carnotaurus size class), adult and alpha.
The rig and clip set are the shared ornithischian mount contract
(`herbivore_mount_family`).
"""

from generators import herbivore_mount_family as shared

FAMILY = "triceratops_frill_v1"
RIG = FAMILY
TEMPLATE = FAMILY
SADDLE_TEMPLATE = "equipment_triceratops_saddle_v1"
PARENTS = shared.PARENTS
CLIPS = shared.CLIPS
LOOPS = shared.LOOPS

# 13 cm per authority tick at 20 Hz; the walk is a 48 % stroll.
WALK_SPEED_MM_PER_S = 1250
RUN_SPEED_MM_PER_S = 2600
LOCOMOTION = shared.speeds(13, WALK_SPEED_MM_PER_S)

# Contact frames at 30 Hz: the brow-horn thrust and the low horn hook.
CONTACT = {"Attack": 12, "AttackLow": 13}

FORMS = {"triceratops_young": 0, "triceratops_adult": 1, "triceratops_alpha": 2}
LENGTHS = ((3.6, 4.4, 4.0), (4.0, 5.0, 4.5), (4.5, 5.6, 5.0))
SEAT_ALONG = 1.0

SADDLE = (
    {"half_width": 0.40, "upper": 0.45, "lower": 0.44, "girth_y": -0.08,
     "stirrup_x": 0.52, "tread_z": -0.56, "seat_lift": 0.040},
    {"half_width": 0.48, "upper": 0.52, "lower": 0.58, "girth_y": -0.08,
     "stirrup_x": 0.59, "tread_z": -0.54, "seat_lift": 0.045},
    {"half_width": 0.56, "upper": 0.62, "lower": 0.62, "girth_y": -0.08,
     "stirrup_x": 0.65, "tread_z": -0.52, "seat_lift": 0.050},
)

# Display sRGB defaults: umber back, olive flanks, sand belly, clay markings.
PALETTE = {
    "dorsal": (0.33, 0.25, 0.17),
    "flank": (0.45, 0.42, 0.28),
    "belly": (0.80, 0.72, 0.55),
    "pattern": (0.20, 0.14, 0.10),
    "accent": (0.66, 0.38, 0.22),
    "eye": (0.74, 0.50, 0.16),
    "keratin": (0.30, 0.24, 0.17),
    "keratin_tip": (0.84, 0.78, 0.64),
}
SADDLE_LEATHER = {
    "leather": (0.30, 0.19, 0.11),
    "strap": (0.18, 0.12, 0.07),
    "blanket": (0.70, 0.56, 0.38),
    "pattern": (0.62, 0.30, 0.16),
    "pattern_dark": (0.12, 0.10, 0.08),
    "bone": (0.84, 0.78, 0.64),
}

TEMPLATES = {
    TEMPLATE: shared.creature_template(FAMILY, LENGTHS, PALETTE, LOCOMOTION),
    SADDLE_TEMPLATE: shared.saddle_template(FAMILY, SADDLE_LEATHER),
}
