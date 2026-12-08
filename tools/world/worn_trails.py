"""Worn-trail routes as the client draws them, for content generators (ADR-0069).

A faithful port of `tbg_world_core::navigation::NavGrid::route` (25 cm cells, weighted octile
A*, open-cell snapping, string pulling with `line_clear`) and of the client's worn-trail goals
(`tbg-world-client/src/game/world_layout/geometry.rs`): from a region's default spawn pad to
the center of each passage trigger, planned for a 150 cm footprint. Generators use it to keep
roadside herds beside the main routes and predators away from them; the Rust contract test
`adr0069_frontier_fauna_contract.rs` re-checks the same rule with the real `NavGrid`.

Coordinates are region centimetres, rectangles are closed (`min <= value <= max`).
"""

import heapq
from math import isqrt

CELL_CM = 25
TRAIL_EXTENT_CM = 150
LINE_SAMPLE_CM = 10
MAX_EXPANDED = 30_000
SNAP_CELLS = 48
NEIGHBORS = (
    (1, 0, 10),
    (-1, 0, 10),
    (0, 1, 10),
    (0, -1, 10),
    (1, 1, 14),
    (1, -1, 14),
    (-1, 1, 14),
    (-1, -1, 14),
)


def rect_tuple(r):
    return (r["min_x_cm"], r["min_z_cm"], r["max_x_cm"], r["max_z_cm"])


def center(r):
    x0, z0, x1, z1 = rect_tuple(r)
    return ((x0 + x1) // 2, (z0 + z1) // 2)


def intersects(a, b):
    return a[0] <= b[2] and a[1] <= b[3] and b[0] <= a[2] and b[1] <= a[3]


def contains(outer, inner):
    return outer[0] <= inner[0] and outer[1] <= inner[1] and inner[2] <= outer[2] and inner[3] <= outer[3]


def _trunc_div(a, b):
    """Integer division rounding toward zero, as Rust's `i64 /`."""
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b > 0) else -q


