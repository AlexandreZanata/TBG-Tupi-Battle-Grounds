"""Offline hand-on-weapon contact check of ART-015-I02 for `humanoid_v2` bodies (authoring time only).

For each weapon and hand, the body's hand is posed with the profile's grip pose exactly as the clips pose it
(`humanoid/motion.py`, `Rig.turn` and `Rig.hand`: a joint's local rotation becomes rest · Q(second) · Q(flex),
the anatomical axes mapped through the bone's rest rotation); the rest of the body stays in its A-pose rest.
A rigid copy of the weapon is placed so its palm frame coincides with the body's `socket_palm_<side>`. Since
ART-015 V2 the frame's orientation is always the profile's `palms.<role>` (normal and fingers, authored so a
real wrist reaches it); its point is the profile's `at` (a point, or the socket it names), else the file's
`socket_hand_<role>`. `--roll-ends` also measures the hand turned to both ends of the palm's `grip` roll, where the runtime arm
may hold it.
Each hand is checked against its own copy; the copy is realised by mapping the hand into the weapon's asset
frame, which is the same rigid transform inverted.

Every hand-skin vertex of the evaluated (skinned, posed) body mesh, i.e. any vertex whose weights on
`hand_<side>` and its 15 digit joints sum above one half, gets a signed distance to the weapon's triangles
(`Surface`): inside or outside by three-ray parity on each closed part of the weapon separately (parts may
overlap), the magnitude from BVH closest points, and the plain nearest-face normal test kept as a counted
cross-check. ART-015-I02 passes when no vertex is deeper than 2 mm.

    blender -b --factory-startup -t 2 --python tools/assets/previews/hand_contact.py -- \
        --weapon besta_tupi [--character human_base] [--suggest] [--render grip.png] [--json out.json]
    blender -b --factory-startup -t 2 --python tools/assets/previews/hand_contact.py -- \
        --all [--suggest] [--render <dir>] --json summary.json --table summary.md

`--suggest` searches palm-socket corrections (5 x 5 x 5 grid over ±6 mm along the palm normal and the
fingers and ±8 degrees of roll about the finger axis, refined once at half spacing; `--search-range` widens
it) and a flexion scale per digit (0.85-1.10), and prints them; it never writes asset or profile files.
A positive shift moves the socket, and the hand with it, along the palm normal (toward and into the weapon)
or toward the fingertips. `--glb` measures a draft file under a published weapon's profile.

`--render` writes one Workbench sheet per weapon: a row per hand, seen from the back of the hand (solid
weapon) and from the palm side (wireframe weapon); skin red deeper than 2 mm, amber inside up to 2 mm, teal
pad within 3 mm of the surface, and red markers drawn in front at every vertex deeper than 2 mm.
"""

import argparse
import hashlib
import json
import math
import re
import shutil
import sys
import tempfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools" / "assets"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from generators import humanoid_digits as digits  # noqa: E402
from generators import humanoid_hand_poses as hand_poses  # noqa: E402
from mounted import _load, _play  # noqa: E402

PROFILES = ROOT / "assets" / "presentation" / "weapons.json"
WEAPON_TABLE = ROOT / "crates" / "tbg-world-client" / "src" / "game" / "mount_profile.rs"
DEEP_MM = 2.0  # ART-015-I02
CONTACT_MM = 3.0  # a pad vertex within this distance of the surface, either side, touches it
FAR_M = 0.05  # nearest-point search radius; farther vertices are clear of the weapon
PARITY_RAYS = tuple(Vector(d).normalized() for d in ((0.83, 0.38, 0.47), (-0.26, 0.91, 0.32), (0.34, -0.42, 0.84)))
SIGN = {"l": 1.0, "r": -1.0}
ROLES = ("primary", "support")
STEPS = (-1.0, -0.5, 0.0, 0.5, 1.0)  # the correction grid, as fractions of `--search-range`
FLEX_SCALES = (0.85, 0.90, 0.95, 1.00, 1.05, 1.10)
PANEL = (640, 480)
SKIN, WEAPON_TINT = (0.80, 0.64, 0.53, 1.0), (0.42, 0.36, 0.30, 1.0)
DEEP_RED, SHALLOW_AMBER, PAD_TEAL = (0.90, 0.05, 0.05, 1.0), (0.98, 0.62, 0.10, 1.0), (0.10, 0.62, 0.62, 1.0)


# ---------------------------------------------------------------- frames


def to_blender(v):
    """glTF asset-frame vector (+Y up, +Z muzzle) to Blender (+Z up, front -Y)."""
    return Vector((v[0], -v[2], v[1]))


def to_gltf(v, places=4):
    return [round(v[0], places), round(v[2], places), round(-v[1], places)]


def palm_matrix(origin, normal, fingers):
    """Blender object matrix of a palm frame: local +Z out of the palm, local -Y along the fingers."""
    z = normal.normalized()
    y = -(fingers - z * fingers.dot(z)).normalized()
    m = Matrix((y.cross(z), y, z)).transposed().to_4x4()
    m.translation = origin
    return m


def rigid(matrix):
    """A world matrix without scale (sockets are unit scale by contract; this guards stray scale)."""
    loc, rot, _ = matrix.decompose()
    return Matrix.Translation(loc) @ rot.to_matrix().to_4x4()


def frame_asset(m):
    """A palm frame as the `palms` entries write it: origin, palmar normal and finger direction (asset frame)."""
    return {"at": to_gltf(m.translation), "normal": to_gltf(m.col[2].xyz, 3), "fingers": to_gltf(-m.col[1].xyz, 3)}


