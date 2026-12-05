"""Body shape targets of the canonical (ART-016): skeleton warps, sculpt variants and MakeHuman tissue.

Three methods, each where it reads best:

- **Warp** (`shoulders`, `hips`, `mass`): the survivor's own body variation (`skeleton.Warp` through the
  skin weights, `humanoid._warp_point`), exact for every vertex and joint; the head is refitted with the
  shoulder breadth it compensates (`head.fit`). `mass` adds a torso depth scale about the spine.
- **Sculpt** (`frame`, `muscle`): the survivor's anatomical masses at the varied `female` or
  `muscularity`, reached by moving each canonical vertex along its normal onto the varied field.
- **Tissue** (`fat`, `chest`, `belly`, `waist`, `arms`, `legs`, `neck`, soft hips): CC0 MakeHuman targets
  carried from the hm08 body by a landmark thin-plate map and closest points, then smoothed.

Patches that are not body (boots, belt, hems, hidden fans) follow the nearest body or head vertices;
hands move rigidly with their wrist.
Below the head-neck seam the head's hidden skirt follows the neck (`skirt`).
"""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

from generators import identity_family
from generators.humanoid import _warp_point
from generators.humanoid.skeleton import ARM, LEG, MIDLINE, Warp, bones as reference_bones, warped_bones
from generators.humanoid.survivor import masses as survivor_masses
from generators.sculpt import sdf

from .skirt import Skirt

TORSO_BONES = ("pelvis", "spine_01", "spine_02", "spine_03")
SPINE_Y = 0.010
APPEARANCE = {"outfit": float(identity_family.OUTFIT)}

# Warp targets: anatomy changes of the survivor variation, and a torso depth scale for `mass`.
WARPS = {
    "shoulders+": ({"shoulder_scale": 1.12}, 1.0), "shoulders-": ({"shoulder_scale": 0.90}, 1.0),
    "hips+": ({"hip_scale": 1.09}, 1.0), "hips-": ({"hip_scale": 0.92}, 1.0),
    "mass+": ({"shoulder_scale": 1.08, "hip_scale": 1.07, "build": 1.22}, 1.14),
    "mass-": ({"shoulder_scale": 0.93, "hip_scale": 0.94, "build": 0.85}, 0.90),
}
# The feminine frame: the survivor `female` blend of masses and face, on a narrower shoulder line and a
# wider pelvis (the sliders still set both).
FRAME = ({"female": 1.0}, {"shoulder_scale": 0.91, "hip_scale": 1.07})
# Muscle: the survivor sculpt at another muscularity, with MakeHuman's muscle macro for definition.
MUSCLE = {"muscle+": ({"muscularity": 0.85}, {"macro_maxmuscle": 1.8}),
          "muscle-": ({"muscularity": 0.22}, {"macro_minmuscle": 1.0})}
