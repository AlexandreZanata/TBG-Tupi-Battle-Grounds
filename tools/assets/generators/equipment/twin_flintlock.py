"""Pistola de Silex Dupla: twin-barrel break-action flintlock sidearm (ART-015).

Two round browned barrels joined by a top rib tip down together with their
wooden fore-end about a hinge pin at the front of the action bar
(`pistol_barrels`); a single right-side lock primes the breech. Walnut
frame bending into a bird's-head grip with a carved Tupi band and a bone
pommel; brass guard. Origin: the trigger-hand palm on the grip.
"""

from mathutils import Vector

from . import flintlock_parts as fp
from .weapon_geometry import X, palm_fingers, point, sight

NAME = "Pistola de Silex Dupla"
TEXTURES = {0: (1024, 1024, 512), 1: (512, 256, 128)}

BARREL_X = 0.0118
BARRELS = [(0.0, 0.0106, 1.0), (-0.004, 0.0106, 1.0), (-0.006, 0.0101, 1.0), (-0.060, 0.0099, 1.0),
           (-0.242, 0.0091, 1.0), (-0.2435, 0.0097, 1.0), (-0.255, 0.0097, 1.0)]
BORE = 0.0060
HINGE = Vector((0.0, -0.041, -0.0135))
BARRELS_OPEN_DEG = 34.0
RIB_Z = 0.0068
# Frame: straight action bar and standing breech bending into the grip.
# (y, z, half_w, up, down, radius, top_w)
FRAME = [
    (-0.043, -0.0195, 0.0165, 0.0080, 0.0075, 0.0050, 0.0160),
    (-0.030, -0.0195, 0.0185, 0.0080, 0.0085, 0.0045, 0.0180),
    (0.0004, -0.0195, 0.0200, 0.0080, 0.0095, 0.0045, 0.0190),
    (0.0012, -0.0195, 0.0245, 0.0330, 0.0100, 0.0060, 0.0200),
    (0.030, -0.0195, 0.0245, 0.0330, 0.0110, 0.0060, 0.0200),
    (0.060, -0.0220, 0.0240, 0.0285, 0.0130, 0.0070, 0.0180),
    (0.080, -0.0330, 0.0140, 0.0200, 0.0145, 0.0080, 0.0125),
    (0.093, -0.0500, 0.0092, 0.0160, 0.0140, 0.0075, 0.0085),
    (0.104, -0.0680, 0.0088, 0.0155, 0.0140, 0.0075, 0.0082),
    (0.113, -0.0830, 0.0098, 0.0165, 0.0148, 0.0076, 0.0090),
    (0.116, -0.0890, 0.0096, 0.0160, 0.0145, 0.0075, 0.0088),
]
LOD1_FRAME = (0, 2, 3, 5, 6, 8, 9, 10)
FOREND = [(-0.205, -0.0040, -0.0200, 0.0150, 0.0140, 0.0055), (-0.192, -0.0035, -0.0220, 0.0172, 0.0160, 0.0060),
          (-0.120, -0.0030, -0.0232, 0.0185, 0.0170, 0.0065), (-0.054, -0.0030, -0.0235, 0.0190, 0.0175, 0.0065)]
LUMP = [(-0.034, -0.0040, -0.0115, 0.0180, 0.0180, 0.0020), (0.0, -0.0040, -0.0115, 0.0180, 0.0180, 0.0020)]
# Carrying palm: on the grip's right flank behind the back strap, fingers wrapping the slim grip; fitted with
# tools/assets/previews/weapon_hand_fit.py to SidearmGrip (ART-015-I02). (position, into, fingers), frame-local.
PRIMARY = (Vector((-0.0096, 0.1253, -0.0729)), Vector((0.998, 0.063, 0.029)), Vector((0.070, -0.906, -0.418)))
# Support palm cupping the fore-end's front under the barrels, normal up into it (LongWeaponSupport).
SUPPORT = (Vector((0.0117, -0.1919, -0.0327)), Vector((0.288, -0.248, 0.925)), Vector((-0.956, -0.133, 0.262)))
REAR_SIGHT = Vector((0.0, 0.006, 0.0160))
LOCK = fp.Lock(0.0245, scale=0.75, y=0.016, z=0.0, furniture="iron")


def _frame_point(k, side):
    """A point on the frame's front (side -1) or back (+1) surface at station k, in (y, z)."""
    y, z, _, up, down, _, _ = FRAME[k]
    a = Vector((0.0, *FRAME[max(k - 1, 0)][:2]))
    b = Vector((0.0, *FRAME[min(k + 1, len(FRAME) - 1)][:2]))
    normal = X.cross((b - a).normalized())
    p = Vector((0.0, y, z)) + normal * (up if side > 0 else -down)
    return p.y, p.z


def primary_palm():
    return PRIMARY[0].copy()


def offset():
    return -primary_palm()


def _barrels(lod):
    joint = "pistol_barrels"
    count = 8 if lod else 16
    stations = BARRELS if not lod else [BARRELS[0], BARRELS[3], BARRELS[-1]]
    parts = [fp.barrel(f"barrel_{side}", stations, BORE, 0.012 if lod else 0.04, joint=joint, round_count=count,
                       x=BARREL_X * sign, importance=1.2, params={"browned": True})
             for side, sign in (("left", 1.0), ("right", -1.0))]
    ys = [s[0] for s in FOREND]
    parts.append(fp.stock("forend", FOREND, ys, None, {"ring_mm": 1.6, "tone": 0.95}, 1 if lod else 3, joint=joint))
    if lod:
        return parts
    parts.append(fp.strap("rib", [(-0.003, RIB_Z), (-0.120, RIB_Z - 0.0004), (-0.243, RIB_Z - 0.0008)], 0.0045,
                          0.0012, "iron", joint=joint, importance=1.3))
    parts.append(fp.stock("barrel_lump", LUMP, [s[0] for s in LUMP], None, {}, 1, joint=joint, material="iron"))
    parts.append(fp.end_cap("forend_tip", (-0.208, -0.205, -0.193, -0.191),
                            lambda y, g: fp.stock_outline(FOREND, max(y, -0.205), 3, g)[0], "bone", grow=0.0009))
    parts[-1].joint = joint
    parts[-1].weights = [{joint: 1.0} for _ in parts[-1].verts]
    parts.append(fp.blade_sight("front_bead", -0.238, RIB_Z + 0.0012, 0.0028, 0.008, "brass", joint=joint))
    return parts


