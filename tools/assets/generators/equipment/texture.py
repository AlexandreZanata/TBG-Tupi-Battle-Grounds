"""American Old West frontier saddle 1024 px PBR atlas, synthesized with NumPy (AF07, ART-009).

One 1024 px atlas holds five material zones (`saddle.REGIONS`):
- `blanket`: rugged diamond-quilted frontier wool/canvas ranch pad with heavy stitched
  oiled-leather flank wear guards and understated twin ranch edge stripes (NO indigenous motifs).
- `seat`: rich oiled chestnut Western saddle leather with stamped basketweave border tooling,
  organic pebble grain, edge burnishing, rider seat patina, and double waxed-thread stitching.
- `strap`: distressed dark latigo harness leather with creased borders, punched buckle holes,
  and heavy linen stitching.
- `stirrup`: steamed hickory/oak bent-wood grain with rawhide lacing.
- `metal`: hand-forged antiqued frontier brass & blackened-iron hardware (`Metallic = 0.88`).

Outputs sRGB Color (1024 px), tangent-space Normal (1024 px), and packed ORM (512 px)
with genuine AO crevices, roughness variation, and metallic channel.
"""

import numpy as np

from generators.sculpt.bake import linear

from .saddle import REGIONS

SIZE = 1024
NORMAL_STRENGTH = 2.6


def _rgb(appearance, key):
    return np.array([linear(appearance[f"{key}_{channel}"]) for channel in ("r", "g", "b")], dtype=np.float64)