# Tissue targets: (MakeHuman body targets with weights, MakeHuman head targets with weights). MakeHuman's
# measured targets are gentle; the weights carry them to extremes that still read at game distance. Limb and
# hip weights stay lower: sliders combine, and stacked limb targets (pear, frail) must not balloon the
# thighs or collapse the arms.
TISSUE = {
    "fat+": ({"macro_maxweight": 3.4, "belly_incr": 0.45, "upperarm_fat_incr": 1.0, "lowerarm_fat_incr": 0.7,
              "upperleg_fat_incr": 0.7, "lowerleg_fat_incr": 0.6, "buttocks_incr": 0.5},
             {"head_fat_incr": 1.0, "neck_double_incr": 1.0}),
    "fat-": ({"macro_minweight": 2.4, "upperarm_fat_decr": 0.5, "upperleg_fat_decr": 0.5},
             {"head_fat_decr": 0.9, "neck_double_decr": 0.6}),
    "chest+": ({"bust_incr": 1.6, "pectoral_incr": 0.9}, {}),
    "chest-": ({"bust_decr": 1.3, "pectoral_decr": 0.9}, {}),
    "belly+": ({"belly_incr": 1.0, "waist_incr": 0.5}, {}),
    "belly-": ({"belly_decr": 1.0, "waist_decr": 0.5}, {}),
    "waist+": ({"waist_incr": 2.0}, {}),
    "waist-": ({"waist_decr": 1.7}, {}),
    "hips+": ({"hips_incr": 0.9, "buttocks_incr": 0.7}, {}),
    "hips-": ({"hips_decr": 1.1, "buttocks_decr": 0.8}, {}),
    "arms+": ({"upperarm_incr": 1.8, "lowerarm_muscle_incr": 1.1, "lowerarm_fat_incr": 0.5}, {}),
    "arms-": ({"upperarm_decr": 1.2, "lowerarm_muscle_decr": 0.8, "lowerarm_fat_decr": 0.4}, {}),
    "legs+": ({"thigh_incr": 1.5, "calf_incr": 1.3}, {}),
    "legs-": ({"thigh_decr": 1.2, "calf_decr": 1.0}, {}),
    "neck+": ({"neck_incr": 2.4}, {"neck_incr": 2.4}),
    "neck-": ({"neck_decr": 2.0}, {"neck_decr": 2.0}),
}
# hm08 helper joints and the survivor landmarks they stand for (reference metres).
LANDMARKS = {
    "l-shoulder": ARM["shoulder"], "l-elbow": ARM["elbow"], "l-hand": ARM["wrist"],
    "l-finger-3-1": ARM["knuckle"], "l-clavicle": ARM["sternal"],
    "l-upper-leg": LEG["hip"], "l-knee": LEG["knee"], "l-ankle": LEG["ankle"],
    "l-foot-1": LEG["ball"], "l-foot-2": LEG["toe_tip"], "neck": MIDLINE["neck_base"],
    "head": MIDLINE["skull_base"], "pelvis": MIDLINE["pelvis"],
}


class Matches:
    """GLB vertex classes: head and globe vertices with their model index, body, hands and the rest."""

    def __init__(self, lod, model):
        head_points, globe_points = model.positions()
        self.head, self.head_model = _match(lod.points, head_points)
        self.globe, self.globe_model = _match(lod.points, globe_points)
        taken = np.zeros(len(lod.points), dtype=bool)
        taken[self.head] = taken[self.globe] = True
        self.body = np.nonzero(lod.region("body") & ~taken)[0]
        self.hand = np.nonzero(lod.region("skin", "ear") & ~taken)[0]
        rest = np.ones(len(lod.points), dtype=bool)
        rest[np.concatenate((self.head, self.globe, self.body, self.hand))] = False
        self.other = np.nonzero(rest)[0]


def _match(points, model_points, tolerance=2e-5):
    tree = KDTree(len(model_points))
    for index, point in enumerate(model_points):
        tree.insert(point, index)
    tree.balance()
    found, model = [], []
    for index, point in enumerate(points):
        _, model_index, distance = tree.find(point)
        if distance < tolerance:
            found.append(index)
            model.append(model_index)
    return np.array(found, dtype=int), np.array(model, dtype=int)


def joint_deltas(lod, warp):
    reference = reference_bones()
    warped = warped_bones(warp)
    deltas = np.zeros((len(lod.joint_names), 3))
    for index, name in enumerate(lod.joint_names):
        if name in reference:
            deltas[index] = np.array(warped[name][0]) - np.array(reference[name][0])
    return deltas


def _deepen(points, influences, depth):
    if depth == 1.0:
        return points
    torso = np.array([sum(w for bone, w in row if bone in TORSO_BONES) for row in influences])
    # The neck and head keep their depth: the skull does not grow with the trunk.
    fade = np.clip((1.47 - points[:, 2]) / 0.06, 0, 1)
    factor = 1 + (depth - 1) * torso * fade
    deeper = points.copy()
    deeper[:, 1] = SPINE_Y + (points[:, 1] - SPINE_Y) * factor
    return deeper


def warped(lod, matches, model, change, depth=1.0):
    """Exact survivor variation of every vertex; the head refits its skull breadth."""
    anatomy = {**identity_family.NEUTRAL_ANATOMY, **change}
    warp = Warp(anatomy)
    reference = reference_bones()
    points = lod.points.copy()
    head_points, globe_points = model.positions(anatomy)
    points[matches.head] = head_points[matches.head_model]
    points[matches.globe] = globe_points[matches.globe_model]
    moved = np.array([tuple(_warp_point(Vector(point), row, warp, reference))
                      for point, row in zip(points, lod.influences)])
    moved = _deepen(moved, lod.influences, depth)
    return moved - lod.points, joint_deltas(lod, warp)


