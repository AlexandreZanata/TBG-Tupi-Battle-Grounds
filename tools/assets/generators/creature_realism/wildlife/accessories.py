"""Closed-manifold keratin, enamel, ivory, tongue and feather accessories (ADR-0069).

Every accessory is a swept closed shell weighted rigidly to one bone (`cr_bone_id`) and
tagged with its tissue (`cr_acc_kind`): 1 keratin claw / hoof / nail, 2 tongue, 3 enamel
tooth, 4 horn keratin, 5 ivory tusk, 6 contour / flight feather. The high-poly set is the
bake source; the game-ready set (fewer sides) joins the LOD0 body before the unwrap.
"""

from math import cos, pi, radians, sin, tau

import bmesh
import bpy
from mathutils import Quaternion, Vector

from generators.creature_realism.herbivores.eyes_and_keratin import _add_swept_tube
from generators.sculpt.bake import Nodes, color as _color, linear as _linear

KERATIN, TONGUE, ENAMEL, HORN, IVORY, FEATHER = 1, 2, 3, 4, 5, 6


def _basis(direction, up_hint=Vector((0.0, 0.0, 1.0))):
    d = direction.normalized()
    if abs(d.dot(up_hint)) > 0.95:
        up_hint = Vector((0.0, -1.0, 0.0))
    side = d.cross(up_hint).normalized()
    up = side.cross(d).normalized()
    return d, side, up


def _ring(center, side, up, rx, rz, sides, flat_bottom=0.0):
    pts = []
    for k in range(sides):
        a = tau * k / sides
        s, c = sin(a), cos(a)
        z = c * rz * (1.0 - flat_bottom if c < 0.0 else 1.0)
        pts.append(center + side * (s * rx) + up * z)
    return pts


