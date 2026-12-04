"""Procedural weapon surfaces painted in physical units (ART-009, ART-015).

Every painter fills one atlas island from per-texel coordinates in meters:
`u` and `v` on the island (v runs along the part's long axis) and `p`, a
seamless 3D embedding (a loft wraps `u` around its own perimeter). It
returns linear color, height in meters, roughness and metallic. Detail sizes
are chosen in millimeters and kept soft, so the mip chain stays calm (no
single-texel speckle that would shimmer in first person).
"""

import numpy as np

from generators.sculpt.bake import linear

TWO_PI = 2.0 * np.pi


# ---------------------------------------------------------------- noise

def _hash(ix, iy, iz, seed):
    h = (ix.astype(np.int64) * 73856093) ^ (iy.astype(np.int64) * 19349663) ^ (iz.astype(np.int64) * 83492791)
    h = (h ^ (seed * 2654435761)) & 0xFFFFFFFF
    h = ((h ^ (h >> 15)) * 2246822519) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 3266489917) & 0xFFFFFFFF
    h = h ^ (h >> 16)
    return (h & 0xFFFFFF).astype(np.float64) / 16777216.0


def noise(x, y, z, seed=0):
    """Smooth 3D value noise in [0, 1] at unit lattice spacing."""
    ix, iy, iz = np.floor(x), np.floor(y), np.floor(z)
    fx, fy, fz = x - ix, y - iy, z - iz
    fx, fy, fz = (f * f * (3.0 - 2.0 * f) for f in (fx, fy, fz))
    ix, iy, iz = ix.astype(np.int64), iy.astype(np.int64), iz.astype(np.int64)
    out = 0.0
    for dx in (0, 1):
        wx = fx if dx else 1.0 - fx
        for dy in (0, 1):
            wy = fy if dy else 1.0 - fy
            for dz in (0, 1):
                wz = fz if dz else 1.0 - fz
                out = out + _hash(ix + dx, iy + dy, iz + dz, seed) * wx * wy * wz
    return out


def fbm(p, scale, seed, octaves=3, stretch=(1.0, 1.0, 1.0)):
    """Fractal noise; `scale` is the feature size in meters, `stretch` elongates it per axis."""
    total, amplitude, norm = 0.0, 1.0, 0.0
    x, y, z = (p[i] / (scale * stretch[i]) for i in range(3))
    for octave in range(octaves):
        total = total + amplitude * noise(x, y, z, seed + octave * 101)
        norm += amplitude
        amplitude *= 0.5
        x, y, z = x * 2.03, y * 2.03, z * 2.03
    return total / norm


