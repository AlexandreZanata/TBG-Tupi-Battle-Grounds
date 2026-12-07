"""Shared Raptor-grade biological skin, scale, pigmentation, and wet-eye library (CR02/CR04/CR05).

Consolidates every proven hyperrealism technique from the published `raptor_forest` pilot
(`creature_realism/raptor/shading.py` + `skin_finish.py`) into reusable shader and texture
building blocks so all mount families achieve one unified AAA prehistoric visual standard
while preserving each species' distinct biology and palette:

  1. Organic 3D spatial warp (`organic_warp`) so scale fields follow living muscle flow
  2. Crisp Voronoi `DISTANCE_TO_EDGE` + `F1` polygonal reptile scales (`voronoi_scales`)
  3. Anisotropic swept `SAW`-wave shingled dorsal armor (`shingled_dorsal_scales`)
  4. Segmented transverse ventral throat & belly scute bands (`ventral_scute_bands`)
  5. Transverse foot/metatarsus scutes & fine wrinkled joint/eyelid folds (`joint_wrinkles`)
  6. Scale-fragmented diagonal pigment islands + facial mosaic + broken tail banding
     (`scale_fragmented_islands`) — color breaks cleanly along individual scale borders!
  7. Narrow weathered dry-keratin rims on armor/osteoderm/brow scales (`weathered_scale_rim`)
  8. Per-scale luminance life (`±21%`), dark inter-scale mortar seams, and `micro_pores`
  9. Unified NumPy wet 3D eye PBR synthesizer supporting vertical-slit predator pupils
     and horizontal-oval herbivore pupils (`build_eye_material`)
"""

import numpy as np

from generators.sculpt.bake import linear as _linear, new_image, pack, runtime_material, store


def lerp_f(n, fac, a, b):
    """Scalar linear interpolation in Blender shader nodes."""
    return n.math(
        "ADD",
        n.math("MULTIPLY", a, n.math("SUBTRACT", 1.0, fac)),
        n.math("MULTIPLY", b, fac),
    )


def vec_scale(n, vec, sx, sy, sz, offset=(0.0, 0.0, 0.0)):
    """Anisotropic vector scale + offset (`MULTIPLY_ADD`)."""
    node = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(vec, node.inputs[0])
    node.inputs[1].default_value = (sx, sy, sz)
    node.inputs[2].default_value = offset
    return node.outputs[0]


def organic_warp(n, coords, scale=9.5, amp=0.014, detail=3.0):
    """Subtle living-skin coordinate warp so scale rows never look mathematically rigid."""
    noise = n.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = scale
    noise.inputs["Detail"].default_value = detail
    n.link(coords, noise.inputs["Vector"])
    warped = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(noise.outputs["Color"], warped.inputs[0])
    warped.inputs[1].default_value = (amp, amp, amp)
    n.link(coords, warped.inputs[2])
    return warped.outputs[0]


def voronoi_scales(n, vec, scale, rand=0.82, groove_hi=0.14, power=0.52):
    """Return `(dome, groove, f1_color)` for crisp interlocking reptile pebble/armor scales."""
    edge = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    edge.inputs["Scale"].default_value = scale
    edge.inputs["Randomness"].default_value = rand
    n.link(vec, edge.inputs["Vector"])

    f1 = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    f1.inputs["Scale"].default_value = scale
    f1.inputs["Randomness"].default_value = rand
    n.link(vec, f1.inputs["Vector"])

    groove = n.ramp(edge.outputs["Distance"], 0.0, groove_hi)
    dome = n.math("POWER", groove, power)
    return dome, groove, f1.outputs["Color"]


def shingled_dorsal_scales(n, wcoords, off, scale, saw_scale=17.0, aniso=(1.30, 0.52, 0.88), rand=0.74):
    """Raptor-style swept overlapping dorsal armor scales modulated by a SAW shingle wave."""
    dome, grv, cell_id = voronoi_scales(
        n, vec_scale(n, wcoords, aniso[0], aniso[1], aniso[2], off), scale=scale, rand=rand
    )
    sweep = n.new(
        "ShaderNodeTexWave",
        _wave_type="BANDS",
        _bands_direction="Y",
        _wave_profile="SAW",
        Scale=saw_scale,
        Distortion=2.0,
        Detail=2.0,
    )
    n.link(vec_scale(n, wcoords, 1.0, 0.86, 1.38), sweep.inputs["Vector"])
    shingled = n.math("MULTIPLY", dome, n.math("MULTIPLY_ADD", sweep.outputs["Fac"], 0.30, 0.72))
    return shingled, grv, cell_id


