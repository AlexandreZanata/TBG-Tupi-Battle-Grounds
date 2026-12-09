"""Spec builders shared by the Creature Lab species modules.

A spec has the production paleo shape (`generators.paleo.species`): limb
segments are (length, pitch from vertical, + = distal end forward); neck and
head are (length, elevation); tail segments are (length, droop: + falls,
- rises). `girth` sizes the flesh masses. Lab-only keys (`muzzle`, `ears`,
`feet`, `hide`, ...) are read by `creature_lab.body` and `creature_lab.hide`.
"""

# Head proportions a species leaves unset: a plain tapering reptile skull.
_HEAD = {"hinge_forward": 0.12, "jaw_short": 0.05, "chin": 0.30, "eye_forward": 0.30, "eye_up": 0.24,
         "snout_tip": 0.40}


def leg(x, segments, toe, ball_z, toe_z=None, splay=0.004, **more):
    """A walking limb (hind of any plan, fore of a quadruped)."""
    return {"x": x, "segments": list(segments), "ball_z": ball_z, "toe": toe,
            "toe_z": ball_z * 0.5 if toe_z is None else toe_z, "splay": splay, **more}


def arm(x, drop, segments):
    """A biped's free forelimb hanging `drop` below the shoulder line."""
    return {"x": x, "drop": drop, "segments": list(segments)}


def animal(plan, *, trunk, hind, fore, neck, head, tail, girth, features=(), cover="scale", pattern="plain",
           pupil="round", toes=3, fingers=3, **extra):
    """One complete spec; `extra` carries the feature configs and the `hide`."""
    return {"plan": plan, "trunk": dict(trunk), "hind": hind, "fore": fore, "neck": list(neck),
            "head": {**_HEAD, **head}, "tail": list(tail), "girth": dict(girth), "toes": toes,
            "fingers": fingers, "pupil": pupil, "cover": cover, "pattern": pattern,
            "features": list(features), **extra}