def smooth(edge0, edge1, value):
    t = np.clip((value - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def rgb(appearance, key):
    return np.array([linear(appearance[f"{key}_{channel}"]) for channel in ("r", "g", "b")])


def _edge_wear(ctx, width):
    """1 on a worn edge line, falling off over `width` meters."""
    wear = np.zeros_like(ctx["u"])
    params = ctx["params"]
    if ctx["kind"] == "loft" and params.get("edges_u"):
        perimeter = ctx["perimeter"]
        frac = (ctx["u"] - (ctx["width"] - perimeter) * 0.5) / np.maximum(perimeter, 1e-6)
        for edge in params["edges_u"]:
            distance = np.abs(((frac - edge + 0.5) % 1.0) - 0.5) * perimeter
            wear = np.maximum(wear, np.exp(-distance / width))
    if ctx["kind"] == "plane" and "edge_distance" in ctx:
        wear = np.maximum(wear, np.exp(-ctx["edge_distance"] / width))
    if params.get("edges_v"):
        for edge in params["edges_v"]:
            wear = np.maximum(wear, np.exp(-np.abs(ctx["v"] - edge) / width))
    return wear


def _bands(v, bands):
    mask = np.zeros_like(v)
    for low, high in bands:
        mask = np.maximum(mask, smooth(low - 0.004, low + 0.004, v) * (1.0 - smooth(high - 0.004, high + 0.004, v)))
    return mask


# ---------------------------------------------------------------- motifs

def tupi_motif(u, v, period, kind):
    """Groove mask (0..1) of an original Tupi-inspired geometric band.

    `zigzag` is a double chevron line, `diamond` stepped nested diamonds,
    `greca` a stepped meander. Lines are ~0.18 of the period wide.
    """
    a = (u / period) % 1.0
    b = (v / period) % 1.0
    if kind == "zigzag":
        tri = np.abs(2.0 * a - 1.0)
        line = np.minimum(np.abs(b - 0.25 - 0.5 * tri), np.abs(b - 0.75 + 0.5 * tri))
        return 1.0 - smooth(0.06, 0.12, line)
    if kind == "diamond":
        d = np.abs(a - 0.5) + np.abs(b - 0.5)
        stepped = np.floor(d * 6.0) / 6.0
        ring = np.abs(((stepped * 3.0) % 1.0) - 0.5)
        return (1.0 - smooth(0.18, 0.28, ring)) * (d < 0.5)
    # greca: stepped meander from offset squares
    sa = np.floor(a * 4.0)
    sb = np.floor(b * 4.0)
    step = ((sa + sb) % 4.0 == 0) | ((sa == 3) & (sb < 3)) | ((sb == 0) & (sa > 0))
    return step.astype(np.float64) * 0.9


# ---------------------------------------------------------------- materials

def wood(ctx):
    """Oiled hardwood: growth rings cut by the part's surface, grain along v, pores, carving."""
    p, v, rng, params = ctx["p"], ctx["v"], ctx["rng"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "wood")) * params.get("tone", 1.0)
    pith_angle = rng.uniform(0.0, TWO_PI)
    pith = rng.uniform(0.06, 0.16)
    warp = 0.0035 * (fbm(p, 0.010, ctx["seed"] + 3, 3, (1.0, 1.0, 9.0)) - 0.5)
    radial = np.hypot(p[0] - pith * np.cos(pith_angle), p[1] - pith * np.sin(pith_angle)) + warp
    knot = np.zeros_like(v)
    area = ctx["width"] * ctx["height"]
    for _ in range(int(rng.poisson(params.get("knots", 0.0) * area * 10.0))):
        ku, kv = rng.uniform(0.0, ctx["width"]), rng.uniform(0.0, ctx["height"])
        rx, ry = rng.uniform(0.0015, 0.003), rng.uniform(0.004, 0.009)
        d2 = ((ctx["u"] - ku) / rx) ** 2 + ((v - kv) / ry) ** 2
        knot = np.maximum(knot, np.exp(-d2))
        radial = radial + 0.0035 * np.exp(-d2 / 6.0)
    spacing = params.get("ring_mm", 2.4) * 1e-3
    phase = (radial / spacing) % 1.0
    late = smooth(0.62, 0.80, phase) * (1.0 - smooth(0.88, 0.99, phase))
    streak = fbm(p, 0.006, ctx["seed"] + 9, 2, (1.0, 1.0, 14.0))
    mottle = fbm(p, 0.040, ctx["seed"] + 17, 3, (1.0, 1.0, 3.0))
    pores = smooth(0.62, 0.80, fbm(p, 0.0016, ctx["seed"] + 23, 2, (1.0, 1.0, 8.0)))
    shade = (1.05 - 0.22 * late) * (0.84 + 0.30 * mottle) * (0.90 + 0.20 * streak) * (1.0 - 0.10 * pores)
    shade = shade * (1.0 - 0.55 * smooth(0.25, 0.9, knot))
    color = base[None, None, :] * shade[..., None]
    height = 0.00005 * late - 0.00004 * pores - 0.0002 * knot
    rough = 0.52 + 0.08 * (1.0 - late) + 0.06 * pores - 0.06 * mottle
    if params.get("raw"):
        rough = rough + 0.12
    carve = _carving(ctx)
    if carve is not None:
        groove, dirt = carve
        color = color * (1.0 - 0.45 * groove[..., None]) * (1.0 - 0.18 * dirt[..., None])
        height = height - params.get("carve_depth", 0.0007) * groove
        rough = rough + 0.18 * groove
    handled = _bands(v, params.get("handled", ()))
    color = color * (1.0 - 0.14 * handled[..., None])
    rough = rough - 0.10 * handled
    wear = _edge_wear(ctx, 0.0018)
    color = color * (1.0 + 0.22 * wear[..., None])
    rough = rough - 0.08 * wear
    return color, height, np.clip(rough, 0.30, 0.92), np.zeros_like(v)


def _carving(ctx):
    params = ctx["params"]
    bands = params.get("carve")
    if not bands:
        return None
    u, v = ctx["u"], ctx["v"]
    groove = np.zeros_like(v)
    for low, high, kind, period in bands:
        inside = (v >= low) & (v <= high)
        local = tupi_motif(u, v - low, period, kind)
        border = (np.abs(v - low) < 0.0008) | (np.abs(v - high) < 0.0008)
        groove = np.maximum(groove, np.where(inside, local, 0.0))
        groove = np.maximum(groove, border.astype(np.float64) * 0.9)
    soft = groove
    dirt = np.clip(soft * 1.2, 0.0, 1.0)
    return soft, dirt


def leather(ctx):
    """Vegetable-tanned leather: mottle, creases across the wrap, saddle stitches on its seam."""
    p, u, v, params = ctx["p"], ctx["u"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "leather"))
    mottle = fbm(p, 0.020, ctx["seed"] + 5, 3)
    grain = fbm(p, 0.0018, ctx["seed"] + 7, 2)
    crease_field = fbm(p, 0.012, ctx["seed"] + 11, 2, (3.0, 3.0, 0.6))
    crease = 1.0 - smooth(0.0, 0.05, np.abs(crease_field - 0.5))
    color = base[None, None, :] * ((0.82 + 0.30 * mottle) * (0.96 + 0.06 * grain) * (1.0 - 0.18 * crease))[..., None]
    height = 0.00006 * grain - 0.00018 * crease
    rough = 0.62 + 0.10 * grain - 0.12 * mottle + 0.06 * crease
    stitch = np.zeros_like(u)
    if ctx["kind"] == "loft":
        perimeter = ctx["perimeter"]
        start = (ctx["width"] - perimeter) * 0.5
        for line in params.get("stitch_u", (0.012, -0.012)):
            position = start + (line % perimeter if line >= 0 else perimeter + line)
            across = np.abs(u - position)
            dash = 0.5 + 0.5 * np.cos(TWO_PI * v / 0.0042)
            stitch = np.maximum(stitch, (1.0 - smooth(0.0005, 0.0010, across)) * smooth(0.1, 0.5, dash))
    thread = rgb(ctx["appearance"], params.get("thread_key", "fiber")) * 0.85
    color = color * (1.0 - stitch[..., None]) + thread[None, None, :] * stitch[..., None]
    height = height + 0.00030 * stitch
    if ctx["kind"] == "loft":
        length = ctx["height"]
        edge = np.exp(-np.minimum(v, length - v) / 0.0012)
        color = color * (1.0 - 0.30 * edge[..., None])
        height = height + 0.00010 * edge
    wear = _edge_wear(ctx, 0.0020)
    color = color * (1.0 - 0.15 * wear[..., None])
    rough = rough - 0.10 * wear
    return color, height, np.clip(rough, 0.35, 0.9), np.zeros_like(v)


