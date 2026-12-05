"""Physical textile edges, belt, split riding tunic, wrist guards, pouch and shell clasp, fitted to the body."""

from math import cos, pi, sin, tau

from mathutils import Vector

from ..skeleton import ARM
from .fitting import loop_tube

# The neckline opening (centre y, radius) and the armhole plane (x, z, (x, z) normal) that shading paints.
NECKLINE = (0.002, 0.082)
ARMHOLE = (0.150, 1.450, (0.966, 0.258))


def _around(field, center, z, angles, groups_field=None):
    """Surface distance from a vertical axis at `center`, height `z`, toward each angle (0 = front)."""
    origin = Vector((center[0], center[1], z))
    directions = [Vector((sin(a), -cos(a), 0.0)) for a in angles]
    reaches = (groups_field or field).exits([origin] * len(angles), directions, 0.30)
    return origin, directions, [r or 0.0 for r in reaches]


def _place(p, rows, skin):
    """Write rows of (point, surface point) and weight each by the body skin under it."""
    weights = skin([surface for row in rows for _, surface in row])
    indices, k = [], 0
    for row in rows:
        indices.append([p.point(point, weights[k + i]) for i, (point, _) in enumerate(row)])
        k += len(row)
    return indices


def belt(p, field, skin, n=18):
    angles = [tau * i / n for i in range(n)]
    envelope = [0.0] * n
    for z in (1.008, 1.028, 1.048):
        _, directions, reaches = _around(field, (0.0, 0.008), z, angles)
        envelope = [max(a, b) for a, b in zip(envelope, reaches)]
    rows = []
    for z, offset in ((1.004, 0.0010), (1.009, 0.0048), (1.046, 0.0048), (1.052, 0.0012)):
        origin = Vector((0.0, 0.008, z))
        rows.append([(origin + d * (r + offset), origin + d * r) for d, r in zip(directions, envelope)])
    rings = _place(p, rows, skin)
    p.grid(rings, "leather")
    p.cap(rings[0], "leather", True)
    p.cap(rings[-1], "leather", False)
    return envelope, directions


def hem_panels(p, field, skin):
    """A lapped textile hem that clears the hips and thighs and leaves the saddle line free."""
    for side in (-1, 1):
        angles = [side * (0.12 + i * (pi - 0.24) / 8) for i in range(9)]
        envelope = [0.0] * len(angles)
        for z in (0.870, 0.920, 0.970, 1.015):
            _, directions, reaches = _around(field, (0.0, 0.010), z, angles)
            envelope = [max(a, b) for a, b in zip(envelope, reaches)]
        rows = []
        for z, clearance in ((0.861, 0.012), (0.879, 0.011), (0.973, 0.006), (1.019, 0.003)):
            row = []
            for a, d, r in zip(angles, directions, envelope):
                origin = Vector((0.0, 0.010, z + 0.017 * abs(cos(a)) ** 2))
                row.append((origin + d * (r + clearance), origin + d * r))
            rows.append(row)
        p.grid(_place(p, rows, skin), "cloth", reverse=side < 0, wrap=False)


def front_strap(p, field, skin):
    """The bandolier over the chest, lying on the tunic, with its clasp and keeper."""
    front = [
        (-0.116, -0.083, 1.001),
        (-0.086, -0.111, 1.103),
        (-0.036, -0.113, 1.208),
        (0.032, -0.120, 1.319),
        (0.112, -0.086, 1.405),
        (0.134, -0.046, 1.435, True),
        # Over the shoulder (fitted from above) and down onto the back, where the paint carries it on.
        (0.144, -0.004, 1.452, True),
        (0.130, 0.046, 1.428, True),
        (0.098, 0.086, 1.372),
    ]
    # Short spans keep the strap on the surface between its fitted stations, over the chest and the shoulder.
    stations = []
    for a, b in zip(front, front[1:]):
        for t in (0.0, 1.0 / 3.0, 2.0 / 3.0):
            near = a if t < 0.5 else b
            stations.append(tuple(u + (v - u) * t for u, v in zip(a[:3], b[:3])) + tuple(near[3:]))
    stations.append(front[-1])
    rows, shifts = [], []
    for index, (x, y, z, *over) in enumerate(stations):
        center = Vector((-x, y, z))
        # The last station tucks the strap end into the back, where the paint carries it on.
        lift = 0.0042 if index < len(stations) - 1 else -0.003
        # Both edges and the middle are fitted on their own, so the strap lies flat across a curved chest.
        row = []
        for d in (-1, 0, 1):
            if over:
                top = center + Vector((-d * 0.017, d * 0.010, 0.12))
                drop = field.first_hit([top], [(0.0, 0.0, -1.0)], 0.25)[0]
                surface = top - Vector((0.0, 0.0, drop if drop is not None else 0.12))
                row.append((surface + Vector((0.0, 0.0, lift)), surface))
                continue
            nominal = center + Vector((-d * 0.017, 0.0, -d * 0.012))
            axis = Vector((0.0, 0.012, nominal.z))
            direction = (nominal - axis).normalized()
            reach = field.exits([axis], [direction], 0.30)[0] or (nominal - axis).length
            row.append((axis + direction * (reach + lift), axis + direction * reach))
            if d == 0:
                shifts.append((z, row[-1][0] - center))
        rows.append(row)
    p.grid(_place(p, rows, skin), "leather", wrap=False, reverse=True)
    shift = min(shifts, key=lambda item: abs(item[0] - 1.34))[1]
    p.tube(
        [
            (Vector((-0.048, -0.118, 1.330)) + shift, 0.014, 0.004, "spine_03"),
            (Vector((-0.054, -0.116, 1.340)) + shift, 0.015, 0.004, "spine_03"),
            (Vector((-0.059, -0.114, 1.347)) + shift, 0.011, 0.003, "spine_03"),
        ],
        "metal",
        6,
        axis=(1, 0, 0),
    )


