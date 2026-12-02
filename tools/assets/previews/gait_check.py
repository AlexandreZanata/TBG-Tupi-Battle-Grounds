"""Measure foot contact and ground clearance of a published GLB's clips (SR12).

The root is moved forward at each clip's locomotion speed, as the client does,
and every stance is checked for slip: a planted ball of the foot must not move
in the world. Reports JSON. Run:

blender --background --factory-startup --python gait_check.py -- \
    <report.json> <lod.glb> <Clip>:<mm_per_s>[,<Clip>:<mm_per_s>...] [--feet toe_l,toe_r] [--markers]

Speed 0 checks a clip in place (Idle, Hit, Death). For every clip the report
lists the lowest skin vertex at the first and last frame, which shows a body
sinking into or floating above the ground.
"""

import json
import sys
from pathlib import Path

import bpy
from mathutils import Vector

FPS = 30
CONTACT_M = 0.012


def _load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    return [obj for obj in bpy.data.objects if obj not in before]


def _play(armature, strip, frame):
    state = armature.animation_data
    for track in state.nla_tracks:
        track.mute = True
    state.action = strip.action
    if strip.action_slot is not None:
        state.action_slot = strip.action_slot
    bpy.context.scene.frame_set(frame + 1)


def _lowest(meshes, parts=False):
    """Lowest skin point and the joint that mostly moves it; with `parts`, per joint."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    lowest, owner, by_joint = None, None, {}
    for obj in meshes:
        evaluated = obj.evaluated_get(depsgraph)
        mesh = evaluated.to_mesh()
        for vertex in mesh.vertices:
            z = (evaluated.matrix_world @ vertex.co).z
            source = obj.data.vertices[vertex.index]
            group = max(source.groups, key=lambda item: item.weight, default=None)
            name = obj.vertex_groups[group.group].name if group else None
            by_joint[name] = min(by_joint.get(name, z), z)
            if lowest is None or z < lowest:
                lowest, owner = z, name
        evaluated.to_mesh_clear()
    if parts:
        return {name: round(value, 3) for name, value in sorted(by_joint.items(), key=lambda item: str(item[0]))}
    return [round(lowest, 4), owner]


def _stances(track):
    """Split per-frame (contact, position) samples into contact runs."""
    runs, current = [], []
    for contact, point in track:
        if contact:
            current.append(point)
        elif current:
            runs.append(current)
            current = []
    if current:
        runs.append(current)
    return runs


def _subframe_contacts(armature, strip, speed, feet):
    """Measure the cyclic support interval from ground height and published foot velocity."""
    start, end = strip.action.frame_range
    steps = max(120, round((end - start) * 4))
    seconds = (end - start) / FPS
    points = {name: [] for name in feet}
    _play(armature, strip, 0)
    for index in range(steps):
        frame = start + (end - start) * index / steps
        bpy.context.scene.frame_set(int(frame), subframe=frame - int(frame))
        for name in feet:
            points[name].append(armature.matrix_world @ armature.pose.bones[name].head)

    result = {}
    for name, path in points.items():
        floor = min(p.z for p in path)
        pairs = list(zip(path, path[1:] + path[:1]))
        # A grounded foot travels backwards in model space at the registered ground speed.
        support = [max(a.z, b.z) <= floor + 0.025
                   and abs((b.y - a.y) * steps / seconds - speed) <= 0.15 * speed
                   for a, b in pairs]
        starts = [i for i in range(steps) if support[i] and not support[i - 1]]
        spans = []
        for i in starts:
            length = 1
            while length < steps and support[(i + length) % steps]:
                length += 1
            spans.append((length, i))
        length, start_index = max(spans, default=(int(all(support)) * steps, 0))
        result[name] = {
            "touchdown_phase": round(start_index / steps, 4),
            "liftoff_phase": round(((start_index + length) % steps) / steps, 4),
            "stance_fraction": round(length / steps, 4),
            "peak_marker_height_m": round(max(p.z for p in path), 5),
            "max_neighbor_height_change_m": round(max(abs(a.z - b.z) for a, b in pairs), 5),
        }
    return {"samples_per_cycle": steps, "feet": result}


def _clip(armature, meshes, strip, speed, feet, markers=False):
    first, last = (int(value) for value in strip.action.frame_range)
    count = last - first
    samples = {name: [] for name in feet}
    for index in range(count + 1):
        _play(armature, strip, index)
        travel = speed * index / FPS
        for name in feet:
            ball = armature.matrix_world @ armature.pose.bones[name].head
            # The animal faces -Y; moving the root forward shifts every foot by -travel.
            samples[name].append(Vector((ball.x, ball.y - travel, ball.z)))
    result = {"frames": count, "seconds": round(count / FPS, 4), "speed_m_per_s": speed}
    for name, points in samples.items():
        floor = min(point.z for point in points)
        track = [(point.z <= floor + CONTACT_M, point) for point in points]
        slips = [max((point - run[0]).to_2d().length for point in run) for run in _stances(track)]
        result[name] = {
            "lowest_ball_m": round(floor, 4),
            "highest_ball_m": round(max(point.z for point in points), 4),
            "stance_frames": sum(contact for contact, _ in track),
            "max_slip_m": round(max(slips, default=0.0), 4),
        }
    _play(armature, strip, 0)
    result["lowest_skin_first_m"] = _lowest(meshes)
    _play(armature, strip, count)
    result["lowest_skin_last_m"] = _lowest(meshes)
    if speed == 0:
        result["lowest_by_joint_last_m"] = _lowest(meshes, parts=True)
    if markers and speed > 0:
        result["subframe_contacts"] = _subframe_contacts(armature, strip, speed, feet)
    return result


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    report, model, specs = Path(args[0]), Path(args[1]), args[2]
    feet = ["toe_l", "toe_r"]
    if "--feet" in args:
        feet = args[args.index("--feet") + 1].split(",")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = FPS
    objects = _load(model)
    armature = next(obj for obj in objects if obj.type == "ARMATURE")
    # Only skinned meshes: the importer may add display shapes for bones.
    meshes = [obj for obj in objects if obj.type == "MESH" and obj.find_armature() is not None]
    strips = {strip.action.name: strip for track in armature.animation_data.nla_tracks for strip in track.strips}
    results = {}
    for spec in specs.split(","):
        clip, speed = spec.split(":")
        if clip in strips:
            results[clip] = _clip(armature, meshes, strips[clip], int(speed) / 1000, feet, "--markers" in args)
        else:
            results[clip] = {"missing": True, "clips": sorted(strips)}
    report.write_text(json.dumps(results, indent=2, sort_keys=True) + "\n", encoding="ascii")


main()
