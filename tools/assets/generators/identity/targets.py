"""Assemble `identity.bin` from the exported canonical LODs (ART-016).

Targets are computed on LOD 0 in the survivor's reference space (`body_targets`, `face_targets`), then
carried to LOD 1 by each distant vertex's closest point on the LOD 0 surface of the same atlas tile.
Normal deltas turn each exported normal by the change of the welded surface normal, so seams and the
painted normal map keep their frame.
"""

from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

from generators import identity_family

from . import body_targets, face_targets, glb_arrays, overlay, sidecar, space
from .wear import fitfile
from .head_model import HeadModel

BODY_ORDER = ("frame+", "mass+", "mass-", "fat+", "fat-", "muscle+", "muscle-", "shoulders+", "shoulders-",
              "chest+", "chest-", "belly+", "belly-", "waist+", "waist-", "hips+", "hips-", "arms+", "arms-",
              "legs+", "legs-", "neck+", "neck-")
# ART-016-I03: no target moves a vertex further than this.
MAX_DISPLACEMENT_M = 0.12
# Published modules (`assets/equipment/identity_*`), read for their anchors.
ASSETS = Path(__file__).resolve().parents[4] / "assets"
# Module vertices above this reference height ride the head's surface; lower ones the nearest body part.
HEAD_ANCHOR_Z = 1.52
ANCHOR_SKIP_TILES = ("eye", "iris", "oral_cavity", "gap")


def normal_deltas(lod, delta):
    """Exported normals turned by the change of the welded surface normal; returns mesh-space deltas."""
    before = lod.vertex_normals(lod.points)
    after = lod.vertex_normals(lod.points + delta)
    turned = lod.normals + (after - before)
    turned /= np.maximum(np.linalg.norm(turned, axis=1, keepdims=True), 1e-9)
    return space.to_mesh(turned - lod.normals)


class Transfer:
    """LOD 1 vertex -> barycentric LOD 0 corners on the same tile."""

    def __init__(self, high, low):
        self.corners = np.zeros((len(low.points), 3), dtype=int)
        self.weights = np.zeros((len(low.points), 3))
        trees = {}
        for tile in np.unique(low.tiles):
            mask = (high.tiles[high.triangles] == tile).all(axis=1)
            triangles = high.triangles[mask] if mask.any() else high.triangles
            trees[tile] = (BVHTree.FromPolygons([Vector(p) for p in high.points], triangles.tolist()), triangles)
        for index, (point, tile) in enumerate(zip(low.points, low.tiles)):
            tree, triangles = trees[tile]
            location, _, face, _ = tree.find_nearest(Vector(point))
            corner = triangles[face]
            self.corners[index] = corner
            self.weights[index] = body_targets._barycentric(np.array(location), high.points[corner])

    def carry(self, delta):
        return (self.weights[..., None] * delta[self.corners]).sum(axis=1)


def compute(out_dir):
    """{target name: (joint deltas or None, {lod: reference deltas})}, the two LODs and the LOD 0 matches."""
    lods = {lod: space.Lod(Path(out_dir) / f"lod{lod}.glb") for lod in (0, 1)}
    model = HeadModel()
    body, matches = body_targets.compute(lods[0], model)
    face = face_targets.compute(lods[0], matches, model)
    transfer = Transfer(lods[0], lods[1])
    result = {}
    for name in BODY_ORDER:
        delta, joints = body[f"body.{name}"]
        result[f"body.{name}"] = (joints, {0: delta, 1: transfer.carry(delta)})
    for name, delta in face.items():
        result[name] = (None, {0: delta, 1: transfer.carry(delta)})
    return result, lods, matches, model


def check_bounds(targets):
    for name, (_, deltas) in targets.items():
        largest = max(float(np.linalg.norm(delta, axis=1).max()) for delta in deltas.values())
        if largest > MAX_DISPLACEMENT_M:
            raise ValueError(f"{name} moves a vertex {largest:.3f} m (ART-016-I03 allows {MAX_DISPLACEMENT_M})")