def ventral_scute_bands(n, x, y, z, wcoords, off, band_scale=22.0, seg_scale=68.0, z_tilt=-0.72):
    """Raptor-style ribbed transverse throat & belly reptile scute bands segmented by cells."""
    wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    wave.inputs["Scale"].default_value = band_scale
    wave.inputs["Distortion"].default_value = 2.4
    wave.inputs["Detail"].default_value = 2.0
    axis = n.new("ShaderNodeCombineXYZ")
    n.link(x, axis.inputs["X"])
    n.link(n.math("MULTIPLY_ADD", z, z_tilt, y), axis.inputs["Y"])
    n.link(z, axis.inputs["Z"])
    n.link(axis.outputs[0], wave.inputs["Vector"])

    dome = n.math("POWER", n.ramp(wave.outputs["Fac"], 0.08, 0.72), 0.54)
    grv = n.ramp(wave.outputs["Fac"], 0.02, 0.22)
    seg_dome, seg_grv, seg_id = voronoi_scales(
        n, vec_scale(n, wcoords, 0.98, 0.90, 1.06, off), scale=seg_scale, rand=0.72
    )
    dome = n.math("MULTIPLY", dome, n.math("MULTIPLY_ADD", seg_dome, 0.38, 0.62))
    grv = n.math("MULTIPLY", grv, n.math("MULTIPLY_ADD", seg_grv, 0.36, 0.64))
    return dome, grv, seg_id


def joint_wrinkles(n, coords, wcoords, off, fine_scale=250.0, crease_scale=44.0, distortion=5.4):
    """Ultra-fine micro-pebble + wrinkled flexion creases for throat, armpits, groins & eyelids."""
    fine_dome, fine_grv, fine_id = voronoi_scales(
        n, vec_scale(n, wcoords, 1.0, 1.0, 1.0, off), scale=fine_scale, rand=0.90
    )
    crease = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    crease.inputs["Scale"].default_value = crease_scale
    crease.inputs["Distortion"].default_value = distortion
    crease.inputs["Detail"].default_value = 3.0
    n.link(coords, crease.inputs["Vector"])
    h = n.math("ADD", n.math("MULTIPLY", fine_dome, 0.54), n.math("MULTIPLY", crease.outputs["Fac"], 0.46))
    return h, fine_grv, fine_id


def scale_fragmented_islands(
    n,
    coords,
    wcoords,
    y,
    head_mask,
    per_scale,
    inv_sc=1.0,
    body_scale=5.4,
    face_scale=30.0,
    band_scale=3.4,
    tail_y0=0.45,
    tail_y1=1.35,
    tilt_z=-0.43,
    frag_amp=0.082,
    lo=0.49,
    hi=0.61,
):
    """Raptor `_moss_pigment` generalized: diagonal flowing pigment islands snapping to scale edges.

    - Sweeps obliquely across ribs, shoulders & thighs via Z-tilted Y flow
    - Switches to intricate fine scale mosaic on the head (`face_scale`)
    - Fragments color boundaries directly at the individual Voronoi scale level (`frag_amp * per_scale`)
    - Transitions into broken organic caudal bands along the tail (`tail_y0..tail_y1`)
    """
    body_noise = n.new("ShaderNodeTexNoise", Scale=body_scale * inv_sc, Detail=2.3, Roughness=0.62)
    flow = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(wcoords, flow.inputs[0])
    flow.inputs[1].default_value = (1.18, 0.76, 1.32)
    split = n.new("ShaderNodeSeparateXYZ")
    n.link(wcoords, split.inputs[0])
    tilt = n.new("ShaderNodeCombineXYZ")
    n.link(n.math("MULTIPLY", split.outputs["Z"], tilt_z), tilt.inputs["Y"])
    n.link(tilt.outputs[0], flow.inputs[2])
    n.link(flow.outputs[0], body_noise.inputs["Vector"])

    face_noise = n.new("ShaderNodeTexNoise", Scale=face_scale * inv_sc, Detail=1.9, Roughness=0.65)
    n.link(vec_scale(n, wcoords, 0.86, 1.0, 0.78), face_noise.inputs["Vector"])
    mosaic = n.mix(head_mask, body_noise.outputs["Color"], face_noise.outputs["Color"])
    intensity = n.new("ShaderNodeRGBToBW")
    n.link(mosaic, intensity.inputs["Color"])

    threshold = n.math("MULTIPLY_ADD", per_scale, frag_amp, intensity.outputs[0])
    island = n.ramp(threshold, lo, hi)

    bands = n.new(
        "ShaderNodeTexWave",
        _wave_type="BANDS",
        _bands_direction="Y",
        Scale=band_scale * inv_sc,
        Distortion=4.4,
        Detail=2.6,
    )
    n.link(vec_scale(n, coords, 0.85, 1.0, 0.75), bands.inputs["Vector"])
    band_fac = n.ramp(bands.outputs["Fac"], 0.30, 0.74)
    tail = n.ramp(y, tail_y0, tail_y1)
    tail_pigment = n.math("MULTIPLY", band_fac, n.math("MULTIPLY_ADD", island, 0.44, 0.54))
    return n.math("MULTIPLY_ADD", tail, n.math("SUBTRACT", tail_pigment, island), island)


