"""Check an ART-015 weapon's joint travels for pass-through: moving parts vs the rest, rest to full travel.

Usage:
  blender --background --factory-startup --python tools/assets/previews/weapon_motion_check.py -- MODULE

MODULE is a generator module under `generators.equipment` exposing `parts(lod)`,
`joints()` and `describe()["joints"]` (asset-frame travels, ART-015). Rigid
parts move with their joint; blended parts (bow limbs and string) are skipped.
Each moving part is tested at 0, 1/4, 1/2, 3/4 and full travel against every
part of another joint; a pair that touches at rest is a designed contact
and is listed separately. Several joints listed together in `--with` move at once.
"""

import math
import sys
from pathlib import Path

from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

STEPS = (0.0, 0.25, 0.5, 0.75, 1.0)


def _asset_to_blender(vector):
    x, y, z = vector
    return Vector((x, -z, y))


def _motion(spec, origin, fraction):
    if "rotate" in spec:
        axis = _asset_to_blender(spec["rotate"]).normalized()
        return (Matrix.Translation(origin) @ Matrix.Rotation(math.radians(spec["degrees"] * fraction), 4, axis)
                @ Matrix.Translation(-origin))
    if "translate" in spec:
        return Matrix.Translation(_asset_to_blender(spec["translate"]) * fraction)
    return Matrix.Identity(4)


def _tree(part, matrix):
    verts = [matrix @ v for v in part.verts]
    return BVHTree.FromPolygons(verts, [face[0] for face in part.faces], epsilon=0.0)


def _rigid_joint(part):
    joints = {name for weights in part.weights for name in weights}
    return next(iter(joints)) if len(joints) == 1 else None


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    module_name = args[0]
    together = args[args.index("--with") + 1:] if "--with" in args else []
    from importlib import import_module
    module = import_module(f"generators.equipment.{module_name}")
    parts = module.parts(0)
    origins = {name: position for name, _, position in module.joints()}
    travels = module.describe()["joints"]
    groups = [[name] for name in travels if name not in together] + ([together] if together else [])
    by_joint = {}
    for part in parts:
        by_joint.setdefault(_rigid_joint(part), []).append(part)
    for group in groups:
        moving = [part for name in group for part in by_joint.get(name, [])]
        others = [part for name, items in by_joint.items() if name not in group and name is not None for part in items]
        if not moving:
            print(f"[motion] {'+'.join(group)}: no rigid parts")
            continue
        static_trees = [(other, _tree(other, Matrix.Identity(4))) for other in others]
        contacts, hits = set(), {}
        for fraction in STEPS:
            for part in moving:
                joint = _rigid_joint(part)
                tree = _tree(part, _motion(travels[joint], origins[joint], fraction))
                for other, other_tree in static_trees:
                    if tree.overlap(other_tree):
                        key = (part.name, other.name)
                        if fraction == 0.0:
                            contacts.add(key)
                        elif key not in contacts:
                            hits.setdefault(key, []).append(fraction)
        print(f"[motion] {'+'.join(group)}: {', '.join(f'{j}={travels[j]}' for j in group)}")
        print(f"[motion]   rest contacts: {sorted(contacts) or 'none'}")
        print(f"[motion]   new contacts while moving: {hits or 'none'}")


main()
