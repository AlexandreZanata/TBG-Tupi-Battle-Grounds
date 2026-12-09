"""Shared ancestral ornaments: horned skulls, tusks, fang merlons, fire bowls and banners.

Every helper takes a Mason and points in the game frame (x, y, z); `tan` and `fwd` are
unit (x, z) directions along the piece and toward the viewer the ornament faces.
"""

from math import atan2, cos, pi, sin

BANNERS = ("ochre", "madder", "teal")


def yaw_of(tan):
    """Box yaw that turns local +x onto the (x, z) direction `tan`."""
    return atan2(-tan[1], tan[0])


def _off(base, tan, fwd, a, up, b):
    return (base[0] + tan[0] * a + fwd[0] * b, base[1] + up, base[2] + tan[1] * a + fwd[1] * b)


def skull(m, base, tan, fwd, size, lod=0):
    """Horned skull boss in bone: cranium, snout, brow horns curling forward and dark sockets."""
    yaw = yaw_of(tan)
    m.box(_off(base, tan, fwd, 0, 0, 0.05 * size), (size, size * 0.62, size * 0.5), "bone", yaw, taper=0.85)
    m.box(_off(base, tan, fwd, 0, -size * 0.12, size * 0.42), (size * 0.5, size * 0.4, size * 0.5), "bone", yaw,
          taper=0.8)
    if lod >= 2:
        return
    sides = 6 if lod == 0 else 4
    for side in (-1, 1):
        root = _off(base, tan, fwd, side * size * 0.42, size * 0.15, 0)
        mid = _off(base, tan, fwd, side * size * 0.72, size * 0.55, 0.1 * size)
        tip = _off(base, tan, fwd, side * size * 0.78, size * 0.85, 0.55 * size)
        m.tube([root, mid, tip], [size * 0.13, size * 0.08, size * 0.015], "bone", sides)
        if lod == 0:
            eye = _off(base, tan, fwd, side * size * 0.2, size * 0.12, 0.05 * size + size * 0.25 + 0.01)
            m.box(eye, (size * 0.16, size * 0.14, 0.04), "shadow", yaw)


def tusk(m, root, tip, lift, r0, r1, region="bone", segments=5, sides=6):
    """Curved tusk or rib from `root` to `tip`, bowed upward by `lift` metres at mid-length."""
    pts, radii = [], []
    for i in range(segments + 1):
        t = i / segments
        bow = sin(pi * t) * lift
        pts.append((root[0] + (tip[0] - root[0]) * t, root[1] + (tip[1] - root[1]) * t + bow,
                    root[2] + (tip[2] - root[2]) * t))
        radii.append(r0 + (r1 - r0) * t ** 1.3)
    m.tube(pts, radii, region, sides)


def fang(m, origin, tan, fwd, c, width, height, d0, d1, region="basalt", hook=0.0):
    """A fang merlon: flat-sided spike with a slight hooked tip, standing on `origin`."""
    w = width / 2
    poly = [(c - w, 0.0), (c + w, 0.0), (c + w * 0.92, height * 0.46), (c + w * 0.4 + hook, height * 0.77),
            (c + hook * 1.6, height), (c - w * 0.4 + hook, height * 0.77), (c - w * 0.92, height * 0.46)]
    m.prism(poly, origin, tan, fwd, d0, d1, region)


def fire_bowl(m, x, y, z, radius, lod=0, stone="basalt", flame=1.0):
    """Stone fire bowl with an ember bed and an emissive flame cone (no light; the flame glows)."""
    sides = 12 if lod == 0 else (8 if lod == 1 else 6)
    r = radius
    m.lathe(x, z, [(0.0, r * 0.45), (r * 0.25, r * 0.4), (r * 0.42, r * 0.95), (r * 0.62, r * 1.05),
                   (r * 0.7, r * 0.98)], stone, sides, y0=y)
    # The coal bed crowns the rim so its glowing cracks show above the bowl's lid.
    m.lathe(x, z, [(r * 0.68, r * 0.93), (r * 0.7 + 0.05, r * 0.86)], "ember", sides, y0=y)
    fs = max(5, sides - 2)
    h = r * 1.6 * flame
    base = r * 0.7 + 0.04
    m.lathe(x, z, [(base, r * 0.75), (base + h * 0.3, r * 0.6), (base + h * 0.7, r * 0.25), (base + h, 0.0)], "fire",
            fs, y0=y)
    if lod == 0:
        # A second, offset tongue keeps the silhouette from reading as a cone.
        m.lathe(x + r * 0.22, z - r * 0.15, [(base, r * 0.32), (base + h * 0.5, r * 0.22), (base + h * 0.85, 0.0)],
                "fire", 5, y0=y)


def banner(m, top, tan, fwd, width, height, cloth, lod=0, pole=True):
    """Hanging cloth with a swallow-tail hem from a bronze rod centred at `top` (rod height)."""
    w, h = width / 2, height
    if lod == 0:
        poly = [(-w, 0.25 * h / 2), (-w * 0.3, 0.0), (0.0, 0.12 * h), (w * 0.3, 0.0), (w, 0.25 * h / 2), (w, h),
                (-w, h)]
    else:
        poly = [(-w, 0.0), (w, 0.0), (w, h), (-w, h)]
    origin = (top[0], top[1] - 0.06 - h, top[2])
    m.prism(poly, origin, tan, fwd, -0.03, 0.03, cloth, tile=(width, h))
    if pole:
        m.box((top[0], top[1], top[2]), (width + 0.35, 0.08, 0.08), "bronze", yaw_of(tan))


def plinth(m, x, z, width, depth, height, yaw=0.0, lod=0, carved=True):
    """Stepped stone plinth with a basalt foot below grade and a carved band at lod 0-1."""
    m.box((x, (height - 0.6) / 2 - 0.0, z), (width + 0.4, height + 0.6, depth + 0.4), "basalt", yaw)
    m.box((x, height + 0.15, z), (width, 0.3, depth), "ashlar", yaw)
    if carved and lod <= 1:
        m.box((x, height * 0.5, z), (width + 0.46, min(0.9, height * 0.6), depth + 0.46), "carved", yaw)


def ring_points(cx, cz, radius, count, phase=0.0):
    return [(cx + radius * cos(phase + 2 * pi * k / count), cz + radius * sin(phase + 2 * pi * k / count))
            for k in range(count)]
