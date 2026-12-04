"""Open work-hat crown and rolled braided brim, fitted above the grower's brows."""

from math import sin, cos, tau


def build(p):
    # The first section is the hidden inside apex. The section goes to the brim edge and returns over the roof.
    profile = [
        (0.020, 0.023, 1.766),
        (0.075, 0.086, 1.756),
        (0.087, 0.096, 1.704),
        (0.123, 0.132, 1.702),
        (0.176, 0.178, 1.696),
        (0.198, 0.189, 1.696),
        (0.201, 0.192, 1.699),
        (0.198, 0.189, 1.703),
        (0.177, 0.176, 1.704),
        (0.121, 0.128, 1.709),
        (0.109, 0.116, 1.710),
        (0.110, 0.116, 1.718),
        (0.103, 0.112, 1.759),
        (0.089, 0.098, 1.781),
        (0.063, 0.074, 1.795),
        (0.024, 0.032, 1.801),
    ]
    count = 24 * p.detail
    rows = []
    for rx, ry, z in profile:
        ring = []
        for i in range(count):
            a = tau * i / count
            brim = max(0, (rx - 0.118) / (0.201 - 0.118))
            curl = (0.018 * max(0, cos(a)) + 0.005 * sin(2 * a + 0.5) - 0.003) * brim
            ring.append(p.point((rx * sin(a), 0.008 - ry * cos(a), z + curl), "head"))
        rows.append(ring)
    for i, (lo, hi) in enumerate(zip(rows, rows[1:])):
        p.grid([lo, hi], "leather" if i == 10 else "straw")
    p.cap(rows[0], "hair", True)
    p.cap(rows[-1], "straw", False)


def driver_cap(p):
    """A short leather visor tilts above the eyes; the segmented crown follows the skull."""
    n = 18 * p.detail
    crown = []
    for rx, ry, z in (
        (0.097, 0.109, 1.695),
        (0.101, 0.112, 1.705),
        (0.106, 0.114, 1.719),
        (0.097, 0.107, 1.744),
        (0.076, 0.089, 1.765),
        (0.033, 0.044, 1.777),
    ):
        crown.append(
            [
                p.point(
                    (rx * sin(a), 0.007 - ry * cos(a), z - 0.011 * (1 - max(0, cos(a))) if z < 1.71 else z),
                    "head",
                )
                for a in [i * tau / n for i in range(n)]
            ]
        )
    p.grid(crown, "leather")
    p.cap(crown[0], "trim", True)
    p.cap(crown[-1], "leather", False)
    top = []
    bottom = []
    for extension in (0, 0.5, 1):
        row = []
        other = []
        for i in range(11):
            # A short peak that dips over the eyes, narrower than a modern cap's wraparound brim.
            a = (i / 10 - 0.5) * 2.05
            c = cos(a)
            s = sin(a)
            pos = (
                s * (0.097 + 0.010 * extension),
                0.006 - c * (0.105 + 0.050 * extension),
                1.704 - 0.004 * extension * c - 0.006 * s * s,
            )
            row.append(p.point(pos, "head"))
            other.append(p.point((pos[0], pos[1], pos[2] - 0.0035), "head"))
        top.append(row)
        bottom.append(other)
    p.grid(top, "leather", wrap=False, reverse=True)
    p.grid(bottom, "leather", wrap=False)
    rim = top[0] + [row[-1] for row in top[1:]] + top[-1][-2::-1] + [top[1][0]]
    lower = bottom[0] + [row[-1] for row in bottom[1:]] + bottom[-1][-2::-1] + [bottom[1][0]]
    p.grid([rim, lower], "trim", reverse=False)
