"""Closed solids for wear modules: thick tubes, slabs, sweeps, lathes, superellipsoids and studs.

Every builder adds one closed two-manifold (ART-003-I01) and then `orient` makes its winding consistent and
outward, so builders never reason about face order. UVs are part-local: `u` across, `v` along; long parts
map `v` with a ping-pong wave so a strap of any length samples a short texture without a seam.
"""

from collections import deque
from math import cos, pi, sin, tau

import numpy as np
from mathutils import Vector


def arc(points):
    points = np.asarray([tuple(p) for p in points], dtype=float)
    return np.concatenate(([0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))))


def pingpong(distance, length):
    """Distance along a part mapped to v in [0, 1], mirrored every `length` metres."""
    phase = np.mod(np.asarray(distance, dtype=float) / length, 2.0)
    return np.where(phase > 1.0, 2.0 - phase, phase)


def frames(path, up=(0.0, 0.0, 1.0)):
    """(tangent, side, normal) per path point by parallel transport from `up`."""
    path = [Vector(p) for p in path]
    out = []
    normal = Vector(up)
    for i, point in enumerate(path):
        ahead = path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]
        tangent = ahead.normalized() if ahead.length > 1e-9 else Vector((0, 0, 1))
        normal = normal - tangent * normal.dot(tangent)
        if normal.length < 1e-6:
            normal = tangent.orthogonal()
        normal.normalize()
        out.append((tangent, tangent.cross(normal).normalized(), normal))
    return out


def grid_normals(grid, wrap):
    """Outward unit normals of a (rows, cols, 3) surface grid (outward = away from each row's centroid for a
    wrapped tube; along +across x along otherwise)."""
    grid = np.asarray(grid, dtype=float)
    if wrap:
        across = np.roll(grid, -1, axis=1) - np.roll(grid, 1, axis=1)
    else:
        across = np.gradient(grid, axis=1)
    along = np.gradient(grid, axis=0) if len(grid) > 1 else np.zeros_like(grid)
    normal = np.cross(across, along)
    normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-12)
    if wrap:
        outward = grid - grid.mean(axis=1, keepdims=True)
        sign = np.sign((normal * outward).sum(axis=2).sum())
        normal *= sign if sign else 1.0
    return normal


def _ids(m, grid, part, island):
    return [[m.point(tuple(p), part, island) for p in row] for row in np.asarray(grid)]


def tube(m, outer, part, thickness, island=-1, us=None, vs=None, inner_step=2):
    """A thick tube from a (rows, cols, 3) grid of closed outer rings: outer wall, an inner wall at
    `thickness` (every `inner_step` column) and rims at both ends. Returns the outer ids."""
    outer = np.asarray(outer, dtype=float)
    rows, cols = outer.shape[:2]
    step = inner_step if cols % inner_step == 0 and cols // inner_step >= 4 else 1
    normal = grid_normals(outer, True)
    thick = np.broadcast_to(np.asarray(thickness, dtype=float), (rows, cols))
    inner = (outer - normal * thick[..., None])[:, ::step]
    us = np.linspace(0.0, 1.0, cols + 1) if us is None else np.asarray(us)
    vs = np.linspace(0.0, 1.0, rows) if vs is None else np.asarray(vs)
    start = len(m.faces)
    out_ids, in_ids = _ids(m, outer, part, island), _ids(m, inner, part, island)
    m.grid(out_ids, part, us, vs, True)
    m.grid(in_ids, part, us[::step], vs, True, reverse=True)
    for row in (0, rows - 1):
        o_uv = [(us[c], vs[row]) for c in range(cols)]
        i_uv = [(us[c * step], vs[row]) for c in range(len(in_ids[row]))]
        m.zip(out_ids[row], in_ids[row], o_uv, i_uv, part, False)
    orient(m, start)
    return out_ids


