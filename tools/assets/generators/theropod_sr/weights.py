"""Skin weights from anatomical ownership of the distance-field masses (ART-004/005).

A vertex belongs mostly to the mass whose surface it lies on, softly to its
neighbors, and each mass names the joints that move it. Limbs blend into the
body only through their root masses, so a hand never takes chest weights.
The mouth is split exactly at the lip cut so the jaw opens cleanly.
"""

import numpy as np

from generators.sculpt import sdf
from .flesh import MOUTH

MEMBERSHIP = 0.020  # meters of distance difference per e-fold of membership
BONE_SPREAD = 0.060  # meters, joint blending inside a multi-joint mass
LIP = 0.0045  # half-width of the head/jaw transition across the mouth line
CHEEK = 0.07  # the transition fades over this distance behind the mouth corner
MAX_INFLUENCES = 4
MIN_WEIGHT = 0.02


def _family(group):
    return "body" if group in ("body", "jaw") else group


def _segment_distance(points, head, tail):
    head, tail = np.asarray(head), np.asarray(tail)
    axis = tail - head
    t = np.clip(((points - head) @ axis) / max(float(axis @ axis), 1e-12), 0.0, 1.0)
    return np.linalg.norm(points - (head + t[:, None] * axis), axis=1)


def _bone_shares(prim, points, bones):
    if len(prim.bones) == 1:
        return {prim.bones[0]: np.ones(len(points))}
    distances = np.stack([_segment_distance(points, *bones[name]) for name in prim.bones])
    logits = -(distances - distances.min(axis=0)) / BONE_SPREAD
    shares = np.exp(logits)
    shares /= shares.sum(axis=0)
    return dict(zip(prim.bones, shares))


def _mouth_split(points, totals, warp):
    corner, tip = (np.asarray(warp.point(point, "head")) for point in MOUTH)
    along = np.clip((points[:, 1] - corner[1]) / (tip[1] - corner[1]), 0.0, None)
    line = corner[2] + (tip[2] - corner[2]) * along
    below = np.clip(0.5 - (points[:, 2] - line) / (2 * LIP), 0.0, 1.0)
    below = below * below * (3 - 2 * below)
    behind = np.clip((points[:, 1] - corner[1]) / (CHEEK * warp.head), 0.0, 1.0)
    head, jaw = totals.get("head"), totals.get("jaw")
    if head is None or jaw is None:
        return
    combined = head + jaw
    original = np.divide(jaw, combined, out=np.zeros_like(jaw), where=combined > 0)
    share = below * (1.0 - behind) + original * behind
    totals["jaw"] = combined * share
    totals["head"] = combined * (1.0 - share)


def skin(points, prims, bones, warp):
    """Return per-vertex lists of (joint, weight), at most four, summing to one."""
    unions = [prim for prim in prims if not prim.subtract]
    distance = np.stack([sdf.distance(prim, points) for prim in unions])
    owner = distance.argmin(axis=0)
    owner_family = np.array([_family(unions[index].group) for index in owner])
    owner_root = np.array([unions[index].root for index in owner])
    nearest = distance.min(axis=0)
    totals = {}
    for index, prim in enumerate(unions):
        family = _family(prim.group)
        if family == "body":
            # A body vertex, or a vertex on a limb's root mass, may take body joints.
            allowed = (owner_family == "body") | owner_root
        else:
            allowed = (owner_family == family) | ((owner_family == "body") & prim.root)
        membership = np.where(allowed, np.exp(-(distance[index] - nearest) / MEMBERSHIP), 0.0)
        if not membership.any():
            continue
        for bone, share in _bone_shares(prim, points, bones).items():
            totals[bone] = totals.get(bone, 0.0) + membership * share
    _mouth_split(points, totals, warp)
    names = sorted(totals)
    matrix = np.stack([totals[name] for name in names], axis=1)
    result = []
    for row in matrix:
        order = np.argsort(-row, kind="stable")[:MAX_INFLUENCES]
        kept = [(names[i], row[i]) for i in order if row[i] > 0]
        total = sum(weight for _, weight in kept)
        kept = [(name, weight / total) for name, weight in kept if weight / total >= MIN_WEIGHT]
        total = sum(weight for _, weight in kept)
        result.append([(name, weight / total) for name, weight in kept])
    return result