def weathered_scale_rim(n, grv, zone_mask, base_col, rim_col, strength=0.34):
    """Raptor's narrow weathered dry-keratin shoulder rim around armor/brow/dorsal scales."""
    rim = n.math("MULTIPLY", n.ramp(grv, 0.06, 0.24), n.ramp(grv, 0.82, 0.41))
    rim = n.math("MULTIPLY", rim, zone_mask)
    return n.mix(n.math("MULTIPLY", rim, strength), base_col, rim_col)


def apply_crevice_and_scale_variation(
    n,
    base_col,
    grv,
    per_scale,
    eye_mask,
    crevice_strength=0.40,
    eye_strength=0.50,
    var_amp=0.42,
    var_base=0.79,
    crevice_col=(0.019, 0.017, 0.013, 1.0),
):
    """Darken inter-scale mortar crevices, frame recessed eyelids, and add ±21% per-scale life."""
    crevice = n.math("SUBTRACT", 1.0, grv)
    col = n.mix(n.math("MULTIPLY", crevice, crevice_strength), base_col, crevice_col)
    col = n.mix(n.math("MULTIPLY", eye_mask, eye_strength), col, (0.024, 0.021, 0.017, 1.0))

    scale_var = n.math("MULTIPLY_ADD", per_scale, var_amp, var_base)
    mult = n.new("ShaderNodeMix")
    mult.data_type = "RGBA"
    mult.blend_type = "MULTIPLY"
    mult.inputs[0].default_value = 1.0
    n.link(col, mult.inputs[6])
    comb = n.new("ShaderNodeCombineColor")
    for ch in comb.inputs[:3]:
        n.link(scale_var, ch)
    n.link(comb.outputs[0], mult.inputs[7])
    return mult.outputs[2]


def micro_pores(n, coords, height, inv_sc=1.0, scale=340.0, weight=0.075):
    """Layer tactile high-frequency dermal micro-grain over scale domes so zero pixels look plastic."""
    grain = n.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = scale * inv_sc
    grain.inputs["Detail"].default_value = 4.0
    n.link(coords, grain.inputs["Vector"])
    return n.math("ADD", height, n.math("MULTIPLY", grain.outputs["Fac"], weight))