def slab(m, outer, part, thickness, island=-1, us=None, vs=None, normals=None):
    """A closed slab over an open (rows, cols, 3) grid: outer face, inner face `thickness` below and a rim
    of quads around the border."""
    outer = np.asarray(outer, dtype=float)
    rows, cols = outer.shape[:2]
    normal = grid_normals(outer, False) if normals is None else np.asarray(normals)
    thick = np.broadcast_to(np.asarray(thickness, dtype=float), (rows, cols))
    inner = outer - normal * thick[..., None]
    us = np.linspace(0.0, 1.0, cols) if us is None else np.asarray(us)
    vs = np.linspace(0.0, 1.0, rows) if vs is None else np.asarray(vs)
    start = len(m.faces)
    out_ids, in_ids = _ids(m, outer, part, island), _ids(m, inner, part, island)
    m.grid(out_ids, part, us, vs, False)
    m.grid(in_ids, part, us, vs, False, reverse=True)
    border = [(0, c) for c in range(cols)] + [(r, cols - 1) for r in range(1, rows)] + \
             [(rows - 1, c) for c in range(cols - 2, -1, -1)] + [(r, 0) for r in range(rows - 2, 0, -1)]
    for k in range(len(border)):
        (r0, c0), (r1, c1) = border[k], border[(k + 1) % len(border)]
        ids = [out_ids[r0][c0], out_ids[r1][c1], in_ids[r1][c1], in_ids[r0][c0]]
        uv = [(us[c0], vs[r0]), (us[c1], vs[r1]), (us[c1], vs[r1]), (us[c0], vs[r0])]
        m.face(ids, uv, part)
    orient(m, start)
    return out_ids


def sweep(m, stations, profile, part, island=-1, vs=None, caps=True):
    """Sweep a closed 2D `profile` [(x, y)] along stations [(centre, x axis, y axis, scale)], capped with
    fans. `vs` gives one local v per station (default: by arc length over [0, 1])."""
    count = len(profile)
    rings = []
    for centre, x_axis, y_axis, scale in stations:
        sx, sy = (scale, scale) if np.isscalar(scale) else scale
        rings.append([Vector(centre) + Vector(x_axis) * (px * sx) + Vector(y_axis) * (py * sy) for px, py in profile])
    vs = np.linspace(0.0, 1.0, len(stations)) if vs is None else np.asarray(vs)
    us = np.linspace(0.0, 1.0, count + 1)
    start = len(m.faces)
    ids = [[m.point(p, part, island) for p in ring] for ring in rings]
    m.grid(ids, part, us, vs, True)
    if caps:
        for k, v in ((0, vs[0]), (len(ids) - 1, vs[-1])):
            centre = m.point(Vector(stations[k][0]), part, island)
            m.fan(ids[k], centre, [(us[i], v) for i in range(count)], (0.5, v), part, False)
    orient(m, start)
    return ids


def lathe(m, origin, axis, ref, profile, segments, part, island=-1, vs=None):
    """A solid of revolution: `profile` [(radius, height)] from one end to the other around `axis`; a zero
    radius at an end becomes a pole, any other end a fan cap."""
    origin, axis = Vector(origin), Vector(axis).normalized()
    ref = (Vector(ref) - axis * Vector(ref).dot(axis)).normalized()
    side = axis.cross(ref)
    vs = np.linspace(0.0, 1.0, len(profile)) if vs is None else np.asarray(vs)
    us = np.linspace(0.0, 1.0, segments + 1)
    start = len(m.faces)
    rings, poles = [], {}
    for k, (radius, height) in enumerate(profile):
        centre = origin + axis * height
        if radius <= 1e-7:
            poles[k] = m.point(centre, part, island)
            continue
        rings.append((k, [m.point(centre + (ref * cos(tau * i / segments) + side * sin(tau * i / segments)) * radius,
                                  part, island) for i in range(segments)]))
    for (k0, ring0), (k1, ring1) in zip(rings, rings[1:]):
        m.grid([ring0, ring1], part, us, [vs[k0], vs[k1]], True)
    for end, (k, ring) in ((0, rings[0]), (len(profile) - 1, rings[-1])):
        pole = poles.get(end)
        if pole is None:
            pole = m.point(origin + axis * profile[end][1], part, island)
        m.fan(ring, pole, [(us[i], vs[k]) for i in range(segments)], (0.5, vs[end]), part, False)
    orient(m, start)
    return rings


