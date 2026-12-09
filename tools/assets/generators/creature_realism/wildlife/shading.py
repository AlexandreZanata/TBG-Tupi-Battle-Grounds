"""Semantic zone masks and the multi-tissue biological shader of the Frontier Fauna (ADR-0069).

`tag_zones` bakes `cr_region` into two feathered colour layers on the high-poly sculpt:
  `CR_Zones`  R oral mucosa (crisp), G eyelid / nostril, B feet, A joint creases
  `CR_Detail` R keratin (beak / horn base), G frill / crest / ear, B trunk, A head mask
`skin_material` blends three integuments steered by the species `cover`:
  scale   - fine facial pebbles, shingled dorsal scales, flank rosettes, ventral scute bands,
            wrinkled joints, toe scutes, frill vascular grooves, pigment islands and bands;
  fur     - flow-aligned strands and clumps over a darker underfur with lighter guard-hair
            tips, countershading, face mask, bare wrinkled trunk / nose / footpads;
  feather - barbed contour feathers with scalloped tips over a downy base, scaly shanks.
Keratin beaks, oral mucosa and eyelids keep their own tissue in every cover.
"""

from math import exp

import bmesh
import bpy
import numpy as np

from generators.creature_realism import skin_biology as bio
from generators.creature_realism.herbivores.cage_ops import (EYELID_NOSTRIL_REGIONS, FOOT_REGIONS, ORAL_REGIONS,
                                                              REGION_BEAK_LOWER, REGION_BEAK_UPPER, REGION_CREST,
                                                              REGION_CREST_RIM, REGION_EYELID, REGION_FRILL,
                                                              REGION_FRILL_RIM, REGION_HEAD, REGION_HORN,
                                                              REGION_HORN_BASE, REGION_JAW, REGION_NOSTRIL)
from generators.sculpt.bake import Nodes, color as _color, linear as _linear

from .head import REGION_EAR, REGION_TRUNK