def build_eye_material(
    appearance,
    name="CR_Eye",
    size=512,
    pupil_shape="slit",
    slit_len=0.225,
    slit_w_max=0.044,
    pupil_rx=0.140,
    pupil_ry=0.092,
    iris_r=0.325,
    cornea_rough=0.088,
    warm_tint=(1.0, 1.0, 1.0),
):
    """Synthesize a razor-sharp wet multi-layer 3D Eye PBR material (512 px color/normal + 256 px ORM).

    Supports both fierce predator vertical-slit eyes (`pupil_shape="slit"`) and calm
    intelligent herbivore horizontal-oval eyes (`pupil_shape="oval"`).
    """
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float64)
    u = (xx + 0.5) / size - 0.5
    v = (yy + 0.5) / size - 0.5
    r = np.hypot(u, v)
    ang = np.arctan2(v, u)

    fibers = (
        0.48 * np.sin(ang * 38.0 + 1.8 * np.sin(r * 42.0))
        + 0.30 * np.sin(ang * 79.0 - 2.2 * np.cos(r * 65.0) + 1.3)
        + 0.22 * np.cos(ang * 141.0 + r * 90.0)
    )
    fibers = 0.5 + 0.5 * np.clip(fibers, -1.0, 1.0)
    flecks = 0.5 + 0.5 * np.sin(ang * 23.0 + np.sin(r * 55.0) * 3.0) * np.cos(r * 78.0 + ang * 7.0)

    if pupil_shape == "slit":
        t_v = np.clip(np.abs(v) / slit_len, 0.0, 1.0)
        half_w = slit_w_max * np.power(np.maximum(0.0, 1.0 - t_v * t_v), 1.35)
        pupil_edge = np.clip((half_w - np.abs(u)) / 0.0065, 0.0, 1.0) * (np.abs(v) < slit_len).astype(np.float64)
        col_r = 0.11
    else:
        p_dist = np.power(np.abs(u / pupil_rx) ** 2.3 + np.abs(v / pupil_ry) ** 2.3, 1.0 / 2.3)
        pupil_edge = np.clip((1.0 - p_dist) / 0.065, 0.0, 1.0)
        col_r = 0.165

    limbal = np.clip((r - (iris_r - 0.065)) / 0.058, 0.0, 1.0)
    sclera = np.clip((r - iris_r) / 0.032, 0.0, 1.0)
    collarette = np.exp(-((r - col_r) / 0.055) ** 2) * (1.0 - pupil_edge)

    eye_srgb = np.array([
        appearance.get("eye_r", 0.90),
        appearance.get("eye_g", 0.66),
        appearance.get("eye_b", 0.14),
    ], dtype=np.float64)
    eye_lin = np.array([_linear(c) for c in eye_srgb], dtype=np.float64) * np.asarray(warm_tint, dtype=np.float64)
    inner_fire = np.clip(eye_lin * np.array([1.22, 0.74, 0.36]), 0.0, 0.92)
    outer_iris = np.clip(eye_lin * np.array([0.74, 0.78, 0.58]), 0.0, 0.76)
    limbal_col = np.array([0.022, 0.015, 0.008], dtype=np.float64)
    sclera_col = np.array([0.038, 0.032, 0.022], dtype=np.float64)
    pupil_col = np.array([0.003, 0.003, 0.004], dtype=np.float64)

    rgb = outer_iris[None, None, :] * (0.66 + 0.56 * fibers[..., None])
    rgb = rgb * (1.0 - 0.28 * flecks[..., None] * np.clip((r - 0.12) / 0.18, 0.0, 1.0)[..., None])
    rgb = rgb * (1.0 - collarette[..., None] * 0.58) + inner_fire[None, None, :] * (collarette[..., None] * 0.58)
    rgb = rgb * (1.0 - limbal[..., None] * 0.84) + limbal_col[None, None, :] * (limbal[..., None] * 0.84)
    rgb = rgb * (1.0 - sclera[..., None]) + sclera_col[None, None, :] * sclera[..., None]
    rgb = rgb * (1.0 - pupil_edge[..., None]) + pupil_col[None, None, :] * pupil_edge[..., None]

    def _to_srgb(arr):
        return np.where(arr <= 0.0031308, arr * 12.92, 1.055 * np.power(np.clip(arr, 1e-8, 1.0), 1.0 / 2.4) - 0.055)

    col_rgba = np.ones((size, size, 4), dtype=np.float32)
    col_rgba[..., :3] = np.clip(_to_srgb(rgb), 0.0, 1.0)

    iris_h = fibers * (1.0 - sclera) * (1.0 - pupil_edge) * 0.28
    dh_du = np.gradient(iris_h, axis=1)
    dh_dv = np.gradient(iris_h, axis=0)
    nx_m = -dh_du * 1.35
    ny_m = -dh_dv * 1.35
    nz_m = np.ones_like(nx_m)
    inv_l = 1.0 / np.sqrt(nx_m * nx_m + ny_m * ny_m + nz_m * nz_m)
    nrm_rgba = np.ones((size, size, 4), dtype=np.float32)
    nrm_rgba[..., 0] = np.clip(nx_m * inv_l * 0.5 + 0.5, 0.0, 1.0)
    nrm_rgba[..., 1] = np.clip(ny_m * inv_l * 0.5 + 0.5, 0.0, 1.0)
    nrm_rgba[..., 2] = np.clip(nz_m * inv_l * 0.5 + 0.5, 0.0, 1.0)

    osize = max(32, size // 2)
    orm_rgba = np.ones((osize, osize, 4), dtype=np.float32)
    sclera_dn = sclera.reshape(osize, size // osize, osize, size // osize).mean(axis=(1, 3))
    orm_rgba[..., 0] = 0.94 - 0.12 * sclera_dn
    orm_rgba[..., 1] = cornea_rough + 0.14 * sclera_dn
    orm_rgba[..., 2] = 0.0

    imgs = {
        "color": new_image(f"{name}_color", size, "sRGB"),
        "normal": new_image(f"{name}_normal", size, "Non-Color"),
        "orm": new_image(f"{name}_orm", osize, "Non-Color"),
    }
    store(imgs["color"], col_rgba)
    store(imgs["normal"], nrm_rgba)
    store(imgs["orm"], orm_rgba)
    pack(imgs)

    mat = runtime_material(imgs)
    mat.name = name
    return mat
