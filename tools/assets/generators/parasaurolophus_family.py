"""Parasaurolophus "Coroa Ancestral" mount: rig, forms, clips and saddle fit (importable without Blender).

A crested hadrosaur ridden on four legs. Three Evolution forms are separate exports
at in-game size: young (raptor size class), adult and alpha. The rig and clip set
are the shared ornithischian mount contract (`herbivore_mount_family`).
"""

from generators import herbivore_mount_family as shared

FAMILY = "parasaurolophus_crested_v1"
RIG = FAMILY
TEMPLATE = FAMILY
SADDLE_TEMPLATE = "equipment_parasaurolophus_saddle_v1"
PARENTS = shared.PARENTS
CLIPS = shared.CLIPS
LOOPS = shared.LOOPS

# 14 cm per authority tick at 20 Hz; the walk is a 46 % stroll.
WALK_SPEED_MM_PER_S = 1300
RUN_SPEED_MM_PER_S = 2800
LOCOMOTION = shared.speeds(14, WALK_SPEED_MM_PER_S)

# Contact frames at 30 Hz: the crest-and-beak sweep and the low shove.
CONTACT = {"Attack": 10, "AttackLow": 11}

# Asset id -> Evolution form; world keys are bound in each recipe.
FORMS = {"parasaurolophus_young": 0, "parasaurolophus_adult": 1, "parasaurolophus_alpha": 2}
# Snout-to-tail length in meters per form (min, max, recipe value).
LENGTHS = ((3.7, 4.5, 4.1), (4.2, 5.2, 4.7), (4.7, 5.9, 5.3))
# The saddle sits this far along `spine_01`, from the hip toward the chest.
SEAT_ALONG = 0.80

# Rest cross-section of each form's back at `socket_saddle` for the recipe length: the
# widest half-width, its depth under the back top (the upper half-ellipse), the belly
# closure below it, the girth station, and the stirrup and seat fit for a human rider.
# Measured on the form's masses and checked on the built LOD0 with measure_flank.py.
SADDLE = (
    {"half_width": 0.242, "upper": 0.47, "lower": 0.30, "girth_y": -0.08,
     "stirrup_x": 0.47, "tread_z": -0.62, "seat_lift": 0.025},
    {"half_width": 0.29, "upper": 0.52, "lower": 0.39, "girth_y": -0.08,
     "stirrup_x": 0.49, "tread_z": -0.60, "seat_lift": 0.030},
    {"half_width": 0.354, "upper": 0.62, "lower": 0.45, "girth_y": -0.08,
     "stirrup_x": 0.52, "tread_z": -0.58, "seat_lift": 0.035},
)

# Display sRGB defaults: green back, ochre flanks, cream belly, brown bands.
PALETTE = {
    "dorsal": (0.27, 0.33, 0.20),
    "flank": (0.55, 0.46, 0.26),
    "belly": (0.84, 0.78, 0.60),
    "pattern": (0.26, 0.19, 0.12),
    "accent": (0.70, 0.52, 0.22),
    "eye": (0.80, 0.56, 0.18),
    "keratin": (0.20, 0.17, 0.13),
    "keratin_tip": (0.46, 0.40, 0.31),
}
SADDLE_LEATHER = {
    "leather": (0.36, 0.23, 0.13),
    "strap": (0.22, 0.14, 0.08),
    "blanket": (0.74, 0.66, 0.44),
    "pattern": (0.40, 0.46, 0.22),
    "pattern_dark": (0.13, 0.11, 0.08),
    "bone": (0.82, 0.76, 0.62),
}

TEMPLATES = {
    TEMPLATE: shared.creature_template(FAMILY, LENGTHS, PALETTE, LOCOMOTION),
    SADDLE_TEMPLATE: shared.saddle_template(FAMILY, SADDLE_LEATHER),
}