def correction(tn_mm, tf_mm, roll_deg):
    """Palm-local socket correction: shift along the normal and the fingers, roll about the finger axis."""
    shift = Vector((0.0, -tf_mm, tn_mm)) / 1000.0
    return Matrix.Translation(shift) @ Quaternion(Vector((0.0, -1.0, 0.0)), math.radians(roll_deg)).to_matrix().to_4x4()


# ---------------------------------------------------------------- data


def deep_merge(base, overrides):
    """The runtime's merge (`profile.rs`): objects merge key by key, anything else replaces."""
    if isinstance(base, dict) and isinstance(overrides, dict):
        out = dict(base)
        for key, value in overrides.items():
            out[key] = deep_merge(out.get(key), value)
        return out
    return base if overrides is None else overrides


def profile_table(path=PROFILES):
    """Merged presentation profile (family plus overrides) of every weapon key."""
    doc = json.loads(path.read_text())
    merged = {}
    for key, entry in doc["weapons"].items():
        profile = deep_merge(json.loads(json.dumps(doc["families"][entry["family"]])), entry.get("overrides", {}))
        profile["family"] = entry["family"]
        merged[key] = profile
    return merged


def weapon_catalog(profiles):
    """Asset id -> profile key, from the client's `WEAPONS` table plus profile keys whose own GLB exists."""
    pairs = re.findall(r'key:\s*"([^"]+)",\s*asset_id:\s*"([^"]+)"', WEAPON_TABLE.read_text())
    catalog = {}
    for key, asset_id in pairs:
        catalog.setdefault(asset_id, key)
    for key in profiles:
        asset_id = key.replace("-", "_")
        if asset_id not in catalog and (ROOT / "assets" / "equipment" / asset_id / "lod0.glb").exists():
            catalog[asset_id] = key
    return catalog


def targets(options, profiles):
    """(asset id, profile key, lod0 path) of every weapon to measure; a key may stand for its asset id."""
    catalog = weapon_catalog(profiles)
    if options.all:
        return [(asset_id, key, ROOT / "assets" / "equipment" / asset_id / "lod0.glb")
                for asset_id, key in catalog.items()]
    by_key = {key: asset_id for asset_id, key in catalog.items()}
    result = []
    for name in options.weapon:
        asset_id = by_key.get(name, name)
        derived = asset_id.replace("_", "-")
        key = catalog.get(asset_id) or (derived if derived in profiles else None)
        result.append((asset_id, key, options.glb or ROOT / "assets" / "equipment" / asset_id / "lod0.glb"))
    return result


def snapshot(path, scratch):
    """Copy a GLB that another worker may be rewriting, and hash exactly the bytes that get measured."""
    copy = Path(scratch) / f"{path.parent.name}-{path.name}"
    shutil.copyfile(path, copy)
    return copy, hashlib.sha256(copy.read_bytes()).hexdigest()


def import_model(path, scratch):
    copy, sha = snapshot(path, scratch)
    model = _load(copy)
    copy.unlink()
    _play(model, "-", 0)
    bpy.context.view_layer.update()
    model["sha256"] = sha
    return model


def remove_model(model):
    blocks = [obj.data for obj in model["objects"] if obj.data is not None]
    bpy.data.batch_remove(model["objects"])
    bpy.data.batch_remove([block for block in blocks if block.users == 0])


# ---------------------------------------------------------------- hand


def turn(bone, axis, degrees):
    """`motion.Rig.turn`: rotate a pose bone about an armature-space axis through its head."""
    local = bone.bone.matrix_local.to_quaternion().inverted() @ axis
    bone.rotation_quaternion = bone.rotation_quaternion @ Quaternion(local, math.radians(degrees))


def pose_hand(armature, side, pose):
    """`motion.Rig.hand` on a reset hand: knuckle second angle, then each joint's flexion delta from rest."""
    bones = armature.pose.bones
    for name in digits.bone_names(side):
        bones[name].rotation_mode = "QUATERNION"
        bones[name].rotation_quaternion = Quaternion()
    s = SIGN[side]
    joints, seconds = hand_poses.deltas(hand_poses.clamp(pose))
    for digit, angle in seconds:
        if angle:
            turn(bones[f"{digit}_01_{side}"], Vector(digits.axis_to_world(digits.secondary_axis(digit), s)), angle)
    for digit, joint, delta in joints:
        if delta:
            axis = Vector(digits.axis_to_world(digits.flexion_axis(digit, joint), s))
            turn(bones[f"{digit}_{joint + 1:02d}_{side}"], axis, delta)


def scaled(pose, scales):
    """The pose with each digit's three flexions (not its spread or opposition) multiplied by its scale."""
    return {d: (v[0], *(f * scales.get(d, 1.0) for f in v[1:])) for d, v in pose.items()}


def pad_direction(armature, digit, side):
    """Rest direction the end phalanx's pad faces: where its tip moves when it flexes (axis x bone)."""
    bone = armature.data.bones[f"{digit}_03_{side}"]
    along = (bone.tail_local - bone.head_local).normalized()
    axis = Vector(digits.axis_to_world(digits.flexion_axis(digit, 2), SIGN[side]))
    return axis.cross(along).normalized()