def pouch(p, field, style):
    """The hip pouch and its trimmed flap, hung against the side of the hip."""
    s = -1 if style != 2 else 1
    axis = Vector((0.0, 0.008, 0.975))
    target = Vector((s * 0.139, -0.042, 0.975))
    direction = (target - axis).normalized()
    reach = field.exits([axis], [direction], 0.30)[0] or (target - axis).length
    # The pouch body is 0.034 deep across X; its back rests on the hip.
    shift = axis + direction * (reach + 0.030) - target
    shift.z = 0.0
    p.tube(
        [
            (Vector((s * 0.134, -0.038, 0.930)) + shift, 0.027, 0.020, "pelvis"),
            (Vector((s * 0.144, -0.043, 0.947)) + shift, 0.040, 0.034, "pelvis"),
            (Vector((s * 0.139, -0.042, 0.995)) + shift, 0.045, 0.034, "pelvis"),
            (Vector((s * 0.137, -0.043, 1.008)) + shift, 0.039, 0.029, "pelvis"),
        ],
        "leather",
        8,
    )
    p.tube(
        [
            (Vector((s * 0.144, -0.060, 0.979)) + shift, 0.030, 0.019, "pelvis"),
            (Vector((s * 0.141, -0.058, 1.000)) + shift, 0.041, 0.023, "pelvis"),
            (Vector((s * 0.139, -0.050, 1.009)) + shift, 0.037, 0.020, "pelvis"),
        ],
        "trim",
        8,
    )


def explorer_layers(p, style, field, skin):
    belt(p, field, skin)
    hem_panels(p, field, skin)
    front_strap(p, field, skin)
    pouch(p, field, style)


def tunic_edges(p, field, skin):
    """Rolled hems along the scooped neckline and both armholes, where the painted tunic ends."""
    center_y, radius = NECKLINE
    count = 34
    tops = []
    for i in range(count):
        a = tau * i / count
        tops.append(Vector((radius * sin(a), center_y - radius * cos(a), 1.62)))
    drops = field.first_hit(tops, [(0.0, 0.0, -1.0)] * count, 0.35)
    if None in drops:
        raise ValueError("the neckline does not meet the shoulders")
    points = [top - Vector((0.0, 0.0, t)) for top, t in zip(tops, drops)]
    _edge(p, field, skin, points, 0.0048, 0.0019)
    x0, z0, (nx, nz) = ARMHOLE
    for s in (1, -1):
        normal = Vector((s * nx, 0.0, nz))
        across = Vector((0.0, 1.0, 0.0))
        down = normal.cross(across).normalized()
        if down.z > 0:
            down = -down
        center = Vector((s * x0, 0.012, z0)) + down * 0.075
        directions = [across * cos(tau * i / 30) + down * sin(tau * i / 30) for i in range(30)]
        reaches = field.first_exit([center] * 30, directions, 0.20)
        points = [center + d * r for d, r in zip(directions, reaches)]
        if s < 0:
            points.reverse()
        # The armhole plane cuts shoulder, chest and back in turn, so its loop needs more smoothing.
        _edge(p, field, skin, points, 0.0046, 0.0019, passes=5)


def _edge(p, field, skin, points, half_width, half_height, passes=2):
    """Roll a hem along a closed surface loop; `passes` smooths a loop that steps between body masses.

    A hem is one continuous cord: it spans the hollows between collarbone, neck and shoulder instead of
    dipping into each one, and its section does not twist with every ridge it crosses.
    """
    count = len(points)

    def blur(values, times=1):
        for _ in range(times):
            values = [(values[i - 1] + values[i] * 2.0 + values[(i + 1) % count]) * 0.25 for i in range(count)]
        return values

    normals = [normal.normalized() for normal in blur([field.normal(point) for point in points], passes)]
    centers = blur(points, passes)
    rise = [max((point - center).dot(normal), 0.0) for point, center, normal in zip(points, centers, normals)]
    rise = blur([max(rise[i - 1], rise[i], rise[(i + 1) % count]) for i in range(count)])
    lifted = [center + normal * height for center, normal, height in zip(centers, normals, rise)]
    loop_tube(p, lifted, normals, skin(points), "trim", half_width, half_height, sides=4)