def rawhide(ctx):
    """A thong wound in a spiral: raised rounded turns with dark gaps."""
    p, u, v, params = ctx["p"], ctx["u"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "rawhide"))
    pitch = params.get("pitch_mm", 7.0) * 1e-3
    turn = ctx.get("theta", u / max(ctx["width"], 1e-6) * TWO_PI) / TWO_PI
    phase = (v / pitch + turn) % 1.0
    profile = np.sin(np.pi * np.clip(phase / 0.94, 0.0, 1.0)) ** 0.6
    gap = 1.0 - smooth(0.0, 0.35, profile)
    mottle = fbm(p, 0.012, ctx["seed"] + 13, 3)
    veins = fbm(p, 0.004, ctx["seed"] + 19, 2, (1.0, 1.0, 0.3))
    grime = smooth(0.35, 0.75, fbm(p, 0.020, ctx["seed"] + 21, 2))
    shade = (0.78 + 0.30 * mottle) * (0.95 + 0.08 * veins) * (1.0 - 0.45 * gap) * (1.0 - 0.22 * grime)
    color = base[None, None, :] * shade[..., None]
    height = 0.0005 * profile
    rough = 0.50 + 0.15 * gap + 0.08 * veins
    return color, height, np.clip(rough, 0.35, 0.9), np.zeros_like(v)