def hand_sample(body, armature, side, palm):
    """Hand-skin vertices of one side with their dominant joint, digit and pad flag (rest geometry)."""
    names = [f"hand_{side}"] + digits.bone_names(side)
    missing = [n for n in names if n not in body.vertex_groups]
    if missing:
        raise SystemExit(f"{body.name}: no vertex groups {missing[:3]}...; not a humanoid_v2 body")
    groups = {body.vertex_groups[n].index: n for n in names}
    pads = {d: pad_direction(armature, d, side) for d in digits.DIGITS}
    normal = palm.col[2].xyz
    to_world = body.matrix_world.to_3x3()
    index, joint, digit, pad = [], [], [], []
    for v in body.data.vertices:
        weights = {groups[g.group]: g.weight for g in v.groups if g.group in groups}
        if sum(weights.values()) <= 0.5:
            continue
        name = max(weights, key=weights.get)
        owner = "palm" if name.startswith("hand_") else name.split("_")[0]
        facing = (to_world @ v.normal).normalized()
        is_pad = facing.dot(normal) > 0.5 if owner == "palm" else (
            name.endswith(f"_03_{side}") and facing.dot(pads[owner]) > 0.5)
        index.append(v.index)
        joint.append(name)
        digit.append(owner)
        pad.append(is_pad)
    return {"side": side, "index": np.array(index), "joint": np.array(joint), "digit": np.array(digit),
            "pad": np.array(pad), "tris": hand_triangles(body, index)}


def hand_triangles(body, index):
    """Body triangles whose three corners are all hand-skin vertices, indexed into the sample."""
    body.data.calc_loop_triangles()
    position = {v: i for i, v in enumerate(index)}
    return [[position[v] for v in t.vertices] for t in body.data.loop_triangles
            if all(v in position for v in t.vertices)]


