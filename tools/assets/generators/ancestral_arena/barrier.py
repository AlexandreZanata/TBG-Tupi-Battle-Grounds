"""Field barrier: the quarter wall on the combat ellipse, its tusk gates and carved totems.

The barrier quarter is swept on the field ellipse between the Q1 field-gate cuts (z = 3 m
and x = 3 m); its field face carries the carved glyph frieze and, near, a row of bone
spikes leaning over the sand. The field gate's pivot is its first post, so the pivot sits
inside the post's obstacle while the opening stays clear; local +x runs along the barrier
to the second post and local +z faces away from the field.
"""

from math import ceil, hypot

from . import plan
from .decor import BANNERS, banner, skull, tusk, yaw_of
from .mason import Mason

G = plan.GRADE
TOP = plan.BARRIER_TOP


def section(lod):
    """Closed barrier section (s, y, region of the edge to the next point), field side first."""
    if lod >= 3:
        return [(-0.5, G, "carved"), (-0.5, TOP + 0.15, "basalt"), (0.5, TOP + 0.15, "ashlar"), (0.5, G, "sand")]
    p = [(-0.75, G, "basalt"), (-0.75, 0.25, "basalt"), (-0.5, 0.25, "carved" if lod <= 1 else "ashlar"),
         (-0.5, TOP, "basalt"), (-0.6, TOP, "basalt"), (-0.6, TOP + 0.15, "basalt"), (0.6, TOP + 0.15, "basalt"),
         (0.6, TOP, "basalt"), (0.5, TOP, "ashlar"), (0.5, 0.25, "basalt"), (0.75, 0.25, "basalt"),
         (0.75, G, "sand")]
    return p


class Quarter:
    span = plan.BARRIER_QUARTER

    def at(self, t, s):
        theta = plan.span_theta(self.span, s, t, plan.FIELD)
        return plan.point(plan.FIELD, theta, s)

    def frame(self, t, s=0.0):
        x, z = self.at(t, s)
        x1, z1 = self.at(min(1.0, t + 0.002), s)
        x0, z0 = self.at(max(0.0, t - 0.002), s)
        n = hypot(x1 - x0, z1 - z0)
        tan = ((x1 - x0) / n, (z1 - z0) / n)
        return (x, z), tan, (tan[1], -tan[0])

    def length(self, s=0.0, steps=64):
        total, last = 0.0, self.at(0.0, s)
        for i in range(1, steps + 1):
            p = self.at(i / steps, s)
            total += hypot(p[0] - last[0], p[1] - last[1])
            last = p
        return total


def barrier_quarter(mirror):
    def model(lod):
        px, pz = plan.barrier_pivot()
        m = Mason(lod, mirror=mirror, origin=(px, 0.0, pz))
        q = Quarter()
        spacing = {0: 2.0, 1: 3.0, 2: 6.0}.get(lod, 12.0)
        count = max(2, ceil(q.length() / spacing)) + 1
        prof = section(lod)
        rows = []
        for i in range(count):
            t = i / (count - 1)
            rows.append([(q.at(t, s)[0], y, q.at(t, s)[1]) for s, y, _ in prof])
        m.sweep(rows, [r for _, _, r in prof])
        if lod <= 1:
            # Bone spikes lean over the sand every 2 m (lod 0) or 4 m (lod 1).
            step = 2.0 if lod == 0 else 4.0
            spikes = int(q.length() / step)
            for k in range(spikes):
                (x, z), tan, out = q.frame((k + 0.5) / spikes)
                inward = (-out[0], -out[1])
                root = (x + inward[0] * 0.2, TOP + 0.1, z + inward[1] * 0.2)
                tip = (x + inward[0] * 0.95, TOP + 0.95, z + inward[1] * 0.95)
                tusk(m, root, tip, 0.12, 0.11, 0.015, segments=3 if lod == 0 else 2, sides=5 if lod == 0 else 4)
        if lod <= 2:
            # Short carved pilasters every ~8 m break the long run.
            piers = max(2, round(q.length() / 8.0))
            for k in range(1, piers):
                (x, z), tan, out = q.frame(k / piers)
                m.box((x, (G + TOP + 0.45) / 2, z), (0.8, TOP + 0.45 - G, 1.3), "basalt", yaw_of(tan))
        return m

    return model


def totem(lod):
    """Carved post riding the barrier; its skull faces the field (local -z)."""
    m = Mason(lod)
    m.box((0.0, (TOP + 0.15 + 3.1) / 2, 0.0), (0.62, 3.1 - TOP - 0.15, 0.62), "carved", 0.0, taper=0.85)
    m.box((0.0, 3.2, 0.0), (0.8, 0.22, 0.8), "basalt")
    skull(m, (0.0, 3.62, -0.08), (1.0, 0.0), (0.0, -1.0), 0.7, lod)
    if lod == 0:
        for side in (-1, 1):
            tusk(m, (side * 0.3, 2.2, -0.2), (side * 0.85, 3.3, -0.65), 0.15, 0.09, 0.012)
    return m


def field_gate(mirror):
    """Half field gate: a carved post and one great tusk rising to meet its mirror overhead."""

    def model(lod):
        m = Mason(lod, mirror=mirror)
        mid = plan.FIELD_POST_CENTRE
        post = plan.FIELD_POST
        m.box((0.0, (G + 0.5) / 2, 0.0), (post, 0.5 - G, post), "basalt")
        m.box((0.0, 0.5 + 1.6, 0.0), (post - 0.2, 3.2, post - 0.2), "ashlar", 0.0, taper=0.88)
        if lod <= 1:
            m.box((0.0, 2.35, 0.0), (post - 0.26, 0.8, post - 0.26), "carved")
        m.box((0.0, 3.85, 0.0), (post, 0.3, post), "basalt")
        skull(m, (0.0, 4.35, -0.35), (1.0, 0.0), (0.0, -1.0), 0.85, lod)
        if lod <= 1:
            skull(m, (0.0, 4.35, 0.35), (-1.0, 0.0), (0.0, 1.0), 0.85, lod + 1)
        if lod <= 2:
            tusk(m, (0.25, 3.6, 0.0), (mid + 0.12, 7.6, 0.0), 1.5, 0.42, 0.1,
                 segments={0: 7, 1: 5}.get(lod, 3), sides={0: 8, 1: 6}.get(lod, 4))
        if lod <= 1 and not mirror:
            m.lathe(mid, 0.0, [(6.95, 0.26), (7.15, 0.3), (7.35, 0.26)], "rope", 8)
            banner(m, (mid, 6.85, 0.0), (1.0, 0.0), (0.0, 1.0), 1.3, 2.2, BANNERS[1], lod)
        if lod <= 1:
            m.box(((post / 2 + mid) / 2, -0.02, 0.0), (mid - post / 2, 0.12, 1.3), "paving")
        return m

    return model
