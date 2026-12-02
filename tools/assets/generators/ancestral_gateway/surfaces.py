"""Bake mineral, fibre and hammered-metal microrelief into one shared 1024px PBR atlas."""

import struct
import zlib
from itertools import pairwise
from pathlib import Path

import numpy as np

TILES = (
    "basalt",
    "sandstone",
    "wood",
    "bronze",
    "verdigris",
    "moss",
    "quartz",
    "shadow",
)
SOURCE = (
    Path(__file__).resolve().parents[4]
    / "asset_source/environment/ancestral_gateway_ruin"
)
MAPS = ("ancestral_basecolor", "ancestral_normal", "ancestral_orm")


def png(path, data):
    height, width, _ = data.shape

    def chunk(tag, body):
        return (
            struct.pack(">I", len(body))
            + tag
            + body
            + struct.pack(">I", zlib.crc32(tag + body))
        )

    rows = b"".join(b"\x00" + row.tobytes() for row in data)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def tile(index, seed):
    # Fine surface relief is sampled at twice the output resolution in each direction.
    h, w = 512, 1024
    y, x = np.mgrid[:h, :w].astype(np.float32)
    x /= w
    y /= h
    rng = np.random.default_rng(seed + 71 * index)

    def noise(fx, fy):
        grid = rng.uniform(-1, 1, size=(fy, fx)).astype(np.float32)
        px, py = x * fx, y * fy
        ix, iy = px.astype(int), py.astype(int)
        tx, ty = px - ix, py - iy
        tx, ty = tx * tx * (3 - 2 * tx), ty * ty * (3 - 2 * ty)
        a = grid[iy % fy, ix % fx] * (1 - tx) + grid[iy % fy, (ix + 1) % fx] * tx
        b = (
            grid[(iy + 1) % fy, ix % fx] * (1 - tx)
            + grid[(iy + 1) % fy, (ix + 1) % fx] * tx
        )
        return a * (1 - ty) + b * ty

    broad, strata, grain, pits = (
        noise(6, 5),
        noise(30, 17),
        noise(115, 85),
        noise(235, 145),
    )
    veins = np.exp(
        -24 * np.abs(np.sin((7 * x + 2 * y + 0.23 * broad + 0.055 * strata) * np.pi))
    )
    val = 0.14 * broad + 0.105 * strata + 0.055 * grain + 0.035 * pits
    height = 1.0 * broad + 0.56 * strata + 0.21 * grain + 0.09 * pits
    bases = [
        (88, 94, 87),
        (132, 115, 87),
        (80, 49, 27),
        (144, 99, 44),
        (50, 85, 74),
        (86, 105, 54),
        (37, 149, 136),
        (65, 64, 56),
    ]
    color = np.array(bases[index]) * (1 + val[:, :, None])
    rough = (
        np.full((h, w), [0.85, 0.89, 0.83, 0.45, 0.62, 0.91, 0.29, 0.89][index])
        + 0.07 * grain
    )
    metal = np.zeros((h, w))
    if index in (0, 1, 7):
        fracture = np.clip(0.38 - 0.7 * broad - 0.46 * strata, 0, 1) * veins
        mineral = np.clip((pits - 0.46) * 2.5, 0, 1)
        lichen = np.clip((broad + 0.48 * strata + 0.18 * grain - 0.53) * 2, 0, 0.75)
        color += (mineral * 13 - fracture * 35)[:, :, None]
        color += lichen[:, :, None] * np.array([12, 16, -7])
        height -= fracture * 0.75
    elif index == 2:
        ripple = np.sin(
            (y * 35 + 0.7 * broad + 0.23 * strata + np.sin(x * 12) * 0.25) * 2 * np.pi
        )
        fibre = noise(7, 160) * 0.55 + ripple * 0.3 + noise(14, 72) * 0.5
        color += fibre[:, :, None] * np.array([30, 23, 14])
        height += 0.24 * fibre
    elif index in (3, 4):
        patina = np.clip(
            (broad + 0.6 * strata + 0.3 * grain - (0.36 if index == 3 else -0.15))
            * 1.45,
            0,
            1,
        )
        patina = patina[:, :, None]
        color = (
            color * (1 - patina)
            + np.array([51, 89, 73]) * (1 + val[:, :, None]) * patina
        )
        if index == 4:
            edge = np.clip((grain + 0.4 * pits - 0.5) * 1.6, 0, 0.8)[:, :, None]
            color = color * (1 - edge) + np.array([157, 112, 58]) * edge
        metal = np.clip(0.78 - 0.65 * patina[:, :, 0] + 0.11 * grain, 0, 1)
        rough += 0.18 * patina[:, :, 0]
        height += 0.25 * patina[:, :, 0] - 0.17 * veins
    elif index == 5:
        color += np.maximum(grain + 0.6 * pits, 0)[:, :, None] * np.array([39, 42, 4])
    elif index == 6:
        color += veins[:, :, None] * np.array([38, 74, 49])
        height += 0.65 * veins
    if index == 7:
        # A buried painter's frieze. Four distinct incised marks are modelled in
        # the high-resolution relief and survive the game bake through edge light.
        paths = [
            [
                (-0.55, -0.55),
                (0.45, -0.55),
                (0.45, 0),
                (0, 0),
                (0, 0.56),
                (-0.55, 0.56),
            ],
            [(-0.5, 0), (0, -0.7), (0.5, 0), (0, 0.7), (-0.5, 0)],
            [(-0.55, -0.52), (-0.05, -0.52), (-0.05, 0.08), (0.52, 0.08), (0.52, 0.62)],
            [(-0.52, -0.64), (0.04, -0.05), (-0.40, 0.42), (0.54, 0.42)],
        ]
        dist = np.full_like(x, 2)
        for i, points in enumerate(paths):
            u = (x - (0.24 + i * 0.175)) / 0.105
            v = (y - 0.51) / 0.39
            for (ax, ay), (bx, by) in pairwise(points):
                vx, vy = bx - ax, by - ay
                t = np.clip(((u - ax) * vx + (v - ay) * vy) / (vx * vx + vy * vy), 0, 1)
                dist = np.minimum(
                    dist, np.sqrt((u - ax - t * vx) ** 2 + (v - ay - t * vy) ** 2)
                )
        recess = np.clip((0.13 - dist) * 15, 0, 1)
        edge = np.exp(-(((dist - 0.13) / 0.045) ** 2))
        height += 0.28 * edge - 0.75 * recess
        color += edge[:, :, None] * np.array([29, 22, 10]) - recess[
            :, :, None
        ] * np.array([41, 38, 28])
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * 2.8
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * 2.8
    normal = np.stack((-dx, dy, np.ones_like(dx)), axis=2)
    normal /= np.linalg.norm(normal, axis=2)[:, :, None]
    orm = np.stack(
        (
            np.clip(0.96 + np.minimum(height, 0) * 0.085, 0.6, 1),
            np.clip(rough, 0.15, 0.99),
            metal,
        ),
        axis=2,
    )

    def resolve(a):
        return np.rint(
            np.clip(a.reshape(h // 2, 2, w // 2, 2, 3).mean((1, 3)), 0, 255)
        ).astype("uint8")

    return resolve(color), resolve((normal + 0.99999) * 127.5), resolve(orm * 255)


def bake(seed):
    SOURCE.mkdir(exist_ok=True, parents=True)
    atlases = [np.empty((1024, 1024, 3), dtype="uint8") for _ in MAPS]
    for i in range(8):
        row, col = divmod(i, 2)
        for atlas, piece in zip(atlases, tile(i, seed)):
            atlas[row * 256 : (row + 1) * 256, col * 512 : (col + 1) * 512] = piece
    for name, atlas in zip(MAPS, atlases):
        png(SOURCE / (name + ".png"), atlas)
        distant = atlas.reshape(256, 4, 256, 4, 3).mean((1, 3))
        if name.endswith("_normal"):
            vectors = distant / 127.5 - 1
            vectors /= np.linalg.norm(vectors, axis=2, keepdims=True).clip(0.001)
            distant = (vectors + 1) * 127.5
        png(SOURCE / (name + "_distant.png"), np.rint(distant).astype("uint8"))
