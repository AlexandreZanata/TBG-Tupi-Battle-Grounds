"""Rider and saddle sockets on the measured back of a ridden ornithischian (ART-007).

As for the Ankylosaurus, `socket_saddle` sits on the highest skin point over the
midline at the saddle station along `spine_01`, and `socket_rider` the saddle's seat
height above it; both are bone children of `spine_01` with unit scale and the rest
pose's world orientation, so a level saddle stays level on the standing animal.
"""

import bpy
from mathutils import Matrix, Vector

from generators import mounting


def station(bones, along):
    """The saddle station `along` `spine_01` from its hip end, in the bones' space."""
    hip, chest = (Vector(point) for point in bones["spine_01"])
    return hip.lerp(chest, along)


def back_top(body, at):
    """The skin over the midline at the station's cross-section, found by a ray cast down onto
    the runtime mesh; a broad decimated back may have no vertex right at the station, where
    a highest-vertex search would land on the belly instead."""
    bpy.context.view_layer.update()
    hit, location, _, _ = body.ray_cast(Vector((0.0, at.y, 50.0)), Vector((0.0, 0.0, -1.0)))
    if hit:
        return location.z
    for reach in (0.04, 0.08, 0.14):
        near = [vertex.co.z for vertex in body.data.vertices
                if abs(vertex.co.x) < reach and abs(vertex.co.y - at.y) < 0.05]
        if near:
            return max(near)
    raise ValueError("no skin over the saddle station")


def place(armature, body, bones, along):
    """Create `socket_saddle` and `socket_rider` on `spine_01`; returns their rest positions."""
    at = station(bones, along)
    top = back_top(body, at)
    points = {
        "socket_saddle": Vector((0.0, at.y, top)),
        "socket_rider": Vector((0.0, at.y, top + mounting.SADDLE_SEAT_M)),
    }
    for name, point in points.items():
        socket = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(socket)
        socket.parent = armature
        socket.parent_type, socket.parent_bone = "BONE", "spine_01"
        bpy.context.view_layer.update()
        socket.matrix_world = Matrix.Translation(point)
        bpy.context.view_layer.update()
        # Strip bone-parent decomposition drift so glTF exports exact unit scale (ART-007-I03).
        location, rotation, _ = (socket.matrix_parent_inverse @ socket.matrix_basis).decompose()
        socket.matrix_parent_inverse = Matrix()
        socket.location = location
        socket.rotation_mode = "QUATERNION"
        socket.rotation_quaternion = rotation.normalized()
        socket.scale = (1.0, 1.0, 1.0)
    return points
