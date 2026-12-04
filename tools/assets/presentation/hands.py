"""Export the `humanoid_v2` hand rig for the client's runtime finger posing (ART-004 0.2.0, ART-015).

The client poses a finger joint as `rest_local * second * flex`, the same composition the clips bake
in Blender (`humanoid/motion.py`, `Rig.hand`). This script reads the published near model of every
humanoid, takes each digit joint's rest local rotation from the file, maps the anatomical axes of
`humanoid_digits` (Blender armature space) into the joint's own glTF frame, checks that every body
variation agrees, and writes `assets/presentation/hands.json` with the named pose library.

    python3 tools/assets/presentation/hands.py           # write
    python3 tools/assets/presentation/hands.py --check   # fail if the file is stale
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools" / "assets"))

from generators import humanoid_digits as digits  # noqa: E402
from generators import humanoid_hand_poses as hand_poses  # noqa: E402

CHARACTERS = ("human_base", "frontier_soldier", "relic_scout", "farmer_grower", "farmer_storekeeper", "farmer_carter")
OUT = ROOT / "assets" / "presentation" / "hands.json"
# Rest rotations of the variations agree to rounding; a larger spread means a body moved its hand.
AGREEMENT = 2e-3


def _glb_nodes(path):
    data = path.read_bytes()
    length = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20:20 + length])["nodes"]


def _qmul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return np.array([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
                     aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz])


def _qrot(q, v):
    u = np.array(q[:3])
    w = q[3]
    return 2.0 * u.dot(v) * u + (w * w - u.dot(u)) * np.array(v) + 2.0 * w * np.cross(u, v)


def _qinv(q):
    return np.array([-q[0], -q[1], -q[2], q[3]])


def _to_gltf(v):
    """Blender (x, y, z), +Z up and front -Y, to glTF (x, z, -y), +Y up and front +Z."""
    return np.array([v[0], v[2], -v[1]])


def _model_rotations(nodes):
    """World rotation of every named node from the scene roots, plus its rest local rotation."""
    parent = {child: index for index, node in enumerate(nodes) for child in node.get("children", [])}
    cache = {}

    def world(index):
        if index not in cache:
            local = np.array(nodes[index].get("rotation", [0.0, 0.0, 0.0, 1.0]))
            cache[index] = local if index not in parent else _qmul(world(parent[index]), local)
        return cache[index]

    return {node.get("name"): (world(i), np.array(node.get("rotation", [0.0, 0.0, 0.0, 1.0])))
            for i, node in enumerate(nodes)}


def joints(character):
    """Per side, the 15 digit joints with rest local rotation and local flexion and second axes."""
    rotations = _model_rotations(_glb_nodes(ROOT / "assets" / "characters" / character / "lod0.glb"))
    result = {}
    for side, s in (("l", 1.0), ("r", -1.0)):
        entries = []
        for digit in digits.DIGITS:
            for joint in range(3):
                name = f"{digit}_{joint + 1:02d}_{side}"
                if name not in rotations:
                    raise SystemExit(f"{character}: no joint {name}; rebuild it with the humanoid_v2 rig")
                model, rest = rotations[name]
                inverse = _qinv(model)
                flex = _qrot(inverse, _to_gltf(digits.axis_to_world(digits.flexion_axis(digit, joint), s)))
                second = _qrot(inverse, _to_gltf(digits.axis_to_world(digits.secondary_axis(digit), s)))
                entries.append({"bone": name, "rest": rest, "flex": flex, "second": second})
        result[side] = entries
    return result


def _agree(reference, other, character):
    for side in ("l", "r"):
        for a, b in zip(reference[side], other[side]):
            for key in ("rest", "flex", "second"):
                gap = min(np.abs(a[key] - b[key]).max(), np.abs(a[key] + b[key]).max() if key == "rest" else 9.0)
                if gap > AGREEMENT:
                    raise SystemExit(f"{character}: {a['bone']} {key} differs from human_base by {gap:.4f}")


def _round(values, places=6):
    return [round(float(v), places) for v in values]


def document():
    reference = joints(CHARACTERS[0])
    for character in CHARACTERS[1:]:
        if (ROOT / "assets" / "characters" / character / "lod0.glb").exists():
            _agree(reference, joints(character), character)
    sides = {side: [{"bone": e["bone"], "rest": _round(e["rest"]), "flex": _round(e["flex"]),
                     "second": _round(e["second"])} for e in entries] for side, entries in reference.items()}
    return {
        "schema_version": 1,
        "rig": "humanoid_v2",
        "digits": list(digits.DIGITS),
        "rest_flexion": {digit: list(digits.rest_flexion(digit)) for digit in digits.DIGITS},
        "limits": {"finger": [list(x) for x in hand_poses.FINGER_LIMITS],
                   "thumb": [list(x) for x in hand_poses.THUMB_LIMITS], "spread": hand_poses.SPREAD_LIMIT},
        "sides": sides,
        "poses": {name: {digit: list(pose[digit]) for digit in digits.DIGITS}
                  for name, pose in sorted(hand_poses.POSES.items())},
    }


def render(doc):
    return json.dumps(doc, indent=1, sort_keys=False) + "\n"


def main(argv):
    text = render(document())
    if "--check" in argv:
        if not OUT.exists() or OUT.read_text() != text:
            raise SystemExit(f"{OUT.relative_to(ROOT)} is stale: run tools/assets/presentation/hands.py")
        print("hands.json is current")
        return
    OUT.write_text(text)
    print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main(sys.argv[1:])
