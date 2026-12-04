"""Shared bow parts (ART-015): braced stave, string blended between limbs and nock, nocked arrow.

Authoring space is Blender's (+Z up, target toward -Y, weapon-left +X); the
archer stands at +Y. A `BowLayout` holds the braced stave's centerline and
the canonical full draw: the string translates +Y by `draw` while each limb
rotates about its pivot at the riser fade by `limb_angle` (negative about +X
for the upper limb, positive for the lower). The string's intermediate rings
take the blend weight that keeps each half straight at full draw.
"""

from dataclasses import dataclass, field
from math import radians

from mathutils import Matrix, Vector

from .weapon_geometry import Part, X, Y, Z, extrude, frame, loft, ring_ellipse


def smoothstep(edge0, edge1, value):
    t = min(max((value - edge0) / (edge1 - edge0), 0.0), 1.0)
    return t * t * (3.0 - 2.0 * t)


@dataclass
class BowLayout:
    """Geometry shared by a bow's parts. Heights `h` are measured from the bow center."""

    grip: Vector                 # stave centerline at the palm height
    center_z: float              # bow center (arrow pass) height
    stations: list               # [(h, half_width, half_depth, offset_y)] lower tip -> upper tip
    pivots: tuple                # (lower h, upper h) of the limb pivots at the fades
    bend: float                  # length past a pivot over which the limb weight rises 0 -> 1
    nock: Vector                 # arrow nock on the string at brace
    tip_lower: Vector = None     # string attachment points at brace
    tip_upper: Vector = None
    draw: float = 0.50
    limb_angle: float = 0.0      # radians, magnitude; solved by `solve_draw`
    extra: dict = field(default_factory=dict)

    def centerline(self, h):
        hs = [s[0] for s in self.stations]
        ys = [s[3] for s in self.stations]
        h = min(max(h, hs[0]), hs[-1])
        for i in range(len(hs) - 1):
            if hs[i] <= h <= hs[i + 1]:
                t = (h - hs[i]) / (hs[i + 1] - hs[i])
                y = ys[i] + (ys[i + 1] - ys[i]) * t
                return Vector((self.grip.x, self.grip.y + y, self.center_z + h))
        return Vector((self.grip.x, self.grip.y + ys[-1], self.center_z + h))

    def pivot(self, upper):
        return self.centerline(self.pivots[1] if upper else self.pivots[0])

    def limb_weight(self, co):
        """Rigid handle, then each limb's share rises smoothly past its pivot so the limb bends."""
        h = co.z - self.center_z
        lower, upper = self.pivots
        if h >= 0.5 * (lower + upper):
            return {"weapon_root": 1.0 - smoothstep(upper - 0.012, upper + self.bend, h),
                    "bow_limb_upper": smoothstep(upper - 0.012, upper + self.bend, h)}
        w = smoothstep(-0.012, self.bend, lower - h)
        return {"weapon_root": 1.0 - w, "bow_limb_lower": w}

    def limb_matrix(self, upper, fraction=1.0):
        magnitude = self.extra.get("angle_upper" if upper else "angle_lower", self.limb_angle)
        angle = -magnitude * fraction if upper else magnitude * fraction
        pivot = self.pivot(upper)
        return Matrix.Translation(pivot) @ Matrix.Rotation(angle, 4, "X") @ Matrix.Translation(-pivot)

    def string_offset(self, fraction=1.0):
        return Vector((0.0, self.draw * fraction, 0.0))


def solve_draw(layout):
    """Limb angle at full draw that keeps each string half its braced length."""
    for upper, tip in ((True, layout.tip_upper), (False, layout.tip_lower)):
        key = "angle_upper" if upper else "angle_lower"
        rest = (tip - layout.nock).length
        low, high = 0.0, radians(60.0)
        for _ in range(60):
            layout.extra[key] = 0.5 * (low + high)
            moved = layout.limb_matrix(upper) @ tip
            if (moved - (layout.nock + layout.string_offset())).length > rest:
                low = layout.extra[key]
            else:
                high = layout.extra[key]
    layout.limb_angle = 0.5 * (layout.extra["angle_upper"] + layout.extra["angle_lower"])
    return layout.limb_angle


def d_ring(center, tangent, half_w, half_d, count):
    """D-section: flat back toward the target, rounded belly toward the archer. Starts on the back."""
    side, belly = frame(tangent, Y)
    if belly.y < 0:
        belly = -belly
        side = -side
    back = ring_ellipse(center, side, belly, half_w, half_d, count, 3.6, -0.25)
    front = ring_ellipse(center, side, belly, half_w, half_d, count, 2.1, -0.25)
    return [b if (b - center).dot(belly) < 0 else f for b, f in zip(back, front)]


def stave(layout, name, count, segments_fn, params, importance=1.0):
    """The braced stave as one loft; `segments_fn(heights)` maps ring ranges to materials."""
    part = Part(name, importance=importance, sharp_deg=55.0)
    rings, heights = [], []
    for h, half_w, half_d, _ in layout.stations:
        before = layout.centerline(h - 0.01)
        after = layout.centerline(h + 0.01)
        rings.append(d_ring(layout.centerline(h), after - before, half_w, half_d, count))
        heights.append(h)
    loft(part, rings, "wood", segments=segments_fn(heights), params=params,
         cap_params={"edges_v": ()})
    part.reweight(layout.limb_weight)
    return part


