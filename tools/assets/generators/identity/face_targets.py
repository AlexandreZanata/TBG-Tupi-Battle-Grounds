"""Face shape targets of the canonical (ART-016): the survivor's closed-form fit and CC0 MakeHuman targets.

Every face target is the difference of two fits of the same runtime head (`head_model.HeadModel`):
the varied fit either changes one closed-form fit parameter (`face_width`, `jaw_width`, the forward
projection `nose_length`, `age`), adds source-space movements of CC0 MakeHuman face targets (MPFB
2.0.17, carried onto the runtime head by `prepare_makehuman.py`), or adds the head's own facial action
units. Deltas fade out toward the neck rim (source height 5.80 dm), where the head patch meets the
body, so no face target opens the neck seam.
"""

import numpy as np

# name -> sign -> (fit parameters, MakeHuman face targets, facial action units), weights per unit.
FACE = {
    "width": {"+": ({"face_width": 1.075}, {}, {}), "-": ({"face_width": 0.925}, {}, {})},
    "height": {"+": ({}, {"forehead_vert_incr": 0.7, "chin_height_incr": 0.6, "nose_vert_incr": 0.3}, {}),
               "-": ({}, {"forehead_vert_decr": 0.7, "chin_height_decr": 0.6, "nose_vert_decr": 0.3}, {})},
    "jaw": {"+": ({"jaw_width": 1.18}, {"chin_width_incr": 0.4}, {}),
            "-": ({"jaw_width": 0.89}, {"chin_width_decr": 0.4}, {})},
    "chin": {"+": ({}, {"chin_prominent_incr": 0.9, "chin_height_incr": 0.25}, {}),
             "-": ({}, {"chin_prominent_decr": 0.9, "chin_height_decr": 0.2}, {})},
    "cheekbones": {"+": ({}, {"cheek_bones_incr": 1.0}, {}),
                   "-": ({}, {"cheek_bones_decr": 1.0, "cheek_volume_decr": 0.5}, {})},
    "nose_length": {"+": ({}, {"nose_vert_incr": 0.9}, {}), "-": ({}, {"nose_vert_decr": 0.9}, {})},
    "nose_width": {"+": ({}, {"nose_horiz_incr": 1.0, "nose_flaring_incr": 0.5}, {}),
                   "-": ({}, {"nose_horiz_decr": 0.9, "nose_flaring_decr": 0.5}, {})},
    "nose_projection": {"+": ({"nose_length": 1.15}, {}, {}), "-": ({"nose_length": 0.88}, {}, {})},
    "eye_height": {"+": ({}, {"eye_up": 0.8}, {}), "-": ({}, {"eye_down": 1.0}, {})},
    "eye_spacing": {"+": ({}, {"eye_out": 1.0}, {}), "-": ({}, {"eye_in": 1.0}, {})},
    "eye_opening": {"+": ({}, {}, {"opened-up": 0.8}), "-": ({}, {}, {"slit": 0.6})},
    "brow_height": {"+": ({}, {"eyebrows_up": 1.0}, {}), "-": ({}, {"eyebrows_down": 1.0}, {})},
    "lips": {"+": ({}, {"upperlip_volume_incr": 1.0, "lowerlip_volume_incr": 1.0}, {}),
             "-": ({}, {"upperlip_volume_decr": 1.0, "lowerlip_volume_decr": 1.0}, {})},
    "mouth_width": {"+": ({}, {"mouth_horiz_incr": 1.0}, {}), "-": ({}, {"mouth_horiz_decr": 1.0}, {})},
    "ear_size": {"+": ({}, {"ear_scale-incr": 0.8}, {}), "-": ({}, {"ear_scale-decr": 0.8}, {})},
    "ear_shape": {"+": ({}, {"ear_shape-pointed": 0.7, "ear_lobe-decr": 0.4}, {}),
                  "-": ({}, {"ear_shape-round": 0.8, "ear_lobe-incr": 0.5}, {})},
    # A gentle face at rest against a stern one: the survivor's own mouth and brow set.
    "expression": {"+": ({}, {}, {"mouth-corner-puller": 0.45, "up": 0.18, "slit": 0.10}),
                   "-": ({}, {}, {"down": 0.50, "mouth-depression": 0.35, "mouth-compression": 0.25})},
    # Older: the survivor's weathering (hollow cheeks, jowls, lower brow) and MakeHuman's aged head and
    # lower lids; younger: MakeHuman's young head.
    "age": {"+": ({"age": 1.0}, {"head_age_incr": 0.9, "eye_bag_incr": 0.5}, {}),
            "-": ({}, {"head_age_decr": 1.0}, {})},
}
RIM_H = 5.82
RIM_FADE = 0.25


def rim_fade(model):
    t = np.clip((model.points[:, 1] - RIM_H) / RIM_FADE, 0, 1)
    return t * t * (3 - 2 * t)


def movement(model, faces, units):
    moved, eyes = np.zeros_like(model.points), np.zeros((2, 3))
    for name, weight in faces.items():
        face, shift = model.face(name)
        moved, eyes = moved + face * weight, eyes + shift * weight
    for name, weight in units.items():
        moved = moved + model.unit(name) * weight
    return moved, eyes


def head_delta(model, anatomy, faces, units):
    """(head deltas, globe deltas) of one face variation in reference metres."""
    moved, eyes = movement(model, faces, units)
    head, globes = model.positions(anatomy, moved, eyes)
    canonical_head, canonical_globes = model.positions()
    return (head - canonical_head) * rim_fade(model)[:, None], globes - canonical_globes


def compute(lod, matches, model):
    """Every face target of LOD 0 as {name: reference-space deltas (N, 3)}."""
    targets = {}
    for slider, signs in FACE.items():
        for sign, (anatomy, faces, units) in signs.items():
            head, globes = head_delta(model, anatomy, faces, units)
            delta = np.zeros_like(lod.points)
            delta[matches.head] = head[matches.head_model]
            delta[matches.globe] = globes[matches.globe_model]
            targets[f"face.{slider}{sign}"] = delta
    return targets
