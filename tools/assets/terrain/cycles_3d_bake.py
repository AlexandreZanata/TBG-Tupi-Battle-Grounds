"""ENV01-ENV02 High-Resolution 3D-Scattered Seamless Terrain Baker (Blender Cycles OptiX).

Constructs genuine 3D botanical and geological ground patches (with exact 3x3
toroidal periodic wrapping so every blade, leaf, twig, angular rock shard, mud
ripple and bedrock slab tiles with zero seam), combines them with per-pixel
4D-toroidal procedural Cycles micro-detail (soil crumbs, mineral grain, cracks,
sedimentary strata, organic humus mottling), bakes 2048 px production maps
(unlit linear Albedo, physical 3D Tangent-Space Normal, true 3D Height,
calibrated Roughness, raytraced Cavity AO), and linear-box-downsamples 2x to
1024 px game-ready stacked arrays for `tbg-world-client`.

Run headless via Blender:
    blender --background --factory-startup --python cycles_3d_bake.py -- <recipe.json> <out.npz> [--stone]
"""

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Vector

TAU = 2.0 * math.pi
PROD_SIZE = 2048
GAME_SIZE = 1024


def hex_linear(code):
    code = code.lstrip("#")
    out = []
    for i in (0, 2, 4):
        c = int(code[i : i + 2], 16) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*out, 1.0)


def _setup_cycles(samples=4):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.seed = 0
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = 2
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 0
    scene.cycles.transmission_bounces = 0
    scene.cycles.transparent_max_bounces = 0
    scene.cycles.volume_bounces = 0
    use_gpu = False
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "OPTIX"
        prefs.get_devices()
        for dev in prefs.devices:
            if dev.type == "OPTIX":
                dev.use = True
                use_gpu = True
            else:
                dev.use = False
    except Exception:
        use_gpu = False
    scene.cycles.device = "GPU" if use_gpu else "CPU"
    world = bpy.data.worlds.new("TerrainBakeWorld")
    scene.world = world
    world.light_settings.distance = 0.09
    return scene


def _periodic_offsets(x, y, tile, margin):
    """Return all (dx, dy) wraps needed so geometry crossing [0, tile] repeats seamlessly."""
    xs = [0.0]
    ys = [0.0]
    if x < margin:
        xs.append(tile)
    elif x > tile - margin:
        xs.append(-tile)
    if y < margin:
        ys.append(tile)
    elif y > tile - margin:
        ys.append(-tile)
    return [(dx, dy) for dx in xs for dy in ys]