def tag_zones(hp_obj, marks):
    mesh = hp_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    reg_layer = bm.faces.layers.int.get("cr_region")
    z_layer = bm.loops.layers.color.get("CR_Zones") or bm.loops.layers.color.new("CR_Zones")
    d_layer = bm.loops.layers.color.get("CR_Detail") or bm.loops.layers.color.new("CR_Detail")
    n = len(bm.verts)
    ch = {k: np.zeros(n) for k in ("oral", "eye", "foot", "joint", "ker", "frill", "trunk", "head")}
    cnt = np.zeros(n)
    head_ids = {REGION_HEAD, REGION_JAW, *EYELID_NOSTRIL_REGIONS, REGION_BEAK_UPPER, REGION_BEAK_LOWER, REGION_HORN,
                REGION_HORN_BASE, REGION_FRILL, REGION_FRILL_RIM, REGION_CREST, REGION_CREST_RIM, REGION_EAR,
                REGION_TRUNK, *ORAL_REGIONS}
    for f in bm.faces:
        rid = f[reg_layer] if reg_layer is not None else 0
        vals = {"eye": rid in EYELID_NOSTRIL_REGIONS, "foot": rid in FOOT_REGIONS,
                "ker": rid in (REGION_BEAK_UPPER, REGION_BEAK_LOWER, REGION_HORN, REGION_HORN_BASE),
                "frill": rid in (REGION_FRILL, REGION_FRILL_RIM, REGION_CREST, REGION_CREST_RIM, REGION_EAR),
                "trunk": rid == REGION_TRUNK, "head": rid in head_ids}
        oral = rid in ORAL_REGIONS
        for v in f.verts:
            i = v.index
            if oral:
                ch["oral"][i] = 1.0
            for k, on in vals.items():
                ch[k][i] += 1.0 if on else 0.0
            cnt[i] += 1.0
    inv = 1.0 / np.maximum(cnt, 1.0)
    for k in ("eye", "foot", "ker", "frill", "trunk", "head"):
        ch[k] *= inv

    bones = marks["bones"]
    size = marks["size"]
    plan = marks["plan"]
    fore = ("arm", "forearm", "hand") if plan == "biped" else ("upperarm", "forearm", "hand")
    joints = [(0.5 * (bones["neck_01"][1] + bones["spine_02"][1]), 0.10 * size)]
    for s in ("l", "r"):
        for name, r in (("thigh", 0.05), ("shin", 0.04), ("foot", 0.03), (fore[0], 0.04), (fore[1], 0.035),
                        (fore[2], 0.03)):
            joints.append((bones[f"{name}_{s}"][0], r * size))
    pts = np.array([v.co[:] for v in bm.verts])
    for c, r in joints:
        d2 = np.sum((pts - np.array(c[:])) ** 2, axis=1) / (r * r)
        ch["joint"] = np.maximum(ch["joint"], np.exp(-d2))

    src, dst = [], []
    for e in bm.edges:
        a, b = e.verts[0].index, e.verts[1].index
        src += [a, b]
        dst += [b, a]
    src, dst = np.array(src), np.array(dst)
    deg = np.bincount(src, minlength=n).astype(np.float64)
    inv_d = 1.0 / np.maximum(deg, 1.0)

    def feather(arr, iters):
        for _ in range(iters):
            acc = np.zeros(n)
            np.add.at(acc, src, arr[dst])
            arr = 0.35 * arr + 0.65 * acc * inv_d
        return arr

    for k, it in (("eye", 5), ("foot", 6), ("ker", 3), ("frill", 8), ("trunk", 6), ("head", 6), ("joint", 2)):
        ch[k] = feather(ch[k], it)
    for f in bm.faces:
        for lp in f.loops:
            i = lp.vert.index
            lp[z_layer] = (float(ch["oral"][i]), float(ch["eye"][i]), float(ch["foot"][i]), float(ch["joint"][i]))
            lp[d_layer] = (float(ch["ker"][i]), float(ch["frill"][i]), float(ch["trunk"][i]), float(ch["head"][i]))
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def _lin(rgb):
    return tuple(_linear(v) for v in rgb) + (1.0,)


def _stretched(n, coords, scale, stretch, offset=(0.0, 0.0, 0.0)):
    node = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
    n.link(coords, node.inputs[0])
    node.inputs[1].default_value = tuple(scale * s for s in stretch)
    node.inputs[2].default_value = offset
    return node.outputs[0]


def _noise(n, vec, scale, detail=4.0, rough=0.6):
    node = n.new("ShaderNodeTexNoise", Scale=scale, Detail=detail, Roughness=rough)
    n.link(vec, node.inputs["Vector"])
    return node.outputs["Fac"]


