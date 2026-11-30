"""Blockout placeholders: plain box silhouettes that stand in for unmade art (ART-012).

They are published with `placeholder: true` so no build mistakes them for
final models. Authoring space is Blender's: +Z up, front toward -Y.
"""

import bmesh
import bpy

from generators.probes import _add_box, _finish_mesh, _link, _material

# (low corner, high corner) in meters at scale 1, for a biped with a tail.
_MOUNT = (
    ((-0.35, -0.9, 0.9), (0.35, 0.7, 1.5)),  # body
    ((-0.2, -1.5, 1.3), (0.2, -0.9, 1.9)),  # neck and head, toward the front
    ((-0.12, 0.7, 1.1), (0.12, 1.9, 1.35)),  # tail
    ((-0.3, -0.15, 0.0), (-0.1, 0.15, 0.9)),  # right leg
    ((0.1, -0.15, 0.0), (0.3, 0.15, 0.9)),  # left leg
)
_RIDER = (
    ((-0.22, -0.2, 1.5), (0.22, 0.2, 2.15)),  # torso
    ((-0.14, -0.16, 2.15), (0.14, 0.12, 2.45)),  # head
)


def build_biped(recipe):
    """A tailed biped silhouette, optionally with a seated rider block."""
    shape, color = recipe["sections"]["shape"], recipe["sections"]["color"]
    boxes = _MOUNT + (_RIDER if shape["rider"] >= 0.5 else ())
    mesh = bmesh.new()
    for low, high in boxes:
        _add_box(mesh, [c * shape["scale"] for c in low], [c * shape["scale"] for c in high])
    root = _link(bpy.data.objects.new("asset_root", None))
    material = _material("blockout", (color["red"], color["green"], color["blue"]))
    _link(_finish_mesh(mesh, "body", material), root)