def blob(m, centre, axes, part, island=-1, rows=8, cols=12, power=2.0, shape=None):
    """A superellipsoid around `centre` with half-axes `axes` (x, y, z Vectors); `power` > 2 squares it off.
    `shape(u, v)` may scale the radius (u around, v pole to pole in [0, 1])."""
    centre = Vector(centre)
    ax, ay, az = (Vector(a) for a in axes)
    exponent = 2.0 / power
    start = len(m.faces)
    rings = []
    for r in range(1, rows):
        v = r / rows
        theta = pi * v
        st, ct = sin(theta), cos(theta)
        ring = []
        for c in range(cols):
            phi = tau * c / cols
            sp, cp = sin(phi), cos(phi)
            x = np.sign(st) * abs(st) ** exponent * np.sign(cp) * abs(cp) ** exponent
            y = np.sign(st) * abs(st) ** exponent * np.sign(sp) * abs(sp) ** exponent
            z = np.sign(ct) * abs(ct) ** exponent
            scale = shape(c / cols, v) if shape else 1.0
            ring.append(m.point(centre + (ax * x + ay * y) * scale + az * z, part, island))
        rings.append(ring)
    us = np.linspace(0.0, 1.0, cols + 1)
    vs = [r / rows for r in range(1, rows)]
    m.grid(rings, part, us, vs, True)
    top = m.point(centre + az, part, island)
    bottom = m.point(centre - az, part, island)
    m.fan(rings[0], top, [(us[c], vs[0]) for c in range(cols)], (0.5, 0.0), part, False)
    m.fan(rings[-1], bottom, [(us[c], vs[-1]) for c in range(cols)], (0.5, 1.0), part, False)
    orient(m, start)
    return rings


def stud(m, centre, normal, radius, height, part, island=-1, segments=8):
    """A small dome (rivet, stud) whose base sits a little under `centre` along `normal`."""
    normal = Vector(normal).normalized()
    base = Vector(centre) - normal * height * 0.6
    profile = [(radius * 0.92, 0.0), (radius, height * 0.35), (radius * 0.8, height * 0.85), (radius * 0.35, height * 1.05),
               (0.0, height * 1.1)]
    return lathe(m, base, normal, normal.orthogonal(), profile, segments, part, island)


def orient(m, start):
    """Make the winding of the faces added since `start` consistent and outward (positive volume)."""
    faces = list(range(start, len(m.faces)))
    edges = {}
    for f in faces:
        face = m.faces[f]
        for k in range(len(face)):
            edges.setdefault(frozenset((face[k], face[(k + 1) % len(face)])), []).append(f)
    seen = set()
    for seed in faces:
        if seed in seen:
            continue
        component = _consistent(m, seed, edges, seen)
        if _volume(m, component) < 0:
            for f in component:
                _flip(m, f)


def _directed(face):
    return {(face[k], face[(k + 1) % len(face)]) for k in range(len(face))}


def _consistent(m, seed, edges, seen):
    queue, component = deque([seed]), [seed]
    seen.add(seed)
    while queue:
        f = queue.popleft()
        mine = _directed(m.faces[f])
        for a, b in mine:
            for g in edges[frozenset((a, b))]:
                if g in seen:
                    continue
                if (a, b) in _directed(m.faces[g]):
                    _flip(m, g)
                seen.add(g)
                component.append(g)
                queue.append(g)
    return component


def _flip(m, f):
    m.faces[f] = tuple(reversed(m.faces[f]))
    m.face_uv[f] = list(reversed(m.face_uv[f]))


def _volume(m, faces):
    total = 0.0
    for f in faces:
        ids = m.faces[f]
        p0 = m.points[ids[0]]
        for k in range(1, len(ids) - 1):
            total += p0.dot(m.points[ids[k]].cross(m.points[ids[k + 1]]))
    return total