def skin_material(appearance, marks, seed):
    spec = marks["spec"]
    cover = spec["cover"]
    size = marks["size"]
    inv = 2.0 / max(size, 0.5)
    mat = bpy.data.materials.new(f"{spec['label']}_HP_Skin")
    mat.use_nodes = True
    n = Nodes(mat)
    bsdf = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    geom = n.new("ShaderNodeNewGeometry")
    xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, xyz.inputs[0])
    x, y, z = xyz.outputs
    nxyz = n.new("ShaderNodeSeparateXYZ")
    n.link(geom.outputs["Normal"], nxyz.inputs[0])
    nx, ny, nz = nxyz.outputs
    ax = n.math("ABSOLUTE", x)

    zones = n.new("ShaderNodeAttribute", _attribute_name="CR_Zones")
    zs = n.new("ShaderNodeSeparateColor")
    n.link(zones.outputs["Color"], zs.inputs["Color"])
    oral = n.ramp(zs.outputs["Red"], 0.18, 0.62)
    eye = n.ramp(zs.outputs["Green"], 0.14, 0.68)
    foot = n.ramp(zs.outputs["Blue"], 0.14, 0.68)
    joint = n.ramp(zones.outputs["Alpha"], 0.18, 0.85)
    det = n.new("ShaderNodeAttribute", _attribute_name="CR_Detail")
    ds = n.new("ShaderNodeSeparateColor")
    n.link(det.outputs["Color"], ds.inputs["Color"])
    ker = n.ramp(ds.outputs["Red"], 0.20, 0.72)
    frill = n.ramp(ds.outputs["Green"], 0.14, 0.68)
    trunk = n.ramp(ds.outputs["Blue"], 0.14, 0.68)
    head = n.ramp(det.outputs["Alpha"], 0.15, 0.68)
    body = n.math("SUBTRACT", 1.0, head)

    shift = (seed % 997) * 0.017
    off = (shift, shift * 0.61, shift * 0.37)
    wco = bio.organic_warp(n, coords, scale=9.0 * inv, amp=0.015 / inv, detail=3.0)
    bones = marks["bones"]
    hip_z = bones["thigh_l"][0].z
    knee_z = bones["shin_l"][0].z
    tail_y0, tail_y1 = bones["tail_01"][1].y, bones["tail_03"][1].y

    dorsal = n.ramp(nz, 0.05, 0.75)
    ventral = n.ramp(nz, -0.12, -0.72)
    belly = n.math("MULTIPLY", ventral, body)
    leg = n.math("MULTIPLY", n.ramp(z, hip_z - 0.05 * size, knee_z), body)

    c_dorsal = _color(appearance, "dorsal")
    c_flank = _color(appearance, "flank")
    c_belly = _color(appearance, "belly")
    c_pattern = _color(appearance, "pattern")
    c_accent = _color(appearance, "accent")
    pat = appearance.get("pattern_strength", 0.6)

    base = n.mix(dorsal, c_flank, c_dorsal)
    base = n.mix(n.math("MULTIPLY", n.ramp(z, hip_z * 0.55, hip_z * 0.15), body), base,
                 tuple(0.82 * v for v in c_flank[:3]) + (1.0,))
    base = n.mix(belly, base, c_belly)

    if cover in ("scale",) or cover == "feather":
        cheek_d, cheek_g, cheek_id = bio.voronoi_scales(n, bio.vec_scale(n, wco, 1.0, 0.8, 1.08, off), scale=120.0 * inv,
                                                        rand=0.8)
        dors_d, dors_g, dors_id = bio.shingled_dorsal_scales(n, wco, off, scale=70.0 * inv, saw_scale=16.0 * inv,
                                                             aniso=(1.25, 0.55, 0.9), rand=0.75)
        fl_d, fl_g, fl_id = bio.voronoi_scales(n, bio.vec_scale(n, wco, 1.0, 0.76, 1.06, off), scale=88.0 * inv,
                                               rand=0.86)
        bel_d, bel_g, _ = bio.ventral_scute_bands(n, x, y, z, wco, off, band_scale=24.0 * inv, seg_scale=70.0 * inv,
                                                  z_tilt=-0.7)
        jh, jg, _ = bio.joint_wrinkles(n, coords, wco, off, fine_scale=240.0 * inv, crease_scale=40.0 * inv)
        toe = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=30.0 * inv, Distortion=1.1)
        n.link(bio.vec_scale(n, coords, 0.16, 1.0, 0.2, off), toe.inputs["Vector"])
        on_toes = n.math("MULTIPLY", foot, n.ramp(nz, 0.15, 0.7))
        armor = n.math("MULTIPLY", dorsal, n.ramp(z, hip_z - 0.05 * size, hip_z + 0.05 * size))
        h = fl_d
        g = fl_g
        h = bio.lerp_f(n, armor, h, dors_d)
        g = bio.lerp_f(n, armor, g, dors_g)
        h = bio.lerp_f(n, head, h, cheek_d)
        g = bio.lerp_f(n, head, g, cheek_g)
        h = bio.lerp_f(n, belly, h, bel_d)
        g = bio.lerp_f(n, belly, g, bel_g)
        h = bio.lerp_f(n, on_toes, h, n.ramp(toe.outputs["Fac"], 0.08, 0.72))
        jm = n.math("MAXIMUM", joint, eye)
        h = bio.lerp_f(n, jm, h, jh)
        g = bio.lerp_f(n, jm, g, jg)
        h = bio.micro_pores(n, coords, h, inv_sc=inv, scale=320.0, weight=0.07)
        sid = n.mix(head, fl_id, cheek_id)
        sid = n.mix(armor, sid, dors_id)
        sep = n.new("ShaderNodeSeparateColor")
        n.link(sid, sep.inputs["Color"])
        per = sep.outputs["Red"]
        islands = bio.scale_fragmented_islands(n, coords, wco, y, head, per, inv_sc=inv, body_scale=5.0,
                                               face_scale=28.0, band_scale=3.0, tail_y0=tail_y0, tail_y1=tail_y1,
                                               tilt_z=-0.43, frag_amp=0.085, lo=0.48, hi=0.60)
        scale_col = n.mix(n.math("MULTIPLY", islands, 0.55 * pat), base, c_pattern)
        spots = spec.get("spots", 0.0)
        if spots:
            sp = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
            sp.inputs["Scale"].default_value = 14.0 * inv
            sp.inputs["Randomness"].default_value = 0.9
            n.link(wco, sp.inputs["Vector"])
            dot = n.math("MULTIPLY", n.ramp(sp.outputs["Distance"], 0.20, 0.10), n.math("MULTIPLY", dorsal, spots))
            scale_col = n.mix(dot, scale_col, c_accent)
        bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y", Scale=2.6 * inv, Distortion=4.0,
                      Detail=2.5)
        n.link(bio.vec_scale(n, wco, 0.85, 1.0, 0.75, off), bands.inputs["Vector"])
        band_m = n.math("MULTIPLY", n.ramp(n.math("MULTIPLY_ADD", per, 0.075, bands.outputs["Fac"]), 0.5, 0.76),
                        n.math("MULTIPLY", pat * 0.7, n.math("MULTIPLY", n.ramp(nz, -0.2, 0.35), body)))
        scale_col = n.mix(band_m, scale_col, c_pattern)
        scale_col = bio.weathered_scale_rim(n, g, armor, scale_col, c_belly, strength=0.30)
        scale_col = bio.apply_crevice_and_scale_variation(n, scale_col, g, per, eye, crevice_strength=0.38,
                                                          eye_strength=0.5, var_amp=0.40, var_base=0.80)
        scale_rough = n.math("MULTIPLY_ADD", g, -0.18, 0.80)

    if cover == "fur":
        fur = spec["fur"]
        strand_mm = fur.get("strand_mm", 3.0) * size / 2.0
        dens = 1000.0 / (strand_mm * 0.85)
        down = n.math("MAXIMUM", n.ramp(n.math("ABSOLUTE", nx), 0.35, 0.8), leg)
        sb = _noise(n, _stretched(n, wco, dens, (1.0, 0.22, 1.0), off), 1.0, 5.5, 0.68)
        sl = _noise(n, _stretched(n, wco, dens, (1.0, 1.0, 0.22), off), 1.0, 5.5, 0.68)
        strand = n.ramp(bio.lerp_f(n, down, sb, sl), 0.30, 0.72)
        cb = _noise(n, _stretched(n, wco, 1.0, (1.0, 0.40, 1.0), off), 22.0 * inv, 4.5, 0.62)
        cl = _noise(n, _stretched(n, wco, 1.0, (1.0, 1.0, 0.40), off), 22.0 * inv, 4.5, 0.62)
        clump = n.ramp(bio.lerp_f(n, down, cb, cl), 0.32, 0.74)
        mottle = _noise(n, _stretched(n, wco, 1.0, (1.0, 1.0, 1.0), off), 2.2 * inv, 3.5, 0.5)
        fur_col = n.mix(n.math("MULTIPLY", n.ramp(mottle, 0.36, 0.72), 0.32 * pat), base, c_pattern)
        saddle = fur.get("saddle", 0.0)
        if saddle:
            sad = n.math("MULTIPLY", n.ramp(nz, 0.2, 0.8), n.math("MULTIPLY", body, saddle))
            fur_col = n.mix(sad, fur_col, c_pattern)
        mask = fur.get("mask", 0.0)
        if mask:
            muzzle = n.math("MULTIPLY", head, n.ramp(nz, 0.1, -0.5))
            fur_col = n.mix(n.math("MULTIPLY", muzzle, mask), fur_col, c_belly)
        under = tuple(v * 0.40 for v in c_dorsal[:3]) + (1.0,)
        fur_col = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, strand), 0.55), fur_col, under)
        tips = tuple(min(1.0, v * 1.45 + 0.03) for v in c_flank[:3]) + (1.0,)
        grizzle = n.math("MULTIPLY", n.math("MULTIPLY", strand, clump), fur.get("grizzle", 0.4) + 0.0)
        fur_col = n.mix(grizzle, fur_col, tips)
        fur_col = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, clump), 0.30), fur_col, under)
        fur_h = n.math("ADD", n.math("MULTIPLY", strand, 0.95), n.math("MULTIPLY", clump, 0.85))
        fur_rough = n.math("MULTIPLY_ADD", strand, -0.12, 0.90)
        # Bare skin: trunk, nose pads, eyelids and footpads (wrinkled, darker, slightly moist on the nose).
        bare_skin = n.math("MAXIMUM", trunk, n.math("MAXIMUM", eye, n.math("MULTIPLY", foot, n.ramp(nz, -0.3, -0.85))))
        nose_pad = spec.get("nose_pad")
        if nose_pad:
            tip = marks["skull_base"] + marks["head_fwd"] * marks["head_len"] * nose_pad[0]
            dist = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
            n.link(coords, dist.inputs[0])
            dist.inputs[1].default_value = tuple(tip)
            nose = n.ramp(dist.outputs["Value"], marks["head_depth"] * nose_pad[1], marks["head_depth"] * nose_pad[1] * 0.6)
            bare_skin = n.math("MAXIMUM", bare_skin, nose)
        wr = n.new("ShaderNodeTexWave", _wave_type="RINGS", Scale=34.0 * inv, Distortion=3.0, Detail=3.0)
        n.link(coords, wr.inputs["Vector"])
        skin_h = n.math("MULTIPLY", wr.outputs["Fac"], 0.6)
        skin_col = n.mix(n.ramp(wr.outputs["Fac"], 0.3, 0.8), _lin(spec["bare_skin"][0]), _lin(spec["bare_skin"][1]))
        fur_col = n.mix(bare_skin, fur_col, skin_col)
        fur_h = bio.lerp_f(n, bare_skin, fur_h, skin_h)
        fur_rough = bio.lerp_f(n, bare_skin, fur_rough, 0.55)
        if nose_pad:
            fur_rough = bio.lerp_f(n, nose, fur_rough, 0.30)
        col, h, rough = fur_col, fur_h, fur_rough
    elif cover == "feather":
        fe = spec["feather"]
        pitch = fe["row"] * size
        rows = n.math("DIVIDE", n.math("ADD", y, n.math("MULTIPLY", z, -0.35)), pitch)
        ph = n.math("FRACT", n.math("ADD", rows, n.math("MULTIPLY", _noise(n, coords, 3.0 * inv), 0.6)))
        tip = n.ramp(ph, 0.78, 0.98)
        barb = _noise(n, _stretched(n, wco, 1.0, (1.0, 0.10, 1.0), off), 260.0 * inv, 4.0, 0.6)
        down_n = _noise(n, coords, 60.0 * inv, 5.0, 0.7)
        fea_col = n.mix(n.math("MULTIPLY", tip, 0.55 * pat), base, c_pattern)
        crest = n.math("MULTIPLY", frill, 1.0)
        fea_col = n.mix(crest, fea_col, c_accent)
        fea_col = n.mix(n.math("MULTIPLY", n.ramp(barb, 0.35, 0.75), 0.25), fea_col,
                        tuple(v * 0.55 for v in c_dorsal[:3]) + (1.0,))
        fea_h = n.math("ADD", n.math("MULTIPLY", ph, 0.6), n.math("MULTIPLY", barb, 0.5))
        fea_h = n.math("ADD", fea_h, n.math("MULTIPLY", down_n, 0.2))
        shank = n.math("MAXIMUM", foot, n.math("MULTIPLY", leg, n.ramp(z, knee_z, knee_z * 0.7)))
        col = n.mix(shank, fea_col, scale_col)
        h = bio.lerp_f(n, shank, fea_h, h)
        rough = bio.lerp_f(n, shank, n.math("MULTIPLY_ADD", barb, -0.08, 0.78), scale_rough)
    else:
        col, rough = scale_col, scale_rough
        fr = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="X", Scale=30.0 * inv, Distortion=2.4,
                   Detail=2.5)
        n.link(bio.vec_scale(n, coords, 1.5, 0.3, 0.5, off), fr.inputs["Vector"])
        frill_col = n.mix(0.5, col, c_accent)
        frill_col = n.mix(n.math("MULTIPLY", n.ramp(fr.outputs["Fac"], 0.3, 0.8), 0.35), frill_col, c_pattern)
        col = n.mix(frill, col, frill_col)
        h = bio.lerp_f(n, frill, h, n.math("ADD", n.math("MULTIPLY", h, 0.5), n.math("MULTIPLY", fr.outputs["Fac"], 0.3)))

    # Keratin beak / horn base, oral mucosa, ground dust: shared by every cover.
    grain = _noise(n, bio.vec_scale(n, coords, 2.2, 0.45, 1.1, off), 66.0 * inv, 5.0, 0.58)
    k_col = n.mix(n.ramp(grain, 0.28, 0.76), _lin(spec["keratin"][0]), _lin(spec["keratin"][1]))
    col = n.mix(ker, col, k_col)
    h = bio.lerp_f(n, ker, h, n.math("MULTIPLY", grain, 0.55))
    rough = bio.lerp_f(n, ker, rough, 0.38)
    dust = n.math("MULTIPLY", foot, n.ramp(z, 0.08 * size / 2.0, 0.01))
    col = n.mix(n.math("MULTIPLY", dust, 0.25), col, (0.26, 0.22, 0.16, 1.0))
    rough = n.math("MULTIPLY_ADD", dust, 0.12, rough)
    gum_n = _noise(n, coords, 40.0 * inv, 3.5)
    gum = n.mix(n.ramp(gum_n, 0.3, 0.74), _lin(spec["tongue"][0]), _lin(spec["tongue"][1]))
    col = n.mix(oral, col, gum)
    h = bio.lerp_f(n, oral, h, n.math("MULTIPLY", gum_n, 0.3))
    rough = bio.lerp_f(n, oral, rough, 0.34)
    scar = appearance.get("scar_strength", 0.0)
    if scar > 0.0:
        sc_n = _noise(n, _stretched(n, wco, 1.0, (1.0, 6.0, 1.0), off), 4.0 * inv, 2.0, 0.5)
        sc_m = n.math("MULTIPLY", n.ramp(sc_n, 0.62, 0.66), scar * 0.8)
        col = n.mix(sc_m, col, c_belly)
        h = n.math("SUBTRACT", h, n.math("MULTIPLY", sc_m, 0.6))
    n.link(col, bsdf.inputs["Base Color"])
    n.link(n.math("ADD", rough, 0.0, clamp=True), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.80 if cover == "scale" else 0.62
    bump.inputs["Distance"].default_value = 0.0032 * size / 2.0
    n.link(h, bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat
