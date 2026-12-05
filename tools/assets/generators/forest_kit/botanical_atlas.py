"""High-detail botanical RGBA alpha-cutout atlases, furrowed bark maps and closed 3D frond cards.

Generates crisp 1024x1024 alpha-tested (`MASK`, `doubleSided: false`) botanical
leaf-spray, fern frond, Araucaria needle-rosette, Cecropia palmate fan and
tropical shrub atlases with 20 px RGB edge-bleed dilation (preventing dark
mipmap fringes at distance), plus deeply furrowed mossy rainforest bark maps
and strictly closed outward-wound two-manifold 3D curved frond-card shells
(`ART-003-I01`, `ART-009-I03`).
"""

import math
import struct
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from generators.sculpt import bake as sculpting_bake

TAU = 2.0 * math.pi


def _srgb_to_linear(rgb):
    arr = np.asarray(rgb, dtype=np.float64)
    return np.where(arr <= 0.04045, arr / 12.92, ((arr + 0.055) / 1.055) ** 2.4)


def _png_rows(array, channels):
    raw = array.astype(np.int16)
    left = np.zeros_like(raw)
    left[:, channels:] = raw[:, :-channels]
    up = np.zeros_like(raw)
    up[1:] = raw[:-1]
    upper_left = np.zeros_like(raw)
    upper_left[1:, channels:] = raw[:-1, :-channels]
    estimate = left + up - upper_left
    pa = np.abs(estimate - left)
    pb = np.abs(estimate - up)
    pc = np.abs(estimate - upper_left)
    paeth = np.where((pa <= pb) & (pa <= pc), left, np.where(pb <= pc, up, upper_left))
    candidates = np.stack((raw, raw - left, raw - up, raw - (left + up) // 2, raw - paeth)) % 256
    cost = np.abs(np.where(candidates > 127, candidates - 256, candidates)).sum(axis=2)
    choice = cost.argmin(axis=0)
    rows = candidates[choice, np.arange(raw.shape[0])].astype(np.uint8)
    return np.concatenate((choice.astype(np.uint8)[:, None], rows), axis=1)


def png_rgba_bytes(array):
    """Encode bottom-up RGBA float `[0..1]` array as deterministic 8-bit RGBA PNG."""
    rgba = np.clip(np.rint(array[::-1, :, :4] * 255.0), 0, 255).astype(np.uint8)
    h, w = rgba.shape[:2]
    filtered = _png_rows(rgba.reshape(h, w * 4), 4)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(filtered.tobytes(), 9))
        + chunk(b"IEND", b"")
    )


def dilate_rgb_over_alpha(rgba, steps=20):
    """Bleed opaque RGB outward into transparent pixels so mipmaps never show dark borders."""
    out = rgba.copy()
    valid = out[..., 3] > 0.35
    rgb = out[..., :3].copy()
    for _ in range(steps):
        empty = ~valid
        if not empty.any():
            break
        acc = np.zeros_like(rgb)
        cnt = np.zeros(valid.shape, dtype=np.float64)
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            v = np.roll(np.roll(valid, dy, axis=0), dx, axis=1)
            m = v & empty
            acc += np.where(m[..., None], np.roll(np.roll(rgb, dy, axis=0), dx, axis=1), 0.0)
            cnt += m.astype(np.float64)
        fill = cnt > 0.0
        if not fill.any():
            break
        rgb = np.where(fill[..., None], acc / np.maximum(cnt, 1.0)[..., None], rgb)
        valid |= fill
    out[..., :3] = rgb
    return out


def pack_maps(images, rgba_keys=("color",)):
    """Embed images as deterministic PNGs (RGBA for alpha-cutout keys, RGB otherwise)."""
    with TemporaryDirectory() as tmp:
        for name, image in list(images.items()):
            path = Path(tmp) / f"{name}.png"
            pix = sculpting_bake.pixels(image)
            if name in rgba_keys:
                path.write_bytes(png_rgba_bytes(pix))
            else:
                path.write_bytes(sculpting_bake.png_bytes(pix))
            loaded = bpy.data.images.load(str(path))
            loaded.colorspace_settings.name = image.colorspace_settings.name
            loaded.name = image.name
            loaded.pack()
            image.user_remap(loaded)
            bpy.data.images.remove(image)
            images[name] = loaded
    return images


def make_image_rgba(name, size, color_space):
    img = bpy.data.images.new(name, width=size, height=size, alpha=True, float_buffer=False)
    img.colorspace_settings.name = color_space
    return img


