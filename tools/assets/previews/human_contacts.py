"""Sample posed grip/weapon surface distances and rider/saddle socket registration in Blender meters."""

from pathlib import Path
import json
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from mounted import _load, _play, _seat_offset
from generators.humanoid_digits import bone_names


def attach(child, socket, offset=None):
    child["root"].parent = socket
    child["root"].matrix_parent_inverse = Matrix()
    child["root"].matrix_basis = offset if offset is not None else Matrix()


def surfaces(objects, labels=None):
    graph = bpy.context.evaluated_depsgraph_get()
    verts = []
    triangles = []
    for obj in objects:
        if obj.type != "MESH":
            continue
        skin = obj.evaluated_get(graph)
        mesh = skin.to_mesh()
        mesh.calc_loop_triangles()
        base = len(verts)
        verts.extend(skin.matrix_world @ v.co for v in mesh.vertices)
        triangles.extend(tuple(base + i for i in tri.vertices) for tri in mesh.loop_triangles)
        if labels is not None:
            for triangle in mesh.loop_triangles:
                weights = {}
                for index in triangle.vertices:
                    for item in mesh.vertices[index].groups:
                        name = obj.vertex_groups[item.group].name
                        weights[name] = weights.get(name, 0.0) + item.weight
                labels.append(max(weights, key=weights.get) if weights else obj.name)
        skin.to_mesh_clear()
    return BVHTree.FromPolygons(verts, triangles, all_triangles=True)


def inside(surface, point):
    # Ray parity avoids giving an exterior point a negative sign at a concave stock/trigger corner.
    votes = 0
    for normal in ((0.83, 0.38, 0.47), (-0.26, 0.91, 0.32), (0.34, -0.42, 0.84)):
        direction = Vector(normal).normalized()
        origin = point
        hits = 0
        while hits < 128:
            contact, _, _, _ = surface.ray_cast(origin, direction, 4.0)
            if contact is None:
                break
            hits += 1
            origin = contact + direction * 0.000006
        votes += hits % 2
    return votes >= 2


def digit_groups(model, side):
    """The thumb and finger vertex groups of one hand: per phalanx on `humanoid_v2`, merged on `humanoid_v1`."""
    obj = next(o for o in model["objects"] if o.type == "MESH" and o.vertex_groups)
    v2 = bone_names(side)
    return v2 if all(name in obj.vertex_groups for name in v2) else ["thumb_" + side, "fingers_" + side]


def vertex_contacts(model, group_names, other, other_labels=None):
    graph = bpy.context.evaluated_depsgraph_get()
    obj = next(o for o in model["objects"] if o.type == "MESH" and o.vertex_groups)
    groups = {obj.vertex_groups[name].index for name in group_names}
    skin = obj.evaluated_get(graph)
    mesh = skin.to_mesh()
    dist = []
    deepest = None
    for v in mesh.vertices:
        # Summed, so a v2 vertex blended between two phalanges still counts as finger skin.
        if sum(g.weight for g in v.groups if g.group in groups) <= 0.5:
            continue
        point = skin.matrix_world @ v.co
        nearest, _, face, d = other.find_nearest(point)
        signed = -d if inside(other, point) else d
        if other_labels is not None and (deepest is None or signed < deepest[0]):
            own_group = obj.vertex_groups[max(v.groups, key=lambda item: item.weight).group].name
            deepest = (signed, {"rider_joint": own_group, "mount_joint": other_labels[face],
                                "point_m": [round(value, 4) for value in point],
                                "nearest_m": [round(value, 4) for value in nearest]})
        dist.append(signed)
    skin.to_mesh_clear()
    dist.sort()
    return {
        **({"deepest_pair": deepest[1]} if deepest is not None else {}),
        "sampled_vertices": len(dist),
        "penetrating_vertices": sum(value < -0.0001 for value in dist),
        "nearest_absolute_mm": round(min(abs(v) for v in dist) * 1000, 2),
        "deepest_signed_mm": round(dist[0] * 1000, 2),
        "median_signed_mm": round(dist[len(dist) // 2] * 1000, 2),
    }


def sample(source):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = 30
    assets = Path(__file__).resolve().parents[3] / "assets"
    model = _load(source)
    offset = _seat_offset(model)
    weapon = _load(assets / "equipment/besta_tupi/lod0.glb")
    attach(weapon, model["sockets"]["socket_weapon_right"])
    record = {}
    for clip, frames in [("Aim", (0, 24)), ("Shoot", (0, 3, 8)), ("Reload", (0, 9, 18, 26))]:
        for frame in frames:
            _play(model, clip, frame)
            bpy.context.view_layer.update()
            weapon_surface = surfaces(weapon["objects"])
            record[f"{clip}_{frame}"] = {
                side: vertex_contacts(model, digit_groups(model, side), weapon_surface)
                for side in ("l", "r")
            }
    mount = _load(assets / "creatures/raptor_forest/lod0.glb")
    saddle = _load(assets / "equipment/raptor_saddle/lod0.glb")
    attach(saddle, mount["sockets"]["socket_saddle"])
    attach(model, mount["sockets"]["socket_rider"], offset)
    _play(model, "-", 0)
    _play(mount, "-", 0)
    bpy.context.view_layer.update()
    record["rest_seat_registration_mm"] = round(
        1000
        * (
            model["sockets"]["socket_seat"].matrix_world.translation
            - mount["sockets"]["socket_rider"].matrix_world.translation
        ).length,
        3,
    )
    for clip, frame in [("RideIdle", 3), ("RideWalk", 9), ("RideRun", 6)]:
        _play(mount, {"RideIdle": "Idle", "RideWalk": "Walk", "RideRun": "Run"}[clip], frame)
        _play(model, clip, frame)
        bpy.context.view_layer.update()
        saddle_surface = surfaces(saddle["objects"])
        mount_parts = []
        mount_surface = surfaces(mount["objects"], mount_parts)
        record[clip + "_leg_to_raptor"] = {
            side: vertex_contacts(model, ("thigh_" + side, "shin_" + side), mount_surface, mount_parts)
            for side in ("l", "r")
        }
        leg = {}
        for side in ("l", "r"):
            b = model["armature"].pose.bones["toe_" + side]
            point = model["armature"].matrix_world @ b.head
            leg[side] = round(saddle_surface.find_nearest(point)[3] * 1000, 2)
        record[clip + "_ball_to_saddle_surface_mm"] = leg
    return record


if __name__ == "__main__":
    source, out = (Path(a).resolve() for a in sys.argv[sys.argv.index("--") + 1 :])
    out.write_text(json.dumps(sample(source), indent=2) + "\n")