def posed_points(body, indices):
    """World positions of the evaluated (skinned, posed) body vertices."""
    bpy.context.view_layer.update()
    evaluated = body.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = evaluated.to_mesh()
    coords = np.empty(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", coords)
    evaluated.to_mesh_clear()
    world = np.array(body.matrix_world)
    points = coords.reshape(-1, 3)[indices]
    return points @ world[:3, :3].T + world[:3, 3]


def palm_local(points, palm):
    """Points in the body palm frame, homogeneous, so a weapon-side frame maps them in one product."""
    inverse = np.array(palm.inverted())
    return np.c_[points, np.ones(len(points))] @ inverse.T


def palm_skin_mm(body, palm):
    """Signed distance of the palm socket origin to the body skin (face normal sign; negative under the skin)."""
    verts, tris = triangles_of([body])
    tree = BVHTree.FromPolygons(verts.tolist(), tris.tolist(), all_triangles=True)
    origin = palm.translation
    location, normal, _, distance = tree.find_nearest(origin)
    return round(distance * 1000.0 * (-1.0 if (origin - location).dot(normal) < 0.0 else 1.0), 2)


# ---------------------------------------------------------------- weapon surface


def triangles_of(objects, frame=None):
    """Evaluated triangles of `objects` as vertex and index arrays, optionally in `frame`'s space."""
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    to_frame = frame.inverted() if frame is not None else Matrix()
    verts, tris = [], []
    for obj in objects:
        if obj.type != "MESH":
            continue
        evaluated = obj.evaluated_get(graph)
        mesh = evaluated.to_mesh()
        mesh.calc_loop_triangles()
        base = len(verts)
        matrix = to_frame @ evaluated.matrix_world
        verts.extend(tuple(matrix @ v.co) for v in mesh.vertices)
        tris.extend(tuple(base + i for i in t.vertices) for t in mesh.loop_triangles)
        evaluated.to_mesh_clear()
    return np.array(verts, dtype=float).reshape(-1, 3), np.array(tris, dtype=np.int64).reshape(-1, 3)


def welded(verts, tris):
    """Triangles re-indexed so coincident vertices (UV and normal seams split them in glTF) share one index."""
    _, weld = np.unique(np.round(verts / 1e-5).astype(np.int64), axis=0, return_inverse=True)
    return weld.reshape(-1)[tris]


def edges_of(welded_tris):
    """Unique edges of welded triangles, as sorted index pairs."""
    pairs = np.concatenate([welded_tris[:, [0, 1]], welded_tris[:, [1, 2]], welded_tris[:, [2, 0]]])
    return np.sort(pairs, axis=1)


def parts_of(welded_tris):
    """Connected parts of welded triangles, each with its closedness.

    A part is closed when every edge is used by an even number of its triangles; ray parity is only
    meaningful for closed parts.
    """
    welded = welded_tris
    parent = list(range(int(welded.max()) + 1 if len(welded) else 0))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    for a, b, c in welded:
        for x, y in ((a, b), (a, c)):
            rx, ry = find(x), find(y)
            if rx != ry:
                parent[ry] = rx
    roots = np.array([find(a) for a in welded[:, 0]])
    parts = []
    for root in np.unique(roots):
        members = np.flatnonzero(roots == root)
        _, counts = np.unique(edges_of(welded[members]), axis=0, return_counts=True)
        parts.append((members, bool((counts % 2 == 0).all())))
    return parts


class Surface:
    """Signed distance to a weapon mesh built from closed parts that may overlap (a trigger set into a stock).

    A point is inside when it is inside any part whose box contains it, by three-ray parity on that part
    alone, so overlapping parts never cancel each other's crossings. The depth is the largest distance to
    the surface of a part that contains the point (a lower bound of the distance out of their union);
    outside every part, the distance is the nearest triangle of the whole mesh.
    """

    def __init__(self, verts, tris):
        self.triangles = len(tris)
        self.tree = BVHTree.FromPolygons(verts.tolist(), tris.tolist(), all_triangles=True)
        joined = welded(verts, tris)
        corner = np.zeros(int(joined.max()) + 1, dtype=np.int64)
        corner[joined.ravel()] = tris.ravel()  # one original vertex per welded index
        # Every edge once, as a segment: a thin part's only trace between hand vertices.
        self.edges = verts[corner[np.unique(edges_of(joined), axis=0)]]
        self.parts = []
        for members, closed in parts_of(joined):
            used, local = np.unique(tris[members], return_inverse=True)
            points = verts[used]
            tree = BVHTree.FromPolygons(points.tolist(), local.reshape(-1, 3).tolist(), all_triangles=True)
            self.parts.append({"tree": tree, "closed": closed, "lo": points.min(0) - 1e-6, "hi": points.max(0) + 1e-6})
        self.lo = np.array([part["lo"] for part in self.parts])
        self.hi = np.array([part["hi"] for part in self.parts])
        self.open_parts = sum(not part["closed"] for part in self.parts)

    @staticmethod
    def _inside(part, point):
        tree = part["tree"]
        if not part["closed"]:  # parity is meaningless on an open part: its nearest face decides
            location, normal, _, _ = tree.find_nearest(point)
            return (point - location).dot(normal) < 0.0
        votes = 0
        for direction in PARITY_RAYS:
            origin, hits = point, 0
            while hits < 256:
                location = tree.ray_cast(origin, direction, 4.0)[0]
                if location is None:
                    break
                hits += 1
                origin = location + direction * 6e-6
            votes += hits % 2
        return votes >= 2

    def signed(self, points, reach=FAR_M):
        """Signed distance (m, negative inside; capped at `reach`) of each point, and how often the plain
        nearest-face normal test of the whole mesh would have given the other sign (a diagnostic of concave
        corners and overlapping parts)."""
        xyz = np.asarray(points)[:, :3]
        boxed = np.all((xyz[:, None, :] >= self.lo[None]) & (xyz[:, None, :] <= self.hi[None]), axis=2)
        result = np.full(len(xyz), reach)
        disagreements = 0
        for i, row in enumerate(xyz):
            point = Vector(row)
            depths = [part["tree"].find_nearest(point)[3] for k in np.flatnonzero(boxed[i])
                      if self._inside(part := self.parts[k], point)]
            location, normal, _, distance = self.tree.find_nearest(point, reach)
            if depths:
                result[i] = -max(depths)
            elif location is not None:
                result[i] = distance
            if location is not None:
                disagreements += ((point - location).dot(normal) < 0.0) != bool(depths)
        return result, disagreements


def weapon_palm_frame(weapon, profile, role, roll=0.0):
    """The palm frame a hand takes on this weapon (Blender, asset space) and where it came from: the socket's
    point (else the profile's `at`) with the profile's orientation, turned `roll` degrees round its grip."""
    to_asset = weapon["root"].matrix_world.inverted()
    palm = profile["palms"][role]
    socket = weapon["sockets"].get(f"socket_hand_{role}")
    at = palm["at"]
    if socket is not None and not isinstance(at, (str, list)):
        origin = (to_asset @ socket.matrix_world).translation
        source = f"socket_hand_{role} point, profile palms.{role} frame"
    elif isinstance(at, str):
        anchor = weapon["sockets"].get(at) or weapon["sockets"].get(f"socket_{at}")
        if anchor is None:
            return None, f"no socket_hand_{role}; profile palms.{role}.at names `{at}`, absent from the GLB"
        origin = (to_asset @ anchor.matrix_world).translation
        source = f"profile palms.{role} at {anchor.name.split('.')[0]}"
    else:
        origin, source = to_blender(at), f"profile palms.{role} at {at}"
    frame = palm_matrix(origin, to_blender(palm["normal"]), to_blender(palm["fingers"]))
    grip = palm.get("grip")
    if grip and roll:
        axis = to_blender(grip["axis"]).normalized()
        centre = origin + frame.col[2].xyz * grip["radius"]
        turn_about = Quaternion(axis, math.radians(roll)).to_matrix().to_4x4()
        frame = Matrix.Translation(centre) @ turn_about @ Matrix.Translation(-centre) @ frame
        source += f", rolled {roll:+.0f} deg"
    return frame, source


def in_weapon(local, weapon_frame, delta=None):
    """Palm-local hand points expressed in the weapon asset frame, the socket corrected by `delta`."""
    frame = weapon_frame @ delta if delta is not None else weapon_frame
    return local @ np.array(frame).T


def skin_crossings(surface, sample, points):
    """Weapon edges that cut through the posed hand skin, by the joint they cross.

    Vertices alone miss a thin part (a bowstring, a trigger blade) that passes between hand vertices; an edge
    of the weapon crossing a hand-skin triangle shows it. Diagnostic only: ART-015-I02 is about vertices.
    """
    skin = BVHTree.FromPolygons(points[:, :3].tolist(), sample["tris"], all_triangles=True)
    crossed = {}
    for a, b in surface.edges:
        start, along = Vector(a), Vector(b - a)
        if along.length < 1e-9:
            continue
        hit = skin.ray_cast(start, along.normalized(), along.length)
        if hit[0] is not None:
            joint = str(sample["joint"][sample["tris"][hit[2]][0]])
            crossed[joint] = crossed.get(joint, 0) + 1
    return dict(sorted(crossed.items(), key=lambda kv: -kv[1]))


# ---------------------------------------------------------------- metrics


def share(flags, places=3):
    return round(float(flags.mean()), places) if len(flags) else 0.0


def hand_metrics(sample, distance):
    """Penetration, contact and per-digit clearance of one posed hand (millimetres)."""
    mm = distance * 1000.0
    deepest = int(np.argmin(mm))
    pads = sample["pad"]
    deep = mm < -DEEP_MM
    by_joint = {}
    for name in sample["joint"][deep]:
        by_joint[str(name)] = by_joint.get(str(name), 0) + 1
    digit_min = {d: round(float(mm[sample["digit"] == d].min()), 2) for d in ("palm",) + digits.DIGITS}
    tips = {d: share(np.abs(mm[pads & (sample["digit"] == d)]) <= CONTACT_MM, 2) for d in digits.DIGITS}
    palm_pad = pads & (sample["digit"] == "palm")
    return {
        "max_depth_mm": round(max(0.0, -float(mm[deepest])), 2),
        "deepest_joint": str(sample["joint"][deepest]) if mm[deepest] < 0.0 else None,
        "deep_vertices": int(deep.sum()),
        "deep_by_joint": dict(sorted(by_joint.items(), key=lambda kv: -kv[1])),
        "penetrating_vertices": int((mm < 0.0).sum()),
        "hand_vertices": int(len(mm)),
        "coverage": share(np.abs(mm[pads]) <= CONTACT_MM),
        "pad_vertices": int(pads.sum()),
        "palm_pad_coverage": share(np.abs(mm[palm_pad]) <= CONTACT_MM),
        "tip_pad_coverage": tips,
        "digit_min_mm": digit_min,
        "pass": bool(-mm[deepest] <= DEEP_MM),
    }


def search_cost(mm, pads, regular):
    """Search objective: a violation of the 2 mm limit dominates, then lost pad contact, then depth and size."""
    depth = max(0.0, -float(mm.min()))
    coverage = float((np.abs(mm[pads]) <= CONTACT_MM).mean()) if pads.any() else 0.0
    return 10.0 * max(0.0, depth - DEEP_MM) + 0.2 * depth + 6.0 * (1.0 - coverage) + regular


def regularity(tn, tf, roll, scales):
    """Prefer the smallest correction among equals: about 0.3 for a full default step of each kind."""
    return (0.3 * (abs(tn) + abs(tf)) / 6.0 + 0.3 * abs(roll) / 8.0
            + 0.5 * sum(abs(k - 1.0) for k in scales.values()) / 0.15)


# ---------------------------------------------------------------- correction search


def flex_positions(body, armature, sample, palm, pose):
    """Palm-local hand points with every digit's flexion scaled by each of `FLEX_SCALES`."""
    result = {}
    for k in FLEX_SCALES:
        pose_hand(armature, sample["side"], scaled(pose, {d: k for d in digits.DIGITS}))
        result[k] = palm_local(posed_points(body, sample["index"]), palm)
    pose_hand(armature, sample["side"], pose)
    return result


def assemble(per_scale, sample, scales):
    """Per vertex, the distance (or point) taken at its own digit's scale; palm vertices at scale 1."""
    out = per_scale[1.0].copy()
    for d, k in scales.items():
        mask = sample["digit"] == d
        out[mask] = per_scale[k][mask]
    return out


def best_scales(surface, sample, weapon_frame, positions, delta, tn, tf, roll):
    """Coordinate descent over the per-digit flexion scales at one socket correction."""
    distance = {k: surface.signed(in_weapon(p, weapon_frame, delta))[0] for k, p in positions.items()}
    scales = {d: 1.0 for d in digits.DIGITS}

    def cost(trial):
        return search_cost(assemble(distance, sample, trial) * 1000.0, sample["pad"], regularity(tn, tf, roll, trial))

    for _ in range(2):
        for d in digits.DIGITS:
            scales[d] = min(FLEX_SCALES, key=lambda k: cost({**scales, d: k}))
    return scales, cost(scales)


def rigid_grid(surface, sample, weapon_frame, points, scales, reach, centre=(0.0, 0.0, 0.0), span=None):
    """Socket corrections on a 5 x 5 x 5 grid of half-width `span` around `centre`, kept inside ±`reach`,
    each scored with fixed flexion scales; best first."""
    (shift_mm, roll_deg), (span_mm, span_deg) = reach, span or reach
    clamp = lambda value, limit: min(limit, max(-limit, value))  # noqa: E731
    ranked = []
    for tn in {clamp(centre[0] + span_mm * f, shift_mm) for f in STEPS}:
        for tf in {clamp(centre[1] + span_mm * f, shift_mm) for f in STEPS}:
            for roll in {clamp(centre[2] + span_deg * f, roll_deg) for f in STEPS}:
                mm = surface.signed(in_weapon(points, weapon_frame, correction(tn, tf, roll)))[0] * 1000.0
                ranked.append((search_cost(mm, sample["pad"], regularity(tn, tf, roll, scales)), tn, tf, roll))
    return sorted(ranked)


def suggest(surface, body, armature, sample, palm, weapon_frame, pose, reach):
    """Socket correction and per-digit flexion scales that minimise `search_cost`, with the hand measured there.

    The coarse grid's three best corrections each get a flexion descent; the best pair is then refined on a
    grid of half the spacing around it with its scales fixed.
    """
    positions = flex_positions(body, armature, sample, palm, pose)
    unit = {d: 1.0 for d in digits.DIGITS}
    candidates = []
    for _, tn, tf, roll in rigid_grid(surface, sample, weapon_frame, positions[1.0], unit, reach)[:3]:
        scales, cost = best_scales(surface, sample, weapon_frame, positions, correction(tn, tf, roll), tn, tf, roll)
        candidates.append((cost, tn, tf, roll, scales))
    _, tn, tf, roll, scales = min(candidates, key=lambda c: c[0])
    half = (reach[0] / 2.0, reach[1] / 2.0)
    _, tn, tf, roll = rigid_grid(surface, sample, weapon_frame, assemble(positions, sample, scales), scales, reach,
                                 (tn, tf, roll), half)[0]
    pose_hand(armature, sample["side"], scaled(pose, scales))
    local = palm_local(posed_points(body, sample["index"]), palm)
    pose_hand(armature, sample["side"], pose)
    in_frame = in_weapon(local, weapon_frame, correction(tn, tf, roll))
    distance, overruled = surface.signed(in_frame)
    after = {**hand_metrics(sample, distance), "normal_test_disagreements": overruled,
             "weapon_edges_crossing_skin": skin_crossings(surface, sample, in_frame)}
    return {**correction_record(weapon_frame, tn, tf, roll, reach), "flex_scale": scales, "after": after}


def correction_record(weapon_frame, tn, tf, roll, reach):
    """A socket correction in palm terms and in the weapon asset frame, with the corrected palm frame."""
    corrected = weapon_frame @ correction(tn, tf, roll)
    return {
        "socket_delta_palm": {"along_normal_mm": round(tn, 2), "along_fingers_mm": round(tf, 2),
                              "roll_about_fingers_deg": round(roll, 2)},
        "socket_delta_asset": {"translate_m": to_gltf(corrected.translation - weapon_frame.translation, 4),
                               "rotate_deg": round(roll, 2), "about_axis": to_gltf(-weapon_frame.col[1].xyz, 3)},
        "corrected_frame_asset": frame_asset(corrected),
        "at_grid_edge": max(abs(tn), abs(tf)) >= reach[0] or abs(roll) >= reach[1],
    }


# ---------------------------------------------------------------- render


class Gallery:
    """Workbench close-ups of a posed hand on a rigidly placed weapon copy, contact-coloured."""

    def __init__(self, body):
        scene = bpy.context.scene
        scene.render.engine = "BLENDER_WORKBENCH"
        scene.render.resolution_x, scene.render.resolution_y = PANEL
        scene.render.image_settings.file_format = "PNG"
        scene.display.shading.light = "STUDIO"
        scene.display.shading.color_type = "VERTEX"
        scene.display.shading.show_object_outline = True
        scene.world = scene.world or bpy.data.worlds.new("contact")
        scene.world.color = (0.05, 0.05, 0.06)
        self.camera = bpy.data.objects.new("contact camera", bpy.data.cameras.new("contact camera"))
        self.camera.data.type = "ORTHO"
        self.camera.data.ortho_scale = 0.24
        self.camera.data.clip_start, self.camera.data.clip_end = 0.01, 4.0
        scene.collection.objects.link(self.camera)
        scene.camera = self.camera
        self.body = body
        self.colors = body.data.color_attributes.new("contact", "BYTE_COLOR", "POINT")
        body.data.color_attributes.active_color = self.colors
        self._mask(body)
        self.label = bpy.data.objects.new("contact label", bpy.data.curves.new("contact label", "FONT"))
        self.label.data.size = 0.0072
        self.label.parent = self.camera
        self.label.location = (-0.115, 0.078, -0.3)
        self.label.show_in_front = True
        scene.collection.objects.link(self.label)

    @staticmethod
    def _mask(body):
        """Show only both forearms and hands, so the torso never hides a grip."""
        group = body.vertex_groups.new(name="contact_view")
        keep = {body.vertex_groups[n].index for side in "lr"
                for n in [f"forearm_{side}", f"hand_{side}"] + digits.bone_names(side)}
        for v in body.data.vertices:
            if sum(g.weight for g in v.groups if g.group in keep) > 0.3:
                group.add([v.index], 1.0, "REPLACE")
        mask = body.modifiers.new("contact view", "MASK")
        mask.vertex_group = group.name
        mask.show_viewport = False  # measurements read the viewport depsgraph, which must keep every vertex

    def paint(self, sample, distance):
        mm = distance * 1000.0
        colors = np.tile(SKIN, (len(self.body.data.vertices), 1))
        rows = sample["index"]
        colors[rows[sample["pad"] & (np.abs(mm) <= CONTACT_MM)]] = PAD_TEAL
        colors[rows[(mm < 0.0) & (mm >= -DEEP_MM)]] = SHALLOW_AMBER
        colors[rows[mm < -DEEP_MM]] = DEEP_RED
        self.colors.data.foreach_set("color_srgb", colors.ravel())
        self.body.data.update()

    @staticmethod
    def dress(weapon):
        """Flat weapon tint, plus a wireframe modifier the palm-side view turns on to see through the weapon."""
        weapon["wires"] = []
        for obj in weapon["objects"]:
            if obj.type != "MESH":
                continue
            attribute = obj.data.color_attributes.new("contact", "BYTE_COLOR", "POINT")
            attribute.data.foreach_set("color_srgb", WEAPON_TINT * len(obj.data.vertices))
            obj.data.color_attributes.active_color = attribute
            wire = obj.modifiers.new("contact wire", "WIREFRAME")
            wire.thickness = 0.0012
            wire.show_viewport = False  # measurements read the viewport depsgraph
            weapon["wires"].append(wire)

    @staticmethod
    def markers(points):
        """Small red octahedra at the given world points, drawn in front of everything."""
        verts, faces = [], []
        for p in points:
            base = len(verts)
            verts.extend(Vector(p) + Vector(o) * 0.0016 for o in
                         ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)))
            faces.extend(tuple(base + i for i in f) for f in
                         ((0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)))
        mesh = bpy.data.meshes.new("contact markers")
        mesh.from_pydata(verts, [], faces)
        attribute = mesh.color_attributes.new("contact", "BYTE_COLOR", "POINT")
        attribute.data.foreach_set("color_srgb", DEEP_RED * len(verts))
        mesh.color_attributes.active_color = attribute
        obj = bpy.data.objects.new("contact markers", mesh)
        obj.show_in_front = True
        bpy.context.scene.collection.objects.link(obj)
        return obj

    def shoot(self, palm, side, view, path, text):
        """One panel: `back` sees the back of the hand, `palm` the palm side through the wire weapon."""
        thumb = palm.col[0].xyz * (1.0 if side == "l" else -1.0)
        normal, wrist = palm.col[2].xyz, palm.col[1].xyz
        direction = (-0.85 * normal + 0.35 * thumb + 0.25 * wrist) if view == "back" else (
            0.80 * normal + 0.45 * thumb + 0.25 * wrist)
        target = palm.translation - wrist * 0.035
        self.camera.location = target + direction.normalized() * 1.0
        self.camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        self.label.data.body = text
        bpy.context.scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)

    def panel(self, weapon, case, view, path):
        """Place the weapon copy on the case's hand, colour the contact and render one view."""
        weapon["root"].matrix_world = case["palm"] @ case["weapon_frame"].inverted()
        for wire in weapon["wires"]:
            wire.show_render = view == "palm"
        self.paint(case["sample"], case["distance"])
        markers = self.markers(case["deep_points"])
        self.shoot(case["palm"], case["sample"]["side"], view, path, f"[{view} view] {case['title']}")
        bpy.data.meshes.remove(markers.data)

    def sheet(self, weapon, cases, out, scratch):
        """Render every case from both views and tile them into one PNG (cases as rows)."""
        self.dress(weapon)
        rows = []
        for n, case in enumerate(cases):
            tiles = []
            for view in ("back", "palm"):
                path = Path(scratch) / f"panel-{n}-{view}.png"
                self.panel(weapon, case, view, path)
                image = bpy.data.images.load(str(path))
                pixels = np.empty(PANEL[0] * PANEL[1] * 4, dtype=np.float32)
                image.pixels.foreach_get(pixels)
                tiles.append(pixels.reshape(PANEL[1], PANEL[0], 4))
                bpy.data.images.remove(image)
                path.unlink()
            rows.append(np.concatenate(tiles, axis=1))
        sheet = np.concatenate(rows[::-1], axis=0)  # Blender images start at the bottom row
        image = bpy.data.images.new("contact sheet", sheet.shape[1], sheet.shape[0], alpha=True)
        image.pixels.foreach_set(sheet.ravel())
        image.filepath_raw = str(out)
        image.file_format = "PNG"
        image.save()
        bpy.data.images.remove(image)
        weapon["root"].matrix_world = Matrix()


