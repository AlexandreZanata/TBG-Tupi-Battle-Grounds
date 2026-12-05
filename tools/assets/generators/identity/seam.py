"""Match the head patch to the body across the head-patch seam: albedo and shading normals (ART-016).

The client recolours skin as `tone * base / reference`, so any jump in the painted base where the head
patch (`face` atlas tile) meets the body bake below the ears, along the jaw and at the nape shows as a hard
edge on every tone, worst on pale ones. The face tile is a cylindrical chart of the head (angle, height),
so the transfer works in that chart: the face's low-frequency colour (blotches, flush, tone) is pulled to
the body skin measured just below the seam at the same head angle, fully at the seam and fading out a few
centimetres above it. Fine detail (pores, grain) is kept.

The patch's skirt also faces down where it tucks into the neck while the neck below faces up: a crease
that any key light draws as a hard edge. The corner normals on both sides turn toward their mean at the
seam. Positions, UVs and the index order never change, so the layout hash holds.
"""

import numpy as np

from generators.humanoid.survivor.patches import TILES

# Body skin is sampled this far below the seam; the face matches it fully up to FEATHER_M[0] above the
# seam and not at all beyond FEATHER_M[1].
BAND_M = 0.02
FEATHER_M = (0.010, 0.045)
# Low-pass of the face tile (metres on the chart) and smoothing of the body colour around the head.
BLUR_M = 0.008
ANGLE_BINS = 72
ANGLE_SIGMA_BINS = 2.5
CHART_HEIGHT_M = 0.255
CHART_BASE_M = 1.50
CHART_WIDTH_M = 0.565
GAIN_RANGE = (0.7, 1.4)
SKIN_MIN = 0.95
# Horizontal rays toward the head axis find the visible surface: per angle bin, SUB_ANGLES rays every
# SCAN_STEP_M from the crown down to the shoulders. The head patch's skirt runs on inside the neck, so the
# visible seam is where the first hit turns from the head patch to the body, not the patch's lowest point.
SUB_ANGLES = 5
SCAN_HEIGHTS = np.arange(1.70, 1.44, -0.002)
RAY_START_M = 0.25
AXIS_Y = 0.004
FACE, BODY, OTHER, MISS = 1, 0, 2, -1
# Normals turn fully at the seam and not at all NORMAL_BAND_M above it (patch) or below it (body). The
# hidden side within NORMAL_HIDDEN_M (the patch's skirt below the seam, the body's tucked top above it)
# turns fully too: those corners share the triangles that cross the seam. The mean is sampled from the
# scan's hits within NORMAL_SAMPLE_M of the seam. The chin keeps its jaw line: the turn fades in between
# these head angles from the front, behind the jaw.
NORMAL_BAND_M = (0.03, 0.02)
NORMAL_HIDDEN_M = 0.02
NORMAL_SAMPLE_M = 0.006
NORMAL_ANGLES = (np.radians(50.0), np.radians(80.0))


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((np.clip(c, 0, None) + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def _circular_smooth(values, weights):
    """Weighted circular Gaussian smoothing of per-bin values (empty bins borrow from neighbours)."""
    offsets = np.arange(-8, 9)
    kernel = np.exp(-0.5 * (offsets / ANGLE_SIGMA_BINS) ** 2)
    total = np.zeros_like(values)
    norm = np.zeros(len(weights))
    for offset, k in zip(offsets, kernel):
        total += np.roll(values * weights[:, None], offset, axis=0) * k
        norm += np.roll(weights, offset) * k
    return total / np.maximum(norm, 1e-9)[:, None]


def rays():
    """Origins and directions of the scan, shaped (angles, heights, 3)."""
    angles = -np.pi + (np.arange(ANGLE_BINS * SUB_ANGLES) + 0.5) * 2 * np.pi / (ANGLE_BINS * SUB_ANGLES)
    angle, height = np.meshgrid(angles, SCAN_HEIGHTS, indexing="ij")
    out = np.stack((np.sin(angle), -np.cos(angle), np.zeros_like(angle)), axis=-1)
    origin = out * RAY_START_M + np.stack((np.zeros_like(angle), np.full_like(angle, AXIS_Y), height), axis=-1)
    return origin, -out


def seam_heights(kind):
    """Per angle bin, the height where the first hit from the crown down turns from head patch to body."""
    body = kind == BODY
    first = np.where(body.any(axis=1), body.argmax(axis=1), len(SCAN_HEIGHTS) - 1)
    step = SCAN_HEIGHTS[0] - SCAN_HEIGHTS[1]
    seam = SCAN_HEIGHTS[first] + step / 2
    return seam.reshape(ANGLE_BINS, SUB_ANGLES).mean(axis=1), seam


def barycentric(points, values, triangles, index, hit):
    """A per-loop attribute (atlas UV, normal) at each hit point inside its triangle (loop-index triangles)."""
    corner = points[triangles[index]]
    v0, v1, v2 = corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0], hit - corner[:, 0]
    d00, d01, d11 = (v0 * v0).sum(1), (v0 * v1).sum(1), (v1 * v1).sum(1)
    d20, d21 = (v2 * v0).sum(1), (v2 * v1).sum(1)
    denom = np.maximum(d00 * d11 - d01 * d01, 1e-18)
    b = (d11 * d20 - d01 * d21) / denom
    c = (d00 * d21 - d01 * d20) / denom
    weights = np.stack((1 - b - c, b, c), axis=1)
    return (values[triangles[index]] * weights[..., None]).sum(axis=1)


def _sample(image, uv):
    """Nearest texel of a bottom-up (rows, cols, channels) image at Blender UVs."""
    rows, cols = image.shape[:2]
    x = np.clip((uv[:, 0] * cols).astype(int), 0, cols - 1)
    y = np.clip((uv[:, 1] * rows).astype(int), 0, rows - 1)
    return image[y, x]


def body_colour(kind, index, hit, seam_rays, mesh, atlas, skin):
    """Mean linear colour of the visible body skin per angle bin in the band just below the seam."""
    points, uvs, triangles = mesh
    depth = seam_rays[:, None] - SCAN_HEIGHTS[None, :]
    keep = (kind == BODY) & (depth > 0.002) & (depth < BAND_M)
    uv = barycentric(points, uvs, triangles, index[keep], hit[keep])
    skin_ok = _sample(skin, uv) > SKIN_MIN
    colour = srgb_to_linear(_sample(atlas, uv[skin_ok])[:, :3])
    bins = (np.nonzero(keep)[0] // SUB_ANGLES)[skin_ok]
    sums = np.zeros((ANGLE_BINS, 3))
    np.add.at(sums, bins, colour)
    counts = np.bincount(bins, minlength=ANGLE_BINS).astype(float)
    return _circular_smooth(sums / np.maximum(counts, 1)[:, None], counts)


def _box(a, radius, axis, wrap):
    pad = [(0, 0)] * a.ndim
    pad[axis] = (radius + 1, radius)
    padded = np.pad(a, pad, mode="wrap" if wrap else "edge")
    total = np.cumsum(padded, axis=axis)
    upper = np.take(total, np.arange(2 * radius + 1, padded.shape[axis]), axis=axis)
    lower = np.take(total, np.arange(0, padded.shape[axis] - 2 * radius - 1), axis=axis)
    return (upper - lower) / (2 * radius + 1)


def blur(a, sigma_cols, sigma_rows):
    """Three box passes per axis: about a Gaussian; columns wrap around the head, rows clamp."""
    for axis, sigma, wrap in ((1, sigma_cols, True), (0, sigma_rows, False)):
        radius = max(1, int(round(sigma)))
        for _ in range(3):
            a = _box(a, radius, axis, wrap)
    return a


def face_tile(shape, pad=2):
    """Pixel slices of the face tile (with the atlas's padding) in the bottom-up atlas, and the chart angle
    and height of each pixel."""
    rows, cols = shape[:2]
    x0, y0, x1, y1 = TILES["face"]
    lo_x, hi_x = round(x0 * cols), round(x1 * cols)
    lo_y, hi_y = round(y0 * rows), round(y1 * rows)
    u = np.clip((np.arange(lo_x - pad, hi_x + pad) + 0.5 - lo_x) / (hi_x - lo_x), 0, 1)
    v = np.clip((np.arange(lo_y - pad, hi_y + pad) + 0.5 - lo_y) / (hi_y - lo_y), 0, 1)
    angle, height = np.meshgrid((u - 0.5) * 2 * np.pi, CHART_BASE_M + CHART_HEIGHT_M * v)
    return (slice(lo_y - pad, hi_y + pad), slice(lo_x - pad, hi_x + pad)), angle, height


def transfer(atlas, seam, body):
    """Pull the face tile's low frequencies to the body colour near the seam; return the new atlas."""
    region, angle, height = face_tile(atlas.shape)
    tile = srgb_to_linear(atlas[region][..., :3])
    rows, cols = tile.shape[:2]
    low = blur(tile, BLUR_M / CHART_WIDTH_M * cols, BLUR_M / CHART_HEIGHT_M * rows)
    position = (angle + np.pi) / (2 * np.pi) * ANGLE_BINS - 0.5
    index = np.arange(ANGLE_BINS)
    edge = np.interp(position, index, seam, period=ANGLE_BINS)
    target = np.stack([np.interp(position, index, body[:, c], period=ANGLE_BINS) for c in range(3)], axis=-1)
    t = np.clip((height - edge - FEATHER_M[0]) / (FEATHER_M[1] - FEATHER_M[0]), 0, 1)
    weight = (1 - t * t * (3 - 2 * t))[..., None]
    gain = np.clip(target / np.maximum(low, 1e-4), *GAIN_RANGE)
    out = atlas.copy()
    out[region + (slice(0, 3),)] = linear_to_srgb(tile * (1 + weight * (gain - 1)))
    return out


def _smoothstep(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def _around(values, position):
    """Per-bin rows interpolated around the head at fractional bin positions."""
    index = np.arange(ANGLE_BINS)
    return np.stack([np.interp(position, index, values[:, c], period=ANGLE_BINS) for c in range(values.shape[1])],
                    axis=-1)


def _angle(points):
    return np.arctan2(points[:, 0], AXIS_Y - points[:, 1])


def _frame(angle):
    """Outward and sideways horizontal unit vectors around the head axis."""
    return np.stack((np.sin(angle), -np.cos(angle)), axis=-1), np.stack((np.cos(angle), np.sin(angle)), axis=-1)


def _local(normals, angle):
    """Normals in the head's frame at each angle: (outward, sideways, up)."""
    out, side = _frame(angle)
    return np.stack(((normals[:, :2] * out).sum(1), (normals[:, :2] * side).sum(1), normals[:, 2]), axis=1)


def seam_normal(kind, index, hit, seam_rays, mesh, normals):
    """Per angle bin, the patch's plus the body's mean shading normal at the visible seam (head frame)."""
    points, _uvs, triangles = mesh
    above = SCAN_HEIGHTS[None, :] - seam_rays[:, None]
    total = np.zeros((ANGLE_BINS, 3))
    for which, near in ((FACE, (above > 0) & (above < NORMAL_SAMPLE_M)),
                        (BODY, (above < 0) & (above > -NORMAL_SAMPLE_M))):
        keep = (kind == which) & near
        values = _local(barycentric(points, normals, triangles, index[keep], hit[keep]), _angle(hit[keep]))
        bins = np.nonzero(keep)[0] // SUB_ANGLES
        sums = np.zeros((ANGLE_BINS, 3))
        np.add.at(sums, bins, values)
        counts = np.bincount(bins, minlength=ANGLE_BINS).astype(float)
        total += _circular_smooth(sums / np.maximum(counts, 1)[:, None], counts)
    return total


def seam_normals(points, normals, kind, seam, target):
    """Corner normals turned toward `target` (per angle bin, head frame) near the visible seam.

    `points`, `normals` and `kind` are per corner (reference space, the corner's polygon kind)."""
    angle = _angle(points)
    position = (angle + np.pi) / (2 * np.pi) * ANGLE_BINS - 0.5
    above = points[:, 2] - np.interp(position, np.arange(ANGLE_BINS), seam, period=ANGLE_BINS)
    out, side = _frame(angle)
    local = _around(target, position)
    world = np.concatenate((local[:, :1] * out + local[:, 1:2] * side, local[:, 2:]), axis=1)
    world /= np.maximum(np.linalg.norm(world, axis=1, keepdims=True), 1e-9)
    near = ((kind == FACE) & (above > -NORMAL_HIDDEN_M)) | ((kind == BODY) & (above < NORMAL_HIDDEN_M))
    # Negative reach is the hidden side: it turns fully.
    reach = np.where(kind == FACE, above / NORMAL_BAND_M[0], -above / NORMAL_BAND_M[1])
    behind_jaw = _smoothstep((np.abs(angle) - NORMAL_ANGLES[0]) / (NORMAL_ANGLES[1] - NORMAL_ANGLES[0]))
    weight = np.where(near, 1 - _smoothstep(reach), 0.0) * behind_jaw
    turned = normals + weight[:, None] * (world - normals)
    return turned / np.linalg.norm(turned, axis=1, keepdims=True)


def _mesh_arrays(body, ground):
    """Per-loop reference positions and atlas UVs, loop triangles, and each triangle's kind."""
    mesh = body.data
    mesh.calc_loop_triangles()
    triangles = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int32)
    mesh.loop_triangles.foreach_get("loops", triangles)
    triangles = triangles.reshape(-1, 3)
    vertex = np.empty(len(mesh.loops), dtype=np.int32)
    mesh.loops.foreach_get("vertex_index", vertex)
    co = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
    mesh.vertices.foreach_get("co", co)
    points = co.reshape(-1, 3)[vertex].astype(float) + np.array((0.0, 0.0, ground))
    uvs = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers[0].data.foreach_get("uv", uvs)
    uvs = uvs.reshape(-1, 2).astype(float)
    centre = uvs[triangles].mean(axis=1)
    x0, y0, x1, y1 = TILES["face"]
    face = (centre[:, 0] >= x0) & (centre[:, 0] <= x1) & (centre[:, 1] >= y0) & (centre[:, 1] <= y1)
    kinds = np.where(face, FACE, np.where(centre[:, 0] < 0.5, BODY, OTHER))
    return (points, uvs, triangles), kinds


def _cast(mesh, kinds):
    """First hit of every scan ray: (kind, triangle index, hit point) shaped like the scan."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree

    points, _uvs, triangles = mesh
    tree = BVHTree.FromPolygons([Vector(p) for p in points], triangles.tolist(), epsilon=0.0)
    origin, direction = rays()
    shape = origin.shape[:2]
    index = np.full(shape, -1)
    hit = np.zeros(shape + (3,))
    for i, j in np.ndindex(*shape):
        location, _normal, found, _distance = tree.ray_cast(Vector(origin[i, j]), Vector(direction[i, j]), 0.5)
        if found is not None:
            index[i, j], hit[i, j] = found, location
    kind = np.where(index >= 0, kinds[np.maximum(index, 0)], MISS)
    return kind, index, hit


def _turn_normals(body, mesh, kinds, scan, seam):
    """Set the body's corner normals turned across the seam as custom normals; `scan` is the cast's
    (kind, triangle index, hit) and `seam` the (per bin, per ray) seam heights."""
    points, _uvs, triangles = mesh
    corner_kind = np.full(len(points), OTHER)
    for column in range(3):
        corner_kind[triangles[:, column]] = kinds
    normals = np.empty(len(points) * 3, dtype=np.float32)
    body.data.corner_normals.foreach_get("vector", normals)
    normals = normals.reshape(-1, 3).astype(float)
    target = seam_normal(*scan, seam[1], mesh, normals)
    turned = seam_normals(points, normals, corner_kind, seam[0], target)
    body.data.normals_split_custom_set([tuple(n) for n in turned])
    body.data.update()


def match(body, ground, skin):
    """Apply the seam transfer to the body material's colour atlas and the body's corner normals in place;
    `skin` is the mask's R channel (bottom-up, atlas size). Returns the seam height and the body colour per
    angle bin."""
    image = body.active_material.node_tree.nodes["Principled BSDF"].inputs["Base Color"].links[0].from_node.image
    cols, rows = image.size
    pixels = np.empty(rows * cols * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(rows, cols, 4)
    mesh, kinds = _mesh_arrays(body, ground)
    kind, index, hit = _cast(mesh, kinds)
    seam, seam_rays = seam_heights(kind)
    colour = body_colour(kind, index, hit, seam_rays, mesh, pixels, skin)
    image.pixels.foreach_set(transfer(pixels, seam, colour).ravel())
    image.update()
    # The exporter writes packed images from their packed bytes: repack the edited pixels.
    image.pack()
    _turn_normals(body, mesh, kinds, (kind, index, hit), (seam, seam_rays))
    return seam, colour