def sinew(ctx):
    """Tight sinew or fibre lashing: fine turns almost square to the axis, a glue sheen."""
    p, u, v, params = ctx["p"], ctx["u"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "fiber"))
    pitch = params.get("pitch_mm", 1.6) * 1e-3
    turn = ctx.get("theta", u / max(ctx["width"], 1e-6) * TWO_PI) / TWO_PI
    phase = (v / pitch + turn) % 1.0
    profile = 0.5 - 0.5 * np.cos(TWO_PI * phase)
    glue = fbm(p, 0.010, ctx["seed"] + 29, 2)
    color = base[None, None, :] * ((0.78 + 0.26 * profile) * (0.92 + 0.12 * glue))[..., None]
    height = 0.00022 * profile
    rough = 0.72 - 0.18 * smooth(0.55, 0.8, glue)
    return color, height, np.clip(rough, 0.35, 0.9), np.zeros_like(v)


def fiber(ctx):
    """Twisted bowstring: three strands spiralling at ~30 degrees."""
    p, u, v, params = ctx["p"], ctx["u"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "fiber"))
    turn = ctx.get("theta", u / max(ctx["width"], 1e-6) * TWO_PI) / TWO_PI
    pitch = params.get("pitch_mm", 9.0) * 1e-3
    phase = (v / pitch * 3.0 + turn * 3.0) % 1.0
    profile = np.sin(np.pi * phase)
    tone = fbm(p, 0.03, ctx["seed"] + 31, 2, (1.0, 1.0, 4.0))
    color = base[None, None, :] * ((0.70 + 0.34 * profile) * (0.92 + 0.12 * tone))[..., None]
    height = 0.00015 * profile
    rough = 0.70 + 0.10 * (1.0 - profile)
    return color, height, np.clip(rough, 0.4, 0.9), np.zeros_like(v)


def iron(ctx):
    """Browned forged iron: dark oxide coat, filing marks along v, pitting, bright worn edges."""
    p, v, params = ctx["p"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "metal"))
    coat = np.array([0.060, 0.052, 0.044]) * params.get("coat", 1.0)
    bare = np.clip(base * 1.35, 0.0, 0.75)
    hammer = fbm(p, 0.008, ctx["seed"] + 37, 3)
    files = fbm(p, 0.0025, ctx["seed"] + 41, 2, (1.0, 1.0, 12.0))
    pits = smooth(0.70, 0.86, fbm(p, 0.0020, ctx["seed"] + 43, 2))
    rust_field = fbm(p, 0.018, ctx["seed"] + 47, 3)
    rust = smooth(0.66, 0.80, rust_field) * params.get("rust", 1.0)
    wear = np.maximum(_edge_wear(ctx, 0.0016), smooth(0.66, 0.9, hammer) * 0.35)
    if params.get("bright"):
        wear = np.maximum(wear, 0.55 + 0.25 * hammer)
    color = coat[None, None, :] * (1.0 - wear[..., None]) + bare[None, None, :] * wear[..., None]
    color = color * (0.88 + 0.20 * hammer[..., None]) * (0.97 + 0.06 * files[..., None])
    rust_color = np.array([0.16, 0.065, 0.025])
    color = color * (1.0 - rust[..., None]) + rust_color[None, None, :] * rust[..., None]
    color = color * (1.0 - 0.35 * pits[..., None])
    metal = (0.55 + 0.45 * wear) * (1.0 - rust)
    rough = 0.46 - 0.18 * wear + 0.08 * files + 0.30 * rust + 0.10 * pits
    height = 0.00003 * files - 0.00006 * pits + 0.00004 * hammer
    if params.get("browned"):
        # A browned barrel: warm dark oxide that reads brown-black, satin rather than mirror.
        color = color * np.array([0.95, 0.80, 0.62])[None, None, :] * 0.8
        metal = metal * 0.7
        rough = rough + 0.10
    if params.get("bore"):
        color = color * 0.45
        rough = rough + 0.15
    return color, height, np.clip(rough, 0.18, 0.9), np.clip(metal, 0.0, 1.0)