def field(prims, points):
    """The survivor sculpt's smooth union evaluated at points (sdf.evaluate without the grid)."""
    values = np.full(len(points), 0.05)
    for prim in prims:
        low, high = sdf.bounds(prim)
        reach = sdf.blend_reach(prim) + 0.01
        near = np.all((points >= low - reach) & (points <= high + reach), axis=1)
        if not near.any():
            continue
        merge = sdf.smooth_subtract if prim.subtract else sdf.smooth_union
        values[near] = merge(values[near], sdf.distance(prim, points[near]), prim.k)
    return values


def projected(lod, matches, change):
    """Move body vertices along their normals onto the sculpt field of a varied anatomy."""
    anatomy = {**identity_family.NEUTRAL_ANATOMY, **change}
    canonical = survivor_masses(APPEARANCE, identity_family.NEUTRAL_ANATOMY)
    varied = survivor_masses(APPEARANCE, anatomy)
    points, normals = lod.points[matches.body], lod.normals[matches.body]
    level = field(canonical, points)
    travel = np.zeros(len(points))
    step = 0.0015
    for _ in range(8):
        probe = points + travel[:, None] * normals
        error = field(varied, probe) - level
        slope = (field(varied, probe + step * normals) - field(varied, probe - step * normals)) / (2 * step)
        travel = np.clip(travel - error / np.clip(slope, 0.3, 3.0), -0.06, 0.06)
    delta = np.zeros_like(lod.points)
    delta[matches.body] = travel[:, None] * normals
    return delta


# hm08 body parts as joint chains with a typical radius (decimetres), for part-restricted matching.
HM_PARTS = {
    "torso": (("pelvis", "neck"), 1.1),
    "head": (("neck", "head", (0.0, 8.6, 0.2)), 0.8),
    "arm_l": (("l-shoulder", "l-elbow", "l-hand", "l-finger-3-1"), 0.4),
    "arm_r": (("r-shoulder", "r-elbow", "r-hand", "r-finger-3-1"), 0.4),
    "leg_l": (("l-upper-leg", "l-knee", "l-ankle", "l-foot-2"), 0.6),
    "leg_r": (("r-upper-leg", "r-knee", "r-ankle", "r-foot-2"), 0.6),
}
ARM_BONES = ("upperarm", "forearm", "hand", "thumb", "index", "middle", "ring", "pinky")
LEG_BONES = ("thigh", "shin", "foot", "toe")


def _chain_distance(points, chain):
    best = np.full(len(points), np.inf)
    for a, b in zip(chain[:-1], chain[1:]):
        ab = b - a
        t = np.clip(((points - a) @ ab) / max(ab @ ab, 1e-12), 0, 1)
        best = np.minimum(best, np.linalg.norm(points - (a + np.outer(t, ab)), axis=1))
    return best


def hm_parts(library):
    names = list(library["joint_names"])
    points = library["body_points"].astype(float)
    scores = []
    for chain, radius in HM_PARTS.values():
        joints = [np.array(item, float) if isinstance(item, tuple) else library["joints"][names.index(item)]
                  for item in chain]
        scores.append(_chain_distance(points, joints) - radius)
    return np.array(list(HM_PARTS))[np.argmin(scores, axis=0)]


def canonical_part(influences):
    bone = max(influences, key=lambda item: item[1])[0] if influences else "root"
    prefix, side = bone.split("_")[0], bone[-1]
    if prefix in ARM_BONES:
        return "arm_" + side
    if prefix in LEG_BONES:
        return "leg_" + side
    return "head" if bone in ("neck", "head") else "torso"


