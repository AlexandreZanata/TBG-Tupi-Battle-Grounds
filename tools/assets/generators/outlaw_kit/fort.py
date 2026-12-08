"""Fortification pieces: palisade wall and corner, Frost Crown stone curtain, watchtower, gate.

Walls run along local x and face out of the quarter at local +z; their 6 m length tiles
edge to edge (pivot at the segment centre). The gate is two mirrored halves: each pivots
on its own tower, the 6 m clear opening's centre sits 4.5 m along local +x.
"""

from .kit import G, X, Z, OutlawMason, barrel, beam, cloth, palisade, stake

WALL_LEN = 6.0
GATE_OFFSET = 4.5  # tower centre to opening centre: 1.5 m tower half + 3 m clear half-opening


def wall(lod):
    m = OutlawMason(lod)
    m.box((0.0, (G + 0.7) / 2, 0.0), (WALL_LEN + 0.2, 0.7 - G, 1.4), "rubble")
    palisade(m, -WALL_LEN / 2 + 0.18, WALL_LEN / 2 - 0.18, 0.15, 4.8, lod, seed=1)
    if lod <= 1:
        for y in (1.6, 3.2):
            beam(m, (-WALL_LEN / 2, y, -0.22), (WALL_LEN / 2, y, -0.22), 0.13, "timber", 6 if lod == 0 else 4)
        m.box((0.0, 2.5, -0.95), (WALL_LEN - 0.1, 0.12, 1.0), "planks")
        for x in (-2.6, 0.0, 2.6):
            beam(m, (x, G, -1.35), (x, 2.45, -1.35), 0.11, "timber", 5)
    if lod == 0:
        for x in (-2.0, 0.0, 2.0):
            m.lathe(x, -0.22, [(1.5, 0.16), (1.72, 0.16)], "rope", 6)
            stake(m, x + 0.4, 0.95, 1.7, 0.08, lod, "charred", lean=(0.0, 0.9), y0=0.0)
    return m


def wall_corner(lod):
    """Square log bastion joining two wall runs at a right angle (2.4 m, taller crown)."""
    m = OutlawMason(lod)
    m.box((0.0, (G + 0.7) / 2, 0.0), (2.6, 0.7 - G, 2.6), "rubble")
    for z in (-1.0, 1.0):
        palisade(m, -1.0, 1.0, z, 5.6, lod, r=0.19, seed=3)
    for x in (-1.0, 1.0):
        for k in range(1, 4 if lod == 0 else 3):
            zz = -1.0 + 2.0 * k / (4 if lod == 0 else 3)
            stake(m, x, zz, 5.6 + 0.2 * (k % 2), 0.19 * (1.0 if lod == 0 else 1.3), lod)
    if lod <= 1:
        m.box((0.0, 3.0, 0.0), (1.9, 0.14, 1.9), "planks")
        barrel(m, 0.3, -0.3, lod, y0=3.07)
    return m


def wall_stone(lod):
    """Coroa de Geada citadel curtain: dressed frost stone, merlons crowned with ice spikes."""
    m = OutlawMason(lod)
    m.box((0.0, (G + 0.6) / 2, 0.0), (WALL_LEN + 0.3, 0.6 - G, 1.9), "rubble")
    m.box((0.0, (0.6 + 4.2) / 2, 0.0), (WALL_LEN, 3.6, 1.5), "frost_stone", taper=0.94)
    m.box((0.0, 4.35, 0.0), (WALL_LEN + 0.2, 0.3, 1.7), "frost_stone")
    merlons = 4 if lod <= 1 else 3
    for k in range(merlons):
        x = -WALL_LEN / 2 + 0.55 + (WALL_LEN - 1.1) * k / (merlons - 1)
        m.box((x, 4.5 + 0.45, 0.45), (0.9, 0.9, 0.6), "frost_stone")
        if lod == 0:
            for dx in (-0.22, 0.0, 0.22):
                m.tube([(x + dx, 5.35, 0.45), (x + dx * 1.3, 5.95 + (0.25 if dx == 0 else 0.0), 0.5)],
                       [0.08, 0.006], "ice", 4)
    if lod <= 1:
        cloth(m, (0.0, 4.15, 0.8), X, Z, 1.3, 2.6, "banner_frostcrown", lod, torn=False)
        m.box((0.0, 4.2, 0.82), (1.6, 0.08, 0.08), "iron")
    return m


