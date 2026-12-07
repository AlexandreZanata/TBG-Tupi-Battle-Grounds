"""Bake one PBR atlas per biome gateway: local stone and growth beside the shared ancestral metals and glyphs.

The eight 512 x 256 tiles keep the layout of the original gateway atlas. Bronze,
verdigris, quartz, the plaque timber and the incised glyph relief are baked from
the original gateway seed, so every passage shares one civilisation's metalwork
and script; only the stone, the growth and the moss/lichen tiles are regional.
"""

import tempfile
from pathlib import Path

import numpy as np

from generators.ancestral_gateway import surfaces

TILES = ("stone", "growth", "plank", "bronze", "verdigris", "moss", "quartz", "glyph")
MAPS = ("basecolor", "normal", "orm")
# The original gateway bake: identical bronze, verdigris, quartz, plank and glyph relief.
SHARED_SEED = 14052
SHARED = {"plank": 2, "bronze": 3, "verdigris": 4, "quartz": 6, "glyph": 7}
# Mean colour of the original glyph stone; each biome re-tints it to its own rock.
GLYPH_BASE = np.array([65.0, 64.0, 56.0])
GLYPH_TINT = {
    "forest": (88, 92, 80),
    "basin": (50, 53, 56),
    "highlands": (170, 140, 98),
}
# Atlas edge per LOD; the near atlas matches the original gateway's texel density.
ATLAS_PX = (1024, 512, 256, 128)


def _grid(seed, index):
    h, w = 512, 1024
    y, x = np.mgrid[:h, :w].astype(np.float32)
    x /= w
    y /= h
    rng = np.random.default_rng(seed + 97 * index)

    def noise(fx, fy):
        grid = rng.uniform(-1, 1, size=(fy, fx)).astype(np.float32)
        px, py = x * fx, y * fy
        ix, iy = px.astype(int), py.astype(int)
        tx, ty = px - ix, py - iy
        tx, ty = tx * tx * (3 - 2 * tx), ty * ty * (3 - 2 * ty)
        a = grid[iy % fy, ix % fx] * (1 - tx) + grid[iy % fy, (ix + 1) % fx] * tx
        b = grid[(iy + 1) % fy, ix % fx] * (1 - tx) + grid[(iy + 1) % fy, (ix + 1) % fx] * tx
        return a * (1 - ty) + b * ty

    return x, y, noise


def _mix(color, target, weight):
    weight = np.clip(weight, 0, 1)[:, :, None]
    return color * (1 - weight) + np.array(target, dtype=np.float32) * weight


def _forest(kind, x, y, noise):
    broad, mid, grain, pits = noise(5, 4), noise(24, 14), noise(110, 70), noise(240, 150)
    if kind == "stone":
        # Weathered granite: feldspar speckle, rain streaks and moss filling the hollows.
        color = np.array([94.0, 97, 87]) * (1 + 0.12 * broad + 0.07 * mid)[:, :, None]
        speckle = np.clip((pits - 0.55) * 3, 0, 1) - np.clip((-pits - 0.6) * 3, 0, 1)
        color += speckle[:, :, None] * np.array([34, 33, 28])
        streak = np.clip(noise(46, 3) * 1.6 - 0.25, 0, 1) * (0.4 + 0.6 * y)
        color = _mix(color, (54, 58, 52), streak * 0.7)
        crack = np.exp(-60 * np.abs(mid + 0.25 * broad - 0.1))
        moss = np.clip((broad + 0.5 * mid - 0.15) * 1.8 + 0.4 * (y - 0.5), 0, 1) * (0.55 + 0.45 * grain)
        color = _mix(color, (58, 84, 34), moss * 0.85)
        color = _mix(color, (40, 38, 32), crack * 0.6)
        height = 0.8 * broad + 0.5 * mid + 0.22 * grain + 0.12 * pits - 0.8 * crack + 0.3 * moss
        rough = 0.86 + 0.06 * moss - 0.12 * streak
        return color, height, rough
    if kind == "growth":
        # Living root bark, grain along U: corded ridges, deep fissures and moss saddles.
        warp = 0.3 * broad + 0.12 * mid + 0.05 * grain
        ridge = np.sin((y * 21 + warp * 5 + noise(7, 3) * 1.6) * np.pi)
        fissure = np.exp(-5 * (ridge + 1)) * np.clip(0.7 + noise(30, 6), 0, 1)
        cord = noise(6, 120) * 0.6 + noise(14, 60) * 0.4
        color = np.array([92.0, 72, 52]) * (1 + 0.14 * broad + 0.12 * cord)[:, :, None]
        color = _mix(color, (124, 108, 86), np.clip(ridge, 0, 1) * 0.35)
        color = _mix(color, (34, 25, 18), fissure)
        moss = np.clip((broad + 0.6 * mid - 0.35) * 2.2, 0, 1) * np.clip(1.1 - fissure, 0, 1)
        color = _mix(color, (64, 90, 36), moss * 0.8)
        lichen = np.clip((pits + 0.4 * grain - 0.62) * 4, 0, 1)
        color = _mix(color, (150, 152, 128), lichen * 0.5)
        height = 0.55 * ridge + 0.4 * cord - 1.1 * fissure + 0.4 * broad + 0.12 * grain + 0.2 * moss
        rough = 0.9 - 0.05 * ridge
        return color, height, rough
    # Moss: clumped cushions with yellow-green tips over dark loam.
    clumps = np.abs(noise(30, 18)) + 0.6 * np.abs(noise(70, 44))
    tips = np.clip(grain + 0.6 * pits, 0, 1)
    color = np.array([46.0, 70, 28]) * (1 + 0.25 * broad)[:, :, None]
    color = _mix(color, (98, 122, 44), tips * 0.75)
    color = _mix(color, (30, 34, 20), np.clip(0.35 - clumps, 0, 1) * 1.5)
    height = 0.9 * clumps + 0.3 * tips + 0.3 * broad
    return color, height, 0.95 - 0.03 * tips