class Builder:
    def __init__(self, name):
        self.bm = bmesh.new()
        self.kind = self.bm.faces.layers.int.new("cr_acc_kind")
        self.bone = self.bm.verts.layers.int.new("cr_bone_id")
        self.names = []
        self.name = name

    def _bone_id(self, bone):
        if bone not in self.names:
            self.names.append(bone)
        return self.names.index(bone)

    def sweep(self, rings, bone, kind, tip=None):
        before = set(self.bm.verts)
        faces = _add_swept_tube(self.bm, rings, tip_pt=tip, cap_base=True, cap_tip=True)
        bid = self._bone_id(bone)
        for f in faces:
            f[self.kind] = kind
        for v in set(self.bm.verts) - before:
            v[self.bone] = bid

    def finish(self):
        bmesh.ops.recalc_face_normals(self.bm, faces=list(self.bm.faces))
        mesh = bpy.data.meshes.new(self.name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        for p in mesh.polygons:
            p.use_smooth = True
        obj = bpy.data.objects.new(self.name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj, list(self.names)


def _curved(b, base, direction, length, radius, curl, bone, kind, sides, rings, flat=0.0, root_back=0.25,
            width=1.0, bend_axis=None):
    """A tapered horn/claw/tooth/tusk bending by `curl` degrees about `bend_axis` along its length."""
    d, side, up = _basis(direction)
    axis = bend_axis if bend_axis is not None else side
    pts, cur, step = [], base - d * (length * root_back * 0.2), length / rings
    heading = d.copy()
    out = []
    for r in range(rings + 1):
        t = r / rings
        taper = (1.0 - t) ** 0.85 * 0.92 + 0.08 * (1.0 - t)
        _, s_r, u_r = _basis(heading, up)
        out.append(_ring(cur, s_r, u_r, radius * width * max(taper, 0.06), radius * max(taper, 0.06), sides, flat))
        heading = (Quaternion(axis, radians(curl / rings)) @ heading).normalized()
        cur = cur + heading * step
        pts.append(cur)
    b.sweep(out[:-1], bone, kind, tip=cur)


def _lip_point(lips, along, side):
    """Interpolate the lip line (`(left, right, along)` stations) at `along`."""
    seq = sorted(lips, key=lambda item: item[2])
    for a, c in zip(seq, seq[1:]):
        if a[2] <= along <= c[2]:
            f = (along - a[2]) / max(c[2] - a[2], 1e-6)
            pa = a[0] if side > 0 else a[1]
            pc = c[0] if side > 0 else c[1]
            return pa.lerp(pc, f)
    last = seq[-1] if along > seq[-1][2] else seq[0]
    return (last[0] if side > 0 else last[1]).copy()


def build(marks, high_poly):
    """Build the species accessory set; returns `(object, bone_names)`."""
    spec = marks["spec"]
    acc = spec["accessories"]
    b = Builder(f"{spec['label']}_Acc_{'HP' if high_poly else 'GR'}")
    sides = 12 if high_poly else 6
    rings = 8 if high_poly else 3
    up = marks["head_up"]
    fwd = marks["head_fwd"]
    size = marks["size"]

    # Claws, hooves and nails at every digit tip.
    for bone, c, d, rx, rzt, rzb in marks["keratin"]:
        foot = spec["limbs"]["hind" if bone.startswith("toe") else "fore"]["foot"]
        claw = foot.get("claw", {"length": 0.03, "kind": "hoof"})
        length = claw["length"] * marks["scale"]
        if claw["kind"] == "hoof" or d.z > -0.5 and abs(d.y) < 0.3 and claw["kind"] == "nail":
            hd = Vector((d.x, d.y, -0.18)).normalized()
            _curved(b, c - hd * length * 0.30, hd, length, max(rx, rzt) * 1.06, 26.0, bone, KERATIN, sides,
                    max(2, rings - 1), flat=0.35, width=1.12)
        else:
            hd = Vector((d.x, d.y, -0.10)).normalized()
            _curved(b, c - hd * length * 0.15, hd, length, max(rx, rzt) * 0.80, claw.get("curl", 55.0), bone,
                    KERATIN, sides, rings, width=0.72)
    for bone, h, t, side in marks["hands"]:
        hand = spec["limbs"]["fore"].get("hand_claws", {"count": 3, "length": 0.05, "radius": 0.008})
        hdir = (t - h).normalized()
        for k in range(hand["count"]):
            spread = (k - (hand["count"] - 1) / 2.0) * 0.5
            base = t + Vector((side * spread * hand["radius"] * 2.2, 0.0, -abs(spread) * hand["radius"]))
            _curved(b, base - hdir * hand["radius"], hdir, hand["length"] * marks["scale"] * (1.0 - 0.15 * abs(spread)),
                    hand["radius"] * marks["scale"], 70.0, bone, KERATIN, sides, rings, width=0.70,
                    bend_axis=Vector((side, 0.0, 0.0)) if hdir.z < -0.3 else None)

    # Tongue resting in the oral floor (optionally forked, monitor lizards).
    ts = marks["tongue"]
    fork = spec["head"].get("tongue", {}).get("fork", 0.0)
    t_rings = []
    for k, (center, width, thick) in enumerate(ts):
        _, s_v, u_v = _basis(fwd, up)
        t_rings.append(_ring(center, s_v, u_v, max(width, 1e-4), max(thick, 1e-4), sides, flat_bottom=0.4))
    b.sweep(t_rings, "jaw", TONGUE, tip=ts[-1][0] + fwd * ts[-1][1] * 0.8)
    if fork:
        for side in (1.0, -1.0):
            base = ts[-1][0]
            tdir = (fwd + Vector((side * 0.35, 0.0, 0.0))).normalized()
            _curved(b, base, tdir, fork * marks["head_len"], ts[-1][1] * 0.45, 0.0, "jaw", TONGUE, sides, 2)

    # Teeth along the lip lines (upper on the skull, lower on the mandible).
    teeth = acc.get("teeth")
    if teeth:
        depth = marks["head_depth"]
        for jaw_key, lips, bone, sign in (("upper", marks["upper_lips"], "head", -1.0),
                                          ("lower", marks["lower_lips"], "jaw", 1.0)):
            for along, length, radius, recurve in teeth.get(jaw_key, ()):
                for side in (1.0, -1.0):
                    p = _lip_point(lips, along, side)
                    inward = Vector((-side * radius * depth * 0.9, 0.0, 0.0))
                    tdir = (up * sign - fwd * 0.12 * recurve).normalized()
                    _curved(b, p + inward - tdir * length * depth * 0.30, tdir, length * depth * 1.25,
                            radius * depth, -24.0 * recurve * sign, bone, ENAMEL, max(5, sides - 2), max(2, rings - 2),
                            width=0.62, bend_axis=Vector((side, 0.0, 0.0)) * -1.0)

    # Tusks: premaxillary ivory spiralling down, out, forward and up (proboscideans).
    tusk = acc.get("tusks")
    if tusk:
        sb = marks["skull_base"]
        hl, hw, hd = marks["head_len"], marks["head_width"], marks["head_depth"]
        for side in (1.0, -1.0):
            base = sb + fwd * (tusk["along"] * hl) + up * (tusk["up"] * hd) + Vector((side * tusk["x"] * hw, 0, 0))
            heading = Vector((side * tusk["out"], -1.0, -tusk["down"])).normalized()
            length = tusk["length"] * marks["scale"]
            radius = tusk["radius"] * marks["scale"]
            n_r = 16 if high_poly else 7
            cur = base - heading * (length * 0.10)
            t_rings = []
            for r in range(n_r + 1):
                t = r / n_r
                _, s_r, u_r = _basis(heading)
                rad = radius * (1.0 - 0.72 * t ** 1.3)
                t_rings.append(_ring(cur, s_r, u_r, rad, rad, sides + 2))
                yaw = Quaternion(Vector((0, 0, 1)), radians(-side * tusk["twist"] / n_r))
                pitch_axis = Vector((1.0, 0.0, 0.0))
                heading = (yaw @ (Quaternion(pitch_axis, radians(tusk["curl"] / n_r)) @ heading)).normalized()
                cur = cur + heading * (length / n_r)
            b.sweep(t_rings[:-1], "head", IVORY, tip=cur)

    # Keratin horns (rhinoceroses): fibrous horns seated on the nasal and frontal bosses.
    for horn in acc.get("horns", ()):
        sb = marks["skull_base"]
        base = sb + fwd * (horn["along"] * marks["head_len"]) + up * (horn["up"] * marks["head_depth"])
        hdir = (up * cos(radians(horn["tilt"])) + fwd * sin(radians(horn["tilt"]))).normalized()
        _curved(b, base - hdir * horn["length"] * marks["scale"] * 0.08, hdir, horn["length"] * marks["scale"],
                horn["radius"] * marks["scale"], horn.get("curl", -20.0), "head", HORN, sides + 2, rings + 2,
                width=horn.get("width", 0.75), bend_axis=Vector((1.0, 0.0, 0.0)))

    # Flight and tail feathers (oviraptorosaurs): thin closed vanes fanned from the bones.
    feathers = acc.get("feathers")
    if feathers:
        bones = marks["bones"]
        for side in (1.0, -1.0):
            s = "l" if side > 0 else "r"
            for bone_name in ("forearm", "hand"):
                h, t = bones[f"{bone_name}_{s}"]
                count = feathers["wing"][bone_name]
                for k in range(count):
                    f = (k + 0.5) / count
                    root = h.lerp(t, f)
                    out = Vector((side * 0.35, 0.55, -0.75)).normalized()
                    length = feathers["wing_length"] * marks["scale"] * (0.7 + 0.5 * f if bone_name == "hand" else 0.75)
                    _vane(b, root, out, length, feathers["width"] * marks["scale"], f"{bone_name}_{s}", sides)
        tail_count = feathers["tail"]
        for k in range(tail_count):
            f = k / max(tail_count - 1, 1)
            bone_name = "tail_06" if f > 0.5 else "tail_05"
            h, t = bones[bone_name]
            side = 1.0 if k % 2 else -1.0
            spread = (f - 0.5) * 2.0
            out = Vector((spread * 0.9, 1.0, 0.10)).normalized()
            _vane(b, t.lerp(h, 0.35 + 0.1 * (k % 2)), out, feathers["tail_length"] * marks["scale"],
                  feathers["width"] * marks["scale"] * 1.1, bone_name, sides)
    return b.finish()


def _vane(b, root, direction, length, width, bone, sides):
    """A flat tapering feather vane (closed lens cross-section)."""
    d, side, up = _basis(direction)
    rings = []
    steps = 4
    for r in range(steps + 1):
        t = r / steps
        w = width * (0.35 + 0.65 * sin(pi * min(1.0, t * 0.85 + 0.12)))
        rings.append(_ring(root + d * (length * t), side, up, w, width * 0.06, max(6, sides)))
    b.sweep(rings, bone, FEATHER, tip=root + d * length * 1.06)


def tag_kind(acc_obj):
    """Copy `cr_acc_kind` into the `CR_AccKind` colour attribute (R = kind / 8)."""
    mesh = acc_obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    kl = bm.faces.layers.int.get("cr_acc_kind")
    col = bm.loops.layers.color.get("CR_AccKind") or bm.loops.layers.color.new("CR_AccKind")
    for f in bm.faces:
        k = f[kl] if kl is not None else KERATIN
        for lp in f.loops:
            lp[col] = (k / 8.0, 0.0, 0.0, 1.0)
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def material(appearance, spec, name):
    """Cycles material for claws, tongue, teeth, horn, ivory and feathers."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    n = Nodes(mat)
    bsdf = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, xyz.inputs[0])
    _, _, z = xyz.outputs
    attr = n.new("ShaderNodeAttribute", _attribute_name="CR_AccKind")
    sep = n.new("ShaderNodeSeparateColor")
    n.link(attr.outputs["Color"], sep.inputs["Color"])
    k8 = n.math("MULTIPLY", sep.outputs["Red"], 8.0)

    def is_kind(k):
        return n.math("COMPARE", k8, float(k), 0.5)

    striae = n.new("ShaderNodeTexNoise", Scale=60.0, Detail=5.0, Roughness=0.6)
    vec = n.new("ShaderNodeVectorMath", _operation="MULTIPLY")
    n.link(coords, vec.inputs[0])
    vec.inputs[1].default_value = (3.0, 3.0, 0.5)
    n.link(vec.outputs[0], striae.inputs["Vector"])
    pap = n.new("ShaderNodeTexNoise", Scale=180.0, Detail=4.0)
    n.link(coords, pap.inputs["Vector"])
    size = spec.get("size", 2.0)

    def lin(rgb):
        return tuple(_linear(v) for v in rgb) + (1.0,)

    c_ker = n.mix(n.ramp(striae.outputs["Fac"], 0.3, 0.75), lin(spec["keratin"][0]), lin(spec["keratin"][1]))
    c_ker = n.mix(n.math("MULTIPLY", n.ramp(z, 0.04 * size / 2.0, 0.005), 0.35), c_ker, lin((0.36, 0.31, 0.24)))
    c_tongue = n.mix(n.ramp(pap.outputs["Fac"], 0.3, 0.72), lin(spec["tongue"][0]), lin(spec["tongue"][1]))
    c_tooth = n.mix(n.ramp(striae.outputs["Fac"], 0.35, 0.8), lin((0.86, 0.82, 0.70)), lin((0.70, 0.63, 0.48)))
    c_horn = n.mix(n.ramp(striae.outputs["Fac"], 0.25, 0.8), lin((0.16, 0.13, 0.10)), lin((0.36, 0.31, 0.24)))
    ivory_band = n.new("ShaderNodeTexWave", _wave_type="RINGS", Scale=6.0, Distortion=3.0, Detail=2.0)
    n.link(coords, ivory_band.inputs["Vector"])
    c_ivory = n.mix(n.ramp(ivory_band.outputs["Fac"], 0.3, 0.9), lin((0.78, 0.70, 0.55)), lin((0.58, 0.47, 0.32)))
    c_ivory = n.mix(n.math("MULTIPLY", n.ramp(striae.outputs["Fac"], 0.45, 0.85), 0.5), c_ivory, lin((0.42, 0.33, 0.22)))
    vane = n.new("ShaderNodeTexWave", _wave_type="BANDS", Scale=90.0, Distortion=1.5)
    n.link(coords, vane.inputs["Vector"])
    c_feather = n.mix(n.ramp(vane.outputs["Fac"], 0.2, 0.8), _color(appearance, "dorsal"), _color(appearance, "pattern"))

    col = c_ker
    for k, c in ((TONGUE, c_tongue), (ENAMEL, c_tooth), (HORN, c_horn), (IVORY, c_ivory), (FEATHER, c_feather)):
        col = n.mix(is_kind(k), col, c)
    n.link(col, bsdf.inputs["Base Color"])
    rough = n.math("MULTIPLY_ADD", striae.outputs["Fac"], 0.12, 0.42)
    for k, r in ((TONGUE, 0.26), (ENAMEL, 0.30), (HORN, 0.55), (IVORY, 0.36), (FEATHER, 0.72)):
        rough = bio_lerp(n, is_kind(k), rough, r)
    n.link(n.math("ADD", rough, 0.0, clamp=True), bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = 0.0
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.30
    bump.inputs["Distance"].default_value = 0.002
    n.link(n.math("ADD", striae.outputs["Fac"], n.math("MULTIPLY", vane.outputs["Fac"], is_kind(FEATHER))),
           bump.inputs["Height"])
    n.link(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def bio_lerp(n, fac, a, b):
    return n.math("ADD", n.math("MULTIPLY", n.math("SUBTRACT", 1.0, fac), a), n.math("MULTIPLY", fac, b))
