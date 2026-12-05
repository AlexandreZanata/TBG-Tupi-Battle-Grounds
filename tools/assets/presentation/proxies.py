"""Export the runtime clearance proxies of humans and held weapons (ART-015 V2, body clearance).

The client keeps a held weapon out of its holder's body with a handful of capsules instead of mesh
collision. This script measures them on the published near models so they follow each body's real
build and each weapon's real shape:

- a human gets capsules for the abdomen, the chest (two side by side, so the cross-section is an
  ellipse rather than a tube), the neck, the head, both upper arms, forearms and thighs; each end
  is a point in a named bone's rest frame, so the capsule follows the skeleton at runtime;
- a weapon gets a chain of capsules along its main axis (its stock and barrel, its stave), a slab
  whose cross-section is much wider than deep (a crossbow prod) lying across the axis instead.

Radii are robust extents (a high percentile, not the maximum), so a strap or a lock screw does not
inflate a whole capsule; the coverage line printed per asset says what share of vertices lies inside.

    python3 tools/assets/presentation/proxies.py           # write assets/presentation/proxies.json
    python3 tools/assets/presentation/proxies.py --check   # fail if the file is stale
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "assets"
OUT = ASSETS / "presentation" / "proxies.json"
HUMANS = ("human_base", "frontier_soldier", "relic_scout", "farmer_grower", "farmer_storekeeper", "farmer_carter")
WEAPONS = (
    "besta_tupi",
    "carabina_explorador",
    "mosquete_cacador_alfa",
    "bacamarte_silex",
    "pistola_silex_dupla",
    "arco_explorador",
    "arco_longo_ipe",
    "besta_aprendiz",
    "bacamarte_aprendiz",
)
# A body vertex belongs to a capsule when its weights on the capsule's bones sum above this.
OWNED = 0.5
# Robust extent: the share of a capsule's vertices its radius must enclose.
PERCENTILE = 96.0
# Slabs along a weapon's main axis; a slab wider than this ratio lies across the axis.
SLABS = 5
ACROSS = 2.5
# Thin moving parts (an arrow, a string, a ramrod) travel with the stroke; the rigid body clears the holder.
MOVING = ("bow_string", "bow_arrow", "crossbow_string", "crossbow_bolt", "ramrod")

# name, (bone, end) a, (bone, end) b, owning bones. `end` is "origin" or "tip" (the child bone's origin).
BODY = (
    ("abdomen", ("spine_01", "origin"), ("spine_03", "origin"), ("spine_01", "spine_02")),
    ("chest", ("spine_03", "origin"), ("neck", "origin"), ("spine_03",)),
    ("neck", ("neck", "origin"), ("head", "origin"), ("neck",)),
    ("head", ("head", "origin"), ("head", "top"), ("head",)),
    ("upperarm_l", ("upperarm_l", "origin"), ("forearm_l", "origin"), ("upperarm_l",)),
    ("upperarm_r", ("upperarm_r", "origin"), ("forearm_r", "origin"), ("upperarm_r",)),
    ("forearm_l", ("forearm_l", "origin"), ("hand_l", "origin"), ("forearm_l",)),
    ("forearm_r", ("forearm_r", "origin"), ("hand_r", "origin"), ("forearm_r",)),
    ("thigh_l", ("thigh_l", "origin"), ("shin_l", "origin"), ("thigh_l",)),
    ("thigh_r", ("thigh_r", "origin"), ("shin_r", "origin"), ("thigh_r",)),
)


def _glb(path):
    data = path.read_bytes()
    length = struct.unpack("<I", data[12:16])[0]
    doc = json.loads(data[20:20 + length])
    rest = data[20 + length:]
    chunk = struct.unpack("<I", rest[:4])[0]
    return doc, rest[8:8 + chunk]


def _accessor(doc, blob, index):
    accessor = doc["accessors"][index]
    view = doc["bufferViews"][accessor["bufferView"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[accessor["type"]]
    dtype = {5126: np.float32, 5121: np.uint8, 5123: np.uint16, 5125: np.uint32}[accessor["componentType"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    stride = view.get("byteStride", 0) or width * np.dtype(dtype).itemsize
    raw = np.frombuffer(blob, dtype=np.uint8, count=stride * accessor["count"], offset=start)
    rows = raw.reshape(accessor["count"], stride)[:, : width * np.dtype(dtype).itemsize]
    return rows.copy().view(dtype).reshape(accessor["count"], width).astype(np.float64)


def _matrix(node):
    m = np.eye(4)
    if "matrix" in node:
        return np.array(node["matrix"], dtype=float).reshape(4, 4).T
    x, y, z, w = node.get("rotation", (0.0, 0.0, 0.0, 1.0))
    r = np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ]
    )
    m[:3, :3] = r * np.array(node.get("scale", (1.0, 1.0, 1.0)))
    m[:3, 3] = node.get("translation", (0.0, 0.0, 0.0))
    return m


def _worlds(doc):
    nodes = doc["nodes"]
    parent = {child: index for index, node in enumerate(nodes) for child in node.get("children", ())}
    out = []
    for index in range(len(nodes)):
        m, at = _matrix(nodes[index]), index
        while at in parent:
            at = parent[at]
            m = _matrix(nodes[at]) @ m
        out.append(m)
    return out


def _mesh_points(doc, blob, worlds):
    """Every rendered vertex in the asset frame, with its skin joints and weights when skinned."""
    points, joints, weights = [], [], []
    for index, node in enumerate(doc["nodes"]):
        if "mesh" not in node:
            continue
        for primitive in doc["meshes"][node["mesh"]]["primitives"]:
            attributes = primitive["attributes"]
            local = _accessor(doc, blob, attributes["POSITION"])
            if "skin" in node:
                # A skinned mesh's vertices are in its bind space, which is the asset frame here.
                points.append(local)
                skin = doc["skins"][node["skin"]]["joints"]
                joints.append(np.array(skin)[_accessor(doc, blob, attributes["JOINTS_0"]).astype(int)])
                weights.append(_accessor(doc, blob, attributes["WEIGHTS_0"]))
            else:
                m = worlds[index]
                points.append(local @ m[:3, :3].T + m[:3, 3])
    stacked = np.concatenate(points)
    if joints:
        return stacked, np.concatenate(joints), np.concatenate(weights)
    return stacked, None, None


def _segment_distance(points, a, b):
    axis = b - a
    t = np.clip(((points - a) @ axis) / max(axis @ axis, 1e-12), 0.0, 1.0)
    return np.linalg.norm(points - (a + np.outer(t, axis)), axis=1), t


def _round(values, places=4):
    return [round(float(v), places) for v in values]


def _local(world, point):
    return (np.linalg.inv(world) @ np.append(point, 1.0))[:3]


def _body(character):
    doc, blob = _glb(ASSETS / "characters" / character / "lod0.glb")
    worlds = _worlds(doc)
    names = {node.get("name"): index for index, node in enumerate(doc["nodes"])}
    points, joints, weights = _mesh_points(doc, blob, worlds)
    origin = {name: worlds[names[name]][:3, 3] for name in names}
    head_top = points[:, 1].max()
    capsules, inside = [], np.zeros(len(points), bool)
    for name, (bone_a, end_a), (bone_b, end_b), owners in BODY:
        owned = np.zeros(len(points))
        for owner in owners:
            owned += np.where(joints == names[owner], weights, 0.0).sum(axis=1)
        mine = points[owned > OWNED]
        a = origin[bone_a]
        b = origin[bone_b] if end_b != "top" else np.array([a[0], head_top, a[2]])
        if name in ("chest", "abdomen"):
            capsules.extend(_pair(name, mine, a, b, bone_a, worlds[names[bone_a]]))
            continue
        if end_b == "top":
            # The skull: from its base to the crown, the cap no higher than the top of the hair.
            capsules.extend(_pair(name, mine, a, b, bone_a, worlds[names[bone_a]], top=head_top))
            continue
        # Centre the axis on the flesh it carries (bones sit nearer the back than the middle).
        axis = (b - a) / np.linalg.norm(b - a)
        offset = mine - a
        across = offset - np.outer(offset @ axis, axis)
        shift = np.median(across, axis=0)
        a2, b2 = a + shift, b + shift
        distance, _ = _segment_distance(mine, a2, b2)
        radius = float(np.percentile(distance, PERCENTILE))
        capsules.append(
            {
                "name": name,
                "a": [bone_a, _round(_local(worlds[names[bone_a]], a2))],
                "b": [bone_b, _round(_local(worlds[names[bone_b]], b2))],
                "r": round(radius, 4),
            }
        )
    for capsule in capsules:
        a = worlds[names[capsule["a"][0]]] @ np.append(capsule["a"][1], 1.0)
        b = worlds[names[capsule["b"][0]]] @ np.append(capsule["b"][1], 1.0)
        distance, _ = _segment_distance(points, a[:3], b[:3])
        inside |= distance <= capsule["r"]
    return capsules, float(inside.mean())


def _pair(name, points, a, b, bone, frame, top=None):
    """Two capsules side by side whose union is a body part's elliptical cross-section.

    The pair lies along the cross-section's longer extent (across the shoulders, or front to back
    for a skull with a bun or a back with a pack) and its radius is the shorter half-extent.
    """
    up = (b - a) / np.linalg.norm(b - a)
    forward = np.array([0.0, 0.0, 1.0]) - up * up[2]
    forward /= np.linalg.norm(forward)
    right = np.cross(up, forward)
    x, z = (points - a) @ right, (points - a) @ forward
    lo_x, hi_x = np.percentile(x, 100 - PERCENTILE), np.percentile(x, PERCENTILE)
    lo_z, hi_z = np.percentile(z, 100 - PERCENTILE), np.percentile(z, PERCENTILE)
    half_x, half_z = (hi_x - lo_x) / 2.0, (hi_z - lo_z) / 2.0
    radius = min(half_x, half_z)
    centre = a + right * (hi_x + lo_x) / 2.0 + forward * (hi_z + lo_z) / 2.0
    along, half = (right, half_x - radius) if half_x >= half_z else (forward, half_z - radius)
    length = b - a
    if top is not None:
        # A skull capsule starts a radius above its base and its cap stops at the crown.
        centre = centre + up * min(radius * 0.5, (top - a[1]) * 0.25)
        length = up * max(top - radius - centre[1], 0.0)
    out = []
    for side, sign in (("l", 1.0), ("r", -1.0)) if along is right else (("front", 1.0), ("back", -1.0)):
        p = centre + along * half * sign
        out.append(
            {
                "name": f"{name}_{side}",
                "a": [bone, _round(_local(frame, p))],
                "b": [bone, _round(_local(frame, p + length))],
                "r": round(float(radius), 4),
            }
        )
    return out


def _weapon(asset_id):
    doc, blob = _glb(ASSETS / "equipment" / asset_id / "lod0.glb")
    points, joints, weights = _mesh_points(doc, blob, _worlds(doc))
    if joints is not None:
        moving = [i for i, node in enumerate(doc["nodes"]) if node.get("name") in MOVING]
        carried = np.where(np.isin(joints, moving), weights, 0.0).sum(axis=1)
        points = points[carried < OWNED]
    # The main axis is the longest extent of the asset's own frame (Z for guns, Y for a bow stave).
    extent = points.max(axis=0) - points.min(axis=0)
    main = int(np.argmax(extent))
    lo, hi = points[:, main].min(), points[:, main].max()
    edges = np.linspace(lo, hi, SLABS + 1)
    capsules = []
    for start, end in zip(edges[:-1], edges[1:]):
        slab = points[(points[:, main] >= start) & (points[:, main] <= end)]
        if len(slab) < 4:
            continue
        others = [k for k in range(3) if k != main]
        span = np.percentile(slab, PERCENTILE, axis=0) - np.percentile(slab, 100 - PERCENTILE, axis=0)
        mid = (np.percentile(slab, PERCENTILE, axis=0) + np.percentile(slab, 100 - PERCENTILE, axis=0)) / 2.0
        wide, thin = sorted(others, key=lambda k: -span[k])
        a, b = mid.copy(), mid.copy()
        if span[wide] > ACROSS * max(span[thin], span[main]):
            radius = max(span[thin], span[main]) / 2.0
            a[wide] -= span[wide] / 2.0 - radius
            b[wide] += span[wide] / 2.0 - radius
        else:
            radius = max(span[wide], span[thin]) / 2.0
            a[main], b[main] = start, end
        capsules.append({"a": _round(a), "b": _round(b), "r": round(float(radius), 4)})
    inside = np.zeros(len(points), bool)
    for capsule in capsules:
        distance, _ = _segment_distance(points, np.array(capsule["a"]), np.array(capsule["b"]))
        inside |= distance <= capsule["r"] + 1e-6
    return capsules, float(inside.mean())


def build():
    bodies, weapons = {}, {}
    for character in HUMANS:
        bodies[character], coverage = _body(character)
        print(f"{character:20s} {len(bodies[character])} capsules, {coverage:.1%} of vertices inside")
    for asset_id in WEAPONS:
        weapons[asset_id], coverage = _weapon(asset_id)
        print(f"{asset_id:22s} {len(weapons[asset_id])} capsules, {coverage:.1%} of vertices inside")
    return {"schema_version": 1, "percentile": PERCENTILE, "bodies": bodies, "weapons": weapons}


def main():
    text = json.dumps(build(), indent=1) + "\n"
    if "--check" in sys.argv[1:]:
        if OUT.read_text() != text:
            sys.exit(f"{OUT.relative_to(ROOT)} is stale: run tools/assets/presentation/proxies.py")
        print("proxies.json is current")
        return
    OUT.write_text(text)
    print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
