"""Model the neutral presentation shorts used in the exterior render."""

from math import cos, pi, sin


def shorts_mesh():
    steps = 24
    bridge = 8
    vertices = []
    faces = []

    def point(x, y, z):
        vertices.append((x, y, z))
        return len(vertices) - 1

    def connect(previous, current, reverse=False):
        for i, before in enumerate(previous):
            j = (i + 1) % len(previous)
            quad = (before, previous[j], current[j], current[i])
            faces.append(tuple(reversed(quad)) if reverse else quad)

    def waist(z, rx, front, back):
        ring = []
        for i in range(2 * steps):
            phase = pi * i / steps
            c = cos(phase)
            ring.append(point(rx * sin(phase), -c * (front if c >= 0 else back), z))
        return ring

    top = waist(0.969, 0.174, 0.138, 0.112)
    belt = waist(0.943, 0.178, 0.140, 0.119)
    hips = waist(0.867, 0.192, 0.151, 0.120)
    connect(top, belt)
    connect(belt, hips)

    seam = [point(0.0, 0.120 - 0.271 * t / bridge,
                  0.867 - 0.113 * sin(pi * t / bridge)**0.63)
            for t in range(1, bridge)]
    for side in (1, -1):
        outer = (hips[:steps + 1] if side == 1 else [hips[0], *reversed(hips[steps:])])
        previous = [*outer, *seam]
        for z, x, rx, front, back in (
            (0.785, 0.094, 0.092, 0.133, 0.101),
            (0.738, 0.092, 0.090, 0.121, 0.096),
            (0.704, 0.090, 0.088, 0.119, 0.094),
        ):
            ring = []
            for i in range(steps + bridge):
                angle = -pi / 4 + (3 * pi / 2) * i / steps
                c = cos(angle)
                ring.append(point(side * (x + rx * sin(angle)),
                                  -c * (front if c >= 0 else back), z))
            connect(previous, ring, reverse=side < 0)
            previous = ring
    return vertices, faces