def _periodic_height_field(rng, grid_n, freqs_amps):
    """Periodic field from a few hand-picked plane waves.

    Kept only for the wet-soil and geological layers, whose published bytes it
    reproduces; a few waves line up into streaks, so new layers use
    `_isotropic_field`.
    """
    ax = np.arange(grid_n, dtype=np.float64) / grid_n
    u, v = np.meshgrid(ax, ax)
    field = np.zeros((grid_n, grid_n), dtype=np.float64)
    for f_lo, f_hi, count, amp in freqs_amps:
        for idx in range(count):
            kx = int(rng.integers(f_lo, f_hi + 1)) * (1 if idx % 2 == 0 else -1)
            ky = int(rng.integers(f_lo, f_hi + 1)) * (1 if (idx // 2) % 2 == 0 else -1)
            if kx == 0 and ky == 0:
                kx = f_lo
            ph = float(rng.uniform(0.0, TAU))
            w = float(rng.uniform(0.65, 1.0)) / max(1.0, math.hypot(kx, ky) ** 0.85)
            field += amp * w * np.cos(TAU * (kx * u + ky * v) + ph)
    lo, hi = field.min(), field.max()
    return (field - lo) / max(hi - lo, 1e-8)


def _isotropic_field(rng, grid_n, bands):
    """Periodic, isotropic band-limited noise in 0..1 (spectral synthesis).

    Each band `(f_lo, f_hi, amp)` keeps every integer wave vector whose length lies
    in `[f_lo, f_hi]` cycles per tile, with a 1/f falloff and random phase. Unlike a
    handful of hand-picked plane waves, no direction dominates, so soil mottling and
    clump density never line up into the parallel streaks a few waves produce.
    """
    k = np.fft.fftfreq(grid_n) * grid_n
    kx, ky = np.meshgrid(k, k)
    radius = np.hypot(kx, ky)
    spectrum = np.fft.fft2(rng.standard_normal((grid_n, grid_n)))
    field = np.zeros((grid_n, grid_n), dtype=np.float64)
    for f_lo, f_hi, amp in bands:
        mask = (radius >= f_lo) & (radius <= f_hi)
        band = np.real(np.fft.ifft2(spectrum * mask / np.maximum(radius, 1.0)))
        field += amp * band / max(float(band.std()), 1e-12)
    lo, hi = np.percentile(field, (0.5, 99.5))
    return np.clip((field - lo) / max(hi - lo, 1e-8), 0.0, 1.0)


def _smoothstep(lo, hi, value):
    t = max(0.0, min(1.0, (value - lo) / (hi - lo)))
    return t * t * (3.0 - 2.0 * t)


def _mix(a, b, t):
    return tuple(a[k] * (1.0 - t) + b[k] * t for k in range(3))


def _scale(color, factor):
    return tuple(min(1.0, channel * factor) for channel in color[:3])


def _sample_periodic(field, x, y, tile):
    n = field.shape[0]
    fx = (x / tile % 1.0) * n
    fy = (y / tile % 1.0) * n
    i0, j0 = int(fx) % n, int(fy) % n
    i1, j1 = (i0 + 1) % n, (j0 + 1) % n
    tx, ty = fx - int(fx), fy - int(fy)
    a = field[j0, i0] * (1.0 - tx) + field[j0, i1] * tx
    b = field[j1, i0] * (1.0 - tx) + field[j1, i1] * tx
    return float(a * (1.0 - ty) + b * ty)


def _build_ground_mesh(name, tile, grid_n, h_field, z_amp, color_fn, rough_fn):
    """Build a seamless 3x3-margined ground substrate with smooth LINEAR per-vertex float colors."""
    bm = bmesh.new()
    # CRITICAL: float_color stores raw linear floats without Blender's BYTE_COLOR sRGB->linear squaring!
    col_l = bm.loops.layers.float_color.new("CR_Col")
    rgh_l = bm.loops.layers.float_color.new("CR_Rgh")

    # Precompute smooth periodic vertex color & roughness grids so quad boundaries have ZERO steps!
    v_cols = [[color_fn(i, j, float(h_field[j, i])) for i in range(grid_n)] for j in range(grid_n)]
    v_rghs = [[float(rough_fn(i, j, float(h_field[j, i]))) for i in range(grid_n)] for j in range(grid_n)]

    pad = 12
    total = grid_n + 2 * pad + 1
    verts = [[None] * total for _ in range(total)]
    idx_map = [[(0, 0)] * total for _ in range(total)]
    for j in range(total):
        jj = (j - pad) % grid_n
        y = (j - pad) * (tile / grid_n)
        for i in range(total):
            ii = (i - pad) % grid_n
            x = (i - pad) * (tile / grid_n)
            z = float(h_field[jj, ii]) * z_amp
            verts[j][i] = bm.verts.new(Vector((x, y, z)))
            idx_map[j][i] = (ii, jj)

    for j in range(total - 1):
        for i in range(total - 1):
            corners = (
                (verts[j][i], idx_map[j][i]),
                (verts[j][i + 1], idx_map[j][i + 1]),
                (verts[j + 1][i + 1], idx_map[j + 1][i + 1]),
                (verts[j + 1][i], idx_map[j + 1][i]),
            )
            f = bm.faces.new(tuple(v for v, _ in corners))
            for lp, (_, (ci, cj)) in zip(f.loops, corners):
                c = v_cols[cj][ci]
                r = v_rghs[cj][ci]
                lp[col_l] = (c[0], c[1], c[2], 1.0)
                lp[rgh_l] = (r, r, r, 1.0)

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def _torus_4d(nodes, links, tile, freq_mul=1.0):
    """Return `(vec3_socket, w_socket)` on an exact periodic 4D torus over `[0, tile]^2`."""
    geom = nodes.new("ShaderNodeNewGeometry")
    sep = nodes.new("ShaderNodeSeparateXYZ")
    links.new(geom.outputs["Position"], sep.inputs["Vector"])

    def _angle(src):
        m = nodes.new("ShaderNodeMath")
        m.operation = "MULTIPLY"
        m.inputs[1].default_value = (TAU / tile) * freq_mul
        links.new(src, m.inputs[0])
        return m.outputs["Value"]

    ax = _angle(sep.outputs["X"])
    ay = _angle(sep.outputs["Y"])

    def _trig(op, src):
        m = nodes.new("ShaderNodeMath")
        m.operation = op
        links.new(src, m.inputs[0])
        return m.outputs["Value"]

    comb3 = nodes.new("ShaderNodeCombineXYZ")
    links.new(_trig("COSINE", ax), comb3.inputs["X"])
    links.new(_trig("SINE", ax), comb3.inputs["Y"])
    links.new(_trig("COSINE", ay), comb3.inputs["Z"])
    w_sock = _trig("SINE", ay)
    return comb3.outputs["Vector"], w_sock


def _make_surface_material(name, tile, *, micro_bump=0.35, macro_scale=6.0, fine_scale=34.0,
                           color_var=0.26, crack_strength=0.0, rock_facets=0.0,
                           speck_col=None, seed_off=0.0):
    """Per-pixel 4D-periodic Cycles material combining linear CR_Col/CR_Rgh with crisp micro-detail."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    links = mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Metallic"].default_value = 0.0

    col_attr = nodes.new("ShaderNodeAttribute")
    col_attr.attribute_name = "CR_Col"
    rgh_attr = nodes.new("ShaderNodeAttribute")
    rgh_attr.attribute_name = "CR_Rgh"
    rgh_sep = nodes.new("ShaderNodeSeparateColor")
    links.new(rgh_attr.outputs["Color"], rgh_sep.inputs["Color"])

    vec3, w_val = _torus_4d(nodes, links, tile, freq_mul=1.0)
    # Offset W by seed so layers don't share identical noise slice
    if seed_off != 0.0:
        w_add = nodes.new("ShaderNodeMath")
        w_add.operation = "ADD"
        w_add.inputs[1].default_value = seed_off
        links.new(w_val, w_add.inputs[0])
        w_sock = w_add.outputs["Value"]
    else:
        w_sock = w_val

    # Multi-scale 4D periodic FBM (medium soil/rock mottling + crisp mm-scale grit)
    n_macro = nodes.new("ShaderNodeTexNoise")
    n_macro.noise_dimensions = "4D"
    n_macro.inputs["Scale"].default_value = macro_scale
    n_macro.inputs["Detail"].default_value = 5.0
    n_macro.inputs["Roughness"].default_value = 0.62
    links.new(vec3, n_macro.inputs["Vector"])
    links.new(w_sock, n_macro.inputs["W"])

    n_fine = nodes.new("ShaderNodeTexNoise")
    n_fine.noise_dimensions = "4D"
    n_fine.inputs["Scale"].default_value = fine_scale
    n_fine.inputs["Detail"].default_value = 6.0
    n_fine.inputs["Roughness"].default_value = 0.68
    links.new(vec3, n_fine.inputs["Vector"])
    links.new(w_sock, n_fine.inputs["W"])

    # Combine macro + fine grit into modulation factor & bump height
    comb_h = nodes.new("ShaderNodeMath")
    comb_h.operation = "MULTIPLY_ADD"
    comb_h.inputs[1].default_value = 0.52
    links.new(n_fine.outputs["Fac"], comb_h.inputs[0])
    m_h = nodes.new("ShaderNodeMath")
    m_h.operation = "MULTIPLY"
    m_h.inputs[1].default_value = 0.48
    links.new(n_macro.outputs["Fac"], m_h.inputs[0])
    links.new(m_h.outputs["Value"], comb_h.inputs[2])
    height_sock = comb_h.outputs["Value"]

    # Base color modulation (organic mottling + crisp mineral grit!)
    c_ramp = nodes.new("ShaderNodeMapRange")
    c_ramp.inputs["From Min"].default_value = 0.22
    c_ramp.inputs["From Max"].default_value = 0.80
    c_ramp.inputs["To Min"].default_value = 1.0 - color_var
    c_ramp.inputs["To Max"].default_value = 1.0 + color_var
    links.new(height_sock, c_ramp.inputs["Value"])

    c_gray = nodes.new("ShaderNodeCombineColor")
    for idx in range(3):
        links.new(c_ramp.outputs["Result"], c_gray.inputs[idx])

    col_mix = nodes.new("ShaderNodeMix")
    col_mix.data_type = "RGBA"
    col_mix.blend_type = "MULTIPLY"
    col_mix.inputs[0].default_value = 1.0
    links.new(col_attr.outputs["Color"], col_mix.inputs[6])
    links.new(c_gray.outputs["Color"], col_mix.inputs[7])
    cur_col = col_mix.outputs[2]
    cur_rgh = rgh_sep.outputs["Red"]

    # Optional 4D periodic Voronoi fracture cracks (dried compacted trail mud or fractured bedrock!)
    if crack_strength > 0.0:
        vor = nodes.new("ShaderNodeTexVoronoi")
        vor.voronoi_dimensions = "4D"
        vor.feature = "DISTANCE_TO_EDGE"
        vor.inputs["Scale"].default_value = 5.5 if rock_facets > 0.0 else 8.5
        # Warp input slightly with macro noise for organic jagged fractures!
        w_mix = nodes.new("ShaderNodeMix")
        w_mix.data_type = "VECTOR"
        w_mix.inputs[0].default_value = 0.22
        links.new(vec3, w_mix.inputs[4])
        links.new(n_macro.outputs["Color"], w_mix.inputs[5])
        links.new(w_mix.outputs[1], vor.inputs["Vector"])
        links.new(w_sock, vor.inputs["W"])

        cr_mask = nodes.new("ShaderNodeMapRange")
        cr_mask.clamp = True
        cr_mask.inputs["From Min"].default_value = 0.0
        cr_mask.inputs["From Max"].default_value = 0.055 if rock_facets > 0.0 else 0.032
        cr_mask.inputs["To Min"].default_value = 1.0
        cr_mask.inputs["To Max"].default_value = 0.0
        links.new(vor.outputs["Distance"], cr_mask.inputs["Value"])

        # Darken inside fracture crevices
        cr_fac = nodes.new("ShaderNodeMath")
        cr_fac.operation = "MULTIPLY"
        cr_fac.inputs[1].default_value = crack_strength * 0.65
        links.new(cr_mask.outputs["Result"], cr_fac.inputs[0])

        cr_dark = nodes.new("ShaderNodeMix")
        cr_dark.data_type = "RGBA"
        cr_dark.inputs[7].default_value = (0.015, 0.012, 0.009, 1.0)
        links.new(cr_fac.outputs["Value"], cr_dark.inputs[0])
        links.new(cur_col, cr_dark.inputs[6])
        cur_col = cr_dark.outputs[2]

        # Carve crevice into bump height!
        cr_sub = nodes.new("ShaderNodeMath")
        cr_sub.operation = "MULTIPLY"
        cr_sub.inputs[1].default_value = -0.85 * crack_strength
        links.new(cr_mask.outputs["Result"], cr_sub.inputs[0])
        h_add = nodes.new("ShaderNodeMath")
        h_add.operation = "ADD"
        links.new(height_sock, h_add.inputs[0])
        links.new(cr_sub.outputs["Value"], h_add.inputs[1])
        height_sock = h_add.outputs["Value"]

    # Optional angular rock cleavage planes (gives bedded_rock crisp stepped slate/sandstone faces!)
    if rock_facets > 0.0:
        vor_f = nodes.new("ShaderNodeTexVoronoi")
        vor_f.voronoi_dimensions = "4D"
        vor_f.feature = "F1"
        vor_f.inputs["Scale"].default_value = 4.2
        links.new(vec3, vor_f.inputs["Vector"])
        links.new(w_sock, vor_f.inputs["W"])

        f_sep = nodes.new("ShaderNodeSeparateColor")
        links.new(vor_f.outputs["Color"], f_sep.inputs["Color"])
        f_ramp = nodes.new("ShaderNodeMapRange")
        f_ramp.inputs["From Min"].default_value = 0.0
        f_ramp.inputs["From Max"].default_value = 1.0
        f_ramp.inputs["To Min"].default_value = 0.78
        f_ramp.inputs["To Max"].default_value = 1.24
        links.new(f_sep.outputs["Red"], f_ramp.inputs["Value"])

        f_gray = nodes.new("ShaderNodeCombineColor")
        for idx in range(3):
            links.new(f_ramp.outputs["Result"], f_gray.inputs[idx])
        f_mix = nodes.new("ShaderNodeMix")
        f_mix.data_type = "RGBA"
        f_mix.blend_type = "MULTIPLY"
        f_mix.inputs[0].default_value = rock_facets
        links.new(cur_col, f_mix.inputs[6])
        links.new(f_gray.outputs["Color"], f_mix.inputs[7])
        cur_col = f_mix.outputs[2]

        fh_mul = nodes.new("ShaderNodeMath")
        fh_mul.operation = "MULTIPLY"
        fh_mul.inputs[1].default_value = rock_facets * 0.55
        links.new(f_sep.outputs["Green"], fh_mul.inputs[0])
        fh_add = nodes.new("ShaderNodeMath")
        fh_add.operation = "ADD"
        links.new(height_sock, fh_add.inputs[0])
        links.new(fh_mul.outputs["Value"], fh_add.inputs[1])
        height_sock = fh_add.outputs["Value"]

    # Optional fine mineral/sand specks (adds crisp micro-grit on trails & gravel!)
    if speck_col is not None:
        n_sp = nodes.new("ShaderNodeTexNoise")
        n_sp.noise_dimensions = "4D"
        n_sp.inputs["Scale"].default_value = 78.0
        n_sp.inputs["Detail"].default_value = 3.0
        links.new(vec3, n_sp.inputs["Vector"])
        links.new(w_sock, n_sp.inputs["W"])
        sp_m = nodes.new("ShaderNodeMapRange")
        sp_m.clamp = True
        sp_m.inputs["From Min"].default_value = 0.68
        sp_m.inputs["From Max"].default_value = 0.80
        sp_m.inputs["To Min"].default_value = 0.0
        sp_m.inputs["To Max"].default_value = 0.55
        links.new(n_sp.outputs["Fac"], sp_m.inputs["Value"])
        sp_mix = nodes.new("ShaderNodeMix")
        sp_mix.data_type = "RGBA"
        sp_mix.inputs[7].default_value = speck_col
        links.new(sp_m.outputs["Result"], sp_mix.inputs[0])
        links.new(cur_col, sp_mix.inputs[6])
        cur_col = sp_mix.outputs[2]

    # Subtle roughness micro-modulation (stays strictly periodic & bounded)
    r_mod = nodes.new("ShaderNodeMapRange")
    r_mod.inputs["From Min"].default_value = 0.2
    r_mod.inputs["From Max"].default_value = 0.8
    r_mod.inputs["To Min"].default_value = -0.05
    r_mod.inputs["To Max"].default_value = 0.05
    links.new(n_fine.outputs["Fac"], r_mod.inputs["Value"])
    r_add = nodes.new("ShaderNodeMath")
    r_add.operation = "ADD"
    r_add.use_clamp = True
    links.new(cur_rgh, r_add.inputs[0])
    links.new(r_mod.outputs["Result"], r_add.inputs[1])

    links.new(cur_col, bsdf.inputs["Base Color"])
    links.new(r_add.outputs["Value"], bsdf.inputs["Roughness"])

    if micro_bump > 0.0:
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = micro_bump
        bump.inputs["Distance"].default_value = 0.022
        links.new(height_sock, bump.inputs["Height"])
        links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


def _add_blade_3d(bm, col_l, rgh_l, base, yaw, lean, length, width, arch, col_base, col_tip, rough):
    """Add a smooth 3D arched grass blade ribbon with central V-fold crease."""
    segs = 4
    ca, sa = math.cos(yaw), math.sin(yaw)
    fwd = Vector((ca, sa, 0.0))
    side = Vector((-sa, ca, 0.0))
    rows = []
    for i in range(segs + 1):
        t = i / segs
        w = width * (1.0 - t * 0.86) * (0.72 + 0.55 * math.sin(math.pi * min(1.0, t * 0.85)))
        reach = length * (t * lean + 0.45 * arch * (t * t))
        lift = length * (t * (1.0 - 0.35 * lean) - 0.52 * arch * (t * t))
        mid = base + fwd * reach + Vector((0.0, 0.0, max(0.001, lift)))
        v_l = bm.verts.new(mid - side * w + Vector((0.0, 0.0, w * 0.24)))
        v_m = bm.verts.new(mid)
        v_r = bm.verts.new(mid + side * w + Vector((0.0, 0.0, w * 0.24)))
        rows.append((v_l, v_m, v_r, t))

    for i in range(segs):
        a0, a1, a2, t0 = rows[i]
        b0, b1, b2, t1 = rows[i + 1]
        c0 = tuple(cb * (1.0 - t0) + ct * t0 for cb, ct in zip(col_base, col_tip))
        c1 = tuple(cb * (1.0 - t1) + ct * t1 for cb, ct in zip(col_base, col_tip))
        for quad, cols in (((a0, a1, b1, b0), (c0, c0, c1, c1)), ((a1, a2, b2, b1), (c0, c0, c1, c1))):
            try:
                f = bm.faces.new(quad)
                f.normal_update()
                if f.normal.z < 0.0:
                    f.normal_flip()
                for lp, col in zip(f.loops, cols):
                    lp[col_l] = (*col[:3], 1.0)
                    lp[rgh_l] = (rough, rough, rough, 1.0)
            except ValueError:
                pass


def _add_leaf_3d(bm, col_l, rgh_l, center, yaw, pitch, roll, length, width, curl, col_a, col_b, rough):
    """Add a sculpted 3D fallen tropical broadleaf with midrib fold and curled edges."""
    rot = Euler((pitch, roll, yaw), "XYZ").to_matrix()
    prof = ((0.0, 0.05), (0.24, 0.72), (0.54, 1.00), (0.80, 0.62), (1.0, 0.04))
    rows = []
    for t, wf in prof:
        ly = (t - 0.45) * length
        w = width * wf
        z_arch = curl * length * (t - 0.5) ** 2 * 1.4
        p_l = center + rot @ Vector((-w, ly, z_arch + w * 0.28))
        p_m = center + rot @ Vector((0.0, ly, z_arch))
        p_r = center + rot @ Vector((w, ly, z_arch + w * 0.28))
        rows.append((bm.verts.new(p_l), bm.verts.new(p_m), bm.verts.new(p_r), t))

    for i in range(len(rows) - 1):
        a0, a1, a2, _ = rows[i]
        b0, b1, b2, _ = rows[i + 1]
        c_mid = tuple(ca * 0.72 + cb * 0.28 for ca, cb in zip(col_a, col_b))
        c_edge = tuple(ca * 0.35 + cb * 0.65 for ca, cb in zip(col_a, col_b))
        for quad, cols in (
            ((a0, a1, b1, b0), (c_edge, c_mid, c_mid, c_edge)),
            ((a1, a2, b2, b1), (c_mid, c_edge, c_edge, c_mid)),
        ):
            try:
                f = bm.faces.new(quad)
                f.normal_update()
                if f.normal.z < 0.0:
                    f.normal_flip()
                for lp, col in zip(f.loops, cols):
                    lp[col_l] = (*col[:3], 1.0)
                    lp[rgh_l] = (rough, rough, rough, 1.0)
            except ValueError:
                pass


def _add_trefoil_3d(bm, col_l, rgh_l, cx, cy, z, tile, rng, col_a, col_b):
    """Add a clover-like trefoil: three round leaflets at 120 degrees, wrapped periodically."""
    yaw0 = float(rng.uniform(0.0, TAU))
    length = float(rng.uniform(0.010, 0.016))
    for k in range(3):
        yaw = yaw0 + k * TAU / 3.0 + float(rng.normal(0.0, 0.15))
        lx = (cx + math.cos(yaw) * length * 0.5) % tile
        ly = (cy + math.sin(yaw) * length * 0.5) % tile
        pitch = float(rng.uniform(-0.10, 0.25))
        for dx, dy in _periodic_offsets(lx, ly, tile, 0.05):
            # The leaf's long axis is its local Y, so turn it a quarter to point outward.
            _add_leaf_3d(bm, col_l, rgh_l, Vector((lx + dx, ly + dy, z)), yaw - math.pi / 2.0, pitch, 0.0,
                         length, length * 0.55, 0.08, col_a, col_b, 0.72)


def _add_twig_3d(bm, col_l, rgh_l, p0, p1, r0, r1, crook, rng, col, rough):
    """Add a crooked 3D fallen forest twig or exposed surface root."""
    d = p1 - p0
    ln = d.length
    if ln < 1e-4:
        return
    u = d / ln
    side = Vector((-u.y, u.x, 0.0))
    if side.length < 1e-4:
        side = Vector((1.0, 0.0, 0.0))
    side.normalize()
    up = Vector((0.0, 0.0, 1.0))
    segs = 4
    sides = 5
    rings = []
    for i in range(segs + 1):
        t = i / segs
        r = r0 * (1.0 - t) + r1 * t
        bend = math.sin(math.pi * t) * crook * ln
        c = p0.lerp(p1, t) + side * bend
        ring = []
        for k in range(sides):
            a = TAU * k / sides
            ring.append(bm.verts.new(c + side * (math.cos(a) * r) + up * (math.sin(a) * r)))
        rings.append(ring)
    for i in range(segs):
        for k in range(sides):
            kn = (k + 1) % sides
            f = bm.faces.new((rings[i][k], rings[i][kn], rings[i + 1][kn], rings[i + 1][k]))
            shade = 0.84 + 0.30 * math.sin(TAU * k / sides)
            vc = tuple(min(1.0, ch * shade) for ch in col[:3])
            for lp in f.loops:
                lp[col_l] = (*vc, 1.0)
                lp[rgh_l] = (rough, rough, rough, 1.0)


def _add_angular_stone_3d(bm, col_l, rgh_l, center, rx, ry, rz, yaw, rng, col_top, col_rim, rough):
    """Add a sharp angular fractured 3D stone shard / scree chip (ZERO round polka-dots!)."""
    rot = Euler((rng.uniform(-0.18, 0.18), rng.uniform(-0.18, 0.18), yaw), "XYZ").to_matrix()
    sides = int(rng.integers(5, 8))
    ang_pts = sorted(rng.uniform(0.0, TAU, size=sides))
    rads = rng.uniform(0.65, 1.22, size=sides)
    base_ring = []
    mid_ring = []
    for a, rf in zip(ang_pts, rads):
        ca, sa = math.cos(a), math.sin(a)
        base_ring.append(bm.verts.new(center + rot @ Vector((ca * rx * rf * 1.12, sa * ry * rf * 1.12, -rz * 0.45))))
        mid_ring.append(bm.verts.new(center + rot @ Vector((ca * rx * rf * 0.82, sa * ry * rf * 0.82, rz * rng.uniform(0.42, 0.80)))))
    apex = bm.verts.new(center + rot @ Vector((rng.uniform(-0.25, 0.25) * rx, rng.uniform(-0.25, 0.25) * ry, rz)))

    for k in range(sides):
        kn = (k + 1) % sides
        facet_var = float(rng.uniform(0.84, 1.16))
        c_top = tuple(min(1.0, c * facet_var) for c in col_top[:3])
        c_rim = tuple(min(1.0, c * facet_var) for c in col_rim[:3])
        f_side = bm.faces.new((base_ring[k], base_ring[kn], mid_ring[kn], mid_ring[k]))
        for lp, col in zip(f_side.loops, (c_rim, c_rim, c_top, c_top)):
            lp[col_l] = (*col, 1.0)
            lp[rgh_l] = (min(0.96, rough + 0.06), min(0.96, rough + 0.06), min(0.96, rough + 0.06), 1.0)
        f_cap = bm.faces.new((mid_ring[k], mid_ring[kn], apex))
        for lp in f_cap.loops:
            lp[col_l] = (*c_top, 1.0)
            lp[rgh_l] = (rough, rough, rough, 1.0)


def _build_layer_scene(layer_name, params, seed):
    """Construct the complete 3D periodic geometry patch for one terrain layer."""
    rng = np.random.default_rng(seed)
    tile = float(params["tiling_m"])
    c = {k: hex_linear(v) for k, v in params["colors"].items()}
    r_lo, r_hi = params["roughness"]
    grid_n = 96

    bm_sc = bmesh.new()
    # CRITICAL: float_color stores raw linear floats directly (no sRGB double-gamma!).
    sc_col = bm_sc.loops.layers.float_color.new("CR_Col")
    sc_rgh = bm_sc.loops.layers.float_color.new("CR_Rgh")

    if layer_name == "grass":
        # Living turf seen from above: a floor of dead thatch under dense, mostly
        # upright tussocks of thin blades, darker clover drifts and a few small bare
        # scuffs. Clump density, hue and clover follow isotropic fields, so the tile
        # reads as tufts and patches at 10-50 cm instead of per-blade static, and no
        # single dark blotch marks the repeat.
        h_field = _isotropic_field(rng, grid_n, [(1, 3, 0.50), (3, 8, 0.32), (8, 20, 0.18)])
        density = _isotropic_field(rng, 256, [(4, 9, 0.55), (9, 20, 0.45)])
        clover = _isotropic_field(rng, 256, [(2, 6, 0.70), (6, 14, 0.30)])
        bare = _isotropic_field(rng, 256, [(3, 8, 0.70), (8, 18, 0.30)])
        hue = _isotropic_field(rng, 256, [(2, 6, 0.55), (6, 16, 0.45)])
        z_amp = 0.012
        thatch = _mix(c["soil"], c["dry"], 0.34)
        cool = (c["mid"][0] * 0.80, c["mid"][1] * 0.98, c["mid"][2] * 1.45)
        dry_prob = float(params.get("dry_amount", 0.24))
        bare_cut = 1.0 - float(params.get("soil_amount", 0.09)) * 0.75

        def g_col(i, j, h):
            x, y = i * tile / grid_n, j * tile / grid_n
            soil = _smoothstep(bare_cut - 0.05, bare_cut + 0.03, _sample_periodic(bare, x, y, tile))
            return _mix(_scale(thatch, 0.62 + 0.40 * h), _mix(c["soil"], thatch, 0.45), soil)

        def g_rgh(i, j, h):
            return 0.90 - 0.04 * h

        ground = _build_ground_mesh("Ground", tile, grid_n, h_field, z_amp, g_col, g_rgh)
        ground.data.materials.append(_make_surface_material(
            "Ground_Mat", tile, micro_bump=0.30, macro_scale=6.0, fine_scale=40.0, color_var=0.16, seed_off=1.1,
        ))

        def ground_z(x, y):
            return _sample_periodic(h_field, x, y, tile) * z_amp

        # Dead thatch lying flat between the tussocks.
        for _ in range(7000):
            ox, oy = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            shade = float(rng.uniform(0.70, 1.20))
            col = _scale(_mix(thatch, c["dry"], float(rng.uniform(0.0, 0.45))), shade)
            # Draw every random shape value once: each periodic copy must be identical.
            yaw = float(rng.uniform(0.0, TAU))
            length = float(rng.uniform(0.03, 0.07))
            width = float(rng.uniform(0.0025, 0.0050))
            for dx, dy in _periodic_offsets(ox, oy, tile, 0.12):
                _add_blade_3d(bm_sc, sc_col, sc_rgh, Vector((ox + dx, oy + dy, ground_z(ox, oy) + 0.001)),
                              yaw, 0.96, length, width, 0.08, _scale(col, 0.82), col, 0.90)

        for _ in range(9000):
            cx, cy = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            dense = _sample_periodic(density, cx, cy, tile)
            in_clover = _sample_periodic(clover, cx, cy, tile) > 0.70
            if (float(rng.random()) > 0.40 + 0.60 * dense
                    or _sample_periodic(bare, cx, cy, tile) > bare_cut - 0.03
                    or (in_clover and float(rng.random()) < 0.65)):
                continue
            warm = _sample_periodic(hue, cx, cy, tile)
            tint = float(rng.uniform(0.86, 1.12))
            leaf = _mix(cool, c["light"], _smoothstep(0.25, 0.80, warm))
            clump_dry = float(rng.random()) < dry_prob * 0.20
            spread = float(rng.uniform(0.012, 0.030))
            stature = 0.80 + 0.45 * dense
            base_z = ground_z(cx, cy)
            for _b in range(int(rng.integers(7, 14))):
                step_x = float(rng.normal(0.0, spread))
                step_y = float(rng.normal(0.0, spread))
                ox, oy = (cx + step_x) % tile, (cy + step_y) % tile
                yaw = math.atan2(step_y, step_x) + float(rng.normal(0.0, 0.7))
                if clump_dry or float(rng.random()) < dry_prob * 0.22:
                    cb = thatch
                    ct = _scale(_mix(c["dry"], thatch, 0.35), float(rng.uniform(0.82, 1.04)))
                    rgh = float(rng.uniform(0.84, 0.92))
                else:
                    cb = _scale(c["deep"], tint * 0.92)
                    lift = float(rng.uniform(0.20, 0.75))
                    ct = _scale(_mix(c["mid"], leaf, lift), tint)
                    rgh = float(rng.uniform(r_lo, r_lo + (r_hi - r_lo) * 0.55))
                length = float(rng.uniform(0.040, 0.100)) * stature
                lean = float(rng.uniform(0.18, 0.62))
                width = float(rng.uniform(0.0035, 0.0075))
                arch = float(rng.uniform(0.15, 0.55))
                for dx, dy in _periodic_offsets(ox, oy, tile, 0.20):
                    _add_blade_3d(bm_sc, sc_col, sc_rgh, Vector((ox + dx, oy + dy, base_z - 0.002)),
                                  yaw, lean, length, width, arch, cb, ct, rgh)

        clover_a = (c["deep"][0] * 0.75 + c["mid"][0] * 0.25, c["deep"][1] * 0.55 + c["mid"][1] * 0.45,
                    (c["deep"][2] * 0.55 + c["mid"][2] * 0.45) * 1.5)
        clover_b = _scale(clover_a, 1.35)
        for _ in range(4800):
            cx, cy = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            if float(rng.random()) > _smoothstep(0.60, 0.78, _sample_periodic(clover, cx, cy, tile)):
                continue
            if _sample_periodic(bare, cx, cy, tile) > bare_cut - 0.03:
                continue
            _add_trefoil_3d(bm_sc, sc_col, sc_rgh, cx, cy, ground_z(cx, cy) + float(rng.uniform(0.014, 0.036)),
                            tile, rng, _scale(clover_a, float(rng.uniform(0.85, 1.15))), clover_b)

        for _ in range(40):
            lx, ly = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            ln = float(rng.uniform(0.035, 0.065))
            ca = _scale(_mix(c["soil"], c["dry"], 0.5), float(rng.uniform(0.8, 1.1)))
            turn = (float(rng.uniform(0.0, TAU)), float(rng.uniform(-0.2, 0.2)), float(rng.uniform(-0.2, 0.2)))
            for dx, dy in _periodic_offsets(lx, ly, tile, 0.10):
                _add_leaf_3d(bm_sc, sc_col, sc_rgh, Vector((lx + dx, ly + dy, ground_z(lx, ly) + 0.006)),
                             *turn, ln, ln * 0.4, 0.25, ca, c["dry"], 0.86)
        z_max_ref = 0.100
        sc_mat = _make_surface_material("Scatter_Mat", tile, micro_bump=0.10, fine_scale=44.0, color_var=0.08, seed_off=1.7)

    elif layer_name == "forest_soil":
        # Humus under the canopy: dark crumbly soil mostly hidden by overlapping leaf
        # litter in several stages of decay, a few dark twigs and small stones. Litter
        # density follows an isotropic field, so drifts form without stripes.
        h_field = _isotropic_field(rng, grid_n, [(1, 3, 0.50), (3, 8, 0.32), (8, 20, 0.18)])
        moss_field = _isotropic_field(rng, grid_n, [(1, 4, 0.70), (4, 10, 0.30)])
        litter = _isotropic_field(rng, 256, [(2, 6, 0.60), (6, 14, 0.40)])
        z_amp = 0.020
        moss_col = (0.045, 0.095, 0.025)

        def s_col(i, j, h):
            m = moss_field[j, i]
            base = _mix(c["dark"], c["mid"], 0.25 + h * 0.60)
            return _mix(base, moss_col, _smoothstep(0.66, 0.92, m) * 0.42)

        def s_rgh(i, j, h):
            return r_hi - (r_hi - r_lo) * (h * 0.45)

        ground = _build_ground_mesh("Ground", tile, grid_n, h_field, z_amp, s_col, s_rgh)
        ground.data.materials.append(_make_surface_material(
            "Ground_Mat", tile, micro_bump=0.48, macro_scale=6.5, fine_scale=42.0,
            color_var=0.22, speck_col=c["leaf_b"], seed_off=2.3,
        ))

        leaf_cols = [c["leaf_a"], c["leaf_b"], c["leaf_c"], _scale(c["leaf_a"], 0.70), _mix(c["dark"], c["leaf_a"], 0.55)]
        for idx in range(2600):
            lx, ly = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            if float(rng.random()) > 0.35 + 0.65 * _sample_periodic(litter, lx, ly, tile):
                continue
            lz = _sample_periodic(h_field, lx, ly, tile) * z_amp + float(rng.uniform(0.002, 0.014))
            tint = float(rng.uniform(0.78, 1.12))
            ca = _scale(leaf_cols[int(rng.integers(0, len(leaf_cols)))], tint)
            cb = _scale(leaf_cols[int(rng.integers(0, len(leaf_cols)))], tint * 0.86)
            ln = float(rng.uniform(0.050, 0.130))
            wd = ln * float(rng.uniform(0.30, 0.48))
            turn = (float(rng.uniform(0.0, TAU)), float(rng.uniform(-0.22, 0.22)), float(rng.uniform(-0.24, 0.24)))
            curl = float(rng.uniform(0.15, 0.42))
            r_lf = float(rng.uniform(0.76, 0.90))
            for dx, dy in _periodic_offsets(lx, ly, tile, 0.36):
                _add_leaf_3d(bm_sc, sc_col, sc_rgh, Vector((lx + dx, ly + dy, lz)),
                             *turn, ln, wd, curl, ca, cb, r_lf)

        twig_col = _mix(c["twig"], c["dark"], 0.45)
        for _ in range(90):
            tx, ty = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            ang = float(rng.uniform(0.0, TAU))
            ln = float(rng.uniform(0.10, 0.34))
            r0 = float(rng.uniform(0.004, 0.011))
            r1 = r0 * float(rng.uniform(0.45, 0.80))
            tz = _sample_periodic(h_field, tx, ty, tile) * z_amp + r0 * 0.5
            p0 = Vector((tx, ty, tz))
            p1 = Vector((tx + math.cos(ang) * ln, ty + math.sin(ang) * ln, tz + float(rng.uniform(-0.004, 0.006))))
            tcol = _scale(twig_col, float(rng.uniform(0.75, 1.10)))
            crook = float(rng.uniform(-0.14, 0.14))
            for dx, dy in _periodic_offsets(tx, ty, tile, ln + 0.30):
                _add_twig_3d(bm_sc, sc_col, sc_rgh, p0 + Vector((dx, dy, 0.0)), p1 + Vector((dx, dy, 0.0)),
                             r0, r1, crook, rng, tcol, 0.88)

        for _ in range(45):
            sx, sy = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            sz = _sample_periodic(h_field, sx, sy, tile) * z_amp
            rx = float(rng.uniform(0.018, 0.050))
            ry, rz = rx * float(rng.uniform(0.62, 1.0)), rx * float(rng.uniform(0.30, 0.52))
            yaw = float(rng.uniform(0.0, TAU))
            s_seed = int(rng.integers(1, 2**31 - 1))
            st_c = _mix(c["mid"], c["twig"], 0.40)
            for dx, dy in _periodic_offsets(sx, sy, tile, 0.32):
                _add_angular_stone_3d(bm_sc, sc_col, sc_rgh, Vector((sx + dx, sy + dy, sz)), rx, ry, rz, yaw,
                                      np.random.default_rng(s_seed), st_c, c["dark"][:3], 0.86)
        z_max_ref = 0.055
        sc_mat = _make_surface_material("Scatter_Mat", tile, micro_bump=0.22, fine_scale=46.0, color_var=0.14, seed_off=2.9)

    elif layer_name == "dirt_path":
        # Trodden earth: compacted loam with soft dusty highs and darker packed
        # hollows, faint drying cracks, crumbs and small half-buried pebbles close to
        # the soil's own tone, plus straw and leaf bits carried in from the verges.
        # Every field is isotropic: the old plane waves read as brushed streaks.
        h_field = _isotropic_field(rng, grid_n, [(1, 3, 0.40), (3, 8, 0.36), (8, 24, 0.24)])
        damp_field = _isotropic_field(rng, grid_n, [(1, 4, 0.65), (4, 10, 0.35)])
        gravel = _isotropic_field(rng, 256, [(2, 6, 0.60), (6, 14, 0.40)])
        z_amp = 0.010

        def p_col(i, j, h):
            earth = _mix(c["damp"], c["earth"], 0.68 + 0.32 * h)
            dusty = _mix(earth, c["light"], _smoothstep(0.55, 0.95, h) * 0.32)
            return _mix(dusty, c["damp"], _smoothstep(0.55, 0.90, damp_field[j, i]) * 0.26)

        def p_rgh(i, j, h):
            return r_lo + (r_hi - r_lo) * (0.35 + 0.65 * h)

        ground = _build_ground_mesh("Ground", tile, grid_n, h_field, z_amp, p_col, p_rgh)
        ground.data.materials.append(_make_surface_material(
            "Ground_Mat", tile, micro_bump=0.70, macro_scale=6.5, fine_scale=52.0,
            color_var=0.18, crack_strength=0.34, speck_col=c["pebble_a"], seed_off=3.7,
        ))

        def ground_z(x, y):
            return _sample_periodic(h_field, x, y, tile) * z_amp

        # Size classes: (count, radius range, share kept outside gravel pockets).
        for count, r_range, sparse in ((2600, (0.0025, 0.0060), 0.55), (900, (0.0060, 0.0140), 0.40),
                                       (140, (0.0150, 0.0300), 0.30), (14, (0.0300, 0.0450), 1.0)):
            for _ in range(count):
                sx, sy = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
                if _sample_periodic(gravel, sx, sy, tile) < 0.45 and float(rng.random()) > sparse:
                    continue
                rx = float(rng.uniform(*r_range))
                rz = rx * float(rng.uniform(0.30, 0.50))
                base_s = c["pebble_a"] if float(rng.random()) < 0.5 else c["pebble_b"]
                st_top = _scale(_mix(base_s, c["earth"], 0.30), float(rng.uniform(0.95, 1.35)))
                st_rim = _mix(c["damp"], base_s, 0.30)
                ry, yaw = rx * float(rng.uniform(0.55, 0.95)), float(rng.uniform(0.0, TAU))
                r_st = float(rng.uniform(0.74, 0.88))
                s_seed = int(rng.integers(1, 2**31 - 1))
                for dx, dy in _periodic_offsets(sx, sy, tile, 0.10):
                    _add_angular_stone_3d(bm_sc, sc_col, sc_rgh, Vector((sx + dx, sy + dy, ground_z(sx, sy) + rz * 0.05)),
                                          rx, ry, rz, yaw, np.random.default_rng(s_seed), st_top, st_rim, r_st)

        # Crumbs and small clods break the flat loam into a granular surface.
        for _ in range(2400):
            sx, sy = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            rx = float(rng.uniform(0.003, 0.010))
            tone = _mix(c["damp"], c["light"], float(rng.uniform(0.0, 0.85)))
            yaw = float(rng.uniform(0.0, TAU))
            s_seed = int(rng.integers(1, 2**31 - 1))
            for dx, dy in _periodic_offsets(sx, sy, tile, 0.06):
                _add_angular_stone_3d(bm_sc, sc_col, sc_rgh, Vector((sx + dx, sy + dy, ground_z(sx, sy))),
                                      rx, rx * 0.8, rx * 0.45, yaw, np.random.default_rng(s_seed), tone, c["damp"], 0.92)

        straw = _mix(c["light"], c["pebble_a"], 0.35)
        for _ in range(140):
            ox, oy = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            col = _scale(straw, float(rng.uniform(0.75, 1.05)))
            yaw, length = float(rng.uniform(0.0, TAU)), float(rng.uniform(0.025, 0.06))
            width = float(rng.uniform(0.002, 0.0035))
            for dx, dy in _periodic_offsets(ox, oy, tile, 0.10):
                _add_blade_3d(bm_sc, sc_col, sc_rgh, Vector((ox + dx, oy + dy, ground_z(ox, oy) + 0.0005)),
                              yaw, 0.97, length, width, 0.05, _scale(col, 0.85), col, 0.90)

        for _ in range(45):
            lx, ly = float(rng.uniform(0.0, tile)), float(rng.uniform(0.0, tile))
            ln = float(rng.uniform(0.030, 0.065))
            yaw = float(rng.uniform(0.0, TAU))
            for dx, dy in _periodic_offsets(lx, ly, tile, 0.10):
                _add_leaf_3d(bm_sc, sc_col, sc_rgh, Vector((lx + dx, ly + dy, ground_z(lx, ly) + 0.002)),
                             yaw, 0.04, 0.04, ln, ln * 0.36, 0.10, c["damp"], c["earth"], 0.86)
        z_max_ref = 0.030
        sc_mat = _make_surface_material("Scatter_Mat", tile, micro_bump=0.32, fine_scale=52.0, color_var=0.12, seed_off=4.1)

    elif layer_name == "wet_soil":
        # Saturated muddy riverbank: isotropic mud basins, mirror-wet puddles, slick pebbles & reeds!
        h_field = _periodic_height_field(rng, grid_n, [(2, 3, 16, 0.42), (4, 7, 16, 0.36), (8, 15, 16, 0.22)])
        ax = np.arange(grid_n, dtype=np.float64) / grid_n
        u_g, v_g = np.meshgrid(ax, ax)
        ripple = 0.5 + 0.5 * np.sin(TAU * (v_g * 4.0 + 0.45 * h_field))
        h_field = np.clip(h_field * 0.90 + ripple * 0.10, 0.0, 1.0)
        puddle_lvl = float(np.percentile(h_field, 20.0))
        is_puddle = h_field < puddle_lvl
        h_puddled = np.where(is_puddle, puddle_lvl - 0.015, h_field)
        z_amp = 0.015

        def w_col(i, j, h):
            if is_puddle[j, i]:
                return tuple(v * 0.82 for v in c["dark"][:3])
            t = max(0.0, min(1.0, (h - puddle_lvl) / max(1.0 - puddle_lvl, 1e-4)))
            return tuple(c["mud"][k] * (1.0 - t * 0.72) + c["silt"][k] * (t * 0.72) for k in range(3))

        def w_rgh(i, j, h):
            if is_puddle[j, i]:
                return 0.11
            t = max(0.0, min(1.0, (h - puddle_lvl) / max(1.0 - puddle_lvl, 1e-4)))
            lo = max(0.46, r_lo)
            hi = max(0.72, r_hi)
            return lo + (hi - lo) * (t ** 0.70)

        ground = _build_ground_mesh("Ground", tile, grid_n, h_puddled, z_amp, w_col, w_rgh)
        ground.data.materials.append(_make_surface_material(
            "Ground_Mat", tile, micro_bump=0.45, macro_scale=6.5, fine_scale=42.0, color_var=0.22, seed_off=5.3,
        ))

        for _ in range(180):
            sx = float(rng.uniform(0.0, tile))
            sy = float(rng.uniform(0.0, tile))
            sz = _sample_periodic(h_puddled, sx, sy, tile) * z_amp - 0.002
            rx = float(rng.uniform(0.018, 0.048))
            ry = rx * float(rng.uniform(0.58, 0.94))
            rz = rx * float(rng.uniform(0.28, 0.44))
            yaw = float(rng.uniform(0.0, TAU))
            s_seed = int(rng.integers(1, 2**31 - 1))
            for dx, dy in _periodic_offsets(sx, sy, tile, 0.30):
                _add_angular_stone_3d(bm_sc, sc_col, sc_rgh, Vector((sx + dx, sy + dy, sz)),
                                      rx, ry, rz, yaw, np.random.default_rng(s_seed), c["pebble"][:3], c["dark"][:3],
                                      0.38)
        for _ in range(65):
            tx = float(rng.uniform(0.0, tile))
            ty = float(rng.uniform(0.0, tile))
            ang = float(rng.uniform(0.0, TAU))
            ln = float(rng.uniform(0.12, 0.34))
            tz = _sample_periodic(h_puddled, tx, ty, tile) * z_amp + 0.003
            p0 = Vector((tx, ty, tz))
            p1 = Vector((tx + math.cos(ang) * ln, ty + math.sin(ang) * ln, tz))
            for dx, dy in _periodic_offsets(tx, ty, tile, ln + 0.30):
                _add_twig_3d(bm_sc, sc_col, sc_rgh, p0 + Vector((dx, dy, 0.0)), p1 + Vector((dx, dy, 0.0)),
                             0.005, 0.003, 0.08, rng, c["silt"][:3], 0.46)
        z_max_ref = 0.032
        sc_mat = _make_surface_material("Scatter_Mat", tile, micro_bump=0.25, fine_scale=44.0, color_var=0.14, seed_off=5.9)

    elif layer_name == "bedded_rock":
        macro = _periodic_height_field(rng, grid_n, [(2, 3, 14, 0.50), (4, 6, 16, 0.50)])
        fine = _periodic_height_field(rng, grid_n, [(6, 13, 18, 0.65), (14, 24, 16, 0.35)])
        terraces = np.floor(macro * 3.0) / 3.0 + np.power((macro * 3.0) % 1.0, 0.42) / 3.0
        h_field = np.clip(0.46 * terraces + 0.32 * macro + 0.22 * fine, 0.0, 1.0)
        z_amp = 0.046

        def b_col(i, j, h):
            tr = terraces[j, i]
            base = tuple(c["dark"][k] * (1.0 - tr) + c["mid"][k] * tr for k in range(3))
            lt = max(0.0, min(1.0, (fine[j, i] - 0.42) * 1.5)) * 0.48
            col = tuple(base[k] * (1.0 - lt) + c["light"][k] * lt for k in range(3))
            m_f = max(0.0, min(1.0, (0.26 - h) * 3.5)) * 0.28
            return tuple(col[k] * (1.0 - m_f) + c["moss"][k] * m_f for k in range(3))

        def b_rgh(i, j, h):
            return 0.86 - 0.12 * fine[j, i]

        ground = _build_ground_mesh("Ground", tile, grid_n, h_field, z_amp, b_col, b_rgh)
        ground.data.materials.append(_make_surface_material(
            "Ground_Mat", tile, micro_bump=0.72, macro_scale=4.5, fine_scale=38.0,
            color_var=0.26, crack_strength=0.85, rock_facets=0.68, speck_col=c["light"], seed_off=6.4,
        ))

        for idx in range(210):
            sx = float(rng.uniform(0.0, tile))
            sy = float(rng.uniform(0.0, tile))
            sz = _sample_periodic(h_field, sx, sy, tile) * z_amp - 0.004
            rx = float(rng.uniform(0.032, 0.115))
            ry = rx * float(rng.uniform(0.45, 0.85))
            rz = rx * float(rng.uniform(0.18, 0.34))
            ct = c["light"] if idx % 3 == 0 else c["mid"]
            yaw = float(rng.uniform(0.0, TAU))
            s_seed = int(rng.integers(1, 2**31 - 1))
            for dx, dy in _periodic_offsets(sx, sy, tile, 0.36):
                _add_angular_stone_3d(bm_sc, sc_col, sc_rgh, Vector((sx + dx, sy + dy, sz)),
                                      rx, ry, rz, yaw, np.random.default_rng(s_seed), ct[:3], c["dark"][:3], 0.80)
        z_max_ref = 0.072
        sc_mat = _make_surface_material("Scatter_Mat", tile, micro_bump=0.45, fine_scale=48.0, color_var=0.18, seed_off=6.8)

    else:  # nest_gravel
        h_field = _periodic_height_field(rng, grid_n, [(2, 3, 16, 0.36), (4, 7, 16, 0.38), (8, 16, 16, 0.26)])
        patch = _periodic_height_field(rng, grid_n, [(2, 4, 16, 0.62), (5, 9, 14, 0.38)])
        z_amp = 0.018

        def n_col(i, j, h):
            p = patch[j, i]
            return tuple(c["loam_dark"][k] * (1.0 - p) + c["loam_light"][k] * p for k in range(3))

        def n_rgh(i, j, h):
            return 0.88 + 0.05 * h

        ground = _build_ground_mesh("Ground", tile, grid_n, h_field, z_amp, n_col, n_rgh)
        ground.data.materials.append(_make_surface_material(
            "Ground_Mat", tile, micro_bump=0.68, macro_scale=6.0, fine_scale=52.0,
            color_var=0.26, crack_strength=0.44, speck_col=c["stone_c"], seed_off=7.2,
        ))

        stone_pal = [c["stone_a"], c["stone_b"], c["stone_c"]]
        for idx in range(620):
            sx = float(rng.uniform(0.0, tile))
            sy = float(rng.uniform(0.0, tile))
            if _sample_periodic(patch, sx, sy, tile) < 0.24 and idx % 4 != 0:
                continue
            sz = _sample_periodic(h_field, sx, sy, tile) * z_amp - 0.002
            tier = idx % 10
            if tier == 0:
                rx = float(rng.uniform(0.042, 0.088))
            elif tier < 4:
                rx = float(rng.uniform(0.020, 0.042))
            else:
                rx = float(rng.uniform(0.009, 0.020))
            ry = rx * float(rng.uniform(0.45, 0.88))
            rz = rx * float(rng.uniform(0.22, 0.42))
            sc = stone_pal[idx % len(stone_pal)]
            ct = tuple(sc[k] * 0.72 + c["loam_light"][k] * 0.28 for k in range(3))
            cr = tuple(c["loam_dark"][k] * 0.68 + sc[k] * 0.32 for k in range(3))
            yaw = float(rng.uniform(0.0, TAU))
            r_st = float(rng.uniform(0.74, 0.88))
            s_seed = int(rng.integers(1, 2**31 - 1))
            for dx, dy in _periodic_offsets(sx, sy, tile, 0.32):
                _add_angular_stone_3d(bm_sc, sc_col, sc_rgh, Vector((sx + dx, sy + dy, sz)),
                                      rx, ry, rz, yaw, np.random.default_rng(s_seed), ct, cr, r_st)
        z_max_ref = 0.045
        sc_mat = _make_surface_material("Scatter_Mat", tile, micro_bump=0.35, fine_scale=52.0, color_var=0.16, seed_off=7.9)

    # Ensure every stone/twig closed sub-shell faces strictly upward/outward without flipping open blades/leaves!
    if layer_name not in ("grass", "forest_soil"):
        bmesh.ops.recalc_face_normals(bm_sc, faces=list(bm_sc.faces))
    for f in bm_sc.faces:
        f.normal_update()
        if layer_name in ("grass", "forest_soil") and f.normal.z < 0.0:
            f.normal_flip()
    sc_mesh = bpy.data.meshes.new("Scatter3D")
    bm_sc.to_mesh(sc_mesh)
    bm_sc.free()
    for p in sc_mesh.polygons:
        p.use_smooth = layer_name in ("grass", "forest_soil", "wet_soil")
    sc_obj = bpy.data.objects.new("Scatter3D", sc_mesh)
    bpy.context.collection.objects.link(sc_obj)
    sc_obj.data.materials.append(sc_mat)
    return [ground, sc_obj], tile, z_max_ref


def _make_height_material(z_max):
    mat = bpy.data.materials.new("HeightBakeMat")
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    links = mat.node_tree.links
    nodes.clear()
    geom = nodes.new("ShaderNodeNewGeometry")
    sep = nodes.new("ShaderNodeSeparateXYZ")
    links.new(geom.outputs["Position"], sep.inputs[0])
    mr = nodes.new("ShaderNodeMapRange")
    mr.clamp = True
    mr.inputs["From Min"].default_value = -0.002
    mr.inputs["From Max"].default_value = z_max
    links.new(sep.outputs["Z"], mr.inputs["Value"])
    em = nodes.new("ShaderNodeEmission")
    comb = nodes.new("ShaderNodeCombineColor")
    for i in range(3):
        links.new(mr.outputs["Result"], comb.inputs[i])
    links.new(comb.outputs["Color"], em.inputs["Color"])
    out = nodes.new("ShaderNodeOutputMaterial")
    links.new(em.outputs["Emission"], out.inputs["Surface"])
    return mat


def _read_image(img):
    w, h = img.size
    arr = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(arr)
    return arr.reshape((h, w, 4))[::-1].astype(np.float64)


def _downsample_2x(arr, is_normal=False):
    h, w, c = arr.shape
    ds = arr.reshape((h // 2, 2, w // 2, 2, c)).mean(axis=(1, 3))
    if is_normal:
        n = ds[..., :3] * 2.0 - 1.0
        n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-8)
        ds[..., :3] = n * 0.5 + 0.5
    return ds


def bake_layer(layer_name, params, seed, prod_size=PROD_SIZE, game_size=GAME_SIZE):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = _setup_cycles(samples=4)
    sources, tile, z_max = _build_layer_scene(layer_name, params, seed)
    if layer_name == "grass":
        # Dense blades fill the default 9 cm occlusion reach and darken the whole turf;
        # a short reach keeps occlusion in the gaps between tussocks.
        scene.world.light_settings.distance = 0.035

    # Pad BakeTarget by pad_px on all four sides (baked at prod_size + 2*pad_px, then cropped!)
    # so EVERY texel of [0, tile]^2 sits strictly in the quad interior — ZERO UV-border ray misses!
    pad_px = 64
    bake_res = prod_size + 2 * pad_px
    pad_m = tile * (pad_px / prod_size)

    bm = bmesh.new()
    uv_l = bm.loops.layers.uv.new("UVMap")
    v0 = bm.verts.new(Vector((-pad_m, -pad_m, 0.0)))
    v1 = bm.verts.new(Vector((tile + pad_m, -pad_m, 0.0)))
    v2 = bm.verts.new(Vector((tile + pad_m, tile + pad_m, 0.0)))
    v3 = bm.verts.new(Vector((-pad_m, tile + pad_m, 0.0)))
    f = bm.faces.new((v0, v1, v2, v3))
    for lp, uv in zip(f.loops, ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0))):
        lp[uv_l].uv = uv
    t_mesh = bpy.data.meshes.new("BakeTarget")
    bm.to_mesh(t_mesh)
    bm.free()
    target = bpy.data.objects.new("BakeTarget", t_mesh)
    bpy.context.collection.objects.link(target)

    t_mat = bpy.data.materials.new("TargetMat")
    t_mat.use_nodes = True
    img_node = t_mat.node_tree.nodes.new("ShaderNodeTexImage")
    t_mat.node_tree.nodes.active = img_node
    target.data.materials.append(t_mat)

    def _run_bake(name, kind, samples, pass_filter=None):
        img = bpy.data.images.new(name, bake_res, bake_res, alpha=True, float_buffer=True)
        img.colorspace_settings.name = "Non-Color"
        img_node.image = img
        scene.cycles.samples = samples
        bpy.ops.object.select_all(action="DESELECT")
        for s in sources:
            s.select_set(True)
        target.select_set(True)
        bpy.context.view_layer.objects.active = target
        opts = {
            "type": kind,
            "use_selected_to_active": True,
            "cage_extrusion": z_max + 0.12,
            "max_ray_distance": z_max + 0.30,
            "margin": 0,
        }
        if kind == "NORMAL":
            opts["normal_space"] = "TANGENT"
        if pass_filter:
            opts["pass_filter"] = pass_filter
        bpy.ops.object.bake(**opts)
        arr = _read_image(img)[pad_px:-pad_px, pad_px:-pad_px]
        bpy.data.images.remove(img)
        return arr

    albedo_prod = _run_bake("albedo", "DIFFUSE", 4, pass_filter={"COLOR"})[..., :3]
    normal_prod = _run_bake("normal", "NORMAL", 4)[..., :3]
    rough_prod = _run_bake("rough", "ROUGHNESS", 4)[..., 0]
    ao_prod = _run_bake("ao", "AO", 16)[..., 0]
    h_mat = _make_height_material(z_max)
    for s in sources:
        s.data.materials[0] = h_mat
    height_prod = _run_bake("height", "EMIT", 2)[..., 0]

    albedo_g = _downsample_2x(albedo_prod, is_normal=False) if game_size == prod_size // 2 else albedo_prod
    normal_g = _downsample_2x(normal_prod, is_normal=True) if game_size == prod_size // 2 else normal_prod
    rough_g = _downsample_2x(rough_prod[..., None])[..., 0] if game_size == prod_size // 2 else rough_prod
    ao_g = _downsample_2x(ao_prod[..., None])[..., 0] if game_size == prod_size // 2 else ao_prod
    height_g = _downsample_2x(height_prod[..., None])[..., 0] if game_size == prod_size // 2 else height_prod

    return {
        "albedo": albedo_g.astype(np.float32),
        "normal": normal_g.astype(np.float32),
        "roughness": rough_g.astype(np.float32),
        "ao": ao_g.astype(np.float32),
        "height": height_g.astype(np.float32),
    }


STONE_RECIPES = {
    "bedded_rock": {
        "tiling_m": 2.75,
        "height": [0.08, 0.94],
        "roughness": [0.76, 0.94],
        "colors": {
            "dark": "#3f3830",
            "mid": "#685e50",
            "light": "#8b7f6d",
            "moss": "#36501f",
        },
    },
    "nest_gravel": {
        "tiling_m": 2.75,
        "height": [0.10, 0.90],
        "roughness": [0.76, 0.94],
        "colors": {
            "loam_dark": "#543e28",
            "loam_light": "#846444",
            "stone_a": "#948571",
            "stone_b": "#6f665b",
            "stone_c": "#ad9674",
        },
    },
}


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :]
    out_npz = Path(argv[1])
    out_npz.parent.mkdir(parents=True, exist_ok=True)
    is_stone = "--stone" in argv
    arrays = {}
    if is_stone:
        seed_base = 904226
        for idx, name in enumerate(("bedded_rock", "nest_gravel")):
            res = bake_layer(name, STONE_RECIPES[name], seed_base + idx * 101)
            for k, v in res.items():
                arrays[f"{name}_{k}"] = v
    else:
        recipe = json.loads(Path(argv[0]).read_text(encoding="utf-8"))
        seed_base = int(recipe["seed"])
        for idx, name in enumerate(("grass", "forest_soil", "dirt_path", "wet_soil")):
            res = bake_layer(name, recipe["layers"][name], seed_base + idx * 101)
            for k, v in res.items():
                arrays[f"{name}_{k}"] = v
    np.savez(out_npz, **arrays)
    print(f"Baked 3D seamless terrain layers -> {out_npz} ({GAME_SIZE}px from {PROD_SIZE}px Cycles)")


if __name__ == "__main__":
    main()
