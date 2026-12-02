"""Sample posed grip/weapon surface distances and rider/saddle socket registration in Blender meters."""

from pathlib import Path
import json
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mounted import _load, _play, _seat_offset


def attach(child, socket, offset=None):
    child["root"].parent = socket
    child["root"].matrix_parent_inverse = Matrix()
    child["root"].matrix_basis = offset if offset is not None else Matrix()


def surfaces(objects):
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


def fingers(model, side, other):
    graph = bpy.context.evaluated_depsgraph_get()
    obj = next(o for o in model["objects"] if o.type == "MESH" and o.vertex_groups)
    groups = {obj.vertex_groups[name + "_" + side].index for name in ("thumb", "fingers")}
    skin = obj.evaluated_get(graph)
    mesh = skin.to_mesh()
    dist = []
    for v in mesh.vertices:
        if not any(g.group in groups and g.weight > 0.5 for g in v.groups):
            continue
        point = skin.matrix_world @ v.co
        _, _, _, d = other.find_nearest(point)
        dist.append(-d if inside(other, point) else d)
    skin.to_mesh_clear()
    dist.sort()
    return {
        "sampled_vertices": len(dist),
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
            record[f"{clip}_{frame}"] = {side: fingers(model, side, weapon_surface) for side in ("l", "r")}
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
