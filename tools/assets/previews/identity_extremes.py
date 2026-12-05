"""ART-016-I02 evidence: self-intersection of combined slider extremes, measured against the neutral body.

Loads the published canonical LOD 0 and its `identity.bin`, applies each combined extreme (body combos with
both frames, all face sliders at either end, and both together) and counts pairs of intersecting triangles
that share no vertex. Pairs the neutral body already has (straps over the skin, the tucked neck top) are
the baseline; a look passes when it adds no skin-on-skin pair and few accessory pairs.

blender --background --factory-startup --python identity_extremes.py -- <assets dir> <out.json>
"""

import json
import sys
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from generators.identity import sidecar, space  # noqa: E402
from identity_looks import CATALOG, COMBOS, body_mix  # noqa: E402

SKIN = ("body", "face", "skin", "ear", "vermilion")
IGNORED = ("eye", "iris", "oral_cavity", "gap")


def pairs(points, triangles, welded):
    tree = BVHTree.FromPolygons([Vector(p) for p in points], triangles.tolist())
    corners = welded[triangles]
    found = set()
    for a, b in tree.overlap(tree):
        if a < b and not set(corners[a]) & set(corners[b]):
            found.add((a, b))
    return found


def displacement(header, area, weights, count):
    total = np.zeros((count, 3))
    for name, weight in weights.items():
        entries = sidecar.target_entries(header, area, name, 0)
        delta = entries["position"].astype(float) * sidecar.POSITION_UNIT_M
        total[entries["index"]] += space.to_reference(delta, 0.0) * weight
    return total


def looks():
    faces = json.loads(CATALOG.read_text(encoding="utf-8"))["face_sliders"]
    names = [item if isinstance(item, str) else item["id"] for item in faces]
    face_plus = {f"face.{name}+": 1.0 for name in names}
    face_minus = {f"face.{name}-": 1.0 for name in names}
    out = {}
    for label, combo in COMBOS.items():
        for frame in (0, 1):
            weights = body_mix(**combo)
            if frame:
                weights["body.frame+"] = 1.0
            out[f"{'F' if frame else 'M'} {label}"] = weights
    out["face all +"] = face_plus
    out["face all -"] = face_minus
    out["M all plus + face +"] = {**body_mix(**COMBOS["all plus"]), **face_plus}
    out["F all minus + face -"] = {**body_mix(**COMBOS["all minus"]), "body.frame+": 1.0, **face_minus}
    return out


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    assets, out = Path(args[0]), Path(args[1])
    family = assets / "characters/identity_human"
    lod = space.Lod(family / "lod0.glb")
    header, area = sidecar.read((family / "identity.bin").read_bytes())
    keep = ~np.isin(lod.tiles[lod.triangles], IGNORED).any(axis=1)
    triangles = lod.triangles[keep]
    skin = np.isin(lod.tiles[triangles], SKIN).all(axis=1)
    baseline = pairs(lod.points, triangles, lod.welded)
    report = {"neutral_pairs": len(baseline), "looks": {}}
    for label, weights in looks().items():
        moved = lod.points + displacement(header, area, weights, len(lod.points))
        new = pairs(moved, triangles, lod.welded) - baseline
        skin_pairs = sum(1 for a, b in new if skin[a] and skin[b])
        report["looks"][label] = {"new_pairs": len(new), "new_skin_pairs": skin_pairs,
                                  "max_move_mm": round(float(np.linalg.norm(moved - lod.points, axis=1).max()) * 1000, 1)}
        print("LOOK", label, report["looks"][label])
    out.write_text(json.dumps(report, indent=2) + "\n")


main()