def mask_material(images, name="Botanical Foliage", cutoff=0.45):
    """Single-sided glTF `MASK` PBR material (valid under ART-009-I03, works with leaf_surface.wesl)."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = True
    if hasattr(mat, "blend_method"):
        mat.blend_method = "CLIP"
    if hasattr(mat, "alpha_threshold"):
        mat.alpha_threshold = cutoff
    n = sculpting_bake.Nodes(mat)
    shader = n.nodes["Principled BSDF"]

    col = n.new("ShaderNodeTexImage")
    col.image = images["color"]
    n.link(col.outputs["Color"], shader.inputs["Base Color"])

    gt = n.new("ShaderNodeMath")
    gt.operation = "GREATER_THAN"
    gt.inputs[1].default_value = cutoff
    n.link(col.outputs["Alpha"], gt.inputs[0])
    n.link(gt.outputs["Value"], shader.inputs["Alpha"])

    nrm_img = n.new("ShaderNodeTexImage")
    nrm_img.image = images["normal"]
    nrm_map = n.new("ShaderNodeNormalMap")
    n.link(nrm_img.outputs["Color"], nrm_map.inputs["Color"])
    n.link(nrm_map.outputs["Normal"], shader.inputs["Normal"])

    orm = n.new("ShaderNodeTexImage")
    orm.image = images["orm"]
    sep = n.new("ShaderNodeSeparateColor")
    n.link(orm.outputs["Color"], sep.inputs["Color"])
    n.link(sep.outputs["Green"], shader.inputs["Roughness"])
    n.link(sep.outputs["Blue"], shader.inputs["Metallic"])

    out_grp = n.nodes.new("ShaderNodeGroup")
    out_grp.node_tree = sculpting_bake._gltf_output_group()
    n.link(sep.outputs["Red"], out_grp.inputs["Occlusion"])
    return mat


PARTS = ("structure", "twig", "foliage")


def declare_part(material, part):
    """Declare what a primitive is, as glTF material extras the client reads (never inferred from names).

    structure: roots, main trunk, structural and secondary branches (the camera never hides it).
    twig: fine shoots that may be hidden where they block the view.
    foliage: leaves and fronds (hidden where they block the view).
    """
    if part not in PARTS:
        raise ValueError(f"unknown botanical part {part!r}")
    material["tbg_part"] = part
    return material


def opaque_material(images, name="Rainforest Bark"):
    """Single-sided glTF `OPAQUE` PBR material."""
    mat = sculpting_bake.runtime_material(images)
    mat.name = name
    return mat


def _value_noise(rng, size, cells):
    grid = rng.random((cells + 1, cells + 1))
    ax = np.linspace(0.0, cells, size, endpoint=False)
    i = ax.astype(int)
    f = ax - i
    f = f * f * (3.0 - 2.0 * f)
    r0 = grid[i][:, i]
    # Proper 2D separable bilinear interpolation
    a = grid[i][:, i] * (1.0 - f)[None, :] + grid[i][:, i + 1] * f[None, :]
    b = grid[i + 1][:, i] * (1.0 - f)[None, :] + grid[i + 1][:, i + 1] * f[None, :]
    return a * (1.0 - f)[:, None] + b * f[:, None]


def _fbm(rng, size, cell_list):
    acc = np.zeros((size, size), dtype=np.float64)
    w, tot = 1.0, 0.0
    for c in cell_list:
        acc += _value_noise(rng, size, c) * w
        tot += w
        w *= 0.5
    return acc / tot


def _normal_from_height(height, strength=2.6):
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * strength
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * strength
    n = np.stack((-dx, -dy, np.ones_like(height)), axis=-1)
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-8)
    return n * 0.5 + 0.5


def _draw_segment(canvas_alpha, canvas_rgb, canvas_h, canvas_r, canvas_ao,
                  u, v, x0, y0, x1, y1, r0, r1, col, h_val, rough_val, ao_val=0.82):
    """Rasterize a tapered woody twig/petiole segment onto the atlas."""
    dx, dy = x1 - x0, y1 - y0
    l2 = max(dx * dx + dy * dy, 1e-8)
    t = np.clip(((u - x0) * dx + (v - y0) * dy) / l2, 0.0, 1.0)
    px = x0 + dx * t
    py = y0 + dy * t
    dist = np.hypot(u - px, v - py)
    rad = r0 * (1.0 - t) + r1 * t
    mask = dist <= rad
    if not mask.any():
        return
    cyl = np.sqrt(np.maximum(0.0, 1.0 - (dist / np.maximum(rad, 1e-6)) ** 2))
    shade = 0.72 + 0.35 * cyl
    h_cur = h_val + 0.08 * cyl
    write = mask & (h_cur >= canvas_h - 0.01)
    canvas_alpha[write] = 1.0
    canvas_rgb[write] = np.clip(col[None, :] * shade[write, None], 0.0, 1.0)
    canvas_h[write] = h_cur[write]
    canvas_r[write] = rough_val
    canvas_ao[write] = ao_val * (0.78 + 0.22 * cyl[write])


def _draw_botanical_leaf(canvas_alpha, canvas_rgb, canvas_h, canvas_r, canvas_ao,
                         u, v, cx, cy, angle, length, width, col_base, col_tip, col_vein,
                         z_layer, rough_base=0.58, serration=0.0, heart=0.0, noise_map=None):
    """Rasterize one organic veined tropical leaf with pointed drip-tip and midrib fold."""
    ca, sa = math.cos(-angle), math.sin(-angle)
    du = u - cx
    dv = v - cy
    # Local coordinates: lx along leaf length [0..1], ly across width [-1..1]
    lx = (du * ca - dv * sa) / max(length, 1e-5)
    ly = (du * sa + dv * ca) / max(width, 1e-5)

    in_box = (lx >= -0.05) & (lx <= 1.05) & (np.abs(ly) <= 1.35)
    if not in_box.any():
        return

    slx = lx[in_box]
    sly = ly[in_box]
    # Natural slender tropical rainforest blade silhouette tapering to pointed drip-tip!
    t = np.clip(slx, 0.0, 1.0)
    if heart > 0.0:
        notch = heart * np.exp(-((np.abs(sly) * 2.2) ** 2)) * 0.22
        t_eff = np.clip((slx - notch) / max(1.0 - notch.min() if notch.size else 1.0, 0.5), 0.0, 1.0)
    else:
        t_eff = t
    # Pointed elliptical drip-tip profile (more organic & less blobby than broad oval)
    half_w = np.sin(np.pi * np.power(t_eff, 0.68)) * (1.0 - 0.22 * t_eff * t_eff)
    if serration > 0.0:
        half_w = half_w * (1.0 - serration * (0.5 - 0.5 * np.cos(t_eff * 18.0 * math.pi)))

    # Soft pointed tip
    inside = (slx >= 0.0) & (slx <= 1.0) & (np.abs(sly) <= half_w) & (half_w > 0.015)
    if not inside.any():
        return

    w_norm = np.abs(sly[inside]) / np.maximum(half_w[inside], 1e-4)
    ti = t_eff[inside]
    # Midrib + arched lateral pinnate veins!
    midrib = np.exp(-((np.abs(sly[inside]) * 14.0) ** 2)) * (1.0 - 0.65 * ti)
    vein_phase = ti * 13.0 - np.abs(sly[inside]) * 3.8
    lat_vein = np.power(np.maximum(0.0, np.cos(vein_phase * math.pi)), 10.0) * (1.0 - w_norm * 0.65) * 0.55
    vein = np.clip(midrib + lat_vein, 0.0, 1.0)

    # Organic slight V-cupped cross-section + vein height relief!
    leaf_h = z_layer + 0.055 * (1.0 - w_norm * w_norm) + 0.025 * midrib + 0.012 * lat_vein - 0.02 * ti
    idx_all = np.flatnonzero(in_box)[inside]
    h_flat = canvas_h.ravel()
    keep = leaf_h >= h_flat[idx_all]
    if not keep.any():
        return
    idx_w = idx_all[keep]

    ti_k = ti[keep]
    vein_k = vein[keep]
    wn_k = w_norm[keep]
    col_grad = col_base[None, :] * (1.0 - ti_k[:, None] * 0.78) + col_tip[None, :] * (ti_k[:, None] * 0.78)
    # Subtle sunlit upper-margin lift + organic chlorophyll noise
    col_leaf = col_grad * (1.0 - vein_k[:, None] * 0.34) + col_vein[None, :] * (vein_k[:, None] * 0.34)
    if noise_map is not None:
        nv = noise_map.ravel()[idx_w]
        col_leaf *= (0.86 + 0.28 * nv)[:, None]
    # Slight darkening near base petiole
    col_leaf *= (0.82 + 0.24 * np.clip(ti_k * 2.2, 0.0, 1.0))[:, None]

    canvas_alpha.ravel()[idx_w] = 1.0
    canvas_rgb.reshape(-1, 3)[idx_w] = np.clip(col_leaf, 0.0, 1.0)
    h_flat[idx_w] = leaf_h[keep]
    canvas_r.ravel()[idx_w] = np.clip(rough_base + 0.08 * vein_k - 0.06 * (1.0 - wn_k), 0.38, 0.88)
    canvas_ao.ravel()[idx_w] = np.clip(0.62 + 0.38 * z_layer - 0.10 * (1.0 - ti_k), 0.45, 1.0)


def paint_botanical_atlas(kind, seed=101, size=1024, palette=None):
    """Paint a 1024x1024 RGBA `color`, RGB `normal`, and half-res `orm` botanical foliage atlas."""
    rng = np.random.default_rng(seed)
    v, u = np.mgrid[0:size, 0:size] / float(size)  # bottom-up rows (`v=0` bottom, `v=1` top)
    alpha = np.zeros((size, size), dtype=np.float64)
    rgb = np.zeros((size, size, 3), dtype=np.float64)
    height = np.full((size, size), -1.0, dtype=np.float64)
    rough = np.full((size, size), 0.62, dtype=np.float64)
    ao = np.full((size, size), 0.88, dtype=np.float64)
    n_org = _fbm(rng, size, [8, 22, 64])

    pal = palette or {}
    c_deep = np.array(pal.get("deep", [0.032, 0.095, 0.024]))
    c_mid = np.array(pal.get("mid", [0.075, 0.195, 0.042]))
    c_tip = np.array(pal.get("tip", [0.165, 0.305, 0.062]))
    c_vein = np.array(pal.get("vein", [0.220, 0.340, 0.095]))
    c_twig = np.array(pal.get("twig", [0.105, 0.072, 0.042]))

    if kind == "broadleaf_spray":
        # Forked rainforest woody branch bearing 28 layered elliptical drip-tip leaves!
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.04, 0.50, 0.78, 0.015, 0.005, c_twig, 0.30, 0.86)
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.28, 0.24, 0.62, 0.010, 0.004, c_twig, 0.32, 0.86)
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.34, 0.76, 0.66, 0.010, 0.004, c_twig, 0.32, 0.86)
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.54, 0.30, 0.82, 0.008, 0.003, c_twig, 0.34, 0.86)
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.58, 0.71, 0.84, 0.008, 0.003, c_twig, 0.34, 0.86)

        leaves = [
            # Lower shaded tier (gives dense core volume while outer tips stay airy & jagged!)
            (0.49, 0.20, 2.55, 0.26, 0.095, 0.24),
            (0.51, 0.22, 0.62, 0.26, 0.095, 0.26),
            (0.38, 0.36, 2.72, 0.25, 0.092, 0.28),
            (0.62, 0.38, 0.44, 0.25, 0.092, 0.30),
            (0.32, 0.49, 2.38, 0.27, 0.096, 0.34),
            (0.68, 0.50, 0.74, 0.27, 0.096, 0.36),
            (0.24, 0.60, 2.15, 0.23, 0.084, 0.40),
            (0.76, 0.62, 0.98, 0.23, 0.084, 0.42),
            (0.49, 0.42, 1.88, 0.26, 0.095, 0.45),
            (0.51, 0.46, 1.24, 0.26, 0.095, 0.48),
            (0.37, 0.61, 2.04, 0.25, 0.088, 0.52),
            (0.63, 0.63, 1.10, 0.25, 0.088, 0.54),
            (0.29, 0.72, 2.48, 0.22, 0.078, 0.58),
            (0.71, 0.74, 0.68, 0.22, 0.078, 0.60),
            (0.41, 0.74, 1.86, 0.24, 0.085, 0.64),
            (0.59, 0.75, 1.28, 0.24, 0.085, 0.66),
            # Sunlit upper crown leaves & terminal drip-tip shoots!
            (0.50, 0.70, 1.56, 0.26, 0.092, 0.72),
            (0.34, 0.80, 1.98, 0.21, 0.074, 0.75),
            (0.66, 0.80, 1.16, 0.21, 0.074, 0.77),
            (0.46, 0.81, 1.72, 0.19, 0.068, 0.81),
            (0.54, 0.81, 1.40, 0.19, 0.068, 0.83),
            # Side accent sprigs
            (0.24, 0.44, 2.95, 0.20, 0.072, 0.38),
            (0.76, 0.46, 0.20, 0.20, 0.072, 0.39),
            (0.42, 0.26, 2.18, 0.22, 0.080, 0.44),
            (0.58, 0.28, 0.96, 0.22, 0.080, 0.46),
            (0.22, 0.68, 2.66, 0.18, 0.064, 0.62),
            (0.78, 0.70, 0.46, 0.18, 0.064, 0.63),
            (0.50, 0.56, 1.58, 0.22, 0.082, 0.69),
        ]
        for idx, (cx, cy, ang, ln, wd, zl) in enumerate(leaves):
            tint = float(rng.uniform(0.80, 1.22))
            depth_mix = (zl - 0.24) / 0.62
            cb = (c_deep * (1.0 - depth_mix * 0.55) + c_mid * (depth_mix * 0.55)) * tint
            ct = (c_mid * (1.0 - depth_mix * 0.68) + c_tip * (depth_mix * 0.68)) * tint
            _draw_botanical_leaf(
                alpha, rgb, height, rough, ao, u, v,
                cx + float(rng.uniform(-0.015, 0.015)), cy + float(rng.uniform(-0.015, 0.015)),
                ang + float(rng.uniform(-0.14, 0.14)), ln * 1.12, wd * 0.76, cb, ct, c_vein, zl,
                rough_base=0.52, noise_map=n_org,
            )

    elif kind == "araucaria_bough":
        # Authentic Brazilian Paraná Pine (Araucaria angustifolia) dense spiky needle rosettes!
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.04, 0.50, 0.82, 0.018, 0.008, c_twig, 0.36, 0.88)
        for bx, by in ((0.24, 0.48), (0.76, 0.48), (0.28, 0.72), (0.72, 0.72)):
            _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, by - 0.18, bx, by, 0.012, 0.006, c_twig, 0.38, 0.88)
        # Radiating sharp triangular scale-needles clustered in candelabra tufts!
        tuft_centers = [
            (0.50, 0.28, 0.30, 0.22),
            (0.28, 0.46, 0.38, 0.23),
            (0.72, 0.46, 0.40, 0.23),
            (0.50, 0.52, 0.52, 0.25),
            (0.30, 0.70, 0.62, 0.22),
            (0.70, 0.70, 0.64, 0.22),
            (0.50, 0.76, 0.78, 0.23),
        ]
        for tx, ty, zl, rad in tuft_centers:
            n_needles = 32
            for k in range(n_needles):
                ang = TAU * k / n_needles + float(rng.uniform(-0.08, 0.08))
                ln = rad * float(rng.uniform(0.74, 1.12))
                wd = ln * 0.115
                tint = float(rng.uniform(0.80, 1.20))
                depth_mix = (zl - 0.25) / 0.58
                cb = (c_deep * (1.0 - depth_mix * 0.5) + c_mid * (depth_mix * 0.5)) * tint
                ct = (c_mid * (1.0 - depth_mix * 0.6) + c_tip * (depth_mix * 0.6)) * tint
                _draw_botanical_leaf(
                    alpha, rgb, height, rough, ao, u, v, tx, ty, ang, ln, wd, cb, ct, c_vein,
                    zl + (k % 3) * 0.03, rough_base=0.60, noise_map=n_org,
                )

    elif kind == "cecropia_fan":
        # Authentic South American Cecropia (Embaúba) iconic 9-lobed palmate umbrella leaf!
        cx, cy = 0.50, 0.46
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.03, cx, cy, 0.014, 0.011, c_vein * 0.75, 0.55, 0.78)
        n_lobes = 9
        for k in range(n_lobes):
            # Fan angles spanning full umbrella rosette, largest lobes pointing outward/upward!
            ang = math.pi * 0.5 + (k - 4) * (TAU / n_lobes)
            size_fac = 1.0 - 0.16 * abs(k - 4) / 4.0
            ln = 0.43 * size_fac
            wd = 0.115 * size_fac
            zl = 0.45 + 0.04 * (k % 3)
            _draw_botanical_leaf(
                alpha, rgb, height, rough, ao, u, v, cx, cy, ang, ln, wd,
                c_deep * 1.05, c_tip, c_vein, zl, rough_base=0.58, serration=0.04, noise_map=n_org,
            )

    elif kind == "fern_frond":
        # Authentic prehistoric Sword Fern / Tree Fern feathery pinnate frond (28 opposite pinnae)!
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.02, 0.50, 0.94, 0.015, 0.003, c_twig, 0.60, 0.80)
        pairs = 15
        for i in range(pairs):
            t = 0.08 + (i / (pairs - 1)) * 0.84
            # Broadest pinnae at 25-45% along rachis, tapering gracefully to fine tip!
            span = 0.42 * math.sin(math.pi * (0.12 + t * 0.86)) * (1.12 - 0.25 * t)
            wd = max(0.020, 0.048 * (1.0 - 0.52 * t))
            zl = 0.36 + 0.34 * t
            for side in (-1.0, 1.0):
                ang = (0.0 if side > 0 else math.pi) + side * (0.28 + 0.34 * t)
                tint = float(rng.uniform(0.90, 1.12))
                cb = (c_deep * (1.0 - t * 0.45) + c_mid * (t * 0.45)) * tint
                ct = (c_mid * (1.0 - t * 0.60) + c_tip * (t * 0.60)) * tint
                _draw_botanical_leaf(
                    alpha, rgb, height, rough, ao, u, v,
                    0.50, t + (0.008 if side > 0 else 0.0), ang, span, wd, cb, ct, c_vein,
                    zl + (0.01 if side > 0 else 0.0), rough_base=0.56, serration=0.14, noise_map=n_org,
                )
        # Terminal pointed apex leaflet
        _draw_botanical_leaf(
            alpha, rgb, height, rough, ao, u, v, 0.50, 0.88, math.pi * 0.5, 0.11, 0.024,
            c_mid, c_tip * 1.1, c_vein, 0.80, rough_base=0.54, noise_map=n_org,
        )

    else:  # tropical_shrub (Philodendron / Heliconia rainforest understory bush!)
        # Top/main region (u in [0.0..1.0], v in [0.16..1.0]): lush branching bush leaf spray!
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.16, 0.50, 0.72, 0.016, 0.006, c_twig, 0.34, 0.86)
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.34, 0.26, 0.60, 0.011, 0.004, c_twig, 0.36, 0.86)
        _draw_segment(alpha, rgb, height, rough, ao, u, v, 0.50, 0.36, 0.74, 0.62, 0.011, 0.004, c_twig, 0.36, 0.86)
        shrub_leaves = [
            (0.46, 0.28, 2.48, 0.30, 0.125, 0.32, 0.45),
            (0.54, 0.28, 0.66, 0.30, 0.125, 0.34, 0.45),
            (0.32, 0.44, 2.76, 0.28, 0.118, 0.38, 0.50),
            (0.68, 0.45, 0.38, 0.28, 0.118, 0.40, 0.50),
            (0.26, 0.58, 2.24, 0.29, 0.122, 0.46, 0.55),
            (0.74, 0.59, 0.90, 0.29, 0.122, 0.48, 0.55),
            (0.45, 0.48, 1.94, 0.31, 0.132, 0.54, 0.55),
            (0.55, 0.49, 1.20, 0.31, 0.132, 0.56, 0.55),
            (0.34, 0.66, 2.02, 0.27, 0.112, 0.64, 0.40),
            (0.66, 0.67, 1.12, 0.27, 0.112, 0.66, 0.40),
            (0.50, 0.64, 1.57, 0.31, 0.128, 0.74, 0.50),
            (0.42, 0.72, 1.80, 0.24, 0.098, 0.80, 0.30),
            (0.58, 0.72, 1.34, 0.24, 0.098, 0.82, 0.30),
        ]
        for cx, cy, ang, ln, wd, zl, hrt in shrub_leaves:
            tint = float(rng.uniform(0.84, 1.16))
            dm = (zl - 0.30) / 0.56
            cb = (c_deep * (1.0 - dm * 0.52) + c_mid * (dm * 0.52)) * tint
            ct = (c_mid * (1.0 - dm * 0.64) + c_tip * (dm * 0.64)) * tint
            _draw_botanical_leaf(
                alpha, rgb, height, rough, ao, u, v,
                cx + float(rng.uniform(-0.015, 0.015)), cy + float(rng.uniform(-0.012, 0.012)),
                ang + float(rng.uniform(-0.10, 0.10)), ln, wd, cb, ct, c_vein, zl,
                rough_base=0.48, heart=hrt, noise_map=n_org,
            )
        # Bottom opaque woody stem strip (`v < 0.14`) so woody shrub stems share the single MASK material!
        stem_mask = v < 0.14
        bark_fib = 0.5 + 0.5 * np.sin(u * 210.0 + n_org * 6.5)
        alpha[stem_mask] = 1.0
        rgb[stem_mask] = np.clip(c_twig[None, :] * (0.70 + 0.55 * bark_fib[stem_mask, None]), 0.0, 1.0)
        height[stem_mask] = 0.40 + 0.18 * bark_fib[stem_mask]
        rough[stem_mask] = 0.88
        ao[stem_mask] = 0.76 + 0.20 * bark_fib[stem_mask]

    # Normalize height where opaque, smooth zero outside, bleed RGB outward into transparent margin!
    h_clean = np.where(alpha > 0.5, height, 0.0)
    normal = _normal_from_height(h_clean, strength=3.4)
    rgba = np.dstack((rgb, alpha))
    rgba = dilate_rgb_over_alpha(rgba, steps=22)

    # Convert linear RGB to sRGB for PNG storage (Blender color_space='sRGB' expects sRGB bytes!)
    srgb = np.where(rgba[..., :3] <= 0.0031308, rgba[..., :3] * 12.92,
                    1.055 * np.power(np.clip(rgba[..., :3], 0.0, 1.0), 1.0 / 2.4) - 0.055)
    color_out = np.dstack((np.clip(srgb, 0.0, 1.0), rgba[..., 3]))

    half = size // 2
    orm_half = np.ones((half, half, 4), dtype=np.float64)
    orm_half[..., 0] = ao.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm_half[..., 1] = rough.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm_half[..., 2] = 0.0

    return {
        "color": color_out.astype(np.float32),
        "normal": np.dstack((normal, np.ones((size, size)))).astype(np.float32),
        "orm": orm_half.astype(np.float32),
    }


def paint_bark_atlas(seed=202, size=1024, bark_srgb=(0.30, 0.22, 0.15), moss_amount=0.38):
    """Paint a razor-sharp deeply furrowed, mossy tropical rainforest bark PBR atlas."""
    rng = np.random.default_rng(seed)
    v, u = np.mgrid[0:size, 0:size] / float(size)
    macro = _fbm(rng, size, [6, 16, 40])
    fine = _fbm(rng, size, [36, 96, min(256, size // 2)])

    # Crisp vertical anastomosing bark ridges, fine longitudinal wood fibers & shadowed fissures!
    warp = (macro - 0.5) * 0.20 + (fine - 0.5) * 0.035
    ridge_a = 0.5 + 0.5 * np.cos(TAU * (u * 16.0 + warp * 5.2))
    ridge_b = 0.5 + 0.5 * np.cos(TAU * (u * 35.0 - warp * 8.0 + v * 1.5))
    fiber = 0.5 + 0.5 * np.cos(TAU * (u * 120.0 + warp * 14.0))
    ridges = np.power(0.55 * ridge_a + 0.30 * ridge_b + 0.15 * fiber, 0.72)
    fissure = np.clip((0.35 - ridges) / 0.35, 0.0, 1.0)
    plates = np.clip(0.5 + 0.5 * np.sin(v * 74.0 + macro * 13.0 + fine * 4.0), 0.0, 1.0)
    height = np.clip(0.50 * ridges + 0.22 * fine + 0.14 * fiber + 0.14 * plates - 0.45 * fissure, 0.0, 1.0)

    bark_lin = _srgb_to_linear(bark_srgb)
    # Rich sunlit gray-brown weathered ridges vs dark chocolate-umber bark cracks
    col = bark_lin[None, None, :] * (0.48 + 0.78 * ridges[..., None]) * (0.82 + 0.36 * fine[..., None])
    col *= 1.0 - 0.62 * fissure[..., None]
    # Pale tropical crustose lichen patches scattered on upper trunk
    lichen = np.clip((macro - 0.66) * 4.2, 0.0, 1.0) * np.clip((ridges - 0.45) * 2.5, 0.0, 1.0) * 0.36
    col = col * (1.0 - lichen[..., None]) + np.array([0.28, 0.32, 0.23])[None, None, :] * lichen[..., None]
    # Lush velvety rainforest moss clinging near lower trunk (`v < 0.38`) & damp crevices!
    base_damp = np.clip((0.40 - v) * 2.8, 0.0, 1.0)
    moss = np.clip((macro - 0.36) * 2.6, 0.0, 1.0) * (base_damp * 0.85 + fissure * 0.30) * moss_amount * 1.45
    moss = np.clip(moss, 0.0, 0.85)
    moss_lin = np.array([0.042, 0.105, 0.024]) * (0.75 + 0.50 * fine[..., None])
    col = col * (1.0 - moss[..., None]) + moss_lin * moss[..., None]

    srgb = np.where(col <= 0.0031308, col * 12.92, 1.055 * np.power(np.clip(col, 0.0, 1.0), 1.0 / 2.4) - 0.055)
    normal = _normal_from_height(height, strength=4.2)
    ao = np.clip(0.52 + 0.48 * ridges - 0.24 * fissure, 0.36, 1.0)
    rough = np.clip(0.82 + 0.14 * fissure + 0.06 * moss - 0.08 * fine, 0.68, 0.97)

    half = size // 2
    orm_half = np.ones((half, half, 4), dtype=np.float64)
    orm_half[..., 0] = ao.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm_half[..., 1] = rough.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm_half[..., 2] = 0.0

    return {
        "color": np.dstack((np.clip(srgb, 0.0, 1.0), np.ones((size, size)))).astype(np.float32),
        "normal": np.dstack((normal, np.ones((size, size)))).astype(np.float32),
        "orm": orm_half.astype(np.float32),
    }


def add_curved_frond_card(bm, uv_layer, origin, fwd, side, length, width,
                          arch=0.22, cup=0.08, thickness=0.005,
                          nu=2, nv=3, uv_box=(0.01, 0.01, 0.99, 0.99), jitter=None):
    """Add a curved, cupped, strictly closed outward-wound two-manifold 3D foliage frond card.

    `origin` is the stem attachment point; `fwd` points along card length; `side` points across width.
    Front faces look toward `+up = fwd x side`, back faces look toward `-up`, perimeter rim seals
    the 2-manifold shell cleanly (`ART-003-I01`, `doubleSided: false`).
    """
    f = Vector(fwd).normalized()
    s = Vector(side)
    s = (s - f * s.dot(f)).normalized()
    up = f.cross(s).normalized()
    orig = Vector(origin) + (jitter if jitter is not None else Vector((0.0, 0.0, 0.0)))
    u0, v0, u1, v1 = uv_box
    ht = thickness * 0.5

    top_grid = []
    bot_grid = []
    uv_grid = []
    for j in range(nv + 1):
        tv = j / nv
        row_t, row_b, row_uv = [], [], []
        # Natural botanical arch along frond length (`tv = 0..1`)
        droop = arch * length * (math.sin(math.pi * tv) * 0.55 - tv * tv * 0.82)
        for i in range(nu + 1):
            tu = i / nu
            su = (tu - 0.5) * 2.0  # [-1..1]
            # Gentle transverse cupping so leaves catch directional sunlight smoothly!
            cup_z = cup * width * (1.0 - su * su)
            pt = orig + f * (tv * length) + s * (su * width * 0.5) + up * (droop + cup_z)
            row_t.append(bm.verts.new(pt + up * ht))
            row_b.append(bm.verts.new(pt - up * ht))
            row_uv.append((u0 + (u1 - u0) * tu, v0 + (v1 - v0) * tv))
        top_grid.append(row_t)
        bot_grid.append(row_b)
        uv_grid.append(row_uv)

    def _add_face(verts, uvs):
        fc = bm.faces.new(verts)
        for lp, uv in zip(fc.loops, uvs):
            lp[uv_layer].uv = uv

    # Front (+up) & Back (-up) interior quads
    for j in range(nv):
        for i in range(nu):
            _add_face(
                (top_grid[j][i], top_grid[j][i + 1], top_grid[j + 1][i + 1], top_grid[j + 1][i]),
                (uv_grid[j][i], uv_grid[j][i + 1], uv_grid[j + 1][i + 1], uv_grid[j + 1][i]),
            )
            _add_face(
                (bot_grid[j][i], bot_grid[j + 1][i], bot_grid[j + 1][i + 1], bot_grid[j][i + 1]),
                (uv_grid[j][i], uv_grid[j + 1][i], uv_grid[j + 1][i + 1], uv_grid[j][i + 1]),
            )

    # Seal all 4 perimeter edges to guarantee strict closed two-manifold!
    for i in range(nu):
        # Bottom edge (j=0)
        _add_face(
            (bot_grid[0][i], bot_grid[0][i + 1], top_grid[0][i + 1], top_grid[0][i]),
            (uv_grid[0][i], uv_grid[0][i + 1], uv_grid[0][i + 1], uv_grid[0][i]),
        )
        # Top edge (j=nv)
        _add_face(
            (top_grid[nv][i], top_grid[nv][i + 1], bot_grid[nv][i + 1], bot_grid[nv][i]),
            (uv_grid[nv][i], uv_grid[nv][i + 1], uv_grid[nv][i + 1], uv_grid[nv][i]),
        )
    for j in range(nv):
        # Left edge (i=0)
        _add_face(
            (top_grid[j][0], top_grid[j + 1][0], bot_grid[j + 1][0], bot_grid[j][0]),
            (uv_grid[j][0], uv_grid[j + 1][0], uv_grid[j + 1][0], uv_grid[j][0]),
        )
        # Right edge (i=nu)
        _add_face(
            (bot_grid[j][nu], bot_grid[j + 1][nu], top_grid[j + 1][nu], top_grid[j][nu]),
            (uv_grid[j][nu], uv_grid[j + 1][nu], uv_grid[j + 1][nu], uv_grid[j][nu]),
        )


def build_blender_maps(arrays, rgba_keys=("color",)):
    """Create, populate, and pack Blender Image datablocks from numpy RGBA float arrays."""
    imgs = {}
    for name, arr in arrays.items():
        cs = "sRGB" if name == "color" else "Non-Color"
        img = make_image_rgba(name, arr.shape[0], cs) if name in rgba_keys else sculpting_bake.new_image(name, arr.shape[0], cs)
        sculpting_bake.store(img, arr)
        imgs[name] = img
    return pack_maps(imgs, rgba_keys=rgba_keys)
