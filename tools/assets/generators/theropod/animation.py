"""Bake procedural body and leg controls onto the light theropod deform rig."""

from math import cos, radians, sin, sqrt, tau

import bpy
from mathutils import Quaternion, Vector

from generators.theropod_family import BITE_CONTACT_FRAME, CLIP_FRAMES, WALK_SPEED_MM_PER_S

FORWARD = Vector((0.0, -1.0, 0.0))
UP = Vector((0.0, 0.0, 1.0))
ACROSS = Vector((1.0, 0.0, 0.0))
STANCE = .58
FPS = 30

# Forward body shift, vertical drop, torso roll, neck extension and jaw pitch.
BITE_POSES = (
    (0, (0.0, 0.0, 0.0, 0.0, 0.0)),
    (4, (-.10, -.078, -5.5, -6.5, 14.0)),
    (5, (.03, -.062, -.5, -6.0, 16.0)),
    (BITE_CONTACT_FRAME, (.23, -.052, 7.5, -7.0, 1.0)),
    (9, (.18, -.056, 6.5, -6.0, 0.0)),
    (16, (.06, -.02, 2.0, -2.5, 3.0)),
    (CLIP_FRAMES["Attack"], (0.0, 0.0, 0.0, 0.0, 0.0)),
)


def _smooth(value):
    return value * value * (3.0 - 2.0 * value)


def _sample_bite(frame):
    for (first, a), (last, b) in zip(BITE_POSES, BITE_POSES[1:]):
        if frame <= last:
            blend = _smooth((frame - first) / (last - first))
            return tuple(x + (y - x) * blend for x, y in zip(a, b))
    return BITE_POSES[-1][1]


def _turn(bone, axis, degrees):
    local = bone.bone.matrix_local.to_quaternion().inverted() @ axis
    bone.rotation_quaternion @= Quaternion(local, radians(degrees))


def _translate(bone, vector):
    bone.location = bone.bone.matrix_local.to_quaternion().inverted() @ vector


def _walk_foot(phase):
    """Stance moves rearward at the authored ground speed, then swings level."""
    span = WALK_SPEED_MM_PER_S / 1000 * CLIP_FRAMES["Walk"] / FPS * STANCE
    if phase < STANCE:
        return (-span / 2 + span * phase / STANCE, 0.0, 0.0)
    lift = (phase - STANCE) / (1.0 - STANCE)
    y = span / 2 - span * _smooth(lift)
    arch = sin(tau / 2 * lift)
    height = .118 * arch ** 1.4
    # Push off toe-down, then raise the toes for a clear landing.
    pitch = 10.0 * sin(tau * lift) * arch
    return (y, height, pitch)


def _bend_leg(hip, target, rest_hip, rest_knee, rest_ankle):
    thigh = (rest_knee - rest_hip).length
    shin = (rest_ankle - rest_knee).length
    direction = (target - hip).normalized()
    distance = min(thigh + shin - 1e-5, max(abs(thigh - shin) + 1e-5, (target - hip).length))
    pole = rest_knee - rest_hip
    bend = (pole - direction * pole.dot(direction)).normalized()
    pivot = (thigh * thigh - shin * shin + distance * distance) / (2 * distance)
    height = sqrt(max(0.0, thigh * thigh - pivot * pivot))
    return hip + direction * pivot + bend * height, hip + direction * distance


def _aim(bone, old, new):
    return old.rotation_difference(new) @ bone.bone.matrix_local.to_quaternion()


def _world_rotation(bone, parent_rotation, wanted):
    rest = bone.parent.bone.matrix_local.to_quaternion().inverted() @ bone.bone.matrix_local.to_quaternion()
    bone.rotation_quaternion = (parent_rotation @ rest).inverted() @ wanted


def _pose_leg(bones, points, side, foot_pose):
    thigh, shin, foot, toe = (bones[f"{name}_{side}"] for name in ("thigh", "shin", "foot", "toe"))
    hip, old_knee = points[thigh.name]
    old_ankle = points[shin.name][1]
    y, z, pitch = foot_pose
    target = old_ankle + Vector((0.0, y, z))
    knee, ankle = _bend_leg(thigh.head, target, hip, old_knee, old_ankle)
    thigh_rot = _aim(thigh, old_knee - hip, knee - thigh.head)
    shin_rot = _aim(shin, old_ankle - old_knee, ankle - knee)
    foot_rot = Quaternion(ACROSS, radians(pitch)) @ foot.bone.matrix_local.to_quaternion()
    _world_rotation(thigh, thigh.parent.matrix.to_quaternion(), thigh_rot)
    _world_rotation(shin, thigh_rot, shin_rot)
    _world_rotation(foot, shin_rot, foot_rot)
    _turn(toe, ACROSS, pitch * .3)