def records(targets, lods):
    """Sidecar target records in mesh space."""
    out = []
    for name, (joints, deltas) in targets.items():
        mesh_joints = None if joints is None else space.to_mesh(joints)
        per_lod = {lod: (space.to_mesh(delta), normal_deltas(lods[lod], delta)) for lod, delta in deltas.items()}
        out.append((name, mesh_joints, per_lod))
    return out


def _tree(points, mask):
    indices = np.flatnonzero(mask)
    tree = KDTree(len(indices))
    for index in indices:
        tree.insert(Vector(points[index]), int(index))
    tree.balance()
    return tree


def anchors(canonical, points):
    """The canonical vertex each module point copies its displacement from (ART-016)."""
    usable = ~canonical.region(*ANCHOR_SKIP_TILES)
    head = _tree(canonical.points, usable & canonical.region("face"))
    body = _tree(canonical.points, usable)
    return np.array([(head if point[2] > HEAD_ANCHOR_Z else body).find(Vector(point))[1] for point in points],
                     dtype=np.uint32)


def module_anchors(lods, assets=ASSETS):
    """(module id, asset id, {lod: anchors}) for every published module file of the family. Wear modules
    (ADR-0048) carry their anchors in `fit.bin`, where rigid islands share one anchor (ART-017)."""
    rows = []
    for module_id, asset, kind, _style in identity_family.module_ids():
        found = {}
        if kind == "wear":
            found = _wear_anchors(module_id, assets / "equipment" / asset, lods)
        for lod, canonical in lods.items():
            path = assets / "equipment" / asset / f"lod{lod}.glb"
            if kind != "wear" and path.exists():
                points = space.to_reference(glb_arrays.mesh_positions(path), canonical.ground)
                found[lod] = anchors(canonical, points)
        if found:
            rows.append((module_id, asset, found))
    return rows


def _wear_anchors(module_id, directory, lods):
    """{lod: anchors} from a published wear module's `fit.bin`, checked against its files and the canonical."""
    path = directory / fitfile.NAME
    if not path.exists():
        return {}
    header, blocks = fitfile.load(path)
    layout = lods[0].arrays["layout"]
    if header["module"] != module_id or header["layout"] != layout:
        raise ValueError(f"{module_id}: fit.bin was fitted to another canonical; rebuild {directory.name}")
    found = {}
    for lod, (anchor_block, _islands) in blocks.items():
        vertices = len(glb_arrays.mesh_positions(directory / f"lod{lod}.glb"))
        if vertices != len(anchor_block):
            raise ValueError(f"{module_id} LOD {lod}: fit.bin has {len(anchor_block)} anchors for {vertices} vertices")
        found[lod] = np.array(anchor_block, dtype=np.uint32)
    return found


def write(out_dir, reference, modules=None):
    """Write `identity.bin` and `layers.png` into `out_dir`; return the targets and the LODs.

    Without explicit `modules`, anchors are computed for every module already published."""
    out_dir = Path(out_dir)
    targets, lods, matches, model = compute(out_dir)
    if modules is None:
        modules = module_anchors(lods)
    check_bounds(targets)
    if lods[0].joint_names != lods[1].joint_names:
        raise ValueError("identity_human LOD 0 and LOD 1 order their skin joints differently")
    strip, layers = overlay.build(lods[0], matches, model)
    (out_dir / "layers.png").write_bytes(strip)
    arrays = lods[0].arrays
    data = sidecar.compose(identity_family.FAMILY_ID, arrays["layout"], reference, arrays["joint_names"],
                           arrays["rest_joints"], {lod: len(item.points) for lod, item in lods.items()},
                           records(targets, lods), layers, list(modules))
    (out_dir / "identity.bin").write_bytes(data)
    return targets, lods
