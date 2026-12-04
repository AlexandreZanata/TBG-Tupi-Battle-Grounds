"""Compact glTF atlas with the Cycles body bake and UV-authored facial pigments and material relief."""

import numpy as np
import bpy
from tempfile import TemporaryDirectory
from pathlib import Path
from generators.sculpt import bake
from . import complexion, face_paint
from .patches import TILES

# The atlas is two squares wide: the body bake on the left, the articulated patch tiles on the right.
ATLAS_SQUARES = 2


def pigment(tile, u, v, a, anatomy, style, seed, skin_ref=None):
    def rgb(k):
        return np.array([a[k + "_" + ch] for ch in "rgb"])

    def tint(base, mask, ink):
        return base * (1 - mask[..., None]) + np.asarray(ink) * mask[..., None]

    def bands(v, f, phase=0):
        return 0.5 + 0.5 * np.sin(v * f * 2 * np.pi + phase)

    rng = np.random.default_rng(seed)
    stipple = rng.uniform(-1, 1, u.shape)
    broad = np.sin(u * 35 + np.sin(v * 21)) * np.cos(v * 19 + u * 3)
    # Patches continue the baked body skin, so the wrists and the neck show no seam in tone.
    skin = rgb("skin") * np.array([1.08, 1.045, 1.035]) if skin_ref is None else np.asarray(skin_ref)
    if tile in ("face", "skin", "ear", "lips", "lid"):
        base = skin * (1 + (0.024 * broad + 0.020 * stipple)[..., None])
        relief = 0.17 * stipple + 0.18 * broad
        rough = 0.60 + 0.05 * broad
        if tile == "face":
            base, relief, rough = face_paint.paint(u, v, a, anatomy, seed, skin, base, relief, rough, stipple, broad)
        if tile == "lips":
            base = tint(base, np.full(u.shape, 0.72), rgb("lip") * np.array([1.08, 1.03, 1.12]))
            line = np.exp(-(((v - 0.5) / 0.09) ** 2))
            base = tint(base, 0.67 * line, skin * 0.25)
            relief = 0.22 * bands(u, 39) + 0.15 * stipple
            rough = 0.47 + 0.08 * broad
        if tile == "lid":
            upper = np.clip(np.sin(u * 2 * np.pi) * 1.7, 0, 1)
            edge = np.clip((v - 0.77) * 5, 0, 1)
            base = tint(base, edge * (0.13 + 0.49 * upper), skin * np.array([0.37, 0.24, 0.21]))
        if tile == "ear":
            # Ear cartilage and nail beds: a little pinker and lighter than the surrounding skin.
            base = tint(base, np.full(u.shape, 0.16), np.array([0.86, 0.60, 0.52]))
    elif tile in ("vermilion", "oral_cavity"):
        if tile == "vermilion":
            # Natural lip color varies through the upper lip and dampens toward the red border; female lips
            # are a little rosier, older lips paler with deeper vertical lines.
            female, age = anatomy.get("female", 0.0), anatomy.get("age", 0.35)
            rose = skin * np.array([1.00, 0.80 - 0.04 * female + 0.05 * age, 0.81 - 0.02 * female + 0.04 * age])
            base = rose * (0.93 + 0.07*v + 0.025*broad + 0.03*stipple)[..., None]
            relief = (0.16 + 0.12 * age)*bands(u + 0.015*broad, 26) + 0.04*stipple
            # Moist toward the inner lip, drier at the border.
            rough = 0.51 + 0.05*broad - 0.10*np.exp(-(((v - 0.5) / 0.22) ** 2)) + 0.06 * age
        else:
            base = skin * (0.26+0.035*broad)[...,None] * (0.89, 0.46, 0.44)
            relief, rough = 0*u, 0.70
    elif tile in ("hair", "brow"):
        flow = u + 0.031*np.sin(5*v + 12*u) + 0.012*np.sin(11*v + 26*u)
        fiber = 0.45*bands(flow, 29, 0.65*np.sin(6*v)) + 0.27*bands(flow+0.004*np.sin(v*8), 72)
        fiber += 0.18*bands(flow+0.009*np.sin(v*4+3*u), 9) + 0.10*stipple
        glints = np.clip((fiber-0.45)*1.9,0,1)
        warmth = np.array([0.115,0.072,0.045])
        # Soft fibre contrast: strong bands read as carved wood rather than hair.
        base = rgb("hair") * (0.78+0.80*fiber[...,None]) + 0.8 * warmth * glints[...,None]
        # Grey strands thread through the locks from about fifty (`age` 0.55).
        grey = np.clip((anatomy.get("age", 0.35) - 0.55) / 0.45, 0, 1)
        strands = np.clip((bands(flow + 0.21, 53, 2.1*np.sin(3*v)) - 0.35) * 2.2, 0, 1)
        base = tint(base, 0.82 * grey * strands, np.array([0.62, 0.60, 0.57]) * (0.85 + 0.3 * fiber[..., None]))
        # Along each lock a soft dark root and a lighter, rougher tip give the shell depth; at the very
        # hairline the hair thins and the skin shows through, so the shell has no hard rim.
        base = base * (0.88 + 0.12 * np.clip(v * 1.6, 0, 1))[..., None]
        if tile == "hair":
            base = tint(base, 0.35 * np.clip(1 - v / 0.06, 0, 1), skin * 0.80)
        rough = 0.69 - 0.16 * glints + 0.045*broad
        relief = fiber*1.2
    elif tile in ("eye", "iris"):
        x, y = 2 * u - 1, 2 * v - 1
        rad = np.hypot(x, y)
        if tile == "eye":
            # Sclera: warm white at the limbus (v 0.3), duller and pinker toward the hidden corners, with a
            # few fine vessels running from the corners toward the iris.
            back = np.clip((v - 0.30) / 0.45, 0, 1)
            corners = np.abs(np.cos(2 * np.pi * u)) ** 6
            base = np.array([0.80, 0.755, 0.70]) * (1 - 0.22 * back)[..., None]
            base = tint(base, 0.20 * corners * (0.3 + 0.7 * back), np.array([0.78, 0.52, 0.48]))
            vessels = np.clip(1 - np.abs(np.sin(2 * np.pi * (u * 9 + 0.35 * np.sin(v * 17 + u * 40))) * 9), 0, 1)
            base = tint(base, 0.25 * vessels * corners * back, np.array([0.66, 0.30, 0.27]))
            relief = 0.0 * u
            rough = 0.10 + 0.04 * back
        else:
            # Iris stroma: radial fibres and crypts over the recipe color, a lighter collarette around the
            # pupil and a dark limbal ring. A small soft catchlight keeps the eye alive under a flat sky.
            angle = np.arctan2(y, x)
            fibres = 0.5 + 0.5 * np.sin(angle * 61 + 2.4 * np.sin(rad * 13 + angle * 3))
            fibres = 0.55 * fibres + 0.45 * (0.5 + 0.5 * np.sin(angle * 23 + np.cos(rad * 17)))
            crypts = np.clip((np.sin(angle * 11 + 5 * rad) * np.cos(rad * 21 - angle * 2) - 0.55) * 3, 0, 1)
            collarette = np.exp(-(((rad - 0.54) / 0.06) ** 2))
            base = rgb("eye") * (0.75 + 1.6 * fibres[..., None])
            base = tint(base, 0.45 * collarette, np.clip(rgb("eye") * 2.6 + np.array([0.08, 0.06, 0.02]), 0, 1))
            base = tint(base, 0.35 * crypts * (rad > 0.45), rgb("eye") * 0.45)
            base = tint(base, np.clip((rad - 0.80) * 5.5, 0, 0.92), rgb("eye") * 0.30)
            base = tint(base, np.clip((0.42 - rad) * 18, 0, 1), (0.012, 0.010, 0.009))
            base = tint(base, 0.45 * np.exp(-(((x + 0.20) / 0.07) ** 2) - ((y - 0.26) / 0.07) ** 2),
                        (0.87, 0.84, 0.78))
            relief = 0.0 * u
            rough = 0.06 + 0.02 * u
    elif tile == "metal":
        base = np.array([0.57, 0.42, 0.24]) * (0.86 + 0.14 * stipple[..., None])
        rough = 0.48 + 0.09 * broad
        relief = 0.15 * stipple
    elif tile == "straw":
        braid = (
            0.45 * bands(3 * u + v, 5)
            + 0.32 * bands(u - v * 0.14, 45)
            + 0.13 * bands(v, 8)
            + 0.10 * stipple
        )
        base = np.array([0.65, 0.48, 0.27]) * (0.79 + 0.49 * braid[..., None])
        relief = braid
        rough = 0.78 + 0.15 * braid
    elif tile == "field_canvas":
        weave = 0.48 * bands(u, 56) + 0.38 * bands(v, 74) + 0.14 * stipple
        base = rgb("tunic") * (0.72 + 0.29 * weave[..., None])
        seams = np.clip(1 - np.minimum(abs(u - 0.04), abs(u - 0.96)) / 0.015, 0, 1) * (bands(v, 20) > 0.22)
        base = tint(base, 0.40 * seams, rgb("pattern"))
        rough = 0.79 + 0.10 * weave
        relief = 0.62 * weave + 0.46 * seams
    elif tile == "cloth":
        warp = bands(u, 39, bands(v, 7)) * 0.52 + bands(v, 78) * 0.37 + 0.11 * stipple
        base = rgb("tunic") * (0.73 + 0.45 * warp[..., None])
        stripe = np.clip((0.18 - v) * 30, 0, 1) * np.clip((v - 0.045) * 30, 0, 1)
        motif = np.abs((u * 9) % 1 - 0.5) * 2 + np.abs(v - 0.113) * 14 < 0.69
        base = tint(base, stripe * (0.48 + 0.43 * motif), rgb("pattern"))
        rough = 0.84 + 0.08 * warp
        relief = warp
    else:
        buff = bands(v + 0.014 * broad, 6) * 0.25 + 0.46 * broad + 0.25 * stipple
        base = rgb("leather") * (0.95 + 0.18 * buff[..., None])
        seam = np.clip(1 - np.minimum(abs(u - 0.085), abs(u - 0.915)) / 0.020, 0, 1) * (bands(v, 17) > 0.30)
        base = tint(base, 0.62 * seam, np.array([0.61, 0.45, 0.25]))
        if tile == "trim":
            base = tint(base, 0.52 + 0.16 * bands(v + u, 9), rgb("pattern"))
        rough = 0.59 + 0.11 * buff
        relief = seam + buff * 0.40
    dy, dx = np.gradient(relief)
    nx, ny = -dx * 0.20, -dy * 0.20
    occlusion = np.full(u.shape, 0.97)
    if tile == "face":
        sculpt = complexion.sculpt_surface(u, v)
        nx += 0.52 * np.clip(2 * sculpt[:,:,0] - 1, -0.38, 0.38)
        ny += 0.52 * np.clip(2 * sculpt[:,:,1] - 1, -0.38, 0.38)
        occlusion *= 0.72 + 0.28 * sculpt[:,:,2]
    nz = 1 / np.sqrt(1 + nx**2 + ny**2)
    normals = np.stack((nx * nz, ny * nz, nz), axis=2) * 0.5 + 0.5
    orm = np.stack(
        (
            occlusion,
            np.broadcast_to(rough, u.shape),
            np.full(u.shape, 0.66 if tile == "metal" else 0),
        ),
        axis=2,
    )
    return np.clip(base, 0, 1), normals, np.clip(orm, 0, 1)