def _idle(bones, phase):
    wave = sin(tau * phase)
    _translate(bones["pelvis"], UP * (.012 * wave))
    _turn(bones["spine_02"], ACROSS, -1.6 * wave)
    _turn(bones["neck_01"], ACROSS, 1.3 * wave)
    _turn(bones["head"], UP, wave * 2.6)
    for index in range(1, 7):
        _turn(bones[f"tail_{index:02}"], UP, .7 * sin(tau * phase - index * .33))
    return ((0.0, 0.0, 0.0),) * 2


def _walk(bones, phase):
    beat = tau * phase
    _translate(bones["pelvis"], ACROSS * (.026 * sin(beat)) + UP * (.014 - .024 * cos(2 * beat)))
    _turn(bones["pelvis"], FORWARD, 3.2 * sin(beat))
    _turn(bones["spine_02"], FORWARD, -2.5 * sin(beat))
    _turn(bones["neck_01"], ACROSS, 2.5 * cos(2 * beat))
    _turn(bones["head"], UP, -2.3 * sin(beat - .4))
    for side, sign in (("l", 1), ("r", -1)):
        _turn(bones[f"arm_{side}"], ACROSS, 7.0 * sign * sin(beat - .52))
        _turn(bones[f"forearm_{side}"], ACROSS, 4.0 * sign * sin(beat - .18))
    for index in range(1, 7):
        _turn(bones[f"tail_{index:02}"], UP, -2.5 * sin(beat - index * .38))
        _turn(bones[f"tail_{index:02}"], ACROSS, .75 * cos(2 * beat - index * .21))
    return _walk_foot(phase), _walk_foot((phase + .5) % 1.0)


def _bite(bones, frame):
    drive, drop, thorax, neck, jaw = _sample_bite(frame)
    _translate(bones["pelvis"], FORWARD * drive + UP * drop)
    _turn(bones["spine_01"], ACROSS, thorax * .32)
    _turn(bones["spine_02"], ACROSS, thorax * .68)
    _turn(bones["neck_01"], ACROSS, neck * .62)
    _turn(bones["neck_02"], ACROSS, neck * .38)
    _turn(bones["head"], ACROSS, -thorax * .35)
    _turn(bones["jaw"], ACROSS, jaw)
    for side in ("l", "r"):
        _turn(bones[f"arm_{side}"], ACROSS, -.7 * thorax)
    for index in range(1, 7):
        _turn(bones[f"tail_{index:02}"], ACROSS, -thorax * .3 / index)
        _turn(bones[f"tail_{index:02}"], UP, -drive * (16.0 - index))
    return ((0.0, 0.0, 0.0),) * 2


def _pose(bones, points, clip, index):
    for bone in bones:
        bone.rotation_quaternion = Quaternion()
    phase = index % CLIP_FRAMES[clip] / CLIP_FRAMES[clip]
    if clip == "Idle":
        feet = _idle(bones, phase)
    elif clip == "Walk":
        feet = _walk(bones, phase)
    else:
        feet = _bite(bones, index)
    bpy.context.view_layer.update()
    for side, foot_pose in zip(("l", "r"), feet):
        _pose_leg(bones, points, side, foot_pose)


def bake(rig, points):
    """Sample the body and foot controls at 30 Hz and retain only deform channels."""
    state = rig.animation_data_create()
    bones = rig.pose.bones
    for bone in bones:
        bone.rotation_mode = "QUATERNION"

    for clip, frame_count in CLIP_FRAMES.items():
        action = bpy.data.actions.new(clip)
        state.action = action
        state.use_nla = False
        for index in range(frame_count + 1):
            _pose(bones, points, clip, index)
            for bone in bones:
                if bone.name != "root":
                    bone.keyframe_insert("rotation_quaternion", frame=index + 1, group=bone.name)
            bones["pelvis"].keyframe_insert("location", frame=index + 1, group="pelvis")
        track = state.nla_tracks.new()
        track.name = clip
        strip = track.strips.new(clip, 1, action)
        strip.name = clip
        if strip.action_slot is None and strip.action_suitable_slots:
            strip.action_slot = strip.action_suitable_slots[0]
        state.action = None

    for bone in bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector((0.0, 0.0, 0.0))
    state.use_nla = True
    bpy.context.view_layer.update()
