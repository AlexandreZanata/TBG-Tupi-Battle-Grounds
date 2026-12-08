"""Monumental north/south gate and east/west preparation-hall gate, as mirrored halves.

Each half pivots on its own tower or pier (inside that block's obstacle) and reaches to
the opening's centre plane at local x = +offset, where the mirrored half (`_m`) placed
on the other tower meets it. Local +z faces out of the coliseum, y is up from the field
grade. Centre ornaments (keystone skull, middle fang, middle banner) belong to the
unmirrored half only. Passage faces stand 5 cm proud of the stands' cheek walls.
"""

from . import plan
from .decor import BANNERS, banner, fang, fire_bowl, skull, tusk
from .mason import Mason

G = plan.GRADE
X = (1.0, 0.0)
Z = (0.0, 1.0)
NZ = (0.0, -1.0)


def _span(a, b):
    """Centre and width of the interval [a, b]."""
    return (a + b) / 2, b - a


def _great_tower(m, x0, x1, lod):
    """Gate tower between local x0 and x1."""
    depth = plan.GREAT_PYLON["outer"] - plan.GREAT_PYLON["inner"]
    hz = depth / 2
    cx, w = _span(x0, x1)
    m.box((cx, (G + 1.6) / 2, 0.0), (w + 0.5, 1.6 - G, depth + 0.6), "basalt")
    m.box((cx, (1.6 + 14.5) / 2, 0.0), (w, 14.5 - 1.6, depth), "ashlar")
    if lod <= 2:
        m.box((cx, 12.6, 0.0), (w + 0.12, 1.0, depth + 0.12), "frieze")
    m.box((cx, 14.7, 0.0), (w + 0.5, 0.4, depth + 0.5), "basalt")
    m.box((cx, 14.9 + 1.3, 0.0), (w - 0.9, 2.6, depth - 0.9), "ashlar")
    top = 17.5
    m.box((cx, top - 0.2, 0.0), (w - 0.5, 0.4, depth - 0.5), "basalt")
    if lod <= 2:
        count = 3 if lod <= 1 else 2
        for k in range(count):
            c = (k - (count - 1) / 2) * (w - 1.6) / max(1, count - 1)
            hook = 0.1 * (1 if k % 2 else -1)
            fang(m, (cx, top, hz - 0.45), X, Z, c, 1.0, 2.0, -0.2, 0.2, hook=hook)
            fang(m, (cx, top, -hz + 0.45), X, Z, c, 1.0, 2.0, -0.2, 0.2, hook=hook)
    if lod <= 1:
        for k in (-1, 1):
            fang(m, (cx + k * (w / 2 - 0.5), top, 0.0), Z, X, 0.0, 1.0, 2.0, -0.2, 0.2)
        fire_bowl(m, cx, top, 0.0, 1.1, lod)
        for z in (hz + 0.02, -hz - 0.02):
            for k in (-1, 1):
                m.box((cx + k * 1.4, 9.0, z), (0.45, 1.8, 0.1), "shadow")
    if lod <= 2:
        banner(m, (cx, 12.0, hz + 0.12), X, Z, 2.6, 6.2, BANNERS[0], lod)
    if lod == 0:
        for z in (hz, -hz):
            for k in (-1, 1):
                m.box((cx + k * (w / 2 + 0.02), 0.5 * (1.6 + 12.1), z), (0.4, 12.1 - 1.6, 0.4), "basalt")


