#!/usr/bin/env python3
"""Generate the owner-approved (2026-12-03) Tupi Coins (TC) pixel-art icon: a worn gold coin
stamped with a T and a raptor.

Writes asset_source/ui/tupi_coin.svg (one rect per run of equal pixels, crisp at any size)
and assets/ui/icons/tupi_coin.png (256 px, nearest-neighbour). Standard library only.
"""

import math
import struct
import zlib
from pathlib import Path

SIZE = 32
SCALE = 8

PALETTE = {
    "o": (74, 44, 6),       # rim outline
    "r": (176, 120, 32),    # rim
    "R": (226, 172, 64),    # rim highlight
    "s": (196, 140, 46),    # face shade
    "f": (232, 182, 74),    # face
    "h": (248, 212, 116),   # face highlight
    "H": (255, 236, 170),   # face shine
    "d": (58, 34, 4),       # stamp
    "w": (255, 240, 190),   # stamp's worn upper edge
    "e": (255, 214, 110),   # raptor eye
}

T_MARK = [
    "#######",
    "#######",
    "..###..",
    "..###..",
    "..###..",
    "..###..",
    "..###..",
]

RAPTOR = [
    "...........#####..",
    "..........#######.",
    "..........##e#####",
    "..........######..",
    ".........####.....",
    "........####......",
    "#.......#####.....",
    "##.....######.#...",
    ".###..#######.#...",
    "..###########.....",
    "....########......",
    ".....##...##......",
    ".....#....#.......",
    "....##...##.......",
]

CHIPS = {(30, 9), (29, 25), (4, 6)}
SCRATCHES = [((8, 21), "w"), ((9, 21), "w"), ((20, 25), "s"), ((21, 24), "s"), ((23, 7), "w")]


def coin():
    grid = [["." for _ in range(SIZE)] for _ in range(SIZE)]
    centre = (SIZE - 1) / 2
    for y in range(SIZE):
        for x in range(SIZE):
            r = math.hypot(x - centre, y - centre)
            if r > 15.6 or (x, y) in CHIPS:
                continue
            # Light from the upper left: rim and face shade by direction and distance.
            light = ((centre - x) + (centre - y)) / (2 * centre)
            if r > 14.4:
                grid[y][x] = "o"
            elif r > 12.6:
                grid[y][x] = "R" if light > 0.25 else "r"
            else:
                shine = light - r / 30
                grid[y][x] = (
                    "H" if shine > 0.35 else "h" if shine > 0.05 else "f" if shine > -0.35 else "s"
                )
    return grid


def stamp(grid, bitmap, left, top):
    for dy, row in enumerate(bitmap):
        for dx, cell in enumerate(row):
            if cell == ".":
                continue
            grid[top + dy][left + dx] = "e" if cell == "e" else "d"
    # A worn highlight sits on every upper edge of the relief.
    for dy, row in enumerate(bitmap):
        for dx, cell in enumerate(row):
            above = top + dy - 1
            if cell != "." and above >= 0 and grid[above][left + dx] in "fhHs":
                grid[above][left + dx] = "w"


def build():
    grid = coin()
    stamp(grid, T_MARK, 6, 7)
    stamp(grid, RAPTOR, 11, 9)
    for (x, y), cell in SCRATCHES:
        if grid[y][x] in "fhHs":
            grid[y][x] = cell
    return grid


def svg(grid):
    rects = []
    for y, row in enumerate(grid):
        x = 0
        while x < SIZE:
            cell = row[x]
            run = 1
            while x + run < SIZE and row[x + run] == cell:
                run += 1
            if cell != ".":
                colour = "#%02X%02X%02X" % PALETTE[cell]
                rects.append(f'<rect x="{x}" y="{y}" width="{run}" height="1" fill="{colour}"/>')
            x += run
    body = "\n  ".join(rects)
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="256" height="256" '
        'shape-rendering="crispEdges">\n  <title>Tupi Coins (TC)</title>\n  '
        + body
        + "\n</svg>\n"
    )


def png(grid):
    rows = []
    for y in range(SIZE * SCALE):
        row = bytearray([0])
        for x in range(SIZE * SCALE):
            cell = grid[y // SCALE][x // SCALE]
            row += bytes(PALETTE[cell]) + bytes([255]) if cell != "." else bytes(4)
        rows.append(bytes(row))
    side = SIZE * SCALE

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(b"".join(rows), 9))
        + chunk(b"IEND", b"")
    )


def main():
    root = Path(__file__).resolve().parents[2]
    grid = build()
    (root / "asset_source/ui/tupi_coin.svg").write_text(svg(grid))
    (root / "assets/ui/icons/tupi_coin.png").write_bytes(png(grid))


if __name__ == "__main__":
    main()
