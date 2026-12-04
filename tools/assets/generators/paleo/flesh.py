"""Anatomical masses of the Prehistoric Wildlife species as signed-distance primitives.

One generic body per plan (trunk, neck, head and jaw, tail, limbs) sized by the
species `girth`, plus signature features (osteoderm rows, shell, tail frond,
beak, duck bill, feathers, claws, brow bosses). Every mass names the joints that
move it (`bones`), its skinning family (`group`) and what covers it
(`tags["cover"]`: scale, feather, keratin, shell or scute), which the bake
paints (shading.py). Features are placed on the surface by marching rays
against the body masses, so they sit on the skin for any proportions.
"""

import numpy as np

from generators.sculpt import sdf
from generators.sculpt.sdf import Prim

X = np.array((1.0, 0.0, 0.0))
UP = np.array((0.0, 0.0, 1.0))


def _t(vector):
    return tuple(float(value) for value in vector)


def _unit(vector):
    return vector / max(float(np.linalg.norm(vector)), 1e-9)


def cone(a, b, r1, r2, bones, group="body", cover="scale", **options):
    tags = {"cover": cover, **options.pop("tags", {})}
    return Prim("cone", _t(a), _t(b), float(r1), float(r2), bones=tuple(bones), group=group, tags=tags, **options)


def blob(center, radii, bones, axis=(0.0, -1.0, 0.0), group="body", cover="scale", **options):
    tags = {"cover": cover, **options.pop("tags", {})}
    return Prim("ellipsoid", _t(center), radii=_t(radii), axis=_t(axis), bones=tuple(bones), group=group,
                tags=tags, **options)