def _basin(kind, x, y, noise):
    broad, mid, grain, pits = noise(5, 4), noise(26, 15), noise(120, 80), noise(250, 160)
    if kind == "stone":
        # Columnar basalt: vesicles, cooling striae and glistening wet runs.
        color = np.array([60.0, 63, 69]) * (1 + 0.16 * broad + 0.07 * mid)[:, :, None]
        striae = np.sin((x * 9 + 0.6 * broad) * np.pi * 2) * 0.5 + noise(60, 4) * 0.5
        vesicle = np.clip((-pits - 0.5) * 4, 0, 1)
        wet = np.clip(noise(38, 3) * 1.8 - 0.1, 0, 1) * (0.3 + 0.7 * y)
        color += striae[:, :, None] * np.array([6, 6, 7])
        color = _mix(color, (24, 26, 28), vesicle * 0.8 + wet * 0.45)
        salt = np.clip((noise(70, 5) - 0.55) * 4, 0, 1) * np.clip(0.6 - y, 0, 1)
        color = _mix(color, (150, 150, 140), salt * 0.45)
        height = 0.7 * broad + 0.3 * striae + 0.18 * grain - 0.7 * vesicle
        rough = 0.66 - 0.40 * wet + 0.14 * vesicle
        return color, height, rough
    if kind == "growth":
        # Flood-washed footing: algae skirt below a salt tide line, damp grey above.
        tide = 0.56 + 0.05 * broad + 0.02 * mid
        below = np.clip((y - tide) * 18, 0, 1)
        color = np.array([66.0, 68, 62]) * (1 + 0.12 * broad + 0.08 * grain)[:, :, None]
        algae = below * np.clip(0.55 + 0.6 * mid + 0.3 * grain, 0, 1)
        color = _mix(color, (52, 72, 30), algae * 0.85)
        color = _mix(color, (36, 40, 26), below * np.clip(y - 0.8, 0, 1) * 3)
        lines = np.exp(-((y - tide) / 0.012) ** 2) + 0.6 * np.exp(-((y - tide + 0.14) / 0.008) ** 2)
        color = _mix(color, (176, 172, 156), lines * (0.55 + 0.3 * grain))
        stain = np.clip(noise(40, 3) * 1.5, 0, 1) * (1 - below)
        color = _mix(color, (42, 44, 42), stain * 0.6)
        height = 0.6 * broad + 0.35 * mid + 0.15 * grain + 0.25 * algae + 0.2 * lines
        rough = 0.82 - 0.45 * below - 0.2 * stain
        return color, height, rough
    # Wet moss and filamentous algae, slick and dark.
    strands = noise(8, 90) * 0.6 + noise(20, 160) * 0.4
    color = np.array([50.0, 66, 30]) * (1 + 0.2 * broad + 0.2 * strands)[:, :, None]
    color = _mix(color, (92, 104, 40), np.clip(grain + 0.5 * pits - 0.2, 0, 1) * 0.5)
    height = 0.5 * strands + 0.4 * np.abs(mid) + 0.2 * broad
    return color, height, 0.48 + 0.12 * grain


def _highlands(kind, x, y, noise):
    broad, mid, grain, pits = noise(5, 4), noise(22, 13), noise(115, 75), noise(240, 150)
    if kind == "stone":
        # Pale ochre sandstone: wind-cut strata, sand grain and sparse lichen rosettes.
        level = y * 2.6 + 0.30 * broad + 0.06 * mid
        band = np.floor(level)
        frac = level - band
        palette = np.array([[204, 182, 140], [190, 156, 108], [214, 198, 160], [178, 136, 96], [198, 170, 126]],
                           dtype=np.float32)
        color = palette[(band.astype(int) * 3) % 5] * (1 + 0.08 * broad + 0.05 * grain)[:, :, None]
        groove = np.exp(-((frac - 0.04) / 0.035) ** 2)
        laminae = np.sin((level * 9 + 0.4 * mid) * np.pi * 2) * 0.5
        color = _mix(color, (112, 82, 54), groove * 0.55)
        scour = np.clip(noise(70, 6) * 1.6, 0, 1)
        lichen = np.clip((pits + 0.5 * mid - 0.7) * 3, 0, 1)
        color = _mix(color, (146, 150, 120), lichen * 0.6)
        color = _mix(color, (188, 118, 48), np.clip((grain - 0.7) * 4, 0, 1) * lichen)
        color += laminae[:, :, None] * np.array([7, 6, 4])
        height = 0.6 * broad + 0.25 * mid + 0.2 * grain + 0.12 * pits - 0.9 * groove + 0.25 * scour + 0.15 * laminae
        rough = 0.9 + 0.04 * grain
        return color, height, rough
    if kind == "growth":
        # Fossil bone in matrix: ivory to umber, porous cancellous texture and mineral cracks.
        trabecula = np.abs(noise(90, 60)) + 0.5 * np.abs(noise(180, 110))
        crack = np.exp(-160 * np.abs(noise(16, 6) + 0.15 * mid)) * 0.7
        color = np.array([188.0, 164, 124]) * (1 + 0.1 * broad)[:, :, None]
        color = _mix(color, (124, 92, 60), np.clip(0.45 - trabecula, 0, 1) * 1.3)
        color = _mix(color, (98, 70, 46), np.clip(broad + 0.4 * mid - 0.3, 0, 1) * 0.7)
        color = _mix(color, (64, 46, 32), crack * 0.8)
        fibre = noise(6, 140) * 0.3
        height = 0.5 * broad + 0.35 * trabecula + fibre - 0.6 * crack
        rough = 0.72 + 0.1 * trabecula
        return color, height, rough
    # Crustose lichen: grey-green crust with orange rosettes.
    rosette = np.clip((noise(40, 25) + 0.5 * grain - 0.35) * 3, 0, 1)
    crust = np.abs(noise(60, 40)) + 0.5 * pits
    color = np.array([126.0, 134, 104]) * (1 + 0.12 * broad + 0.1 * grain)[:, :, None]
    color = _mix(color, (192, 124, 46), rosette * 0.8)
    height = 0.6 * crust + 0.3 * rosette + 0.2 * broad
    return color, height, 0.94 - 0.02 * rosette


BIOMES = {"forest": _forest, "basin": _basin, "highlands": _highlands}


def _resolve(a, h, w):
    return np.rint(np.clip(a.reshape(h // 2, 2, w // 2, 2, 3).mean((1, 3)), 0, 255)).astype("uint8")


def regional_tile(biome, kind, seed):
    x, y, noise = _grid(seed, TILES.index(kind))
    color, height, rough = BIOMES[biome](kind, x, y, noise)
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * 2.8
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * 2.8
    normal = np.stack((-dx, dy, np.ones_like(dx)), axis=2)
    normal /= np.linalg.norm(normal, axis=2)[:, :, None]
    cavity = height - (np.roll(height, 6, 0) + np.roll(height, -6, 0) + np.roll(height, 6, 1) + np.roll(height, -6, 1)) / 4
    orm = np.stack((np.clip(0.97 + np.minimum(cavity, 0) * 0.5, 0.55, 1),
                    np.clip(rough, 0.12, 0.99), np.zeros_like(height)), axis=2)
    h, w = height.shape
    return _resolve(color, h, w), _resolve((normal + 0.99999) * 127.5, h, w), _resolve(orm * 255, h, w)


def shared_tile(kind, biome):
    color, normal, orm = surfaces.tile(SHARED[kind], SHARED_SEED)
    if kind == "glyph":
        tint = np.array(GLYPH_TINT[biome], dtype=np.float32) / GLYPH_BASE
        color = np.rint(np.clip(color * tint, 0, 255)).astype("uint8")
    return color, normal, orm


def bake(biome, seed):
    """Return the near atlases as uint8 arrays keyed by map role."""
    atlases = {name: np.empty((1024, 1024, 3), dtype="uint8") for name in MAPS}
    for i, kind in enumerate(TILES):
        row, col = divmod(i, 2)
        pieces = shared_tile(kind, biome) if kind in SHARED else regional_tile(biome, kind, seed)
        for name, piece in zip(MAPS, pieces):
            atlases[name][row * 256:(row + 1) * 256, col * 512:(col + 1) * 512] = piece
    return atlases


def reduce(atlas, name, edge):
    factor = atlas.shape[0] // edge
    if factor == 1:
        return atlas
    small = atlas.reshape(edge, factor, edge, factor, 3).astype(np.float32).mean((1, 3))
    if name == "normal":
        vectors = small / 127.5 - 1
        vectors /= np.linalg.norm(vectors, axis=2, keepdims=True).clip(0.001)
        small = (vectors + 1) * 127.5
    return np.rint(np.clip(small, 0, 255)).astype("uint8")


def write(biome, seed, lod):
    """Write the LOD's three PNGs to a private temporary folder and return their paths by role."""
    folder = Path(tempfile.mkdtemp(prefix=f"tbg-gateway-{biome}-"))
    paths = {}
    for name, atlas in bake(biome, seed).items():
        path = folder / f"gateway_{biome}_{name}.png"
        surfaces.png(path, reduce(atlas, name, ATLAS_PX[lod]))
        paths[name] = path
    return paths