def _skin_reference(color, appearance):
    """Median baked body skin (stored sRGB) near the recipe's skin tone.

    Skin is told from dusty or earth-toned cloth of similar brightness by its hue: the red-green and
    green-blue differences must match the recipe's as well as the level."""
    target = np.array([appearance["skin_" + ch] for ch in "rgb"]) * 0.95
    pixels = color[..., :3].reshape(-1, 3)
    hue = np.abs((pixels[:, 0] - pixels[:, 1]) - (target[0] - target[1]))
    hue = np.maximum(hue, np.abs((pixels[:, 1] - pixels[:, 2]) - (target[1] - target[2])))
    close = pixels[(np.abs(pixels - target).max(axis=1) < 0.09) & (hue < 0.035)]
    return np.median(close, axis=0) if len(close) > 500 else None


def integrate(maps, appearance, anatomy, style, seed):
    """Keep the body bake as the left square and paint the patch tiles into a square beside it."""
    size = max(1024, maps["color"].size[0])
    width = size * ATLAS_SQUARES
    buffers = {}
    spaces = {}
    # Gaps between tiles hold neutral values so lower mips never blend toward black or flat normals.
    neutral = {"color": (0.45, 0.32, 0.24, 1.0), "normal": (0.5, 0.5, 1.0, 1.0), "orm": (1.0, 0.8, 0.0, 1.0)}
    for key, im in maps.items():
        spaces[key] = im.colorspace_settings.name
        im.colorspace_settings.name = "Non-Color"
        if im.size[0] != size:
            im.scale(size, size)
        buffer = np.empty((size, width, 4), dtype=np.float32)
        buffer[:] = neutral[key]
        buffer[:, :size] = bake.pixels(im)
        buffers[key] = buffer
    skin_ref = _skin_reference(buffers["color"][:, :size], appearance)
    for idx, (tile, (x0, y0, x1, y1)) in enumerate(TILES.items()):
        if tile == "lips":
            tile = {1: "field_canvas", 3: "straw"}.get(int(appearance["outfit"]), tile)
        lo_x, hi_x = round(x0 * width), round(x1 * width)
        lo_y, hi_y = round(y0 * size), round(y1 * size)
        pad = 2
        xs = (np.arange(lo_x - pad, hi_x + pad) + 0.5 - lo_x) / (hi_x - lo_x)
        ys = (np.arange(lo_y - pad, hi_y + pad) + 0.5 - lo_y) / (hi_y - lo_y)
        u, v = np.meshgrid(np.clip(xs, 0, 1), np.clip(ys, 0, 1))
        for kind, value in zip(
            ("color", "normal", "orm"), pigment(tile, u, v, appearance, anatomy, style, seed + idx, skin_ref)
        ):
            dest = buffers[kind]
            # Quantize high-frequency microrelief separately from the albedo's smooth facial gradients.
            if kind != "color":
                value = np.round(value * 63) / 63
                if kind == "normal":
                    value = (np.round((value - 0.5) * 124) / 124) + 0.5
            dest[lo_y - pad : hi_y + pad, lo_x - pad : hi_x + pad, :3] = value
    with TemporaryDirectory() as tmp:
        for key, im in list(maps.items()):
            file = Path(tmp) / (key + "_survivor.png")
            file.write_bytes(bake.png_bytes(buffers[key]))
            image = bpy.data.images.load(str(file))
            image.colorspace_settings.name = spaces[key]
            image.pack()
            im.user_remap(image)
            bpy.data.images.remove(im)
            maps[key] = image