class Correspondence:
    """hm08 body -> canonical body: a thin-plate map on joint landmarks, then closest points per part.

    Each canonical vertex takes the closest mapped hm08 point of the same body part (an arm never
    borrows the waist it hangs beside) facing the same way. Deltas are carried by the map's similarity
    (rotation and mean scale), so a MakeHuman target keeps its own proportions wherever it lands.
    """

    def __init__(self, lod, matches, model):
        library = model.library
        self.library = library
        names = list(library["joint_names"])
        source, target = [], []
        for name, point in LANDMARKS.items():
            sides = (("l", 1.0), ("r", -1.0)) if name.startswith("l-") else (("", 1.0),)
            for side, sign in sides:
                key = side + name[1:] if side else name
                source.append(library["joints"][names.index(key)])
                target.append((sign * point[0], point[1], point[2]))
        # The eyeball centres pin the face; the globes are in patch order, right (x < 0) then left.
        _, globes = model.positions()
        for side, globe in zip("rl", np.split(globes, 2)):
            source.append(library["joints"][names.index(f"{side}-eye")])
            target.append(globe.mean(axis=0))
        self.centers = np.asarray(source, dtype=float)
        self._solve(np.asarray(target, dtype=float))
        linear = self.affine[1:].T
        u, sigma, vt = np.linalg.svd(linear)
        self.similarity = (u @ vt) * sigma.mean()
        hm_points = library["body_points"].astype(float)
        quads = library["body_faces"].astype(int)
        self.triangles = np.concatenate((quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]))
        mapped = self.map(hm_points)
        # Whichever way the hm08 faces wind, compare outward normals with the canonical normals.
        corners = mapped[self.triangles]
        normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
        outward = ((corners.mean(axis=1) - mapped.mean(axis=0)) * normals).sum(axis=1)
        self.facing = 1.0 if (outward > 0).mean() > 0.5 else -1.0
        parts = hm_parts(library)[self.triangles[:, 0]]
        self.trees = {}
        for part in HM_PARTS:
            chosen = np.nonzero(parts == part)[0]
            tree = BVHTree.FromPolygons([Vector(p) for p in mapped], self.triangles[chosen].tolist())
            self.trees[part] = (tree, chosen)
        self.corner, self.weights = self._locate(mapped, lod, matches)

    def _solve(self, target, smoothing=1e-4):
        n = len(self.centers)
        kernel = np.linalg.norm(self.centers[:, None] - self.centers[None], axis=-1) + smoothing * np.eye(n)
        poly = np.hstack((np.ones((n, 1)), self.centers))
        system = np.zeros((n + 4, n + 4))
        system[:n, :n], system[:n, n:], system[n:, :n] = kernel, poly, poly.T
        rhs = np.zeros((n + 4, 3))
        rhs[:n] = target
        solution = np.linalg.solve(system, rhs)
        self.radial, self.affine = solution[:n], solution[n:]

    def map(self, points):
        distance = np.linalg.norm(points[:, None] - self.centers[None], axis=-1)
        return distance @ self.radial + self.affine[0] + points @ self.affine[1:]

    def _locate(self, mapped, lod, matches):
        points, normals = lod.points[matches.body], lod.normals[matches.body]
        corner = np.zeros((len(points), 3), dtype=int)
        weights = np.zeros((len(points), 3))
        for row, index in enumerate(matches.body):
            point, normal = Vector(points[row]), Vector(normals[row]) * self.facing
            tree, chosen = self.trees[canonical_part(lod.influences[index])]
            hits = tree.find_nearest_range(point, 0.03) or [tree.find_nearest(point)]
            hits = sorted((hit for hit in hits if hit[0] is not None), key=lambda hit: hit[3])
            choice = next((hit for hit in hits if hit[1].dot(normal) > 0.25), hits[0])
            triangle = self.triangles[chosen[choice[2]]]
            corner[row] = triangle
            weights[row] = _barycentric(np.array(choice[0]), mapped[triangle])
        return corner, weights

    def carry(self, deltas):
        """Per-body-vertex deltas (reference metres) of an hm08 body delta field (decimetres)."""
        hm_delta = (self.weights[..., None] * deltas[self.corner]).sum(axis=1)
        return hm_delta @ self.similarity.T


def _barycentric(point, corners):
    a, b, c = corners
    v0, v1, v2 = b - a, c - a, point - a
    d00, d01, d11, d20, d21 = v0 @ v0, v0 @ v1, v1 @ v1, v2 @ v0, v2 @ v1
    denom = max(d00 * d11 - d01 * d01, 1e-18)
    v = (d11 * d20 - d01 * d21) / denom
    w = (d00 * d21 - d01 * d20) / denom
    weights = np.clip(np.array((1 - v - w, v, w)), 0, 1)
    return weights / weights.sum()


