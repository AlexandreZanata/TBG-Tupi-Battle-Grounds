"""Trims: cords and rope loops, straps that lie on the body, buckles, knots and rivet rows."""

from math import cos, pi, sin, tau

import numpy as np
from mathutils import Vector

from .. import shapes
from ..shapes import arc, frames, pingpong


def circle(sides, radius=1.0):
    return [(radius * cos(tau * k / sides), radius * sin(tau * k / sides)) for k in range(sides)]


def rect(width, height, bevel=0.25):
    """A bevelled rectangle profile (8 points) of the given full width and height."""
    w, h = width / 2, height / 2
    b = min(w, h) * bevel
    return [(w, h - b), (w - b, h), (-w + b, h), (-w, h - b), (-w, -h + b), (-w + b, -h), (w - b, -h), (w, -h + b)]


def loop(m, points, profile, part, island=-1, normals=None, repeat=0.25):
    """A closed sweep (torus-like) of `profile` [(x, y)] around a closed path; y follows `normals`."""
    points = [Vector(p) for p in points]
    count = len(points)
    rings = []
    for i, point in enumerate(points):
        tangent = (points[(i + 1) % count] - points[i - 1]).normalized()
        up = Vector(normals[i]) if normals is not None else Vector((0, 0, 1))
        up = (up - tangent * up.dot(tangent)).normalized()
        side = tangent.cross(up)
        rings.append([m.point(point + side * px + up * py, part, island) for px, py in profile])
    distance = arc(points + points[:1])
    vs = pingpong(distance, repeat)
    us = np.linspace(0.0, 1.0, len(profile) + 1)
    start = len(m.faces)
    m.grid(rings + rings[:1], part, us, vs, True)
    shapes.orient(m, start)
    return rings


def cord(m, points, radius, part, island=-1, sides=6, taper=0.0, repeat=0.2):
    """An open, capped cord along a path; `taper` thins it toward the end."""
    stations = []
    for k, (point, (tangent, side, normal)) in enumerate(zip(points, frames(points))):
        scale = radius * (1 - taper * k / max(len(points) - 1, 1))
        stations.append((point, side, normal, scale))
    vs = pingpong(arc(points), repeat)
    return shapes.sweep(m, stations, circle(sides), part, island, vs=vs)


def strap(m, points, normals, width, thickness, part, island=-1, repeat=0.3, profile=None):
    """A flat strap along a path whose broad face lies on the given outward normals (`profile`: a unit
    cross-section, bevelled by default; `box(1, 1)` halves the triangles)."""
    stations = []
    for i, point in enumerate(points):
        ahead = Vector(points[min(i + 1, len(points) - 1)]) - Vector(points[max(i - 1, 0)])
        tangent = ahead.normalized()
        up = Vector(normals[i])
        up = (up - tangent * up.dot(tangent)).normalized()
        stations.append((Vector(point) + up * thickness * 0.5, tangent.cross(up), up, (width, thickness)))
    vs = pingpong(arc(points), repeat)
    return shapes.sweep(m, stations, profile or rect(1.0, 1.0, 0.18), part, island, vs=vs)


def buckle(m, centre, normal, along, size, part, island=-1, bar=0.004):
    """A rectangular buckle frame with a centre pin, lying on `normal`, its long side across `along`."""
    normal, along = Vector(normal).normalized(), Vector(along).normalized()
    across = normal.cross(along).normalized()
    w, h = size
    corners = [Vector(centre) + across * (sx * w / 2) + along * (sy * h / 2)
               for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    path = []
    for a, b in zip(corners, corners[1:] + corners[:1]):
        path += [a + (b - a) * t for t in (0.0, 0.5)]
    loop(m, path, circle(4, bar * 0.75), part, island, normals=[normal] * len(path))
    pin = [Vector(centre) - along * h * 0.45, Vector(centre) + along * h * 0.55]
    cord(m, pin, bar * 0.45, part, island, sides=4)


def rivets(m, points, normals, radius, part, island_for=None):
    """A small dome per point; `island_for(i)` gives its rigid island (default: its own)."""
    for i, (point, normal) in enumerate(zip(points, normals)):
        island = island_for(i) if island_for else m.island()
        shapes.stud(m, point, normal, radius, radius * 0.7, part, island)


def knot(m, centre, normal, size, part, island=-1):
    """A tied knot: a squashed blob with two short hanging tails."""
    normal = Vector(normal).normalized()
    side = normal.cross(Vector((0, 0, 1))).normalized()
    up = side.cross(normal).normalized()
    shapes.blob(m, centre + normal * size * 0.3, (side * size * 1.2, up * size, normal * size * 0.8), part, island,
                rows=5, cols=8)
    for lean in (-1.0, 1.0):
        tail = [centre + normal * size * 0.4 + side * lean * size * 0.4 - up * size * (0.5 + k * 1.1) +
                side * lean * size * 0.25 * k for k in range(5)]
        cord(m, tail, size * 0.32, part, island, sides=5, taper=0.4)


def row_path(grid, z, lift=0.0):
    """A closed path around a torso grid at height `z` (each column cut at its own height), lifted outward
    by `lift`, and its outward normals."""
    grid = np.asarray(grid)
    row = []
    for c in range(grid.shape[1]):
        column = grid[:, c]
        order = np.argsort(column[:, 2])
        row.append([np.interp(z, column[order, 2], column[order, k]) for k in range(3)])
    row = np.array(row)
    centre = row.mean(axis=0)
    out = row - centre
    out[:, 2] = 0
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    return [Vector(p) for p in row + out * lift], [Vector(n) for n in out]


def hang(start, length, steps=6, sway=(0.0, 0.0)):
    """A short hanging path from `start` (straight down with an optional sideways sway)."""
    start = Vector(start)
    return [start + Vector((sway[0] * t, sway[1] * t, -length * t)) for t in np.linspace(0.0, 1.0, steps)]


def unit(vector):
    return Vector(vector).normalized()


def angle_vector(angle):
    """Horizontal direction at a torso column angle (pi = back, 2pi = front)."""
    return Vector((sin(angle), -cos(angle), 0.0))


HALF = pi / 2  # quarter turn of a torso column angle


def band(m, ring, width, thickness, part, island=-1, lift=0.0):
    """A flat band around a closed ring of points (a strap around a cuff, a wrap around a limb)."""
    ring = [Vector(tuple(p)) for p in ring]
    centre = sum(ring, Vector()) / len(ring)
    normals = [(p - centre).normalized() for p in ring]
    points = [p + n * (lift + thickness / 2) for p, n in zip(ring, normals)]
    return loop(m, points, box(width, thickness), part, island, normals=normals)


def box(width, height):
    """A plain rectangle profile (4 points) of the given full width and height."""
    w, h = width / 2, height / 2
    return [(w, h), (-w, h), (-w, -h), (w, -h)]


def front_index(points, lean=0.0):
    """Index of the ring point most to the front (-Y), leaning toward +X (`lean` > 0) or -X."""
    return min(range(len(points)), key=lambda i: points[i][1] - lean * points[i][0])
