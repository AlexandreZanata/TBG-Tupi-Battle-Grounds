"""A short groomed beard grown from the fitted face: a thin closed hair slab over the jaw, chin and lip.

The slab follows the face's own triangles, so it shares the expression shapes of the skin under it:
every slab vertex copies the facial action offsets of the face vertex it grows from. It also shares the
face chart's UVs, where `face_paint` draws the beard hair: the slab's thickness falls to nothing at its
border, and there the same painted hair on the skin carries the beard out to its soft edge.
"""

import numpy as np

from .head import face_uv

# Recipes above this `stubble` grow a beard; at 2.5 it is a full short beard.
ONSET = 1.8


def amount(anatomy):
    """0-1 beard length for a recipe: none for women or below the stubble onset."""
    if anatomy.get("female", 0.0) >= 0.5:
        return 0.0
    return float(np.clip((anatomy.get("stubble", 1.0) - ONSET) / (2.5 - ONSET), 0, 1))


def mask(x, y, z):
    """0-1 beard coverage on the canonical face: jaw, chin, cheeks below the cheekbone and the moustache.

    `y` is the canonical depth (front negative): the beard stops at the sideburn in front of the ear
    and never wraps around the nape."""
    ax = np.abs(x)
    cheek_top = 1.606 + 0.016 * np.clip((ax - 0.030) / 0.035, 0, 1)
    upper = np.clip((cheek_top - z) / 0.016, 0, 1)
    lower = np.clip((z - 1.524) / 0.020, 0, 1)
    # Keep the lips and the corners of the mouth clear; the moustache stops at the upper lip.
    mouth = np.exp(-((x / 0.027) ** 2) - ((z - 1.589) / 0.0075) ** 2)
    lip_gap = np.clip(1 - 1.6 * mouth, 0, 1)
    under_nose = np.clip((1.612 - z) / 0.004, 0, 1)
    sideburn = np.clip((0.004 - y) / 0.016, 0, 1)
    return upper * lower * lip_gap * np.where(ax < 0.028, under_nose, 1.0) * sideburn


def _normals(points, faces):
    tris = np.concatenate([faces[:, [0, 1, 2]], faces[:, [0, 2, 3]]]) if faces.shape[1] == 4 else faces
    normals = np.zeros_like(points)
    cross = np.cross(points[tris[:, 1]] - points[tris[:, 0]], points[tris[:, 2]] - points[tris[:, 0]])
    for k in range(3):
        np.add.at(normals, tris[:, k], cross)
    return normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)


def _border(faces, keep):
    """Vertices on the kept faces' outline, and the vertices one edge in from it."""
    edges = {}
    for k in keep:
        poly = list(faces[k])
        for a, b in zip(poly, poly[1:] + poly[:1]):
            edges[(a, b)] = edges.get((a, b), 0) + 1
    rim = {v for (a, b) in edges if (b, a) not in edges for v in (a, b)}
    inner = {v for k in keep for v in faces[k] if v not in rim and any(w in rim for w in faces[k])}
    return edges, rim, inner


def build(patch, anatomy):
    length = amount(anatomy)
    if length <= 0:
        return
    face = patch.face
    fitted, canonical, faces = face["fitted"], face["canonical"], face["faces"]
    cover = mask(canonical[:, 0], canonical[:, 1], canonical[:, 2])
    # Only skin faces carry hair, and only where all corners have some coverage.
    # ponytail: whole face triangles are kept, so the cheek border steps along the head's mesh and reads
    # jagged in close-ups; cutting the border along the painted mask, or hair cards, would smooth it.
    keep =[k for k, poly in enumerate(faces) if face["regions"][k] in (0, 3) and cover[poly].min() > 0.02]
    if not keep:
        return
    used = np.unique(faces[keep])
    normals = _normals(fitted, faces)
    edges, rim, inner = _border(faces, keep)
    # Fuller at the chin and jaw, shorter on the cheeks and moustache; nothing at the border.
    chin = np.exp(-((canonical[:, 0] / 0.035) ** 2) - ((canonical[:, 2] - 1.556) / 0.020) ** 2)
    thickness = (0.0020 + 0.0045 * length) * cover * (0.70 + 0.50 * chin)
    taper = np.ones(len(fitted))
    taper[list(rim)] = 0.0
    taper[list(inner)] = 0.45
    # The rim keeps a hair's breadth off the skin: a vertex on the skin would weld to it in the shell check.
    thickness = np.maximum(thickness * taper, 0.00015)
    outer, inner_side = {}, {}
    for i in used:
        uv = face_uv(canonical[i])
        outer[i] = (patch.point(fitted[i] + normals[i] * thickness[i], "head"), uv)
        inner_side[i] = (patch.point(fitted[i] - normals[i] * 0.0004, "head"), uv)
    for k in keep:
        poly = list(faces[k])
        patch.polygon([outer[i][0] for i in poly], "face", [outer[i][1] for i in poly])
        patch.polygon([inner_side[i][0] for i in poly[::-1]], "face", [inner_side[i][1] for i in poly[::-1]])
    # Close the slab along its border, so it is a solid that needs no generated cap.
    for (a, b) in list(edges):
        if (b, a) in edges:
            continue
        patch.polygon([outer[b][0], outer[a][0], inner_side[a][0], inner_side[b][0]], "face",
                      [outer[b][1], outer[a][1], inner_side[a][1], inner_side[b][1]])
    # The slab moves with the face under it in every facial action.
    size = len(patch.vertices)
    for name, offsets in patch.expressions.items():
        grown = np.zeros((size, 3))
        grown[: len(offsets)] = offsets
        for i in used:
            source = face["ids"][i]
            grown[outer[i][0]] = offsets[source]
            grown[inner_side[i][0]] = offsets[source]
        patch.expressions[name] = grown