def dense_body_target(library, name):
    delta = np.zeros((len(library["body_points"]), 3))
    delta[library[f"body__{name}__index"].astype(int)] = library[f"body__{name}__delta"]
    return delta


def tissue(lod, matches, model, correspondence, body_mix, head_mix):
    delta = np.zeros_like(lod.points)
    hm = sum(dense_body_target(model.library, name) * weight for name, weight in body_mix.items())
    delta[matches.body] = correspondence.carry(hm)
    if head_mix:
        movement, eyes = 0, np.zeros((2, 3))
        for name, weight in head_mix.items():
            face, shift = model.face(name)
            movement, eyes = movement + face * weight, eyes + shift * weight
        head_points, globe_points = model.positions(movement=movement, eye_shift=eyes)
        canonical_head, canonical_globes = model.positions()
        delta[matches.head] = (head_points - canonical_head)[matches.head_model]
        delta[matches.globe] = (globe_points - canonical_globes)[matches.globe_model]
    return delta


def follow(lod, matches, delta, exact_hands=False):
    """Patches take the deltas of the nearest body or head vertices; hands move with their wrist."""
    sources = np.concatenate((matches.body, matches.head))
    tree = KDTree(len(sources))
    for row, index in enumerate(sources):
        tree.insert(lod.points[index], row)
    tree.balance()
    for index in matches.other:
        found = tree.find_n(lod.points[index], 6)
        weights = np.array([1 / max(distance, 1e-4) for _, _, distance in found])
        rows = [sources[row] for _, row, _ in found]
        delta[index] = (weights[:, None] * delta[rows]).sum(axis=0) / weights.sum()
    if not exact_hands:
        for sign in (1.0, -1.0):
            wrist = np.array((sign * ARM["wrist"][0], ARM["wrist"][1], ARM["wrist"][2]))
            side = matches.hand[np.sign(lod.points[matches.hand, 0]) == sign]
            ring = matches.body[np.linalg.norm(lod.points[matches.body] - wrist, axis=1) < 0.035]
            if len(ring) and len(side):
                delta[side] = delta[ring].mean(axis=0)
    return delta


def compute(lod, model):
    """Every body target of LOD 0 as {name: (reference-space deltas (N, 3), joint deltas (J, 3))}."""
    matches = Matches(lod, model)
    targets = {}
    smooth_mask = np.zeros(len(lod.points), dtype=bool)
    smooth_mask[matches.body] = True
    for name, (change, depth) in WARPS.items():
        targets[name] = warped(lod, matches, model, change, depth)
    female, frame_warp = FRAME
    sculpt = projected(lod, matches, female)
    sculpt = lod.smooth(sculpt, smooth_mask, 4)
    head_points, globe_points = model.positions(female)
    canonical_head, canonical_globes = model.positions()
    sculpt[matches.head] = (head_points - canonical_head)[matches.head_model]
    sculpt[matches.globe] = (globe_points - canonical_globes)[matches.globe_model]
    sculpt = follow(lod, matches, sculpt)
    shift, joints = warped(lod, matches, model, frame_warp)
    targets["frame+"] = (sculpt + shift, joints)
    correspondence = Correspondence(lod, matches, model)
    for name, (change, body_mix) in MUSCLE.items():
        delta = projected(lod, matches, change) + tissue(lod, matches, model, correspondence, body_mix, {})
        delta = lod.smooth(delta, smooth_mask, 4)
        head_points, globe_points = model.positions(change)
        delta[matches.head] = (head_points - canonical_head)[matches.head_model]
        targets[name] = (follow(lod, matches, delta), None)
    for name, (body_mix, head_mix) in TISSUE.items():
        delta = tissue(lod, matches, model, correspondence, body_mix, head_mix)
        delta = follow(lod, matches, lod.smooth(delta, smooth_mask, 6))
        if name in targets:
            # Soft hips ride on the skeletal hips.
            previous, joints = targets[name]
            targets[name] = (previous + delta, joints)
        else:
            targets[name] = (delta, None)
    skirt = Skirt(lod.points, lod.normals, matches.head, matches.body)
    return {f"body.{name}": (skirt.follow(delta), joints) for name, (delta, joints) in targets.items()}, matches
