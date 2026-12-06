"""ART-017 fit metrics of the human wear modules (ADR-0056), run in Blender for the canonical's regions.

Penetration of the visible body at the combined extreme bodies (ART-016 combos, both frames): each module
vertex is baked by its anchor like the client, and the 95th percentile of the depth below the nearest
visible body surface is taken over the contact band (vertices within 30 mm). A point counts as below only
when the nearest triangle's face normal and its nearest corner's vertex normal agree: either alone flips in
the slivers and folds of the extreme looks. Coverage: every hidden vertex and every
visible one within the 15 mm margin of a hidden one must meet the module along its normal, or be enclosed
by it. Eye clearance: head pieces keep 40 mm in front of the eyes. Structural findings come from
`wear.py`. One JSON row per module.

blender --background --factory-startup --python wear_fit.py -- [--dir <build dir>] [<item id> ...]
"""

import json
import sys
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "previews"))
from generators.identity import glb_arrays, sidecar, space  # noqa: E402
from generators.identity.wear import catalog, fitfile  # noqa: E402
from identity_looks import COMBOS, body_mix  # noqa: E402
from validators import wear  # noqa: E402

ASSETS = wear.ASSETS
CANONICAL = "characters/identity_human"
CONTACT_M = 0.03          # module vertices this close to the visible body form the contact band
COVER_REACH_M = 0.15      # a covering surface lies within this distance along the body normal
HOLE_DEPTH_M = 0.02       # a module surface this far under a dropped vertex still closes the hole
COVER_TOLERANCE = 0.02    # uncovered share allowed for rays lost in crevices and the canonical's tucked straps
ENCLOSE_M = 0.40          # a skirt, coat or collar encloses a vertex when it lies this close on every side
IGNORED_TILES = ("eye", "iris", "oral_cavity", "gap")


# --- Fit metrics --------------------------------------------------------------------------------------

class Canonical:
    """The published canonical LOD 0 with its targets, hidden-joint labels and the extreme looks."""

    def __init__(self, assets=ASSETS):
        family = Path(assets) / CANONICAL
        self.lod = space.Lod(family / "lod0.glb")
        self.header, self.area = sidecar.read((family / "identity.bin").read_bytes())
        self.dominant = np.array([max(inf, key=lambda item: item[1])[0] if inf else "root"
                                  for inf in self.lod.influences])
        self.usable = ~self.lod.region(*IGNORED_TILES)
        self._dense = {}

    def displacement(self, weights):
        total = np.zeros_like(self.lod.points)
        for name, weight in weights.items():
            if name not in self._dense:
                entries = sidecar.target_entries(self.header, self.area, name, 0)
                delta = np.zeros_like(self.lod.points)
                delta[entries["index"]] = space.to_reference(
                    entries["position"].astype(float) * sidecar.POSITION_UNIT_M, 0.0)
                self._dense[name] = delta
            total += self._dense[name] * weight
        return total


def _looks():
    out = {"neutral": {}}
    for label, combo in COMBOS.items():
        for frame in (0, 1):
            weights = body_mix(**combo)
            if frame:
                weights["body.frame+"] = 1.0
            out[f"{'F' if frame else 'M'} {label}"] = weights
    return out


def _nearest(points, targets, chunk=256):
    """(index, distance) of the nearest of `targets` for each point (chunked brute force)."""
    index = np.zeros(len(points), dtype=np.int64)
    distance = np.zeros(len(points))
    for start in range(0, len(points), chunk):
        block = points[start:start + chunk]
        d2 = ((block[:, None, :] - targets[None, :, :]) ** 2).sum(axis=2)
        k = d2.argmin(axis=1)
        index[start:start + chunk] = k
        distance[start:start + chunk] = np.sqrt(d2[np.arange(len(block)), k])
    return index, distance