def great_gate(mirror):
    """Half of the great gate: one tower and the arch half reaching the passage centre."""

    def model(lod):
        m = Mason(lod, mirror=mirror)
        mid = plan.GREAT_TOWER_OFFSET  # passage centre, 7.5 m from the tower centre
        half = plan.GREAT_PYLON["width"] / 2
        _great_tower(m, -half, half + 0.05, lod)
        depth = plan.GREAT_PYLON["outer"] - plan.GREAT_PYLON["inner"]
        hz = depth / 2
        opening = mid - half - 0.05
        spring = 8.0
        centre = not mirror
        if lod <= 2:
            steps = {0: 6, 1: 4}.get(lod, 2)
            outer = m.pointed_arch((mid, spring, 0.0), X, Z, opening, 1.1, hz - 3.4, hz, "ashlar", steps, sharp=1.15,
                                   sides=(1,))
            apex = spring + outer[-1][1]
            left = [(-opening, spring), (-opening, 14.5), (0.0, 14.5)] + [(u, spring + v) for u, v in reversed(outer)]
            m.prism(left, (mid, 0.0, 0.0), X, Z, hz - 3.3, hz - 0.1, "ashlar")
            inner = m.pointed_arch((mid, spring - 1.0, 0.0), X, Z, opening, 0.8, -hz, -hz + 1.4, "ashlar", steps,
                                   sharp=1.15, sides=(1,))
            top_in = spring - 1.0 + inner[-1][1]
            left = [(-opening, spring - 1.0), (-opening, 14.5), (0.0, 14.5)] + \
                [(u, spring - 1.0 + v) for u, v in reversed(inner)]
            m.prism(left, (mid, 0.0, 0.0), X, Z, -hz + 0.1, -hz + 1.3, "ashlar")
            m.box((mid - opening / 2, 14.5 + 0.6, 0.0), (opening, 1.2, depth), "frieze")
            m.box((mid - opening / 2 - 0.15, 15.9, 0.0), (opening + 0.3, 0.4, depth + 0.4), "basalt")
            if centre:
                skull(m, (mid, apex - 0.6, hz + 0.25), X, Z, 2.3, lod)
            if lod <= 1:
                if centre:
                    skull(m, (mid, top_in - 0.5, -hz - 0.2), (-1.0, 0.0), NZ, 1.5, lod + 1)
                for k in range(3 if centre else 2):
                    c = -(k + 1) * 1.6 if k < 2 else 0.0
                    fang(m, (mid, 16.1, hz - 0.3), X, Z, c, 1.0, 1.9 - 0.25 * abs(c) / 1.6, -0.2, 0.2,
                         hook=0.05 * c / 1.6)
        else:
            m.box((mid - opening / 2, 13.25, hz - 1.7), (opening, 3.7, 3.4), "ashlar")
        if lod <= 1:
            x = half + 0.05 - 1.6
            tusk(m, (x, 1.6, hz + 0.6), (x + 2.9, 10.6, hz + 1.5), 1.2, 0.55, 0.09,
                 segments=6 if lod == 0 else 4, sides=8 if lod == 0 else 6)
            m.box((mid - opening / 2, -0.02, -hz - 2.0), (opening + 0.02, 0.12, depth + 4.0), "paving")
        return m

    return model


def _hall_pier(m, x0, x1, lod, top):
    depth = plan.HALL_PIER["outer"] - plan.HALL_PIER["inner"]
    cx, w = _span(x0, x1)
    m.box((cx, (G + 1.4) / 2, 0.0), (w + 0.5, 1.4 - G, depth + 0.5), "basalt")
    m.box((cx, (1.4 + top) / 2, 0.0), (w, top - 1.4, depth), "ashlar")
    if lod <= 2:
        m.box((cx, 8.6, 0.0), (w + 0.12, 0.9, depth + 0.12), "carved")
    m.box((cx, top + 0.2, 0.0), (w + 0.4, 0.4, depth + 0.4), "basalt")
    if lod <= 1:
        fire_bowl(m, cx, top + 0.4, 0.0, 0.9, lod)
        for k in (-1, 1):
            fang(m, (cx, top + 0.4, k * (depth / 2 - 0.5)), X, Z, 0.0, 1.0, 1.8, -0.25, 0.25)
        if lod == 0:
            for z in (depth / 2 + 0.02, -depth / 2 - 0.02):
                m.box((cx, 6.0, z), (0.4, 1.6, 0.1), "shadow")


def hall_gate(mirror):
    """Half of the trilithon hall gate: one pier and the carved lintel beam to the centre."""

    def model(lod):
        m = Mason(lod, mirror=mirror)
        mid = plan.HALL_PIER_OFFSET  # passage centre, 7.8 m from the pier centre
        half = plan.HALL_PIER["width"] / 2
        top = 15.2
        _hall_pier(m, -half, half + 0.05, lod, top)
        centre = not mirror
        beam = (11.6, 13.4)
        start = half + 0.05 - 0.7
        m.box(((start + mid) / 2, sum(beam) / 2, 0.0), (mid - start, beam[1] - beam[0], 3.0),
              "carved" if lod <= 2 else "ashlar")
        m.box(((start - 0.4 + mid) / 2, beam[1] + 0.15, 0.0), (mid - start + 0.4, 0.3, 3.4), "basalt")
        if lod <= 2:
            if centre:
                skull(m, (mid, beam[1] + 1.25, 0.6), X, Z, 2.0, lod)
            for c in ((-2.0, -4.0, -6.0) if lod <= 1 else (-4.0,)):
                fang(m, (mid, beam[1] + 0.3, 0.0), X, Z, c, 0.9, 1.6, -0.6, 0.6, hook=-0.1)
        if lod <= 1:
            banner(m, (mid - 4.0, beam[0] - 0.1, 1.62), X, Z, 1.7, 4.0, BANNERS[0], lod)
            if centre:
                banner(m, (mid, beam[0] - 0.1, 1.62), X, Z, 1.7, 4.0, BANNERS[1], lod)
            m.box(((half + 0.05 + mid) / 2, -0.02, 0.0), (mid - half - 0.04, 0.12, 7.5), "paving")
        return m

    return model
