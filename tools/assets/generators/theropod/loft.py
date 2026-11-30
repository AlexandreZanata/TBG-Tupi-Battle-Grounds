"""Shared quad-loft primitives and seam-free branch roots (ART-003)."""

from math import cos, sin, tau

from mathutils import Vector


def ring(mesh, center, across, depth, count, axes, phase=0, side=1):
    """Create one closed cross section in the named coordinate plane."""
    verts = []
    for index in range(count):
        angle = phase + index * tau / count
        point = list(center)
        point[axes[0]] += side * across * cos(angle)
        point[axes[1]] += depth * sin(angle)
        verts.append(mesh.verts.new(point))
    return verts


def bridge(mesh, first, second, omit=()):
    """Loft matching cross sections, reserving windows for a welded limb."""
    for index, vertex in enumerate(first):
        if index in omit:
            continue
        next_index = (index + 1) % len(first)
        mesh.faces.new((vertex, first[next_index], second[next_index], second[index]))


def branch_border(rings, start, sector, side):
    """Return the ordered eight-edge perimeter of an open two-by-two window."""
    pairs = ((0, 0), (0, 1), (0, 2), (1, 2), (2, 2), (2, 1), (2, 0), (1, 0))
    return [rings[start + row][(sector + side * offset) % len(rings[start])]
            for row, offset in pairs]


def cap(mesh, vertices, point=None):
    """Close a loft with a fixed fan. Deforming regions stay quads."""
    center = mesh.verts.new(point if point is not None else
                            sum((vertex.co for vertex in vertices), Vector()) / len(vertices))
    for index, vertex in enumerate(vertices):
        mesh.faces.new((vertex, vertices[(index + 1) % len(vertices)], center))
    return center