def field_vest(p, field):
    """Cut and sew the scout-webbing silhouette over the uniform, with three shallow gusseted pockets."""

    def front_y(x, z):
        reach = field.exits([(x, 0.02, z)], [(0.0, -1.0, 0.0)], 0.25)[0]
        return 0.02 - (reach if reach is not None else 0.12)

    rows = []
    for z, w, neck, bone in [
        (1.138, 0.126, 0, "spine_01"),
        (1.157, 0.135, 0, "spine_02"),
        (1.24, 0.146, 0, "spine_02"),
        (1.324, 0.157, 0, "spine_03"),
        (1.405, 0.130, 0.058, "spine_03"),
    ]:
        profile = []
        for q in (-1, -0.76, -0.43, 0, 0.43, 0.76, 1):
            height = z - neck * (1 - q * q)
            profile.append(p.point((w * q, front_y(w * q * 0.92, height) - 0.007, height), bone))
        rows.append(profile)
    p.grid(rows, "field_canvas", wrap=False)
    corners = (
        (-1, -0.62),
        (-0.78, -1),
        (0.78, -1),
        (1, -0.62),
        (1, 0.65),
        (0.76, 1),
        (-0.76, 1),
        (-1, 0.65),
    )
    for q in (-1, 0, 1):
        x = 0.073 * q
        # Each pocket's back sits on the vest panel.
        y = front_y(x, 1.19) - 0.007 - 0.021
        for layers, tex in (
            (
                [(1.15, 0.030, 0.009), (1.156, 0.034, 0.016), (1.219, 0.034, 0.018), (1.226, 0.031, 0.015)],
                "field_canvas",
            ),
            ([(1.198, 0.030, 0.016), (1.208, 0.036, 0.020), (1.232, 0.034, 0.018)], "trim"),
        ):
            rings = [
                [p.point((x + cx * w, y + cy * d, z), "spine_02") for cx, cy in corners]
                for z, w, d in layers
            ]
            p.grid(rings, tex)
            p.cap(rings[0], tex, True)
            p.cap(rings[-1], tex, False)


def bracers(p, field, skin):
    """Leather wrist guards laced to the forearm, with a dyed band near the wrist."""
    for side, s in (("l", 1), ("r", -1)):
        wrist = Vector(ARM["wrist"])
        wrist.x *= s
        up_arm = Vector((-s * 0.707, 0, 0.707))
        lateral = Vector((s * 0.707, 0, 0.707))
        across = Vector((0.0, 1.0, 0.0))
        angles = [tau * i / 16 for i in range(16)]
        directions = [across * cos(a) + lateral * sin(a) for a in angles]
        arm = field.limb("arm_" + side)
        envelope = [0.0] * 16
        for t in (0.020, 0.050, 0.080, 0.105):
            for i, r in enumerate(arm.exits([wrist + up_arm * t] * 16, directions, 0.08)):
                envelope[i] = max(envelope[i], r or 0.0)
        for tex, profile in (
            ("leather", ((0.018, 0.0012), (0.024, 0.0042), (0.101, 0.0042), (0.107, 0.0014))),
            ("trim", ((0.027, 0.0040), (0.029, 0.0062), (0.034, 0.0062), (0.036, 0.0040))),
        ):
            rows = []
            for t, offset in profile:
                origin = wrist + up_arm * t
                rows.append([(origin + d * (r + offset), origin + d * r) for d, r in zip(directions, envelope)])
            rings = _place(p, rows, skin)
            # The left ring runs clockwise about the arm, so its winding is reversed.
            p.grid(rings, tex, reverse=s > 0)
            p.cap(rings[0], tex, s < 0)
            p.cap(rings[-1], tex, s > 0)


def build(p, style, outfit, field, skin, anatomy_field):
    if outfit == 0:
        explorer_layers(p, style, field, skin)
    if outfit == 6:
        # The Living Identity starter: a plain belted tunic, no strap, pouch or bracers.
        belt(p, field, skin)
    # Sleeveless tops: the explorer's tunic, the scout's, the grower's shirt and the storekeeper's top.
    if outfit in (0, 2, 3, 4, 6):
        tunic_edges(p, anatomy_field, skin)
    if outfit == 1:
        field_vest(p, field)
    if outfit in (0, 1, 2, 5):
        bracers(p, field, skin)