def brass(ctx):
    """Cast brass: warm tarnish in the field, polished high spots and edges, verdigris in seams."""
    p, v, params = ctx["p"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "brass"))
    tarnish = fbm(p, 0.012, ctx["seed"] + 53, 3)
    fine = fbm(p, 0.002, ctx["seed"] + 59, 2)
    wear = _edge_wear(ctx, 0.0018)
    dull = smooth(0.35, 0.75, tarnish) * (1.0 - wear)
    color = base[None, None, :] * ((1.0 - 0.45 * dull) * (0.96 + 0.06 * fine))[..., None]
    brown = np.array([0.20, 0.13, 0.05])
    color = color * (1.0 - 0.25 * dull[..., None]) + brown[None, None, :] * 0.25 * dull[..., None]
    verdigris = smooth(0.80, 0.92, fbm(p, 0.006, ctx["seed"] + 61, 2)) * (1.0 - wear) * 0.6
    color = color * (1.0 - verdigris[..., None]) + np.array([0.06, 0.12, 0.08])[None, None, :] * verdigris[..., None]
    rough = 0.30 + 0.22 * dull - 0.10 * wear + 0.30 * verdigris
    metal = 1.0 - 0.8 * verdigris
    height = 0.00002 * fine
    return color, height, np.clip(rough, 0.18, 0.85), np.clip(metal, 0.0, 1.0)


def bone(ctx):
    """Matte bone or ivory: fibrous striations along v, age staining, tiny pits."""
    p, v, params = ctx["p"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "bone"))
    stain = fbm(p, 0.020, ctx["seed"] + 67, 3)
    fibres = fbm(p, 0.0020, ctx["seed"] + 71, 2, (1.0, 1.0, 10.0))
    pits = smooth(0.74, 0.88, fbm(p, 0.0016, ctx["seed"] + 73, 2))
    yellow = np.array([0.95, 0.80, 0.55])
    tint = 1.0 - 0.35 * smooth(0.4, 0.8, stain)
    color = base[None, None, :] * (tint[..., None] * (1.0 - (1.0 - yellow[None, None, :]) * (1.0 - tint[..., None])))
    color = color * (0.92 + 0.10 * fibres[..., None]) * (1.0 - 0.22 * pits[..., None])
    carve = _carving(ctx)
    height = 0.00005 * fibres - 0.00005 * pits
    rough = 0.60 + 0.08 * fibres - 0.10 * stain
    if carve is not None:
        groove, dirt = carve
        color = color * (1.0 - 0.40 * groove[..., None])
        height = height - 0.0005 * groove
        rough = rough + 0.1 * groove
    wear = _edge_wear(ctx, 0.0020)
    color = color * (1.0 + 0.08 * wear[..., None])
    rough = rough - 0.12 * wear
    return color, height, np.clip(rough, 0.35, 0.85), np.zeros_like(v)


def horn(ctx):
    """Polished horn: dark core with amber streaks along v."""
    p, v, params = ctx["p"], ctx["v"], ctx["params"]
    dark = rgb(ctx["appearance"], params.get("color_key", "horn"))
    amber = np.array([0.30, 0.17, 0.06])
    streak = fbm(p, 0.006, ctx["seed"] + 79, 3, (1.0, 1.0, 8.0))
    mix = smooth(0.45, 0.85, streak)
    color = dark[None, None, :] * (1.0 - mix[..., None]) + amber[None, None, :] * mix[..., None]
    rough = 0.36 + 0.08 * (1.0 - mix)
    return color, 0.00002 * streak, np.clip(rough, 0.25, 0.7), np.zeros_like(v)