# ---------------------------------------------------------------- weapon run


def measure_hand(human, weapon, surface, profile, role, options, roll=0.0):
    """Pose one hand with its grip, place the weapon frame on its palm and measure (optionally search)."""
    primary = profile["primary_hand"][0]
    side = primary if role == "primary" else {"l": "r", "r": "l"}[primary]
    weapon_frame, source = weapon_palm_frame(weapon, profile, role, roll)
    pose_name = profile["grip"][role]
    record = {"side": side, "pose": pose_name, "frame_source": source}
    if weapon_frame is None:
        return {**record, "checked": False}, None
    body, armature = human["body"], human["armature"]
    palm = rigid(human["sockets"][f"socket_palm_{side}"].matrix_world)
    sample = hand_sample(body, armature, side, palm)
    pose = hand_poses.POSES[pose_name]
    pose_hand(armature, side, pose)
    world = posed_points(body, sample["index"])
    in_frame = in_weapon(palm_local(world, palm), weapon_frame)
    distance, overruled = surface.signed(in_frame)
    gap = surface.signed(np.array([[*weapon_frame.translation, 1.0]]), reach=10.0)[0][0]
    record.update({"checked": True, "frame_asset": frame_asset(weapon_frame), **hand_metrics(sample, distance),
                   "palm_gap_mm": round(float(gap) * 1000.0, 2), "palm_origin_skin_mm": palm_skin_mm(body, palm),
                   "normal_test_disagreements": overruled, "weapon_edges_crossing_skin": skin_crossings(
                       surface, sample, in_frame)})
    if options.suggest:
        record["suggestion"] = suggest(surface, body, armature, sample, palm, weapon_frame, pose, options.search_range)
    case = {"palm": palm, "weapon_frame": weapon_frame, "sample": sample, "distance": distance,
            "deep_points": world[distance * 1000.0 < -DEEP_MM],
            "title": f"{role} hand {side.upper()} {pose_name}\nmax {record['max_depth_mm']} mm "
                     f"({record['deepest_joint'] or '-'}), >2 mm: {record['deep_vertices']} vertices, "
                     f"pad coverage {record['coverage']:.2f}"}
    return record, case