def _frame(lod):
    stations = FRAME if not lod else [FRAME[k] for k in LOD1_FRAME]
    frame, points = fp.path_loft("frame", stations, "wood", corner_segments=1 if lod else 3,
                                 params={"ring_mm": 1.8, "knots": 1.0, "handled": ((0.11, 0.20),),
                                         "carve": [] if lod else [(0.176, 0.186, "zigzag", 0.008)]})
    parts = [frame]
    y, z, half_w, up, down, radius, top_w = FRAME[-1]
    a, b = Vector((0.0, *FRAME[-2][:2])), Vector((0.0, y, z))
    t = (b - a).normalized()
    cap = []
    for along, grow in ((-0.004, 0.0004), (0.0, 0.0012), (0.008, 0.0013), (0.0105, 0.0002)):
        p = b + t * along
        cap.append((p.y, p.z, half_w + grow, up + grow, down + grow, radius + grow * 0.5, top_w + grow))
    parts.append(fp.path_loft("pommel", cap, "bone", corner_segments=1 if lod else 3, importance=1.1)[0])
    return parts


def _furniture():
    trigger_top = (0.050, -0.0195 - 0.0105)
    guard_path = [(0.008, -0.0310), (0.026, -0.0316), (0.036, -0.0400), (0.045, -0.0475), (0.058, -0.0480),
                  (0.067, -0.0420)]
    for k in (6, 7):
        gy, gz = _frame_point(k, -1)
        guard_path.append((gy - 0.0010, gz - 0.0010))
    parts = [fp.trigger("trigger", trigger_top, 0.017, thickness=0.0042),
             fp.strap("trigger_guard", guard_path, 0.0042, 0.0016, "brass", importance=1.1)]
    top = [(0.003, 0.0146), (0.030, 0.0146), (0.052, _frame_point(5, 1)[1] + 0.0010)]
    parts.append(fp.strap("top_strap", top, 0.0055, 0.0010, "iron", importance=1.3))
    notch = [(-0.0040, 0.0140), (0.0040, 0.0140), (0.0040, 0.0175), (0.0012, 0.0175), (0.0, 0.0160),
             (-0.0012, 0.0175), (-0.0040, 0.0175)]
    parts.append(fp.cross_plate("rear_sight", notch, REAR_SIGHT.y, 0.0022, "iron", importance=1.4))
    for side in (-1.0, 1.0):
        half_w = fp.interp([(s[0], s[2]) for s in FRAME], HINGE.y, 1)
        parts.append(fp.screw_head(f"hinge_pin_{'l' if side > 0 else 'r'}",
                                   Vector((side * (half_w + 0.0002), HINGE.y, HINGE.z)), X * side, 0.0030, 0.0014))
    return parts


def parts(lod=0):
    result = _frame(lod) + _barrels(lod) + LOCK.parts(lod)
    if not lod:
        result += _furniture()
    else:
        result.append(fp.strap("trigger_guard", [(0.008, -0.0310), (0.040, -0.0450), (0.058, -0.0480),
                                                 (0.070, -0.0400), _frame_point(7, -1)], 0.0042, 0.0016, "brass",
                               count=4))
    shift = offset()
    for part in result:
        for vertex in part.verts:
            vertex += shift
    return result


def joints():
    shift = offset()
    return (("weapon_root", None, Vector()),
            ("flint_hammer", "weapon_root", LOCK.cock_axle + shift),
            ("flint_frizzen", "weapon_root", LOCK.frizzen_pivot + shift),
            ("pistol_barrels", "weapon_root", HINGE + shift))


def sockets():
    shift = offset()
    pan, cock_top = LOCK.reload_points()
    support = SUPPORT[0] + shift
    front = Vector((0.0, -0.238, RIB_Z + 0.0012 + 0.0028))
    muzzle = Vector((-BARREL_X, BARRELS[-1][0], 0.0)) + shift
    return {
        "socket_hand_primary": palm_fingers(Vector(), PRIMARY[1], PRIMARY[2]),
        "socket_grip_right": point(Vector()),
        "socket_hand_support": palm_fingers(support, SUPPORT[1], SUPPORT[2]),
        "socket_grip_left": point(support),
        "socket_sight": sight(REAR_SIGHT + shift, front - REAR_SIGHT),
        "socket_projectile_origin": point(muzzle),
        "socket_reload_pan": point(pan + shift),
        "socket_reload_hammer": point(cock_top + shift),
        "socket_reload_breech": point(HINGE + shift),
    }


def describe():
    return {"joints": {"flint_hammer": {"rotate": [1.0, 0.0, 0.0], "degrees": fp.COCK_FALL_DEG},
                       "flint_frizzen": {"rotate": [1.0, 0.0, 0.0], "degrees": fp.FRIZZEN_OPEN_DEG},
                       "pistol_barrels": {"rotate": [1.0, 0.0, 0.0], "degrees": BARRELS_OPEN_DEG}}}