def _noise(rng, size, scale):
    """Smooth value noise in [0, 1] at roughly `scale` pixels per cell."""
    cells = max(2, int(size // max(scale, 1)))
    grid = rng.random((cells + 1, cells + 1))
    t = np.linspace(0.0, cells, size, endpoint=False)
    i = t.astype(int)
    f = t - i
    f = f * f * (3.0 - 2.0 * f)
    rows = grid[i][:, i] * (1.0 - f)[None, :] + grid[i][:, i + 1] * f[None, :]
    rows_next = grid[i + 1][:, i] * (1.0 - f)[None, :] + grid[i + 1][:, i + 1] * f[None, :]
    return rows * (1.0 - f)[:, None] + rows_next * f[:, None]


def _fbm(rng, h, w, scales=(48, 16, 6)):
    """Multi-octave organic fractal noise cropped to `(h, w)`."""
    n = max(h, w)
    out = np.zeros((h, w), dtype=np.float64)
    amp = 0.55
    total = 0.0
    for sc in scales:
        out += amp * _noise(rng, n, sc)[:h, :w]
        total += amp
        amp *= 0.5
    return out / total


def _region_slices(name):
    u0, v0, u1, v1 = REGIONS[name]
    return slice(int(round(v0 * SIZE)), int(round(v1 * SIZE))), slice(int(round(u0 * SIZE)), int(round(u1 * SIZE)))


def _blanket(appearance, rng, color, height, rough, ao, metal):
    """Weathered American frontier quilted wool ranch saddle pad + stitched oiled-leather wear guards.

    Zero indigenous diamond/zigzag motifs: muted dusty earth/charcoal ranch wool, tactile diamond
    quilting channels, simple classic 1880s twin-stripe edge trim, and heavy dark wear leathers.
    """
    rows, cols = _region_slices("blanket")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]

    # Ground every saddle recipe in rugged, dusty frontier wool tones (softly tinted by recipe).
    raw_blanket = _rgb(appearance, "blanket")
    raw_leather = _rgb(appearance, "leather")
    raw_strap = _rgb(appearance, "strap")
    raw_pat = _rgb(appearance, "pattern")

    # Warm weathered ranch canvas/felt base (dusty saddle-oatmeal / weathered charcoal wool)
    frontier_wool = np.array([0.165, 0.132, 0.095]) * 0.65 + raw_blanket * 0.22
    stripe_dark = np.array([0.042, 0.036, 0.032])
    # Understated faded Western rust/umber ranch stripe (never neon or tribal)
    stripe_accent = np.array([0.115, 0.068, 0.042]) * 0.65 + raw_pat * 0.18
    wear_leather = raw_strap * 0.72 + np.array([0.045, 0.025, 0.014]) * 0.35
    stitch_cream = np.array([0.42, 0.36, 0.26])

    out = np.broadcast_to(frontier_wool, (h, w, 3)).copy()
    hem = np.minimum(u, w - 1 - u).astype(np.float64)

    # Heavy twill/felt wool weave + organic ranch dust/sweat mottling
    twill = (np.sin((u + v * 0.5) * (2.0 * np.pi / 4.0)) * 0.5 + 0.5) * 0.55 + (
        np.sin((u - v * 0.5) * (2.0 * np.pi / 3.0)) * 0.5 + 0.5
    ) * 0.45
    wear_mottle = _fbm(rng, h, w, (96, 32, 10))
    out *= (0.86 + 0.24 * wear_mottle)[..., None] * (0.93 + 0.10 * twill)[..., None]

    # Tactile quilted padding channels across the ranch wool pad (soft puffy squares + recessed seam)
    q_u = np.abs(((u + v) % 44) - 22.0) / 22.0
    q_v = np.abs(((u - v) % 44) - 22.0) / 22.0
    quilt_edge = np.minimum(q_u, q_v)
    quilt_puff = np.clip(quilt_edge * 2.4, 0.0, 1.0) ** 0.55
    quilt_seam = quilt_edge < 0.055
    quilt_stitch = (quilt_edge < 0.038) & (((u + v) // 5) % 2 == 0)

    # Classic 1880s US Cavalry / Montana ranch twin edge border stripes parallel to the hem
    outer_trim = (hem >= 18) & (hem < 32)
    inner_trim = (hem >= 40) & (hem < 48)
    pin_stripe = ((hem >= 14) & (hem < 18)) | ((hem >= 32) & (hem < 36))
    out[outer_trim] = stripe_dark * (0.88 + 0.22 * wear_mottle[outer_trim, None])
    out[inner_trim] = stripe_accent * (0.88 + 0.22 * wear_mottle[inner_trim, None])
    out[pin_stripe] = frontier_wool * 0.72

    # Heavy dark oiled wear-leather guard along the lower flanks (where Western fenders rub)
    wear_zone = (hem < 14) | ((hem < 96) & (v > int(h * 0.18)) & (v < int(h * 0.82)))
    # Smoothly curved front/back edges on the leather wear-guard panel
    dv = np.abs(v - h * 0.5) / (h * 0.34)
    wear_arch = (hem < 110.0 * np.sqrt(np.clip(1.0 - dv * dv, 0.0, 1.0))) & (dv < 1.0)
    leather_mask = (hem < 14) | wear_arch

    grain = _fbm(rng, h, w, (20, 7, 3))
    wl_col = wear_leather[None, None, :] * (0.82 + 0.28 * wear_mottle[..., None]) * (0.94 + 0.12 * grain[..., None])
    out = np.where(leather_mask[..., None], wl_col, out)

    # Recessed quilt seams & waxed-thread stitching on wool pad
    out[quilt_seam & (~leather_mask)] *= 0.74
    out[quilt_stitch & (~leather_mask)] = stitch_cream * 0.55

    # Double heavy waxed saddle-stitching around the leather wear-guard perimeter
    edge_dist = np.abs(hem - 110.0 * np.sqrt(np.clip(1.0 - np.minimum(dv, 0.999) ** 2, 0.0, 1.0)))
    wl_stitch = leather_mask & (edge_dist > 3.5) & (edge_dist < 7.5) & ((v // 6) % 2 == 0)
    hem_stitch = (hem >= 7) & (hem <= 10) & ((v // 6) % 2 == 0)
    out[wl_stitch | hem_stitch] = stitch_cream * 0.82

    # Height, AO, Roughness, Metallic
    h_wool = 0.26 * quilt_puff + 0.10 * twill - 0.18 * quilt_seam
    h_leath = 0.42 + 0.16 * grain - 0.24 * (wl_stitch | hem_stitch)
    height[rows, cols] = np.where(leather_mask, h_leath, h_wool)
    ao[rows, cols] = np.where(
        leather_mask,
        np.where(wl_stitch | hem_stitch, 0.72, 0.94),
        np.where(quilt_seam, 0.68, 0.88 + 0.10 * quilt_puff),
    )
    rough[rows, cols] = np.where(leather_mask, 0.50 - 0.08 * wear_mottle, 0.88 + 0.06 * twill)
    metal[rows, cols] = 0.0
    color[rows, cols] = np.clip(out, 0.0, 1.0)


def _western_leather(appearance, rng, color, height, rough, ao, metal, name, key, stitch_lines, tooling=False):
    """Rich hand-tooled oiled American Western saddle leather (seat, skirts, fenders, horn, straps)."""
    rows, cols = _region_slices(name)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]

    base_tone = _rgb(appearance, key)
    # Warm oil-tanned saddle-mahogany / rich chestnut bias so leather looks thick & authentic
    rich_saddle = np.array([0.145, 0.062, 0.024]) if key == "leather" else np.array([0.072, 0.032, 0.014])
    tone = base_tone * 0.48 + rich_saddle * 0.52

    pebble = _fbm(rng, h, w, (14, 6, 3))
    mottle = _fbm(rng, h, w, (80, 32, 12))
    out = tone[None, None, :] * (0.78 + 0.36 * mottle[..., None]) * (0.93 + 0.14 * pebble[..., None])

    # Burnished dark oil-rubbed borders & lighter warm rider-worn patina in the center
    du = np.minimum(u, w - 1 - u) / float(w)
    dv = np.minimum(v, h - 1 - v) / float(h)
    edge = np.minimum(du, dv)
    burnish = np.clip(0.64 + edge * 3.8, 0.64, 1.04)
    center_wear = np.exp(-(((u / w - 0.5) / 0.30) ** 2 + ((v / h - 0.5) / 0.30) ** 2))
    out *= burnish[..., None] * (1.0 + 0.14 * center_wear[..., None])

    h_map = 0.24 * pebble + 0.08 * mottle
    ao_map = np.full((h, w), 0.96, dtype=np.float64)
    r_map = 0.54 - 0.11 * center_wear - 0.06 * mottle

    if tooling:
        # Classic Old West stamped basketweave border band (outer frame, clear of worn center pocket)
        in_border = (edge > 0.045) & (edge < 0.21)
        # Finer, authentic diagonal basketweave stamp cells
        s1 = (u + v) % 18
        s2 = (u - v) % 18
        cell_a = (s1 < 13) & (s2 < 7)
        cell_b = (((u + v + 9) % 18) < 13) & (((u - v + 9) % 18) < 7)
        weave_stamp = in_border & (cell_a | cell_b)
        stamp_groove = in_border & (~weave_stamp)
        # Double tooled framing channels around the basketweave band
        frame_groove = (np.abs(edge - 0.042) < 0.005) | (np.abs(edge - 0.215) < 0.005)
        out[stamp_groove] *= 0.78
        out[frame_groove] *= 0.64
        out[weave_stamp] *= 1.04
        h_map += 0.18 * weave_stamp - 0.24 * frame_groove - 0.12 * stamp_groove
        ao_map = np.where(frame_groove, 0.66, np.where(stamp_groove, 0.80, ao_map))
        r_map = np.where(stamp_groove | frame_groove, 0.66, r_map)
    else:
        # Harness strap: subtle edge creasing + punched cinch buckle holes down the center
        crease = (np.abs(u / w - 0.11) < 0.015) | (np.abs(u / w - 0.89) < 0.015)
        hole_dist = np.hypot(u - w * 0.5, ((v % 44) - 22.0))
        holes = hole_dist < 4.5
        out[crease] *= 0.70
        out[holes] *= 0.24
        h_map -= 0.20 * crease + 0.45 * holes
        ao_map = np.where(holes, 0.35, np.where(crease, 0.76, ao_map))

    # Heavy subtle cream waxed-linen saddle stitching along seams
    stitch_col = np.array([0.40, 0.33, 0.22])
    stitches = np.zeros((h, w), dtype=bool)
    for line in stitch_lines:
        col_px = int(line * (w - 1))
        stitches |= (np.abs(u - col_px) <= 1.2) & ((v // 6) % 2 == 0)
    if tooling:
        for line in (0.028, 0.972):
            row_px = int(line * (h - 1))
            stitches |= (np.abs(v - row_px) <= 1.2) & ((u // 6) % 2 == 0)

    out[stitches] = stitch_col
    h_map = np.where(stitches, h_map + 0.22, h_map)
    ao_map = np.where(stitches, 0.80, ao_map)

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = h_map
    ao[rows, cols] = ao_map
    rough[rows, cols] = np.clip(r_map, 0.32, 0.78)
    metal[rows, cols] = 0.0


def _stirrup_wood(appearance, rng, color, height, rough, ao, metal):
    """Steamed hickory/oak bent-wood Western stirrup arch with rawhide binding grain."""
    rows, cols = _region_slices("stirrup")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]

    wood_base = np.array([0.19, 0.115, 0.058])
    wood_dark = np.array([0.085, 0.048, 0.022])
    warp = _fbm(rng, h, w, (36, 12, 5))
    rings = 0.5 + 0.5 * np.sin((u * 0.22 + warp * 5.2) * 2.0)
    grain = _fbm(rng, h, w, (10, 4, 2))
    out = wood_dark[None, None, :] + (wood_base - wood_dark)[None, None, :] * (0.35 + 0.65 * rings[..., None])
    out *= (0.90 + 0.18 * grain[..., None])

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.24 * rings + 0.12 * grain
    ao[rows, cols] = 0.88 + 0.10 * rings
    rough[rows, cols] = 0.56 - 0.08 * rings
    metal[rows, cols] = 0.0


def _frontier_metal(rng, color, height, rough, ao, metal):
    """Hand-forged antiqued frontier brass & oil-blackened iron hardware (conchos, buckles, D-rings)."""
    rows, cols = _region_slices("metal")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]

    # Warm weathered antiqued brass / gunmetal bronze patina with subtle radial hammer texture
    brass = np.array([0.52, 0.37, 0.15])
    patina = np.array([0.14, 0.10, 0.055])
    hammer = _fbm(rng, h, w, (24, 9, 4))
    du = (u / float(w) - 0.5) * 2.0
    dv = (v / float(h) - 0.5) * 2.0
    rad = np.hypot(du, dv)
    # Engraved Western rosette ring detail in center of concho UVs
    rosette = np.abs(rad - 0.42) < 0.05
    tarnish = np.clip(0.32 + 0.55 * hammer + 0.18 * np.clip(rad, 0.0, 1.0), 0.0, 1.0)
    out = patina[None, None, :] * (1.0 - tarnish[..., None]) + brass[None, None, :] * tarnish[..., None]
    out[rosette] *= 0.58

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.30 * hammer - 0.35 * rosette
    ao[rows, cols] = np.where(rosette, 0.60, 0.90 + 0.08 * hammer)
    rough[rows, cols] = np.clip(0.28 + 0.16 * (1.0 - tarnish) + 0.12 * rosette, 0.22, 0.54)
    metal[rows, cols] = np.where(rosette, 0.65, 0.88)


def _normal(height):
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * NORMAL_STRENGTH
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * NORMAL_STRENGTH
    normal = np.stack((-dx, -dy, np.ones_like(height)), axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return normal * 0.5 + 0.5


def paint(appearance, seed):
    """Return `(color, normal, orm)` as RGBA float arrays (1024/1024/512 px), rows bottom-up."""
    rng = np.random.default_rng(seed)
    color = np.zeros((SIZE, SIZE, 3), dtype=np.float64)
    height = np.zeros((SIZE, SIZE), dtype=np.float64)
    rough = np.full((SIZE, SIZE), 0.55, dtype=np.float64)
    ao = np.ones((SIZE, SIZE), dtype=np.float64)
    metal = np.zeros((SIZE, SIZE), dtype=np.float64)

    _blanket(appearance, rng, color, height, rough, ao, metal)
    _western_leather(appearance, rng, color, height, rough, ao, metal, "seat", "leather", (0.028, 0.972), tooling=True)
    _western_leather(appearance, rng, color, height, rough, ao, metal, "strap", "strap", (0.08, 0.92), tooling=False)
    _stirrup_wood(appearance, rng, color, height, rough, ao, metal)
    _frontier_metal(rng, color, height, rough, ao, metal)

    def rgba(rgb):
        return np.concatenate((rgb, np.ones((*rgb.shape[:2], 1))), axis=-1)

    half = SIZE // 2
    orm = np.ones((half, half, 3), dtype=np.float64)
    orm[..., 0] = ao.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm[..., 1] = rough.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm[..., 2] = metal.reshape(half, 2, half, 2).mean(axis=(1, 3))
    return rgba(color), rgba(_normal(height)), rgba(orm)