def collar(layout, name, h0, h1, grow, count, material, params=None, importance=1.0, steps=2):
    """A wrap around the stave between heights h0 and h1 (bindings, grip wraps), tapered at both ends."""
    part = Part(name, importance=importance, sharp_deg=60.0)
    edge = min(0.0025, (h1 - h0) * 0.2)
    heights = [h0, h0 + edge] + [h0 + edge + (h1 - h0 - 2 * edge) * k / steps for k in range(1, steps)] + [h1 - edge, h1]
    rings = []
    for index, h in enumerate(heights):
        half_w, half_d = stave_section(layout, h)
        rise = grow * (0.25 if index in (0, len(heights) - 1) else 1.0)
        before, after = layout.centerline(h - 0.01), layout.centerline(h + 0.01)
        rings.append(d_ring(layout.centerline(h), after - before, half_w + rise, half_d + rise, count))
    loft(part, rings, material, params=params)
    part.reweight(layout.limb_weight)
    return part


def stave_section(layout, h):
    hs = [s[0] for s in layout.stations]
    for i in range(len(hs) - 1):
        if hs[i] <= h <= hs[i + 1]:
            t = (h - hs[i]) / (hs[i + 1] - hs[i])
            a, b = layout.stations[i], layout.stations[i + 1]
            return a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t
    return layout.stations[-1][1], layout.stations[-1][2]


def _blend(layout, upper, point, t):
    """String weight that lands `point` (fraction t from tip to nock) on the straight half at full draw."""
    tip = layout.tip_upper if upper else layout.tip_lower
    limb = layout.limb_matrix(upper)
    tip_full = limb @ tip
    nock_full = layout.nock + layout.string_offset()
    target = tip_full + (nock_full - tip_full) * t
    by_limb = limb @ point
    by_string = point + layout.string_offset()
    delta = by_string - by_limb
    if delta.length_squared < 1e-12:
        return t
    return min(max((target - by_limb).dot(delta) / delta.length_squared, 0.0), 1.0)


def bowstring(layout, name, radius, serving_radius, serving_half, count, fractions, importance=1.0):
    """Tip to nock to tip as one loft: fibre halves and a sinew serving at the nock."""
    part = Part(name, joint="bow_string", importance=importance, sharp_deg=70.0)
    stations = []  # (point, radius, upper, t)
    for upper, tip in ((False, layout.tip_lower), (True, layout.tip_upper)):
        direction = (layout.nock - tip)
        length = direction.length
        serving_t = 1.0 - serving_half / length
        ts = [f for f in fractions if f < serving_t - 0.01] + [serving_t - 0.004, serving_t]
        half = [(tip + direction * t, radius if t < serving_t - 0.002 else serving_radius, upper, t) for t in ts]
        stations.extend(half if not upper else list(reversed(half)))
        if not upper:
            stations.append((layout.nock, serving_radius, None, 1.0))
    rings, weights = [], []
    for index, (center, r, upper, t) in enumerate(stations):
        before = stations[max(index - 1, 0)][0]
        after = stations[min(index + 1, len(stations) - 1)][0]
        side, up = frame(after - before, X)
        rings.append(ring_ellipse(center, side, up, r, r, count, 2.0, 0.0))
        if upper is None:
            weights.append({"bow_string": 1.0})
        else:
            w = _blend(layout, upper, center, t) if t > 0.0 else 0.0
            limb = "bow_limb_upper" if upper else "bow_limb_lower"
            weights.append({"bow_string": w, limb: 1.0 - w})
    first_serving = next(i for i, s in enumerate(stations) if s[1] == serving_radius)
    last_serving = max(i for i, s in enumerate(stations) if s[1] == serving_radius)
    segments = [(0, first_serving, "fiber", {}), (first_serving, last_serving, "sinew", {"pitch_mm": 1.2}),
                (last_serving, len(stations) - 1, "fiber", {})]
    ids = loft(part, rings, "fiber", segments=segments)
    for ring_ids, w in zip(ids, weights):
        for index in ring_ids:
            raw = {k: v for k, v in w.items() if v > 1e-4}
            total = sum(raw.values())
            part.weights[index] = {k: v / total for k, v in raw.items()}
    return part


def shaft_point(nock, distance):
    return nock + Vector((0.0, -distance, 0.0))


def arrow_shaft(nock, name, stations, count, material, params, importance=1.0):
    """Arrow shaft along -Y from the nock: stations [(distance, radius, material)]."""
    part = Part(name, joint="bow_arrow", importance=importance, sharp_deg=60.0)
    rings = [ring_ellipse(shaft_point(nock, d), X, Z, r, r, count, 2.0, -0.25) for d, r, _ in stations]
    spans = [stations[k][2] for k in range(len(stations) - 1)]
    segments, start = [], 0
    for k in range(1, len(spans) + 1):
        if k == len(spans) or spans[k] != spans[start]:
            segments.append((start, k, spans[start], params.get(spans[start], {})))
            start = k
    loft(part, rings, material, segments=segments)
    return part


def fletching(nock, name, angles_deg, start, length, height, shaft_radius, material, params,
              thickness=0.0006, importance=1.0, profile=None):
    """Feathers set radially around the shaft; `start` is the distance of their rear end from the nock."""
    parts = []
    shape = profile or ((0.0, 0.00), (0.80, 0.05), (1.0, 0.22), (0.95, 0.50), (0.70, 0.78), (0.30, 0.95),
                        (0.06, 1.0))
    for index, angle in enumerate(angles_deg):
        part = Part(f"{name}_{index}", joint="bow_arrow", importance=importance, sharp_deg=40.0)
        radial = Matrix.Rotation(radians(angle), 3, "Y") @ X
        along = Vector((0.0, -1.0, 0.0))
        outline = [(-0.0007, 0.0)] + [(h * height, f * length) for h, f in shape] + [(-0.0007, length)]
        origin = shaft_point(nock, start) + radial * (shaft_radius - 0.0002)
        extrude(part, outline, origin, radial, along, thickness, material, chamfer=0.0,
                params=params, cap_params=params)
        parts.append(part)
    return parts