def watchtower(lod):
    m = OutlawMason(lod)
    half = 1.8
    m.box((0.0, (G + 0.5) / 2, 0.0), (4.4, 0.5 - G, 4.4), "rubble")
    posts = [(-half, -half), (half, -half), (half, half), (-half, half)]
    sides = {0: 7, 1: 5}.get(lod, 4)
    for x, z in posts:
        m.tube([(x, 0.3, z), (x * 0.9, 7.6, z * 0.9)], [0.2, 0.17], "timber", sides)
    if lod <= 1:
        for y0, y1 in ((0.6, 3.2), (3.2, 5.9)):
            for (ax, az), (bx, bz) in zip(posts, posts[1:] + posts[:1]):
                k0, k1 = 1 - 0.1 * y0 / 7.3, 1 - 0.1 * y1 / 7.3
                beam(m, (ax * k0, y0, az * k0), (bx * k1, y1, bz * k1), 0.08, "timber", 4)
    m.box((0.0, 6.0, 0.0), (4.3, 0.16, 4.3), "planks")
    if lod <= 1:
        for x0, z0, x1, z1 in ((-2.0, 2.0, 2.0, 2.0), (-2.0, -2.0, 2.0, -2.0)):
            palisade(m, x0, x1, z0, 1.2, lod, r=0.08, jitter=0.0, y0=6.08)
        for x in (-2.0, 2.0):
            for k in range(5 if lod == 0 else 3):
                stake(m, x, -1.6 + 3.2 * k / (4 if lod == 0 else 2), 1.2, 0.08, lod, y0=6.08)
    m.lathe(0.0, 0.0, [(7.5, 3.1), (7.62, 3.1), (9.6, 0.12)], "thatch", 4 if lod <= 1 else 4)
    if lod <= 1:
        for x in (-0.3, 0.3):
            beam(m, (x, 0.0, half + 0.6), (x, 6.0, half + 0.05), 0.05, "timber", 4)
        for k in range(8 if lod == 0 else 4):
            y = 0.5 + k * 5.3 / (8 if lod == 0 else 4)
            z = half + 0.6 - (y / 6.0) * 0.55
            beam(m, (-0.3, y, z), (0.3, y, z), 0.035, "timber", 4)
    if lod == 0:
        m.lathe(0.0, 0.0, [(9.5, 0.06), (10.6, 0.05)], "timber", 4)
        cloth(m, (0.0, 10.5, 0.06), X, Z, 0.9, 1.4, "banner_ashclaw", lod)
    return m


def gate(mirror):
    """Half fortified gate: a plank blockhouse tower with a stake crown, half the spiked
    lintel and one leaf swung back against the passage wall."""

    def model(lod):
        m = OutlawMason(lod, mirror=mirror)
        m.box((0.0, (G + 0.5) / 2, 0.0), (3.3, 0.5 - G, 3.3), "rubble")
        m.box((0.0, 0.5 + 1.9, 0.0), (3.0, 3.8, 3.0), "planks")
        for x in (-1.45, 1.45):
            for z in (-1.45, 1.45):
                m.tube([(x, 0.3, z), (x, 5.9, z)], 0.17, "timber", {0: 6, 1: 5}.get(lod, 4))
        m.box((0.0, 4.4, 0.0), (3.5, 0.18, 3.5), "planks")
        if lod <= 1:
            for z in (-1.65, 1.65):
                palisade(m, -1.65, 1.65, z, 1.6, lod, r=0.12, jitter=0.15, seed=5, y0=4.45)
            for x in (-1.65, 1.65):
                for k in range(1, 4):
                    stake(m, x, -1.65 + 3.3 * k / 4, 1.6, 0.12, lod, y0=4.45)
            m.box((0.0, 2.6, 1.52), (0.5, 0.8, 0.08), "shadow")
        # Lintel half: a heavy log from the tower to the opening centre, spikes along its top.
        y = 5.4
        beam(m, (1.2, y, 0.0), (GATE_OFFSET + 0.05, y, 0.0), 0.3, "timber", {0: 8, 1: 6}.get(lod, 4))
        if lod <= 1:
            for k in range(3):
                x = 1.9 + k * 0.9
                stake(m, x, 0.0, 1.0 + 0.3 * (k % 2), 0.1, lod, "charred", y0=y + 0.15)
            if not mirror:
                m.box((GATE_OFFSET, y - 0.6, 0.35), (0.7, 0.6, 0.35), "bone", taper=0.8)
        # Leaf swung inward, flat against the passage side (clear of the 6 m opening).
        m.box((1.6, 2.15, -1.55 - 0.1), (0.14, 4.3, 3.0), "planks")
        if lod == 0:
            for yy in (0.8, 3.4):
                m.box((1.69, yy, -1.65), (0.05, 0.14, 2.9), "iron")
        return m

    return model