class Body:
    """Build the masses of one species on its skeleton (body.Skeleton)."""

    def __init__(self, skeleton, spec):
        self.sk = skeleton
        self.spec = spec
        self.g = spec["girth"]
        self.cover = spec["cover"]
        self.length = float(skeleton.tail[-1][1] - skeleton.snout[1])
        self.prims = []
        self.mouth = None

    def add(self, *prims):
        self.prims.extend(prims)

    # -- trunk, neck, tail ------------------------------------------------
    def trunk(self):
        sk, g = self.sk, self.g
        hip, shoulder = sk.hip, sk.shoulder
        axis = _unit(shoulder - hip)
        w, l, d = g["hip"]
        self.add(blob(hip + axis * l * 0.10 - UP * d * 0.50, (w, l, d), ("pelvis", "spine_01"), axis=axis,
                      cover=self.cover, k=0.4 * d))
        bw, bd, drop = g["belly"]
        mid = hip + (shoulder - hip) * 0.50
        span = float(np.linalg.norm(shoulder - hip))
        self.add(blob(mid - UP * (bd * 0.62 + drop), (bw, span * 0.56, bd), ("spine_01", "pelvis", "spine_02"),
                      axis=axis, cover=self.cover, k=0.45 * bd))
        cw, cl, cd = g["chest"]
        self.add(blob(hip + (shoulder - hip) * 0.86 - UP * cd * 0.55, (cw, cl, cd), ("spine_02", "spine_01"),
                      axis=axis, cover=self.cover, k=0.4 * cd))
        self.add(cone(hip, shoulder, g["back"], g["back"] * 0.92, ("pelvis", "spine_01", "spine_02"),
                      aspect=(0.8, 1.15), cover=self.cover, k=0.5 * g["back"]))

    def neck(self):
        sk, g = self.sk, self.g
        r0, r1, r2 = g["neck"]
        points = sk.neck
        self.add(blob(points[0] - UP * r0 * 0.35, (r0 * 1.25, r0 * 1.35, r0 * 1.2), ("spine_02", "neck_01"),
                      axis=_unit(points[1] - points[0]), cover=self.cover, k=0.6 * r0))
        self.add(cone(points[0], points[1], r0, r1, ("neck_01",), aspect=(1.0, 0.86), cover=self.cover, k=0.5 * r1))
        self.add(cone(points[1], points[2], r1, r2, ("neck_02",), aspect=(1.0, 0.86), cover=self.cover, k=0.5 * r2))

    def tail_radius(self, fraction):
        base, tip = self.g["tail"]
        return tip + (base - tip) * (1.0 - fraction) ** 1.0

    def tail(self):
        points = self.sk.tail
        lengths = np.cumsum([0.0] + [float(np.linalg.norm(b - a)) for a, b in zip(points, points[1:])])
        total = lengths[-1]
        aspect = self.g.get("tail_aspect", (1.0, 1.0))
        cover = self.cover
        base = self.tail_radius(0.0)
        self.add(cone(self.sk.hip - UP * base * 0.35 + np.array((0.0, -1.0, 0.0)) * base, points[1],
                      base * 1.1, self.tail_radius(lengths[1] / total), ("pelvis", "tail_01"),
                      aspect=aspect, cover=cover, k=0.3 * base))
        for index in range(len(points) - 1):
            bone = f"tail_{index + 1:02d}"
            neighbors = (bone,) if index == 0 else (bone, f"tail_{index:02d}")
            self.add(cone(points[index], points[index + 1], self.tail_radius(lengths[index] / total),
                          self.tail_radius(lengths[index + 1] / total), neighbors, aspect=aspect, cover=cover,
                          k=0.10 * self.tail_radius(lengths[index] / total)))

    # -- head ---------------------------------------------------------------
    def head_frame(self):
        sk = self.sk
        along = _unit(sk.snout - sk.skull_base)
        up = _unit(np.cross(X, along))
        if up[2] < 0:
            up = -up
        return along, up

    def head(self):
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        length, depth, width = h["length"], h["depth"], h["width"]
        across = width / depth
        self.add(blob(sk.skull_base + along * length * 0.24 - up * depth * 0.10,
                      (width * 0.5, length * 0.30, depth * 0.50), ("head",), axis=along, k=0.30 * depth))
        upper_start = sk.skull_base + along * length * 0.32 - up * depth * 0.08
        tip = sk.snout - along * depth * h["snout_tip"] * 0.5
        self.add(cone(upper_start, tip, depth * 0.40, depth * h["snout_tip"] * 0.5, ("head",),
                      aspect=(1.0, min(1.6, across * 0.95)), k=0.22 * depth))
        jaw_r1, jaw_r2 = depth * 0.24, depth * 0.11
        self.add(cone(sk.jaw_hinge, sk.jaw_tip, jaw_r1, jaw_r2, ("jaw",), group="jaw",
                      aspect=(0.85, min(1.6, across * 0.95)), k=0.14 * depth))
        self.add(blob(sk.jaw_hinge + along * length * 0.06 + up * depth * 0.10,
                      (width * 0.46, length * 0.12, depth * 0.24), ("head", "jaw"), axis=along, k=0.2 * depth))
        corner_t = 0.42 if self.spec["pupil"] == "round" else 0.16
        corner = sk.jaw_hinge + (sk.jaw_tip - sk.jaw_hinge) * corner_t
        corner = corner + up * (jaw_r1 + (jaw_r2 - jaw_r1) * corner_t) * 0.85
        mouth_tip = sk.jaw_tip + up * jaw_r2 * 0.9 + along * jaw_r2 * 0.6
        self.mouth = (corner, mouth_tip)
        radius = h["eye_radius"]
        for sign in (1.0, -1.0):
            center = sk.eye + X * sign * width * 0.42
            self.add(blob(center, (radius * 0.75, radius, radius), ("head",), k=radius * 0.6,
                          tags={"eye": sign}))
            # Brow ridge shading the eye.
            self.add(blob(center + UP * radius * 0.9 + X * sign * -radius * 0.2,
                          (radius * 0.9, radius * 1.6, radius * 0.55), ("head",), axis=along, k=radius * 0.7))

    # -- limbs ----------------------------------------------------------------
    def legs(self):
        g = self.g
        toes = self.spec["toes"]
        for side, sign in (("l", 1.0), ("r", -1.0)):
            hip, knee, ankle, ball, tip = self.sk.legs[side]
            group = f"leg_{side}"
            thigh, shin, foot, toe = (f"{name}_{side}" for name in ("thigh", "shin", "foot", "toe"))
            t0, t1 = g["thigh"]
            s0, s1 = g["shin"]
            m0, m1 = g["meta"]
            femur = knee - hip
            cover = self.cover
            self.add(cone(hip + UP * t0 * 0.25, knee, t0, t1, (thigh,), group=group, aspect=(1.0, 0.78), root=True,
                          cover=cover, k=0.45 * t0))
            self.add(blob(hip + femur * 0.36 + np.array((0.0, 1.0, 0.0)) * t0 * 0.35,
                          (t0 * 0.92, float(np.linalg.norm(femur)) * 0.50, t0 * 1.02), (thigh,), group=group,
                          axis=_unit(femur), cover=cover, k=0.45 * t0))
            if self.sk.plan == "biped":
                # Caudofemoral muscle: the tail pulls the thigh, so they share one mass.
                self.add(cone(self.sk.tail[1] + X * sign * t0 * 0.25, hip - UP * t0 * 0.3, t0 * 0.55, t0 * 0.62,
                              ("tail_01", "pelvis", thigh), group=group, root=True, cover=cover, k=0.5 * t0))
            self.add(blob(knee, (t1 * 0.88, t1 * 0.95, t1 * 0.88), (thigh, shin), group=group, cover=cover,
                          k=0.3 * t1))
            lower_cover = "scale"
            self.add(cone(knee, ankle, s0, s1, (shin,), group=group, aspect=(1.0, 0.85), cover=lower_cover,
                          k=0.35 * s0))
            tibia = ankle - knee
            self.add(blob(knee + tibia * 0.30 + np.array((0.0, 1.0, 0.0)) * s0 * 0.35,
                          (s0 * 0.75, float(np.linalg.norm(tibia)) * 0.30, s0 * 0.80), (shin,), group=group,
                          axis=_unit(tibia), cover=lower_cover, k=0.35 * s0))
            self.add(blob(ankle, (s1 * 0.92,) * 3, (shin, foot), group=group, cover="scale", k=0.25 * s1))
            self.add(cone(ankle, ball, m0, m1, (foot,), group=group, aspect=(0.9, 1.1), cover="scale", k=0.3 * m0))
            self.add(blob(ball, (m1 * 1.3, m1 * 1.4, m1 * 0.85), (foot, toe), group=group, cover="scale",
                          k=0.25 * m1))
            self._digits(ball, tip, toes, g["toe"], toe, group, sign, splay=26.0)

    def _digits(self, ball, tip, count, radius, bone, group, sign, splay, claw=True):
        reach = tip - ball
        length = float(np.linalg.norm(reach))
        angles = np.linspace(-splay, splay, count) if count > 1 else [0.0]
        for index, angle in enumerate(angles):
            outer = abs(angle) / max(splay, 1e-6)
            scale = 1.0 - 0.28 * outer
            rot = np.radians(angle) * sign
            direction = np.array((np.sin(rot) * np.linalg.norm(reach[:2]), reach[1] * np.cos(rot), reach[2]))
            direction = _unit(direction)
            end = ball + direction * length * scale
            self.add(cone(ball + direction * radius, end, radius, radius * 0.75, (bone,), group=group,
                          aspect=(0.8, 1.0), cover="scale", k=0.4 * radius))
            if claw:
                self.add(cone(end - direction * radius * 0.3, end + direction * radius * 1.6 - UP * radius * 0.5,
                              radius * 0.62, radius * 0.12, (bone,), group=group, cover="keratin",
                              k=0.15 * radius, tags={"claw": True}))

    def arms(self):
        g = self.g
        a0, a1, a2, a3 = g["arm"]
        biped = self.sk.plan == "biped"
        for side, sign in (("l", 1.0), ("r", -1.0)):
            joints = self.sk.arms[side]
            group = f"arm_{side}"
            if biped:
                upper, fore, hand = (f"{name}_{side}" for name in ("arm", "forearm", "hand"))
            else:
                upper, fore, hand, finger = (f"{name}_{side}" for name in ("upperarm", "forearm", "hand", "finger"))
            shoulder, elbow, wrist, palm = joints[:4]
            cover = self.cover
            self.add(blob(shoulder + UP * a0 * 0.3, (a0 * 1.25, a0 * 1.45, a0 * 1.3), (upper, "spine_02"),
                          group=group, root=True, cover=cover, k=0.5 * a0))
            self.add(cone(shoulder, elbow, a0, a1, (upper,), group=group, root=True, cover=cover, k=0.35 * a0))
            self.add(cone(elbow, wrist, a1, a2, (fore,), group=group, cover=cover, k=0.3 * a1))
            self.add(cone(wrist, palm, a2, a3, (hand,), group=group, aspect=(0.85, 1.15), cover="scale",
                          k=0.25 * a2))
            if biped:
                fingers = self.spec["fingers"]
                direction = _unit(palm - wrist)
                tip = palm + direction * float(np.linalg.norm(palm - wrist)) * 0.7
                self._digits(palm, tip, min(fingers, 3), a3 * 0.55, hand, group, sign, splay=16.0)
            else:
                self.add(blob(palm, (a3 * 1.3, a3 * 1.3, a3 * 0.85), (hand, finger), group=group, cover="scale",
                              k=0.25 * a3))
                self._digits(palm, joints[4], self.spec["fingers"], a3 * 0.48, finger, group, sign, splay=30.0,
                             claw="duckbill" not in self.spec["features"])

    # -- features ---------------------------------------------------------------
    def surface(self, origin, direction, limit=None):
        """Where a ray from inside the body leaves the current masses (approximate union)."""
        direction = _unit(direction)
        limit = limit or self.length * 0.3
        steps = np.linspace(0.0, limit, 160)
        points = origin[None, :] + steps[:, None] * direction[None, :]
        body = [prim for prim in self.prims if not prim.subtract]
        field = np.min([sdf.distance(prim, points) for prim in body], axis=0)
        outside = np.nonzero(field > 0.0)[0]
        if not len(outside):
            return points[-1]
        return points[outside[0]]

    def spine_path(self, tail_share):
        """Midline points from the neck base to `tail_share` of the tail, with bones."""
        sk = self.sk
        path = [(sk.neck[1], ("neck_01", "neck_02")), (sk.neck[0], ("neck_01", "spine_02"))]
        for t in np.linspace(0.0, 1.0, 6)[1:-1]:
            path.append((sk.shoulder + (sk.hip - sk.shoulder) * t, ("spine_02", "spine_01", "pelvis")))
        path.append((sk.hip, ("pelvis", "tail_01")))
        count = int(round((len(sk.tail) - 1) * tail_share))
        for index in range(1, count + 1):
            path.append((sk.tail[index], (f"tail_{index:02d}",)))
        return path

    def osteoderms(self):
        config = self.spec["osteoderms"]
        path = self.spine_path(config["tail_share"])
        points = np.array([point for point, _ in path])
        lengths = np.cumsum([0.0] + [float(np.linalg.norm(b - a)) for a, b in zip(points, points[1:])])
        stations = np.arange(config["spacing"] * 0.5, lengths[-1], config["spacing"])
        for station in stations:
            index = min(int(np.searchsorted(lengths, station)) - 1, len(points) - 2)
            index = max(index, 0)
            share = (station - lengths[index]) / max(lengths[index + 1] - lengths[index], 1e-9)
            center = points[index] + (points[index + 1] - points[index]) * share
            bones = path[index][1]
            for spread, radius, keel in config["rows"]:
                angle = np.radians(78.0 * spread)
                for sign in (1.0, -1.0):
                    outward = np.array((sign * np.sin(angle), 0.0, np.cos(angle)))
                    at = self.surface(center, outward)
                    self.add(cone(at - outward * radius * 0.7, at + outward * keel, radius, radius * 0.45,
                                  bones, aspect=(1.0, 1.0), cover="scute", k=radius * 0.5))

    def neck_rings(self):
        sk = self.sk
        for share, bone in ((0.35, "neck_01"), (0.85, "neck_02")):
            center = sk.neck[0] + (sk.neck[2] - sk.neck[0]) * share
            for angle in (-55.0, -20.0, 20.0, 55.0):
                outward = np.array((np.sin(np.radians(angle)), 0.0, np.cos(np.radians(angle))))
                at = self.surface(center, outward)
                size = self.g["neck"][1] * 0.28
                self.add(cone(at - outward * size * 0.5, at + outward * size * 1.2, size, size * 0.3, (bone,),
                              cover="scute", k=size * 0.4))

    def tail_frond(self):
        config = self.spec["frond"]
        points = self.sk.tail
        stations = np.linspace(0.40, 0.98, config["pairs"])
        lengths = np.cumsum([0.0] + [float(np.linalg.norm(b - a)) for a, b in zip(points, points[1:])])
        for order, share in enumerate(stations):
            station = share * lengths[-1]
            index = min(max(int(np.searchsorted(lengths, station)) - 1, 0), len(points) - 2)
            t = (station - lengths[index]) / max(lengths[index + 1] - lengths[index], 1e-9)
            center = points[index] + (points[index + 1] - points[index]) * t
            back = _unit(points[index + 1] - points[index])
            grow = 1.0 - 0.35 * order / max(config["pairs"] - 1, 1)
            for sign in (1.0, -1.0):
                outward = _unit(X * sign + back * 0.35)
                at = self.surface(center, X * sign)
                blade = config["length"] * grow
                # Each osteoderm lobe is long outward and narrow along the tail, so the pairs read as a frond.
                thick = max(config["width"] * grow * 0.16, self.length * 0.006)
                self.add(blob(at + outward * blade * 0.42, (config["width"] * grow * 0.72, blade * 0.5, thick),
                              (f"tail_{index + 1:02d}",), axis=outward, up=(0.0, 0.0, 1.0), cover="scute",
                              k=config["width"] * 0.25))

    def shell(self):
        config = self.spec["shell"]
        sk = self.sk
        mid = sk.hip + (sk.shoulder - sk.hip) * 0.5
        base_z = mid[2] - self.g["hip"][2] * 0.2
        center = np.array((0.0, mid[1], base_z))
        bones = ("spine_01", "spine_02", "pelvis")
        half_w, half_l = config["width"] * 0.5, config["length"] * 0.5
        self.add(blob(center + UP * config["height"] * 0.05, (half_w, half_l, config["height"] * 0.62), bones,
                      cover="shell", k=0.02))
        self.add(blob(center + UP * 0.01, (half_w * 1.03, half_l * 1.03, config["height"] * 0.12), bones,
                      cover="shell", k=0.015))
        self.add(blob(center - UP * config["plastron"] * 0.8, (half_w * 0.82, half_l * 0.86, config["plastron"]),
                      bones, cover="shell", k=0.02, tags={"plastron": True}))

    def beak(self):
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        depth = h["depth"]
        tip = sk.snout - along * depth * h["snout_tip"] * 0.45
        self.add(cone(tip - along * h["length"] * 0.20, tip + along * depth * 0.04, depth * 0.34,
                      depth * h["snout_tip"] * 0.42, ("head",), aspect=(1.0, h["width"] / depth * 0.9),
                      cover="keratin", k=depth * 0.06))
        self.add(cone(sk.jaw_tip - along * h["length"] * 0.14, sk.jaw_tip + along * depth * 0.05, depth * 0.14,
                      depth * 0.08, ("jaw",), group="jaw", cover="keratin", k=depth * 0.05))

    def duckbill(self):
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        depth, width = h["depth"], h["width"]
        self.add(blob(sk.snout - along * h["length"] * 0.12 + up * depth * 0.02,
                      (width * 0.62, h["length"] * 0.20, depth * 0.24), ("head",), axis=along, cover="keratin",
                      k=depth * 0.12))
        self.add(blob(sk.jaw_tip - along * h["length"] * 0.06, (width * 0.50, h["length"] * 0.14, depth * 0.14),
                      ("jaw",), group="jaw", axis=along, cover="keratin", k=depth * 0.1))

    def thumb_claw(self):
        a3 = self.g["arm"][3]
        for side, sign in (("l", 1.0), ("r", -1.0)):
            wrist, palm = self.sk.arms[side][2], self.sk.arms[side][3]
            direction = _unit(palm - wrist)
            base = palm - X * sign * a3 * 0.9
            end = base + direction * a3 * 3.2 - X * sign * a3 * 1.2 - UP * a3 * 0.4
            self.add(cone(base, end, a3 * 0.9, a3 * 0.18, (f"hand_{side}",), group=f"arm_{side}", cover="keratin",
                          k=a3 * 0.3, tags={"claw": True}))

    def sickle(self):
        radius = self.g["toe"]
        for side, sign in (("l", 1.0), ("r", -1.0)):
            ball, tip = self.sk.legs[side][3], self.sk.legs[side][4]
            inner = ball - X * sign * radius * 1.6 + UP * radius * 1.4
            raised = inner + np.array((0.0, -radius * 2.6, radius * 2.0))
            end = raised + np.array((0.0, -radius * 1.6, -radius * 2.4))
            self.add(cone(ball, inner, radius, radius * 0.9, (f"toe_{side}",), group=f"leg_{side}", k=radius * 0.4))
            self.add(cone(inner, raised, radius * 0.95, radius * 0.7, (f"toe_{side}",), group=f"leg_{side}",
                          cover="keratin", k=radius * 0.3, tags={"claw": True}))
            self.add(cone(raised, end, radius * 0.7, radius * 0.1, (f"toe_{side}",), group=f"leg_{side}",
                          cover="keratin", k=radius * 0.2, tags={"claw": True}))

    def feathers(self):
        """Folded wing vanes behind forearm and hand, a tapering tail fan and a short crest."""
        config = self.spec["feathers"]
        back = np.array((0.0, 1.0, 0.0))
        # A vane thinner than the runtime voxel meshes into a round pod, so it keeps a minimum thickness.
        thin = self.length * 0.0075
        trailing = _unit(back - UP * 0.35)
        for side, sign in (("l", 1.0), ("r", -1.0)):
            shoulder, elbow, wrist, palm = self.sk.arms[side][:4]
            vane = config["wing"]
            forearm = float(np.linalg.norm(wrist - elbow))
            # The folded wing: secondaries and primaries lie back along the flank from the forearm.
            center = (elbow + wrist) * 0.5 + trailing * vane * 0.45
            level = np.array((0.0, center[1], max(center[2], self.sk.shoulder[2] - self.g["chest"][2] * 0.6)))
            flank = self.surface(level, X * sign)
            center[0] = sign * max(abs(center[0]), abs(flank[0]) + thin * 1.2)
            self.add(blob(center, (max(vane * 0.05, thin), vane * 0.75, max(forearm * 0.45, vane * 0.3)),
                          (f"forearm_{side}", f"hand_{side}"), group=f"arm_{side}", axis=_t(trailing), up=_t(UP),
                          cover="feather", k=vane * 0.10, tags={"vane": True}))
        if self.sk.plan == "biped":
            points = self.sk.tail
            fan = config["tail_fan"]
            for index, width in ((len(points) - 4, 0.55), (len(points) - 3, 0.9), (len(points) - 2, 0.75)):
                center = (points[index] + points[index + 1]) * 0.5
                along = _unit(points[index + 1] - points[index])
                span = float(np.linalg.norm(points[index + 1] - points[index]))
                self.add(blob(center, (fan * 0.5 * width, span * 0.66, max(fan * 0.035, thin)), (f"tail_{index + 1:02d}",),
                              axis=_t(along), cover="feather", k=fan * 0.08, tags={"vane": True}))
        crest = config["crest"]
        head_top = self.sk.skull_base + UP * self.spec["head"]["depth"] * 0.42
        self.add(blob(head_top, (crest * 0.2, crest * 0.9, crest * 0.32), ("head",), cover="feather", k=crest * 0.3))
        for share in (0.25, 0.7):
            center = self.sk.neck[1] + (self.sk.neck[2] - self.sk.neck[1]) * share + UP * self.g["neck"][1] * 0.75
            self.add(blob(center, (crest * 0.22, crest * 1.1, crest * 0.30), ("neck_02",), cover="feather",
                          k=crest * 0.3))

    def brow_bosses(self):
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        scale = self.spec.get("boss_scale", 1.0)
        depth, width = h["depth"], h["width"]
        for sign in (1.0, -1.0):
            center = sk.eye + X * sign * width * 0.30 + up * depth * 0.32 - along * depth * 0.05
            self.add(blob(center, (depth * 0.11 * scale, depth * 0.16 * scale, depth * 0.10 * scale), ("head",),
                          axis=along, cover="scute", k=depth * 0.08))
        for share in (0.45, 0.62, 0.78):
            center = sk.skull_base + (sk.snout - sk.skull_base) * share + up * depth * 0.30
            self.add(blob(center, (depth * 0.06, depth * 0.10, depth * 0.05 * scale), ("head",), axis=along,
                          cover="scute", k=depth * 0.06))

    def feature_scales(self):
        """Rows of enlarged conical feature scales along the flanks (as in abelisaurid skin)."""
        sk = self.sk
        for spread, size in ((0.55, 0.030), (0.85, 0.024)):
            for t in np.linspace(0.05, 0.95, 9):
                center = sk.shoulder + (sk.hip - sk.shoulder) * t
                bones = ("spine_02", "spine_01") if t < 0.5 else ("spine_01", "pelvis")
                for sign in (1.0, -1.0):
                    angle = np.radians(70.0 * spread)
                    outward = np.array((sign * np.sin(angle), 0.0, np.cos(angle)))
                    at = self.surface(center - UP * self.g["chest"][2] * 0.4, outward)
                    size_m = size * self.length / 6.0
                    self.add(cone(at - outward * size_m * 0.5, at + outward * size_m * 0.9, size_m, size_m * 0.3,
                                  bones, cover="scute", k=size_m * 0.4))

    def build(self):
        self.trunk()
        self.neck()
        self.tail()
        self.head()
        self.legs()
        self.arms()
        features = self.spec["features"]
        if "shell" in features:
            self.shell()
        # Surface features go last: they march against the finished body.
        for name in ("beak", "duckbill", "thumb_claw", "sickle", "feathers", "brow_bosses"):
            if name in features:
                getattr(self, name)()
        for name in ("osteoderms", "neck_rings", "tail_frond", "feature_scales"):
            if name in features:
                getattr(self, name)()
        return self.prims
