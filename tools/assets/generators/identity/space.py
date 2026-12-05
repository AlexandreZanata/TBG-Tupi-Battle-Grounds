"""An exported canonical LOD in the survivor's reference space, with its regions and welded surface.

GLB arrays are glTF space (+Y up, +Z front). Targets are computed in the Blender reference space of the
1.75 m survivor before grounding (+Z up, front -Y, `z_ref = z + ground`) and converted back.
"""

import numpy as np

from generators.humanoid.survivor.patches import TILES

from . import glb_arrays

PELVIS_Z = 0.965
HEAD_TILES = ("face", "vermilion", "oral_cavity")
GLOBE_TILES = ("eye", "iris")
HAND_TILES = ("skin", "ear")


def to_reference(points, ground):
    points = np.asarray(points, dtype=float)
    return np.stack((points[:, 0], -points[:, 2], points[:, 1] + ground), axis=1)


def to_mesh(vectors):
    """Reference-space displacements (or normals) to glTF mesh space."""
    vectors = np.asarray(vectors, dtype=float)
    return np.stack((vectors[:, 0], vectors[:, 2], -vectors[:, 1]), axis=1)


def tile_of(u, v_blender):
    if u < 0.5:
        return "body"
    for name, (x0, y0, x1, y1) in TILES.items():
        if x0 <= u <= x1 and y0 <= v_blender <= y1:
            return name
    return "gap"


class Lod:
    def __init__(self, path):
        arrays = glb_arrays.body(path)
        self.arrays = arrays
        names = arrays["joint_names"]
        self.joint_names = names
        pelvis = arrays["rest_joints"][names.index("pelvis")]
        self.ground = PELVIS_Z - pelvis[1]
        self.points = to_reference(arrays["position"], self.ground)
        self.normals = to_reference(arrays["normal"], 0.0)
        self.triangles = arrays["indices"]
        self.rest_joints = to_reference(arrays["rest_joints"], self.ground)
        uv = arrays["texcoord_0"]
        self.tiles = np.array([tile_of(u, 1.0 - v) for u, v in uv])
        joints, weights = arrays["joints_0"].astype(int), arrays["weights_0"]
        self.influences = [[(names[j], float(w)) for j, w in zip(row_j, row_w) if w > 0]
                           for row_j, row_w in zip(joints, weights)]
        self._weld()

    def _weld(self):
        """Collapse seam duplicates so smoothing and normals see one surface."""
        keys = np.round(self.points / 1e-6).astype(np.int64)
        _, self.weld, inverse = np.unique(keys, axis=0, return_index=True, return_inverse=True)
        self.welded = inverse.reshape(-1)
        count = len(self.weld)
        tris = self.welded[self.triangles]
        edges = np.concatenate((tris[:, [0, 1]], tris[:, [1, 2]], tris[:, [2, 0]]))
        edges = np.unique(np.sort(edges, axis=1), axis=0)
        edges = edges[edges[:, 0] != edges[:, 1]]
        self.edges = edges
        self.degree = np.bincount(edges.ravel(), minlength=count)

    def region(self, *tiles):
        return np.isin(self.tiles, tiles)

    def smooth(self, deltas, mask, iterations):
        """Laplacian smoothing of per-vertex deltas over the welded surface, only where `mask` holds."""
        welded = np.zeros((len(self.weld), 3))
        np.add.at(welded, self.welded, deltas)
        welded /= np.bincount(self.welded, minlength=len(self.weld))[:, None]
        movable = np.zeros(len(self.weld), dtype=bool)
        movable[self.welded[mask]] = True
        a, b = self.edges[:, 0], self.edges[:, 1]
        for _ in range(iterations):
            total = np.zeros_like(welded)
            np.add.at(total, a, welded[b])
            np.add.at(total, b, welded[a])
            average = total / np.maximum(self.degree, 1)[:, None]
            welded = np.where(movable[:, None], 0.5 * welded + 0.5 * average, welded)
        return np.where(mask[:, None], welded[self.welded], deltas)

    def vertex_normals(self, points):
        """Area-weighted normals of the welded surface at `points` (reference space)."""
        welded_points = points[self.weld]
        tris = self.welded[self.triangles]
        cross = np.cross(welded_points[tris[:, 1]] - welded_points[tris[:, 0]],
                         welded_points[tris[:, 2]] - welded_points[tris[:, 0]])
        normals = np.zeros_like(welded_points)
        for k in range(3):
            np.add.at(normals, tris[:, k], cross)
        normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
        return normals[self.welded]