class Region:
    """The walkable model of one region document: bounds minus obstacles and water."""

    def __init__(self, doc):
        self.doc = doc
        self.bounds = rect_tuple(doc["bounds"])
        self.solids = [rect_tuple(r) for r in doc.get("obstacles", []) + doc.get("water", [])]

    def walkable(self, x, z, extent):
        area = (x - extent, z - extent, x + extent, z + extent)
        return contains(self.bounds, area) and not any(intersects(s, area) for s in self.solids)

    def line_clear(self, a, b, extent):
        dx, dz = b[0] - a[0], b[1] - a[1]
        samples = max(max(abs(dx), abs(dz)) // LINE_SAMPLE_CM, 1)
        for step in range(samples + 1):
            x = a[0] + _trunc_div(dx * step, samples)
            z = a[1] + _trunc_div(dz * step, samples)
            if not self.walkable(x, z, extent):
                return False
        return True


class NavGrid:
    def __init__(self, region, extent=TRAIL_EXTENT_CM):
        self.region = region
        self.extent = extent
        x0, z0, x1, z1 = region.bounds
        self.ox, self.oz = x0, z0
        self.width = (x1 - x0) // CELL_CM + 1
        self.height = (z1 - z0) // CELL_CM + 1
        self.open = bytearray(b"\x01") * (self.width * self.height)
        reach = extent + CELL_CM
        bands = [
            ((x0, z0), (x1, z0 + reach)),
            ((x0, z1 - reach), (x1, z1)),
            ((x0, z0), (x0 + reach, z1)),
            ((x1 - reach, z0), (x1, z1)),
        ]
        bands += [((s[0] - reach, s[1] - reach), (s[2] + reach, s[3] + reach)) for s in region.solids]
        for low, high in bands:
            lx, lz = self.clamped(low)
            hx, hz = self.clamped(high)
            for cz in range(lz, hz + 1):
                for cx in range(lx, hx + 1):
                    px, pz = self.cell_center((cx, cz))
                    self.open[cz * self.width + cx] = 1 if region.walkable(px, pz, extent) else 0

    def clamped(self, p):
        cx = min(max((p[0] - self.ox) // CELL_CM, 0), self.width - 1)
        cz = min(max((p[1] - self.oz) // CELL_CM, 0), self.height - 1)
        return (cx, cz)

    def cell(self, p):
        c = self.clamped(p)
        inside = (p[0] - self.ox) // CELL_CM == c[0] and (p[1] - self.oz) // CELL_CM == c[1]
        return c if inside else None

    def cell_center(self, c):
        return (self.ox + c[0] * CELL_CM + CELL_CM // 2, self.oz + c[1] * CELL_CM + CELL_CM // 2)

    def free(self, c):
        return 0 <= c[0] < self.width and 0 <= c[1] < self.height and self.open[c[1] * self.width + c[0]] == 1

    def nearest_open(self, c):
        for ring in range(SNAP_CELLS + 1):
            best = None
            for dx in range(-ring, ring + 1):
                for dz in range(-ring, ring + 1):
                    if abs(dx) != ring and abs(dz) != ring:
                        continue
                    cand = (c[0] + dx, c[1] + dz)
                    if not self.free(cand):
                        continue
                    key = (dx * dx + dz * dz, cand)
                    if best is None or key < best:
                        best = key
            if best is not None:
                return best[1]
        return None

    def goal_cell(self, to, start):
        own = self.cell(to)
        if own is not None and self.free(own):
            return own
        c = self.clamped(to)
        nearest = self.nearest_open(c)
        if nearest is None:
            return None

        def reach(cell):
            at = self.cell_center(cell)
            return (at[0] - to[0]) ** 2 + (at[1] - to[1]) ** 2

        limit = (isqrt(reach(nearest)) + CELL_CM) ** 2
        rings = isqrt(limit) // CELL_CM + 2
        cands = [
            (c[0] + dx, c[1] + dz)
            for dx in range(-rings, rings + 1)
            for dz in range(-rings, rings + 1)
            if self.free((c[0] + dx, c[1] + dz))
        ]
        cands = [cell for cell in cands if reach(cell) <= limit]
        return min(cands, key=lambda cell: (octile(cell, start), cell)) if cands else None

    def search(self, start, goal):
        w = self.width
        cost = {}
        parent = {}
        closed = set()
        si = start[1] * w + start[0]
        cost[si] = 0
        parent[si] = None
        frontier = [(2 * octile(start, goal), si)]
        best = (octile(start, goal), si)
        expanded = 0
        while frontier:
            _, index = heapq.heappop(frontier)
            if index in closed:
                continue
            closed.add(index)
            cell = (index % w, index // w)
            if cell == goal:
                return self.unwind(parent, index), True
            best = min(best, (octile(cell, goal), index))
            expanded += 1
            if expanded > MAX_EXPANDED:
                break
            for dx, dz, step in NEIGHBORS:
                nxt = (cell[0] + dx, cell[1] + dz)
                if not self.free(nxt) or (
                    dx != 0 and dz != 0 and (not self.free((cell[0] + dx, cell[1])) or not self.free((cell[0], cell[1] + dz)))
                ):
                    continue
                ni = nxt[1] * w + nxt[0]
                nc = cost[index] + step
                if ni in closed or (ni in cost and cost[ni] <= nc):
                    continue
                cost[ni] = nc
                parent[ni] = index
                heapq.heappush(frontier, (nc + 2 * octile(nxt, goal), ni))
        return self.unwind(parent, best[1]), False

    def unwind(self, parent, index):
        w = self.width
        cells = [(index % w, index // w)]
        while parent.get(index) is not None:
            index = parent[index]
            cells.append((index % w, index // w))
        cells.reverse()
        return cells

    def route(self, start, to):
        region, extent = self.region, self.extent
        if region.line_clear(start, to, extent):
            return [to]
        s = self.nearest_open(self.clamped(start))
        if s is None:
            return None
        goal = self.goal_cell(to, s)
        if goal is None:
            return None
        cells, complete = self.search(s, goal)
        points = [self.cell_center(c) for c in cells]
        if complete and self.cell(to) == goal:
            points[-1] = to
        return pull(start, points, lambda a, b: region.line_clear(a, b, extent))


def octile(a, b):
    dx, dz = abs(a[0] - b[0]), abs(a[1] - b[1])
    return 10 * max(dx, dz) + 4 * min(dx, dz)


def pull(start, points, clear):
    route = []
    anchor = start
    index = 0
    last = max(len(points) - 1, 0)
    while index < len(points):
        if clear(anchor, points[last]):
            furthest = last
        else:
            low, high, stride = index, last, 1
            while index + stride < high:
                if clear(anchor, points[index + stride]):
                    low = index + stride
                    stride *= 2
                else:
                    high = index + stride
            while high - low > 1:
                middle = (low + high) // 2
                if clear(anchor, points[middle]):
                    low = middle
                else:
                    high = middle
            furthest = low
        route.append(points[furthest])
        anchor = points[furthest]
        index = furthest + 1
    return route


def default_spawn(doc):
    pad = next(p for p in doc["spawn_pads"] if p["id"] == doc["default_spawn_pad"])
    return center(pad["bounds"])


def main_routes(doc):
    """Polylines from the default spawn to every passage, as the client's worn trails."""
    region = Region(doc)
    grid = NavGrid(region)
    start = default_spawn(doc)
    routes = []
    for passage in doc.get("passages", []):
        route = grid.route(start, center(passage["trigger"]))
        if route is not None:
            routes.append([start] + route)
    return routes


def point_segment_cm(p, a, b):
    ax, az = a
    bx, bz = b
    dx, dz = bx - ax, bz - az
    length = dx * dx + dz * dz
    if length == 0:
        return ((p[0] - ax) ** 2 + (p[1] - az) ** 2) ** 0.5
    t = max(0.0, min(1.0, ((p[0] - ax) * dx + (p[1] - az) * dz) / length))
    return ((p[0] - ax - t * dx) ** 2 + (p[1] - az - t * dz) ** 2) ** 0.5


def route_distance_cm(p, routes):
    """Distance from `p` to the nearest point of any route polyline."""
    best = float("inf")
    for route in routes:
        if len(route) == 1:
            best = min(best, point_segment_cm(p, route[0], route[0]))
        for a, b in zip(route, route[1:]):
            best = min(best, point_segment_cm(p, a, b))
    return best