def penetration(canonical, points, anchors, hidden):
    """{look: (p95 mm, max mm, contact vertices)} of a module's penetration of the visible body."""
    visible = canonical.usable & ~np.isin(canonical.dominant, list(hidden))
    corners = np.asarray(canonical.lod.triangles).reshape(-1, 3)
    shown = canonical.usable[corners].all(axis=1) & visible[corners].any(axis=1)
    faces = corners[shown].tolist()
    out = {}
    for label, weights in _looks().items():
        moved = canonical.lod.points + canonical.displacement(weights)
        baked = points + (moved[anchors] - canonical.lod.points[anchors])
        tree = BVHTree.FromPolygons([Vector(p) for p in moved], faces)
        normals = canonical.lod.vertex_normals(moved)
        signed, distance = np.zeros(len(baked)), np.full(len(baked), np.inf)
        for i, point in enumerate(baked):
            location, normal, face, gap = tree.find_nearest(Vector(point), CONTACT_M)
            if location is None:
                continue
            corner = min(faces[face], key=lambda v: (Vector(moved[v]) - location).length)
            offset = Vector(point) - location
            signed[i], distance[i] = max(offset.dot(normal), offset.dot(Vector(normals[corner]))), gap
        contact = distance < CONTACT_M
        depth = np.clip(-signed[contact], 0.0, None)
        p95 = float(np.percentile(depth, 95)) * 1000 if len(depth) else 0.0
        out[label] = (round(p95, 2), round(float(depth.max()) * 1000 if len(depth) else 0.0, 1), int(contact.sum()))
    return out


def _ray_hits(origins, directions, triangles, reach, chunk=128):
    """Whether each ray meets any triangle within `reach` (Moller-Trumbore, both faces)."""
    a, b, c = triangles[:, 0], triangles[:, 1], triangles[:, 2]
    e1, e2 = b - a, c - a
    hit = np.zeros(len(origins), dtype=bool)
    for start in range(0, len(origins), chunk):
        o = origins[start:start + chunk, None, :]
        d = directions[start:start + chunk, None, :]
        p = np.cross(d, e2[None])
        det = (e1[None] * p).sum(axis=2)
        ok = np.abs(det) > 1e-12
        inv = np.where(ok, 1.0 / np.where(ok, det, 1.0), 0.0)
        s = o - a[None]
        u = (s * p).sum(axis=2) * inv
        q = np.cross(s, e1[None])
        v = (d * q).sum(axis=2) * inv
        t = (e2[None] * q).sum(axis=2) * inv
        inside = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0) & (t < reach)
        hit[start:start + chunk] = inside.any(axis=1)
    return hit


def coverage(canonical, points, faces, hidden):
    """(uncovered share, checked vertices) at rest. A hidden vertex's triangles are dropped, so the module
    only has to cross its normal line (no see-through hole); a visible vertex within the 15 mm margin of a
    hidden one must be covered from outside. Either passes when the module encloses the vertex (the inner
    thighs under a long coat); skirts are open below, so a view from beneath is not a gameplay view."""
    if not hidden:
        return 0.0, 0
    lod = canonical.lod
    hide = canonical.usable & np.isin(canonical.dominant, list(hidden))
    visible = canonical.usable & ~hide
    border = np.flatnonzero(visible)
    _, distance = _nearest(lod.points[border], lod.points[hide])
    border = border[distance <= catalog.COVER_MARGIN_M]
    inner = np.flatnonzero(hide)
    normals = lod.vertex_normals(lod.points)
    triangles = points[faces]
    crossed = _ray_hits(lod.points[inner] - normals[inner] * HOLE_DEPTH_M, normals[inner], triangles,
                        COVER_REACH_M + HOLE_DEPTH_M)
    crossed[~crossed] = _enclosed(lod, normals, inner[~crossed], triangles)
    covered = _ray_hits(lod.points[border] + normals[border] * 1e-4, normals[border], triangles, COVER_REACH_M)
    covered[~covered] = _enclosed(lod, normals, border[~covered], triangles)
    misses = (~crossed).sum() + (~covered).sum()
    checked = len(inner) + len(border)
    return round(float(misses / max(checked, 1)), 4), int(checked)