def stone(ctx):
    """Knapped flint or chert: conchoidal ripples, glassy, a little chalky cortex."""
    p, v, params = ctx["p"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "stone"))
    cells = fbm(p, 0.004, ctx["seed"] + 83, 2)
    ripple = 0.5 + 0.5 * np.sin(cells * 60.0)
    cortex = smooth(0.70, 0.82, fbm(p, 0.010, ctx["seed"] + 89, 2))
    color = base[None, None, :] * (0.80 + 0.30 * ripple[..., None])
    color = color * (1.0 - cortex[..., None]) + np.array([0.55, 0.50, 0.42])[None, None, :] * cortex[..., None]
    height = 0.00012 * ripple
    rough = 0.28 + 0.10 * ripple + 0.45 * cortex
    return color, height, np.clip(rough, 0.2, 0.9), np.zeros_like(v)


def feather(ctx):
    """Vane: barbs angled back from the rachis, dark bars, a darker tip and a few splits."""
    p, u, v, params = ctx["p"], ctx["u"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "feather"))
    dark = base * params.get("bar_dark", 0.22)
    if ctx["kind"] != "plane":
        return (np.broadcast_to(base * 0.8, (*v.shape, 3)).copy(), np.zeros_like(v), np.full_like(v, 0.7),
                np.zeros_like(v))
    across = u
    barb_phase = (v + across * 1.4) / 0.0016
    barbs = 0.5 + 0.5 * np.cos(TWO_PI * barb_phase)
    bars = smooth(0.45, 0.62, 0.5 + 0.5 * np.sin(TWO_PI * (v + across * 0.6) / params.get("bar_mm", 11.0) / 1e-3))
    split = 1.0 - smooth(0.0, 0.0012, np.abs(((v + across * 1.4) % 0.019) - 0.0095))
    split = split * smooth(0.6, 0.8, fbm(p, 0.01, ctx["seed"] + 97, 2))
    mix = np.clip(bars * params.get("barred", 1.0), 0.0, 1.0)
    color = base[None, None, :] * (1.0 - mix[..., None]) + dark[None, None, :] * mix[..., None]
    color = color * (0.86 + 0.18 * barbs[..., None]) * (1.0 - 0.45 * split[..., None])
    rachis = 1.0 - smooth(0.0007, 0.0014, across)
    color = color * (1.0 - rachis[..., None]) + np.array([0.75, 0.70, 0.58])[None, None, :] * rachis[..., None]
    height = 0.00008 * barbs + 0.0002 * rachis
    rough = 0.72 - 0.08 * barbs
    return color, height, np.clip(rough, 0.4, 0.9), np.zeros_like(v)


def cane(ctx):
    """River cane shaft: glossy straw with fine fibres along v and darker swollen nodes."""
    p, v, params = ctx["p"], ctx["v"], ctx["params"]
    base = rgb(ctx["appearance"], params.get("color_key", "shaft"))
    fibres = fbm(p, 0.0015, ctx["seed"] + 101, 2, (1.0, 1.0, 16.0))
    blotch = fbm(p, 0.03, ctx["seed"] + 103, 2, (1.0, 1.0, 3.0))
    node = np.zeros_like(v)
    for position in params.get("nodes", ()):
        node = np.maximum(node, np.exp(-np.abs(v - position) / 0.0025))
    color = base[None, None, :] * ((0.88 + 0.12 * fibres) * (0.90 + 0.16 * blotch) * (1.0 - 0.38 * node))[..., None]
    rough = 0.34 + 0.10 * fibres + 0.12 * node
    return color, 0.00003 * fibres + 0.0002 * node, np.clip(rough, 0.2, 0.8), np.zeros_like(v)


PAINTERS = {
    "cane": cane,
    "wood": wood,
    "leather": leather,
    "rawhide": rawhide,
    "sinew": sinew,
    "fiber": fiber,
    "iron": iron,
    "brass": brass,
    "bone": bone,
    "horn": horn,
    "stone": stone,
    "feather": feather,
}