def measure_weapon(human, asset_id, key, path, profile, options, scratch, gallery):
    weapon = import_model(path, scratch)
    surface = Surface(*triangles_of(weapon["objects"], weapon["root"].matrix_world))
    record = {"asset_id": asset_id, "profile_key": key, "family": profile["family"], "lod0": str(path),
              "lod0_sha256": weapon["sha256"],
              "lod0_triangles": surface.triangles, "parts": len(surface.parts), "open_parts": surface.open_parts,
              "palm_sockets": sorted(n for n in weapon["sockets"] if n.startswith("socket_hand_")), "hands": {}}
    cases = []
    for role in ROLES:
        record["hands"][role], case = measure_hand(human, weapon, surface, profile, role, options)
        if case is not None:
            cases.append({**case, "title": f"{asset_id} {case['title']}"})
        report_line(asset_id, role, record["hands"][role])
        grip = profile["palms"][role].get("grip")
        if options.roll_ends and grip and record["hands"][role]["checked"]:
            ends = {}
            for roll in grip["roll"]:
                if roll:
                    ends[f"{roll:+.0f}"], _ = measure_hand(human, weapon, surface, profile, role, options, roll)
                    report_line(f"{asset_id} roll {roll:+.0f}", role, ends[f"{roll:+.0f}"])
            record["hands"][role]["roll_ends"] = ends
    if gallery is not None and cases:
        out = options.render / f"{asset_id}.png" if options.all else options.render
        gallery.sheet(weapon, cases, out, scratch)
        record["render"] = str(out)
    remove_model(weapon)
    return record


def report_line(asset_id, role, hand):
    if not hand["checked"]:
        print(f"[hand_contact] {asset_id} {role}: not checked ({hand['frame_source']})")
        return
    verdict = "PASS" if hand["pass"] else "FAIL"
    print(f"[hand_contact] {asset_id} {role} {hand['side']} {hand['pose']}: {verdict} max {hand['max_depth_mm']} mm "
          f"at {hand['deepest_joint']}, >2 mm {hand['deep_vertices']}/{hand['hand_vertices']}, "
          f"coverage {hand['coverage']}, palm gap {hand['palm_gap_mm']} mm")
    if "suggestion" in hand:
        s = hand["suggestion"]
        print(f"[hand_contact]   suggest {s['socket_delta_palm']} flex {s['flex_scale']} -> "
              f"max {s['after']['max_depth_mm']} mm, coverage {s['after']['coverage']}")


# ---------------------------------------------------------------- summary


def table(summary):
    """A small markdown table of the summary."""
    lines = ["| weapon | lod0 sha256 | hand | pose | frame | max depth mm (joint) | >2 mm | coverage | palm gap mm "
             "| min mm palm/T/I/M/R/P | I02 |", "|" + " --- |" * 11]
    for w in summary["weapons"]:
        for role, h in w["hands"].items():
            if not h["checked"]:
                lines.append(f"| {w['asset_id']} | {w['lod0_sha256'][:12]} | {role} {h['side']} | {h['pose']} "
                             f"| {h['frame_source']} | | | | | | not checked |")
                continue
            mins = "/".join(f"{h['digit_min_mm'][d]:.1f}" for d in ("palm",) + digits.DIGITS)
            lines.append(f"| {w['asset_id']} | {w['lod0_sha256'][:12]} | {role} {h['side']} | {h['pose']} "
                         f"| {h['frame_source']} | {h['max_depth_mm']} ({h['deepest_joint'] or '-'}) "
                         f"| {h['deep_vertices']}/{h['hand_vertices']} | {h['coverage']} | {h['palm_gap_mm']} "
                         f"| {mins} | {'pass' if h['pass'] else 'FAIL'} |")
    return "\n".join(lines) + "\n"


def load_human(character, scratch):
    path = Path(character) if character.endswith(".glb") else ROOT / "assets" / "characters" / character / "lod0.glb"
    human = import_model(path, scratch)
    human["body"] = next(o for o in human["objects"] if o.type == "MESH" and o.vertex_groups)
    human["path"] = path
    return human


def options_from(argv):
    parser = argparse.ArgumentParser(prog="hand_contact.py", description=__doc__.split("\n")[0])
    parser.add_argument("--character", default="human_base", help="character id under assets/characters or a .glb")
    parser.add_argument("--weapon", action="append", default=[], help="weapon asset id or profile key (repeatable)")
    parser.add_argument("--glb", type=Path, help="measure this lod0 file instead of the published one (one --weapon)")
    parser.add_argument("--all", action="store_true", help="every weapon of the client table with a lod0.glb")
    parser.add_argument("--suggest", action="store_true", help="search a socket correction and flexion scales")
    parser.add_argument("--search-range", type=lambda text: tuple(float(x) for x in text.split(",")),
                        default=(6.0, 8.0), metavar="MM,DEG", help="half-width of the correction grid (6,8)")
    parser.add_argument("--profiles", type=Path, default=PROFILES, help="weapons.json to read (an authoring draft)")
    parser.add_argument("--flex-scales", type=lambda text: tuple(float(x) for x in text.split(",")),
                        default=FLEX_SCALES, metavar="S,...", help="digit flexion scales --suggest tries")
    parser.add_argument("--roll-ends", action="store_true", help="also measure both ends of each palm's grip roll")
    parser.add_argument("--render", type=Path, help="PNG path (one weapon) or directory (--all)")
    parser.add_argument("--json", type=Path, help="summary JSON path (default: stdout)")
    parser.add_argument("--table", type=Path, help="markdown table path")
    options = parser.parse_args(argv)
    if not options.all and not options.weapon:
        parser.error("name --weapon or --all")
    if options.glb and (options.all or len(options.weapon) != 1):
        parser.error("--glb needs exactly one --weapon")
    return options


def main():
    global FLEX_SCALES
    options = options_from(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    FLEX_SCALES = tuple(sorted({*options.flex_scales, 1.0}))
    profiles = profile_table(options.profiles)
    wanted = targets(options, profiles)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scratch = tempfile.mkdtemp(prefix="hand-contact-", dir=options.json.parent if options.json else None)
    try:
        human = load_human(options.character, scratch)
        gallery = None
        if options.render:
            (options.render if options.all else options.render.parent).mkdir(parents=True, exist_ok=True)
            gallery = Gallery(human["body"])
        summary = {"contract": "ART-015-I02", "tool": "tools/assets/previews/hand_contact.py",
                   "character": {"id": options.character, "lod0_sha256": human["sha256"]},
                   "thresholds_mm": {"deep": DEEP_MM, "contact": CONTACT_MM}, "weapons": []}
        for asset_id, key, path in wanted:
            if key is None or not path.exists():
                print(f"[hand_contact] {asset_id}: no presentation profile or no {path}; skipped")
                continue
            summary["weapons"].append(measure_weapon(human, asset_id, key, path, profiles[key], options, scratch,
                                                     gallery))
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
    text = json.dumps(summary, indent=1) + "\n"
    if options.json:
        options.json.write_text(text)
    else:
        print(text)
    if options.table:
        options.table.write_text(table(summary))


if __name__ == "__main__":
    main()