def _enclosed(lod, normals, vertices, triangles):
    """Whether the module surrounds each body vertex: rays along eight horizontal directions and along the
    horizontal part of the vertex normal all meet it within `ENCLOSE_M` (inside a skirt, coat or collar;
    a hole the normal faces still shows)."""
    if not len(vertices):
        return np.zeros(0, dtype=bool)
    origins = lod.points[vertices]
    flat = normals[vertices] * np.array([1.0, 1.0, 0.0])
    length = np.linalg.norm(flat, axis=1, keepdims=True)
    own = np.where(length > 0.2, flat / np.maximum(length, 1e-9), np.array([1.0, 0.0, 0.0]))
    around = _ray_hits(origins, own, triangles, ENCLOSE_M)
    for angle in np.linspace(0.0, 2 * np.pi, 9)[:-1]:
        rays = np.repeat(np.array([[np.cos(angle), np.sin(angle), 0.0]]), len(vertices), axis=0)
        around &= _ray_hits(origins, rays, triangles, ENCLOSE_M)
    return around


def eye_clearance(canonical, points):
    """Smallest distance (m) from an eye to a module vertex in front of it (within 60 degrees of ahead)."""
    lod = canonical.lod
    eyes = lod.points[lod.region("eye", "iris")]
    best = np.inf
    for centre in (eyes[eyes[:, 0] > 0].mean(axis=0), eyes[eyes[:, 0] < 0].mean(axis=0)):
        offset = points - centre
        length = np.linalg.norm(offset, axis=1)
        ahead = -offset[:, 1] > 0.5 * length
        if ahead.any():
            best = min(best, float(length[ahead].min()))
    return best


def measure(directory, item, canonical):
    """Fit metrics of one built module (LOD 0)."""
    directory = Path(directory)
    _, lods = fitfile.load(directory / fitfile.NAME)
    glb = glb_arrays.Glb.load(directory / "lod0.glb")
    _, mesh = glb.skinned_mesh()
    primitive = mesh["primitives"][0]
    points = space.to_reference(glb.accessor(primitive["attributes"]["POSITION"]), canonical.lod.ground)
    faces = glb.accessor(primitive["indices"]).astype(np.int64).reshape(-1, 3)
    anchors = lods[0][0].astype(np.int64)
    hidden = catalog.hidden_joints(item)
    looks = penetration(canonical, points, anchors, hidden)
    worst = max(looks.items(), key=lambda pair: pair[1][0])
    uncovered, band = coverage(canonical, points, faces, hidden)
    row = {"item": item["id"], "penetration_p95_mm": worst[1][0], "worst_look": worst[0],
           "penetration_max_mm": max(value[1] for value in looks.values()),
           "uncovered": uncovered, "cover_band": band,
           "triangles": [wear._triangles(glb_arrays.Glb.load(directory / f"lod{lod}.glb")) for lod in (0, 1)],
           "bytes": [(directory / f"lod{lod}.glb").stat().st_size for lod in (0, 1)]}
    if item["wear"]["slot"] == "head":
        clearance = eye_clearance(canonical, points)
        row["eye_clearance_mm"] = round(clearance * 1000, 1) if np.isfinite(clearance) else None
    return row


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    root = None
    if args and args[0] == "--dir":
        root, args = Path(args[1]), args[2:]
    items = [catalog.wearables()[item_id] for item_id in args] if args else catalog.modelled()
    canonical = Canonical()
    for item in items:
        asset = catalog.asset_id(item["id"])
        directory = root / asset if root else ASSETS / "equipment" / asset
        if not (directory / "lod0.glb").is_file():
            continue
        row = measure(directory, item, canonical)
        row["findings"] = [finding["message"] for finding in wear.inspect(directory, item)]
        row["fit_ok"] = (row["penetration_p95_mm"] <= catalog.PENETRATION_P95_M * 1000
                         and row["uncovered"] <= COVER_TOLERANCE
                         and (row.get("eye_clearance_mm") or 99) >= catalog.EYE_CLEARANCE_M * 1000)
        print("WEAR_FIT " + json.dumps(row), flush=True)


if __name__ == "__main__":
    main()
