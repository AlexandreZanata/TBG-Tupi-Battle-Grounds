"""A full-stock flintlock long gun assembled from measurements (ART-015): musket, carbine, blunderbuss.

Everything is laid out in gun-local space (bore on Y at z = 0, breech face
at y = 0, muzzle toward -Y) and then moved so the trigger palm is the asset
origin, as ART-015 asks. Joints: `flint_hammer`, `flint_frizzen`, `ramrod`.
"""

from dataclasses import dataclass, field

from mathutils import Vector

from . import flintlock_parts as fp
from .weapon_geometry import Part, X, Z, loft, palm_fingers, point, sight

# Primary (trigger) palm on the right flank of the wrist: palm toward weapon-left,
# fingers forward and a little down; support palm under the forend, fingers to the right.
PRIMARY_INTO = Vector((1.0, 0.0, 0.0))
PRIMARY_FINGERS = Vector((0.0, -0.95, -0.31))
SUPPORT_INTO = Vector((-0.42, 0.0, 0.90))
SUPPORT_FINGERS = Vector((-0.94, -0.34, 0.0))


@dataclass
class LongGun:
    """Measurements of one long gun in gun-local meters."""

    stock: list                    # [(y, top, bottom, half_w, top_w, radius)] nose -> butt
    stock_ys: tuple                # loft ring positions (lod 0); lod 1 takes a subset
    barrel: list                   # [(y, apothem, round_blend)] breech -> muzzle
    bore: float
    lock_flank: float
    trigger_y: float
    guard_bow: list                # [(y, z)] trigger-guard bow below the stock
    rod: tuple                     # (z, y_front, y_back, radius)
    pipes: list                    # [(y0, y1)]
    bands: list                    # [(y0, y1)]
    wrap: tuple                    # (y0, y1) leather wrap at the support hand, or ()
    primary_y: float
    support_y: float
    rear_sight: tuple              # (y, aperture z)
    front_sight: tuple             # (y, height, length)
    carve: list                    # [(y0, y1, kind, period)]
    handled: list                  # [(y0, y1)] darker, smoother wood under the hands
    nose_y: float                  # forend nose cap from nose_y back 0.016 m
    butt_y: float                  # butt plate from butt_y - 0.008 to butt_y + 0.004
    side_plate: bool = True
    rod_body: str = "wood"
    extras: list = field(default_factory=list)   # callables (gun, lod) -> [parts] for signature pieces
    rear_kind: str = "peep"        # "peep" diopter on the tang, or "buckhorn" open sight on the barrel
    front_material: str = "brass"
    bore_profile: tuple = ()       # [(depth, radius)] behind the crown; () keeps a straight bore
    lod1_ys: tuple = ()
    # Palm frames fitted to the grip poses (ART-015-I02): ((x, y, z) gun-local, into, fingers), Blender axes.
    primary: tuple = ()
    support: tuple = ()

    # ------------------------------------------------------------ sections

    def forend_shape(self, y, grow=0.0):
        return fp.stock_outline(self.stock, y, 3, grow)[0]

    def barrel_shape(self, y):
        stations = self.barrel
        if y >= stations[0][0]:
            r, blend = stations[0][1], stations[0][2]
        elif y <= stations[-1][0]:
            r, blend = stations[-1][1], stations[-1][2]
        else:
            ordered = sorted(stations)
            r = fp.interp([(s[0], s[1]) for s in ordered], y, 1)
            blend = fp.interp([(s[0], s[2]) for s in ordered], y, 1)
        return fp.octagon(r, blend, min(0.0016, r * 0.1))

    def rod_shape(self, grow=0.0012):
        z, _, _, radius = self.rod
        return fp.shift(fp.circle(radius + grow, 16), 0.0, z)

    def clasp(self, y):
        """Sections a band or wrap closes around at y."""
        shapes = [self.barrel_shape(y), self.forend_shape(y)]
        if self.rod and self.rod[1] < y < self.rod[2]:
            shapes.append(self.rod_shape())
        return shapes

    def nose_outline(self, y, grow, lod):
        """The fore-end cap closes over the forend and the ramrod channel under it."""
        forend = fp.stock_outline(self.stock, max(y, self.nose_y), 1 if lod else 3, grow)[0]
        if lod:
            return forend
        top, bottom = fp.interp(self.stock, self.nose_y, 1), fp.interp(self.stock, self.nose_y, 2)
        return fp.union_outline([forend, self.rod_shape(0.0010 + grow)], (0.0, 0.5 * (top + bottom)), 0.0, 32)

    def lock(self):
        return fp.Lock(self.lock_flank, furniture="iron")

    # ------------------------------------------------------------ placement

    def primary_palm(self):
        if self.primary:
            return Vector(self.primary[0])
        top, bottom = fp.interp(self.stock, self.primary_y, 1), fp.interp(self.stock, self.primary_y, 2)
        centre = (0.0, 0.5 * (top + bottom) - 0.003)
        x, z = fp.surface_point([self.forend_shape(self.primary_y)], centre, (-1.0, 0.0))
        return Vector((x - 0.0008, self.primary_y, z))

    def support_palm(self):
        if self.support:
            return Vector(self.support[0])
        y = self.support_y
        shapes = self.clasp(y)
        if self.wrap and self.wrap[0] <= y <= self.wrap[1]:
            shapes = [fp.union_outline(shapes, (0.0, -0.006), 0.0016, 24)]
        down = SUPPORT_INTO.normalized()
        x, z = fp.surface_point(shapes, (0.0, -0.006), (-down.x, -down.z))
        return Vector((x - down.x * 0.0008, y, z - down.z * 0.0008))

    @staticmethod
    def palm_axes(frame, into, fingers):
        return (Vector(frame[1]), Vector(frame[2])) if frame else (into, fingers)

    def offset(self):
        return -self.primary_palm()

    def sight_points(self):
        y_rear, z_rear = self.rear_sight
        y_front, height, _ = self.front_sight
        base = self.barrel_shape(y_front)
        top = max(p[1] for p in base)
        return Vector((0.0, y_rear, z_rear)), Vector((0.0, y_front, top + height))

    # ------------------------------------------------------------ parts

    def stock_part(self, lod):
        ys = self.lod1_ys if lod else self.stock_ys
        v0 = ys[0]
        params = {"ring_mm": 2.0, "knots": 1.5,
                  "carve": [(a - v0, b - v0, kind, period) for a, b, kind, period in self.carve] if not lod else [],
                  "handled": [(a - v0, b - v0) for a, b in self.handled]}
        return fp.stock("stock", self.stock, ys, None, params, corner_segments=1 if lod else 3, importance=1.0)

    def barrel_part(self, lod):
        if lod:
            stations = [self.barrel[0], self.barrel[len(self.barrel) // 2], self.barrel[-1]]
            bore = self.bore_profile[::2] + self.bore_profile[-1:] if self.bore_profile else ()
            return fp.barrel("barrel", stations, self.bore, 0.03, round_count=8, importance=1.0,
                             params={"browned": True}, bore_profile=bore)
        return fp.barrel("barrel", self.barrel, self.bore, 0.06, importance=1.2, params={"browned": True},
                         bore_profile=self.bore_profile)

    def furniture(self, lod):
        parts = []
        count = 10 if lod else 32
        for k, (y0, y1) in enumerate(() if lod else self.bands):
            parts.append(fp.band(f"band_{k}", y0, y1, self.clasp, (0.0, -0.006), "brass", count=count,
                                 importance=1.1))
        y_end = self.butt_y
        parts.append(fp.end_cap("butt_plate", (y_end - 0.008, y_end - 0.006, y_end + 0.002, y_end + 0.004),
                                lambda y, g: fp.stock_outline(self.stock, min(y, y_end), 1 if lod else 3, g)[0],
                                "bone", grow=0.0012, importance=1.1))
        y_nose = self.nose_y
        parts.append(fp.end_cap("nose_cap", (y_nose - 0.002, y_nose, y_nose + 0.014, y_nose + 0.016),
                                lambda y, g: self.nose_outline(y, g, lod), "bone", grow=0.0010, importance=1.1))
        parts.append(self.guard(lod))
        if lod:
            return parts
        parts.append(fp.trigger("trigger", (self.trigger_y, fp.interp(self.stock, self.trigger_y, 2) + 0.002),
                                0.021))
        if self.wrap:
            y0, y1 = self.wrap
            parts.append(fp.band("wrap", y0, y1, self.clasp, (0.0, -0.006), "leather", count=24, margin=0.0016,
                                 params={"stitch_u": (0.010, -0.010)}, importance=1.2))
        parts += self.tang()
        if self.side_plate:
            parts += self.left_side_plate()
        return parts

    def guard(self, lod):
        bottom = lambda y: fp.interp(self.stock, y, 2) - 0.0011  # noqa: E731
        front = [(y, bottom(y)) for y in (self.trigger_y - 0.115, self.trigger_y - 0.080, self.trigger_y - 0.045)]
        tail = [(y, bottom(y)) for y in (self.trigger_y + 0.050, self.trigger_y + 0.085, self.trigger_y + 0.125)]
        path = front + [(self.trigger_y + dy, dz) for dy, dz in self.guard_bow] + tail
        if lod:
            path = path[::2] + [path[-1]] if len(path) % 2 == 0 else path[::2]
        return fp.strap("trigger_guard", path, 0.0048, 0.0019, "brass", count=4 if lod else 8, importance=1.1)

    def tang(self):
        top = lambda y: fp.interp(self.stock, y, 1) + 0.0011  # noqa: E731
        plug = Part("breech_plug", importance=1.3, sharp_deg=50.0)
        apothem = self.barrel[0][1]
        loft(plug, [fp.ring_at(y, fp.octagon(r, blend)) for y, r, blend in
                    ((-0.0010, apothem * 0.97, 0.0), (0.0080, apothem * 0.90, 0.2), (0.0125, apothem * 0.78, 0.5))],
             "iron")
        path = [(0.010, 0.0090), (0.028, top(0.028) + 0.0012)] + [(y, top(y)) for y in (0.060, 0.085, 0.105, 0.120)]
        tang = fp.strap("tang", path, 0.0055, 0.0011, "iron", count=8, importance=1.3)
        y_rear, z_rear = self.rear_sight
        if self.rear_kind == "buckhorn":
            barrel_top = max(p[1] for p in self.barrel_shape(y_rear))
            rear = [fp.buckhorn_sight("rear_sight", y_rear, barrel_top, z_rear, "iron")]
        else:
            rear = fp.peep_sight(y_rear, z_rear, top(y_rear) + 0.0022, "iron")
        y_front, height, length = self.front_sight
        base = max(p[1] for p in self.barrel_shape(y_front))
        blade = fp.blade_sight("front_sight", y_front, base, height, length, self.front_material,
                               thickness=0.0024 if self.front_material == "bone" else 0.0018)
        screw = fp.screw_head("tang_screw", Vector((0.0, 0.098, top(0.098) + 0.0010)), Z, 0.0024, 0.0012)
        return [plug, tang, blade, screw] + rear

    def left_side_plate(self):
        x = fp.interp(self.stock, 0.0, 3) + 0.0007
        outline = [(-0.066, -0.014), (-0.060, -0.008), (-0.030, -0.0055), (0.030, -0.0065), (0.064, -0.009),
                   (0.072, -0.014), (0.064, -0.019), (0.030, -0.021), (-0.030, -0.0205), (-0.060, -0.0195)]
        plate = fp.plate("side_plate", outline, x, 0.0016, "brass", chamfer=0.0005)
        screws = [fp.screw_head(f"side_screw_{k}", Vector((x + 0.0008, y, -0.012)), X, 0.0024, 0.0012)
                  for k, y in enumerate((-0.060, 0.066))]
        return [plate] + screws

    def ramrod(self, lod):
        z, y_front, y_back, radius = self.rod
        parts = [fp.rod("ramrod", z, y_front, y_back, radius, body=self.rod_body, count=6 if lod else 8)]
        if lod:
            return parts
        for k, (y0, y1) in enumerate(self.pipes):
            parts.append(fp.sleeve(f"pipe_{k}", y0, y1, (0.0, z), radius + 0.0004, radius + 0.0019, "brass",
                                   count=12))
        return parts

    def parts(self, lod):
        result = [self.stock_part(lod), self.barrel_part(lod)] + self.lock().parts(lod)
        result += self.furniture(lod) + self.ramrod(lod)
        for extra in self.extras:
            result += extra(self, lod)
        offset = self.offset()
        for part in result:
            for vertex in part.verts:
                vertex += offset
        return result

    # ------------------------------------------------------------ rig and sockets

    def joints(self):
        lock, offset = self.lock(), self.offset()
        z, y_front, _, _ = self.rod
        return (("weapon_root", None, Vector()),
                ("flint_hammer", "weapon_root", lock.cock_axle + offset),
                ("flint_frizzen", "weapon_root", lock.frizzen_pivot + offset),
                ("ramrod", "weapon_root", Vector((0.0, y_front, z)) + offset))

    def sockets(self):
        offset = self.offset()
        lock = self.lock()
        pan, cock_top = lock.reload_points()
        rear, front = self.sight_points()
        support = self.support_palm() + offset
        muzzle = Vector((0.0, self.barrel[-1][0], 0.0)) + offset
        z, y_front, _, _ = self.rod
        return {
            "socket_hand_primary": palm_fingers(Vector(), *self.palm_axes(self.primary, PRIMARY_INTO, PRIMARY_FINGERS)),
            "socket_grip_right": point(Vector()),
            "socket_hand_support": palm_fingers(support, *self.palm_axes(self.support, SUPPORT_INTO, SUPPORT_FINGERS)),
            "socket_grip_left": point(support),
            "socket_sight": sight(rear + offset, front - rear),
            "socket_projectile_origin": point(muzzle),
            "socket_reload_muzzle": point(muzzle),
            "socket_reload_pan": point(pan + offset),
            "socket_reload_hammer": point(cock_top + offset),
            "socket_reload_ramrod": {**point(Vector((0.0, y_front, z)) + offset), "parent": "ramrod"},
        }

    def describe(self):
        z, y_front, y_back, _ = self.rod
        front_pipe = min(y0 for y0, _ in self.pipes)
        clear = (y_back - front_pipe) + 0.02
        return {"joints": {"flint_hammer": {"rotate": [1.0, 0.0, 0.0], "degrees": fp.COCK_FALL_DEG},
                           "flint_frizzen": {"rotate": [1.0, 0.0, 0.0], "degrees": fp.FRIZZEN_OPEN_DEG},
                           "ramrod": {"translate": [0.0, 0.0, round(clear, 3)]}},
                "rod_length_m": round(y_back - y_front, 3)}
