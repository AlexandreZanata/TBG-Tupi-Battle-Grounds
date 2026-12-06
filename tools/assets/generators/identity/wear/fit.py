"""Anchors and skin weights of a wear module (ART-017 Fit).

Cloth copies the body vertex by vertex: its anchor is the nearest canonical vertex and its weights the
body's at the nearest skin point, smoothed over the module so seams do not crease. A rigid island shares
the anchor nearest its centroid and one joint at weight 1. Head pieces ride the `head` joint only, so the
first-person mask removes them.
"""

import numpy as np

from . import catalog

INFLUENCES = 4
SMOOTHING = 4


def _neighbours(m):
    pairs = set()
    for face in m.faces:
        for k in range(len(face)):
            a, b = face[k], face[(k + 1) % len(face)]
            pairs.add((min(a, b), max(a, b)))
    return np.array(sorted(pairs), dtype=np.int64).reshape(-1, 2)


def _dense(weights, joints):
    index = {name: k for k, name in enumerate(joints)}
    matrix = np.zeros((len(weights), len(joints)))
    for row, blend in enumerate(weights):
        for name, weight in blend.items():
            matrix[row, index[name]] += weight
    return matrix


def _smooth(matrix, edges, movable, iterations):
    for _ in range(iterations):
        total = np.zeros_like(matrix)
        count = np.zeros(len(matrix))
        np.add.at(total, edges[:, 0], matrix[edges[:, 1]])
        np.add.at(total, edges[:, 1], matrix[edges[:, 0]])
        np.add.at(count, edges[:, 0], 1)
        np.add.at(count, edges[:, 1], 1)
        average = total / np.maximum(count, 1)[:, None]
        matrix = np.where(movable[:, None], 0.5 * matrix + 0.5 * average, matrix)
    return matrix


def _limit(matrix, joints):
    """At most INFLUENCES joints per vertex, normalized, as [(joint, weight)] lists."""
    out = []
    for row in matrix:
        order = np.argsort(row)[::-1][:INFLUENCES]
        kept = [(joints[k], float(row[k])) for k in order if row[k] > 1e-3]
        total = sum(weight for _, weight in kept) or 1.0
        out.append([(name, weight / total) for name, weight in kept])
    return out


def _apply_rules(m, blends):
    """Per-range skin rules: joint remaps (a long skirt rides thighs, not shins) and a bias to a joint."""
    for start, end, remap, bias in getattr(m, "skin_rules", ()):
        for i in range(start, end):
            blend = {}
            for name, weight in blends[i].items():
                target = remap.get(name, name)
                blend[target] = blend.get(target, 0.0) + weight
            if bias:
                joint, amount = bias
                blend = {name: weight * (1 - amount) for name, weight in blend.items()}
                blend[joint] = blend.get(joint, 0.0) + amount
            blends[i] = blend


def skin(m, body, head_only):
    """(anchors u32 per point, weights [(joint, weight)] per point) of a finished module mesh."""
    points = m.positions()
    islands = np.array(m.vertex_island)
    anchors = np.zeros(len(points), dtype=np.uint32)
    blends = [None] * len(points)
    for island_id, island in enumerate(m.islands):
        members = np.flatnonzero(islands == island_id)
        if not len(members):
            continue
        anchor = body.anchor(points[members].mean(axis=0), head_only)
        joint = "head" if head_only else (island.joint or str(body.dominant[anchor]))
        joint = catalog.DROPPED.get(joint, joint)
        anchors[members] = anchor
        for i in members:
            blends[i] = {joint: 1.0}
    cloth = np.flatnonzero(islands < 0)
    for i in cloth:
        anchors[i] = body.anchor(points[i], head_only)
        blends[i] = {"head": 1.0} if head_only else body.skin_at(points[i])
    _apply_rules(m, blends)
    matrix = _dense(blends, catalog.JOINTS)
    movable = (islands < 0) & (not head_only)
    if movable.any():
        matrix = _smooth(matrix, _neighbours(m), np.broadcast_to(movable, len(points)), SMOOTHING)
    return anchors, _limit(matrix, catalog.JOINTS)


def rule(m, start, remap=None, bias=None):
    """Record a skin rule for the points added since `start`."""
    if not hasattr(m, "skin_rules"):
        m.skin_rules = []
    m.skin_rules.append((start, len(m.points), dict(remap or {}), bias))
