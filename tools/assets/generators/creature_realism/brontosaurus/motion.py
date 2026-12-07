"""18-clip animation library for Brontosaurus excelsus (`sauropod_colossal_v1`), baked at 30 Hz.

Authors every clip on a Blender two-bone foot-locked IK solver (`arm->forearm->hand`,
`thigh->shin->foot`) so supporting columnar feet remain firmly planted on `z=0` with
zero foot sliding, distributes neck and tail motion fluidly across all 6 neck and 8 tail
segments, bakes to clean FK deform curves (`LINEAR`, loop-closed <= 0.5 deg / 1 mm),
and removes all temporary IK constraints/empties before GLB export.
"""

from math import asin, cos, pi, sin
import bpy
from mathutils import Euler, Quaternion, Vector

from ... import sauropod_colossal_family as family
from .. import common

FPS = 30
RAD = pi / 180.0


def _q(deg_x=0.0, deg_y=0.0, deg_z=0.0):
    """Local joint rotation in Euler XYZ degrees (`+X` pitches head/tail downward in -Y dir)."""
    return Euler((deg_x * RAD, deg_y * RAD, deg_z * RAD), "XYZ").to_quaternion()


def _reset_pose(arm):
    for pb in arm.pose.bones:
        pb.rotation_mode = "QUATERNION"
        pb.location = (0.0, 0.0, 0.0)
        pb.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)


def _calibrate_pole_angle(
    arm, pb_upper, pb_lower, target_empty, pole_empty, rest_mid_world
):
    """Find the IK pole_angle `(0, pi/2, -pi/2, pi)` that keeps knee/elbow aligned to rest pose."""
    ik = arm.pose.bones[pb_lower].constraints.new("IK")
    ik.target = target_empty
    ik.pole_target = pole_empty
    ik.chain_count = 2
    ik.use_tail = True

    best_ang, best_err = 0.0, 1e18
    for cand in (0.0, pi * 0.5, -pi * 0.5, pi):
        ik.pole_angle = cand
        bpy.context.view_layer.update()
        solved_mid = arm.matrix_world @ arm.pose.bones[pb_upper].tail
        err = (solved_mid - rest_mid_world).length
        if err < best_err:
            best_err = err
            best_ang = cand
    ik.pole_angle = best_ang
    return ik


def _setup_quadruped_ik(arm, bones):
    """Attach world-space foot IK targets & knee/elbow pole targets for all 4 legs."""
    helpers = []
    constraints = []
    targets = {}

    specs = []
    for sgn, s in ((1.0, "l"), (-1.0, "r")):
        # Forelimb: ankle/wrist target at hand[0], elbow pole cleanly behind (+Y)
        specs.append(
            (
                f"fore_{s}",
                f"arm_{s}",
                f"forearm_{s}",
                f"hand_{s}",
                Vector(bones[f"hand_{s}"][0]),
                Vector(bones[f"arm_{s}"][1]) + Vector((sgn * 0.08, 3.0, 0.0)),
                Vector(bones[f"arm_{s}"][1]),
            )
        )
        # Hindlimb: ankle target at foot[0], knee pole cleanly in front (-Y)
        specs.append(
            (
                f"hind_{s}",
                f"thigh_{s}",
                f"shin_{s}",
                f"foot_{s}",
                Vector(bones[f"foot_{s}"][0]),
                Vector(bones[f"thigh_{s}"][1]) + Vector((sgn * 0.08, -3.5, 0.0)),
                Vector(bones[f"thigh_{s}"][1]),
            )
        )

    _reset_pose(arm)
    bpy.context.view_layer.update()
    for key, upper_b, lower_b, foot_b, ankle_pos, pole_pos, mid_pos in specs:
        tgt = bpy.data.objects.new(f"_ik_{key}", None)
        tgt.location = ankle_pos
        bpy.context.collection.objects.link(tgt)

        pole = bpy.data.objects.new(f"_pole_{key}", None)
        pole.location = pole_pos
        bpy.context.collection.objects.link(pole)

        ik = _calibrate_pole_angle(arm, upper_b, lower_b, tgt, pole, mid_pos)
        helpers.extend((tgt, pole))
        constraints.append((arm.pose.bones[lower_b], ik))
        targets[key] = (tgt, ankle_pos, foot_b)

    return targets, helpers, constraints


def _clear_action(arm):
    if arm.animation_data and arm.animation_data.action:
        act = arm.animation_data.action
        arm.animation_data.action = None
        act.use_fake_user = True


def _distribute_neck(
    arm,
    total_pitch,
    total_yaw,
    total_roll=0.0,
    weights=(0.12, 0.16, 0.20, 0.20, 0.18, 0.14),
):
    """Distribute neck pitch/yaw smoothly over `neck_01..06` avoiding sharp tube kinks."""
    for i, w in enumerate(weights, start=1):
        arm.pose.bones[f"neck_0{i}"].rotation_quaternion = _q(
            total_pitch * w, total_roll * w, total_yaw * w
        )


def _distribute_tail(
    arm, amp_yaw, amp_pitch, phase, wave_delay=0.55, stiffness_drop=0.22
):
    """Apply inertial traveling wave along `tail_01..tail_08` (weight + momentum + whip)."""
    for i in range(1, 9):
        frac = (i - 1) / 7.0
        gain = 1.0 + frac * 1.15 - stiffness_drop * (1.0 - frac)
        p = phase - i * wave_delay
        yaw = amp_yaw * gain * sin(p) * (1.0 / 8.0) * 1.4
        pitch = amp_pitch * gain * cos(p * 0.9) * (1.0 / 8.0)
        arm.pose.bones[f"tail_0{i}"].rotation_quaternion = _q(pitch, 0.0, yaw)


def _foot_cycle(u, duty, stride_y, step_h, base_pos, pelvis_pitch_compensate=0.0):
    """Return `(world_pos, toe_pitch_deg, foot_pitch_deg)` for quadrupedal stride phase `u in [0, 1)`."""
    if u < duty:
        # Stance: planted linearly backward (`-Y` -> `+Y`) matching exact world ground travel
        s = u / duty
        dy = (-0.5 + s) * stride_y
        dz = 0.0
        foot_p = -pelvis_pitch_compensate
        toe_p = 0.0
    else:
        # Swing: parabolic arch lifting foot pad clear of ground, ankle relaxes smoothly
        s = (u - duty) / (1.0 - duty)
        dy = (0.5 - s) * stride_y
        lift = sin(pi * s)
        dz = step_h * (lift**0.85)
        foot_p = -14.0 * lift
        toe_p = 18.0 * lift
    pos = base_pos + Vector((0.0, dy, dz))
    return pos, foot_p, toe_p


def _reach_height(arm, chain, end, height):
    """Correct the sagittal reach in world space after body roll and foot IK."""
    joints = [arm.pose.bones[name] for name in chain]
    tip = arm.pose.bones[end]
    for _ in range(4):
        delta = tip.tail - joints[0].head
        reach = delta.length
        axis = Vector((-delta.y, delta.x, 0)).normalized()
        if reach < 1e-4 or axis.length_squared < 0.5:
            break
        target = max(-0.96, min(0.96, (height - joints[0].head.z) / reach))
        pitch = asin(max(-1, min(1, delta.z / reach))) - asin(target)
        if abs(pitch) < 0.003:
            break
        for i, bone in enumerate(joints):
            bone_axis = bone.matrix.to_quaternion().inverted() @ axis
            fraction = (2 * (len(joints) - i)) / (len(joints) * (len(joints) + 1))
            bone.rotation_quaternion = bone.rotation_quaternion @ Quaternion(
                bone_axis, pitch * fraction * 1.3
            )
        bpy.context.view_layer.update()


def _support_neck(arm, clip, u):
    if clip == "Death":
        weight = common.smoothstep(0.25, 0.88, u)
        terminal = 0.24
    elif clip in ("Graze", "Drink"):
        weight = common.smoothstep(0, 0.23, u) * (1 - common.smoothstep(0.77, 1, u))
        terminal = 0.44 if clip == "Graze" else 0.23
    else:
        return
    if weight < 0.001:
        return
    size = arm.data.bones["head"].tail_local.z / 8.06
    reference = arm.data.bones["head"].tail_local.z
    _reach_height(
        arm,
        [f"neck_{i:02}" for i in range(1, 7)],
        "head",
        reference * (1 - weight) + terminal * size * weight,
    )
    if clip == "Death":
        reference = arm.data.bones["tail_08"].tail_local.z
        _reach_height(
            arm,
            [f"tail_{i:02}" for i in range(1, 9)],
            "tail_08",
            reference * (1 - weight) + 0.12 * size * weight,
        )


def _record_and_bake(
    arm, clip_name, n_frames, pose_fn, targets, loop=False, translate_bones=("pelvis",)
):
    """Step through `0..n_frames` keying IK targets + FK rig, bake cleanly to Game Rig."""
    scene = bpy.context.scene
    scene.frame_start = 0
    scene.frame_end = n_frames

    _clear_action(arm)
    tmp_act = bpy.data.actions.new(f"_tmp_{clip_name}")
    arm.animation_data_create()
    arm.animation_data.action = tmp_act
    for target, _, _ in targets.values():
        target.animation_data_clear()

    if "lids" in arm.pose.bones:
        translate_bones = (*translate_bones, "lids")

    for f in range(n_frames + 1):
        u = f / float(n_frames)
        scene.frame_set(f)
        _reset_pose(arm)
        for key, (tgt, base_pos, _) in targets.items():
            tgt.location = base_pos
        pose_fn(u, f, n_frames)
        if "lids" in arm.pose.bones:
            blink = (
                max(0, 1 - abs(u - 0.72) / 0.024)
                if clip_name != "Death"
                else common.smoothstep(0.44, 0.85, u)
            )
            arm.pose.bones["lids"].location = Vector((0, 0, -0.052 * blink))
        # Gestures and pelvis offsets are authored in the animal's anatomical axes.
        # Convert each to that joint's rolled rest frame before Blender solves foot IK.
        for pb in arm.pose.bones:
            rest = pb.bone.matrix_local.to_quaternion()
            pb.rotation_quaternion = rest.inverted() @ pb.rotation_quaternion @ rest
            if pb.name in translate_bones:
                pb.location = rest.inverted() @ pb.location
        bpy.context.view_layer.update()

        if "neck_06" in arm.pose.bones:
            _support_neck(arm, clip_name, u)

        # Key every deform bone (except root) + IK target objects so nla.bake solves smoothly
        for key, (tgt, _, _) in targets.items():
            tgt.keyframe_insert(data_path="location", frame=f)
        for pb in arm.pose.bones:
            if pb.name == "root":
                continue
            if pb.name in translate_bones:
                pb.keyframe_insert(data_path="location", frame=f)
            pb.keyframe_insert(data_path="rotation_quaternion", frame=f)

    # Select all non-root deform bones and bake solved IK + FK poses into permanent clip Action
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="POSE")
    bpy.ops.pose.select_all(action="DESELECT")
    for pb in arm.pose.bones:
        pb.bone.select = pb.name != "root"
    bpy.ops.nla.bake(
        frame_start=0,
        frame_end=n_frames,
        step=1,
        only_selected=True,
        visual_keying=True,
        clear_constraints=False,
        use_current_action=False,
        bake_types={"POSE"},
    )
    bpy.ops.object.mode_set(mode="OBJECT")

    baked_act = arm.animation_data.action
    baked_act.name = clip_name
    baked_act.use_fake_user = True
    common.finalize_baked_action(baked_act, loop=loop, translate_bones=translate_bones)

    # Clean up temporary control action & strip any unbaked channels
    if tmp_act.name in bpy.data.actions:
        bpy.data.actions.remove(tmp_act)
    return baked_act


def bake_all(arm, landmarks, mount_mode=False):
    """Author and bake all 18 `sauropod_colossal_v1` animations cleanly onto `arm`."""
    bones = landmarks["bones"]
    L = landmarks["params"]["L"]
    targets, helpers, constraints = _setup_quadruped_ik(arm, bones)
    actions = []

    def _pin_all_feet():
        for key, (tgt, base_pos, _) in targets.items():
            tgt.location = base_pos

    # 1. Idle (4.0 s = 120f loop): heavy poise, subtle belly breath, lazy tail & gentle neck sway
    def pose_idle(u, f, n):
        _pin_all_feet()
        ph = 2.0 * pi * u
        arm.pose.bones["pelvis"].location = Vector(
            (0.03 * L * sin(ph), 0.0, -0.02 * L * (0.5 - 0.5 * cos(ph)))
        )
        arm.pose.bones["spine_01"].rotation_quaternion = _q(
            0.8 * sin(ph), 0.5 * sin(ph), 0.8 * cos(ph)
        )
        arm.pose.bones["spine_02"].rotation_quaternion = _q(
            1.2 * sin(ph), 0.0, -0.6 * cos(ph)
        )
        arm.pose.bones["spine_03"].rotation_quaternion = _q(
            -0.8 * sin(ph), 0.0, 0.5 * cos(ph)
        )
        _distribute_neck(arm, 5.0 * sin(ph), 7.5 * sin(ph + 0.4), 1.5 * cos(ph))
        arm.pose.bones["head"].rotation_quaternion = _q(
            -2.5 * sin(ph), 0.0, 3.0 * cos(ph)
        )
        arm.pose.bones["jaw"].rotation_quaternion = _q(
            1.2 + 0.8 * sin(ph * 2.0), 0.0, 0.0
        )
        _distribute_tail(arm, 16.0, 5.0, ph)

    actions.append(_record_and_bake(arm, "Idle", 120, pose_idle, targets, loop=True))

    # 2. Breathe (3.0 s = 90f loop): steady deep costal lung heave & relaxed cervical equilibrium
    def pose_breathe(u, f, n):
        _pin_all_feet()
        ph = 2.0 * pi * u
        b = 0.5 - 0.5 * cos(ph)
        arm.pose.bones["pelvis"].location = Vector((0.0, 0.0, -0.025 * L * b))
        arm.pose.bones["spine_01"].rotation_quaternion = _q(-1.6 * b, 0.0, 0.0)
        arm.pose.bones["spine_02"].rotation_quaternion = _q(-2.2 * b, 0.0, 0.0)
        arm.pose.bones["spine_03"].rotation_quaternion = _q(-1.4 * b, 0.0, 0.0)
        _distribute_neck(arm, 3.5 * b, 0.0)
        arm.pose.bones["head"].rotation_quaternion = _q(-2.0 * b, 0.0, 0.0)
        arm.pose.bones["jaw"].rotation_quaternion = _q(1.8 * b, 0.0, 0.0)
        _distribute_tail(arm, 5.0, 4.0, ph)

    actions.append(
        _record_and_bake(arm, "Breathe", 90, pose_breathe, targets, loop=True)
    )

    # 3 & 4. Walk (1.40 m/s, 72f = 2.4s loop) & FastWalk (2.60 m/s, 52f = 1.733s loop)
    def make_locomotion(speed_mps, frames, duty, step_h_m, tail_amp, neck_bob_deg):
        stride = speed_mps * L * duty * (frames / float(FPS))
        # Lateral sequence quadrupedal footfall timing: LH -> LF -> RH -> RF
        phases = {"hind_l": 0.00, "fore_l": 0.25, "hind_r": 0.50, "fore_r": 0.75}

        def pose_walk(u, f, n):
            ph = 2.0 * pi * u
            sway_x = (0.09 * L) * sin(ph)
            drop_z = (0.065 * L) * (-cos(2.0 * ph))
            roll_y = 2.2 * sin(ph)
            pitch_x = 1.6 * cos(2.0 * ph)
            arm.pose.bones["pelvis"].location = Vector((sway_x, 0.0, drop_z))
            arm.pose.bones["pelvis"].rotation_quaternion = _q(
                pitch_x, roll_y, 3.0 * cos(ph)
            )
            arm.pose.bones["spine_01"].rotation_quaternion = _q(
                -1.0 * cos(2.0 * ph), -1.0 * sin(ph), -3.5 * cos(ph)
            )
            arm.pose.bones["spine_02"].rotation_quaternion = _q(
                -1.4 * cos(2.0 * ph), -0.8 * sin(ph), -2.5 * cos(ph)
            )
            arm.pose.bones["spine_03"].rotation_quaternion = _q(
                1.8 * cos(2.0 * ph), 1.0 * sin(ph), 2.5 * cos(ph)
            )
            _distribute_neck(
                arm,
                neck_bob_deg * sin(2.0 * ph) + (6.0 if speed_mps > 2.0 else 0.0),
                6.0 * sin(ph),
            )
            arm.pose.bones["head"].rotation_quaternion = _q(
                -neck_bob_deg * 0.45 * sin(2.0 * ph), 0.0, -3.0 * sin(ph)
            )
            _distribute_tail(arm, tail_amp, 6.0, ph + pi * 0.5)

            for key, ph0 in phases.items():
                tgt, base_pos, foot_b = targets[key]
                fu = (u + ph0) % 1.0
                pos, fp, tp = _foot_cycle(
                    fu, duty, stride, step_h_m * L, base_pos, pitch_x
                )
                tgt.location = pos
                tgt.rotation_euler = (fp * RAD, 0.0, 0.0)
                toe_b = "toe_" + key[-1] if "hind" in key else "finger_" + key[-1]
                arm.pose.bones[toe_b].rotation_quaternion = _q(tp, 0.0, 0.0)

        return pose_walk

    actions.append(
        _record_and_bake(
            arm,
            "Walk",
            72,
            make_locomotion(1.40, 72, 0.68, 0.38, 22.0, 7.5),
            targets,
            loop=True,
        )
    )
    actions.append(
        _record_and_bake(
            arm,
            "FastWalk",
            52,
            make_locomotion(2.60, 52, 0.58, 0.52, 30.0, 11.0),
            targets,
            loop=True,
        )
    )

    # 5 & 6. TurnLeft & TurnRight (2.0 s = 60f loops: shifting planted side steps + neck/tail inertia)
    def make_turn(sgn):
        # sgn = +1 left turn (+Z yaw), -1 right turn (-Z yaw)
        def pose_turn(u, f, n):
            ph = 2.0 * pi * u
            sway = sin(ph)
            arm.pose.bones["pelvis"].location = Vector(
                (0.10 * L * sway, 0.0, -0.04 * L * abs(sin(2.0 * ph)))
            )
            arm.pose.bones["pelvis"].rotation_quaternion = _q(
                0.0, 1.8 * sway, sgn * 7.0 * sin(ph)
            )
            arm.pose.bones["spine_01"].rotation_quaternion = _q(
                0.0, 0.0, sgn * 6.0 * sin(ph)
            )
            arm.pose.bones["spine_02"].rotation_quaternion = _q(
                0.0, 0.0, sgn * 8.0 * sin(ph)
            )
            arm.pose.bones["spine_03"].rotation_quaternion = _q(
                0.0, 0.0, sgn * 10.0 * sin(ph)
            )
            _distribute_neck(arm, 2.0, sgn * 28.0 * (0.5 - 0.5 * cos(ph)))
            _distribute_tail(arm, -sgn * 24.0, 4.0, ph)

            # Diagonal trot-like shuffling step in turn plane (`FL+HR` vs `FR+HL`)
            diag = {"fore_l": 0.0, "hind_r": 0.0, "fore_r": 0.5, "hind_l": 0.5}
            for key, ph0 in diag.items():
                tgt, base_pos, _ = targets[key]
                fu = (u + ph0) % 1.0
                if fu < 0.55:
                    s = fu / 0.55
                    lift = 0.0
                    swing_a = -0.5 + s
                else:
                    s = (fu - 0.55) / 0.45
                    lift = sin(pi * s) * 0.28 * L
                    swing_a = 0.5 - s
                lat = (0.35 * L if "fore" in key else -0.35 * L) * sgn * swing_a
                tgt.location = base_pos + Vector((lat, 0.0, lift))

        return pose_turn

    actions.append(
        _record_and_bake(arm, "TurnLeft", 60, make_turn(1.0), targets, loop=True)
    )
    actions.append(
        _record_and_bake(arm, "TurnRight", 60, make_turn(-1.0), targets, loop=True)
    )

    # 7. Graze (5.0 s = 150f loop): lowers muscular neck forward-down to earth, sweeps/chews, returns smoothly
    def pose_graze(u, f, n):
        _pin_all_feet()
        # Smooth bell down [0..0.22], sweep graze [0.22..0.78], rise [0.78..1.0]
        env = common.smoothstep(0.0, 0.22, u) * (1.0 - common.smoothstep(0.78, 1.0, u))
        sweep = sin((u - 0.20) * 2.0 * pi * 1.5) if 0.20 < u < 0.80 else 0.0
        chew = 0.5 + 0.5 * sin(u * 2.0 * pi * 6.0)
        arm.pose.bones["pelvis"].location = Vector(
            (0.0, -0.15 * L * env, -0.06 * L * env)
        )
        arm.pose.bones["spine_01"].rotation_quaternion = _q(1.0 * env, 0.0, 0.0)
        arm.pose.bones["spine_02"].rotation_quaternion = _q(1.5 * env, 0.0, 0.0)
        arm.pose.bones["spine_03"].rotation_quaternion = _q(
            2.5 * env, 0.0, 3.0 * sweep * env
        )
        _distribute_neck(
            arm,
            58.0 * env,
            24.0 * sweep * env,
            weights=(0.14, 0.18, 0.20, 0.20, 0.16, 0.12),
        )
        arm.pose.bones["head"].rotation_quaternion = _q(
            14.0 * env, 0.0, 8.0 * sweep * env
        )
        arm.pose.bones["jaw"].rotation_quaternion = _q(
            (6.0 * chew + 2.0) * env, 0.0, 0.0
        )
        _distribute_tail(arm, 10.0, -14.0 * env, u * 2.0 * pi)

    actions.append(_record_and_bake(arm, "Graze", 150, pose_graze, targets, loop=True))

    # 8. LookAround (4.5 s = 135f loop): wide scanning horizon & eye sweeps
    def pose_look_around(u, f, n):
        _pin_all_feet()
        ph = 2.0 * pi * u
        yaw = 34.0 * sin(ph) + 12.0 * sin(2.0 * ph)
        pitch = -8.0 * sin(ph * 2.0)
        arm.pose.bones["spine_02"].rotation_quaternion = _q(0.0, 0.0, yaw * 0.12)
        arm.pose.bones["spine_03"].rotation_quaternion = _q(0.0, 0.0, yaw * 0.16)
        _distribute_neck(arm, pitch, yaw * 0.72)
        arm.pose.bones["head"].rotation_quaternion = _q(
            -pitch * 0.4, yaw * 0.12, yaw * 0.22
        )
        arm.pose.bones["eye_l"].rotation_quaternion = _q(0.0, 0.0, 6.0 * sin(ph * 3.0))
        arm.pose.bones["eye_r"].rotation_quaternion = _q(0.0, 0.0, 6.0 * sin(ph * 3.0))
        _distribute_tail(arm, 14.0, 4.0, ph + 1.0)

    actions.append(
        _record_and_bake(arm, "LookAround", 135, pose_look_around, targets, loop=True)
    )

    # 9. Drink (5.0 s = 150f loop): spreads/bends forelimbs lower + extends neck down to water surface z~0
    def pose_drink(u, f, n):
        env = common.smoothstep(0.0, 0.24, u) * (1.0 - common.smoothstep(0.76, 1.0, u))
        for key, (tgt, base_pos, _) in targets.items():
            if "fore" in key:
                sgn = 1.0 if key.endswith("l") else -1.0
                tgt.location = base_pos + Vector(
                    (sgn * 0.35 * L * env, -0.25 * L * env, 0.0)
                )
            else:
                tgt.location = base_pos
        arm.pose.bones["pelvis"].location = Vector(
            (0.0, -0.30 * L * env, -0.62 * L * env)
        )
        arm.pose.bones["spine_01"].rotation_quaternion = _q(6.0 * env, 0.0, 0.0)
        arm.pose.bones["spine_02"].rotation_quaternion = _q(8.0 * env, 0.0, 0.0)
        arm.pose.bones["spine_03"].rotation_quaternion = _q(10.0 * env, 0.0, 0.0)
        _distribute_neck(arm, 68.0 * env, 0.0)
        arm.pose.bones["head"].rotation_quaternion = _q(10.0 * env, 0.0, 0.0)
        sip = max(0.0, sin(u * 2.0 * pi * 5.0)) if 0.25 < u < 0.75 else 0.0
        arm.pose.bones["jaw"].rotation_quaternion = _q(8.0 * sip * env, 0.0, 0.0)
        _distribute_tail(arm, 8.0, -18.0 * env, u * 2.0 * pi)

    actions.append(_record_and_bake(arm, "Drink", 150, pose_drink, targets, loop=True))

    # 10. NeckStretch (4.0 s = 120f loop): towering high canopy stretch & return
    def pose_neck_stretch(u, f, n):
        _pin_all_feet()
        env = common.smoothstep(0.0, 0.28, u) * (1.0 - common.smoothstep(0.72, 1.0, u))
        sway = sin((u - 0.25) * 2.0 * pi) * env
        arm.pose.bones["pelvis"].location = Vector(
            (0.0, 0.15 * L * env, 0.05 * L * env)
        )
        arm.pose.bones["spine_01"].rotation_quaternion = _q(-4.0 * env, 0.0, 0.0)
        arm.pose.bones["spine_02"].rotation_quaternion = _q(-5.0 * env, 0.0, 0.0)
        arm.pose.bones["spine_03"].rotation_quaternion = _q(-7.0 * env, 0.0, 0.0)
        _distribute_neck(arm, -32.0 * env, 12.0 * sway)
        arm.pose.bones["head"].rotation_quaternion = _q(18.0 * env, 0.0, 6.0 * sway)
        _distribute_tail(arm, 10.0, 12.0 * env, u * 2.0 * pi)

    actions.append(
        _record_and_bake(arm, "NeckStretch", 120, pose_neck_stretch, targets, loop=True)
    )

    # 11. TailAdjust (3.0 s = 90f loop): heavy muscular sweep & settle
    def pose_tail_adjust(u, f, n):
        _pin_all_feet()
        ph = 2.0 * pi * u
        env = sin(pi * u)
        arm.pose.bones["pelvis"].location = Vector((0.06 * L * sin(ph), 0.0, 0.0))
        _distribute_tail(arm, 38.0 * env, 8.0, ph, wave_delay=0.65)

    actions.append(
        _record_and_bake(arm, "TailAdjust", 90, pose_tail_adjust, targets, loop=True)
    )

    # 12. Alert (3.0 s = 90f loop): tense vigilant high posture with poised neck & stiffened tail
    def pose_alert(u, f, n):
        _pin_all_feet()
        ph = 2.0 * pi * u
        arm.pose.bones["pelvis"].location = Vector(
            (0.0, 0.0, 0.04 * L * (0.5 - 0.5 * cos(ph)))
        )
        arm.pose.bones["spine_02"].rotation_quaternion = _q(
            -3.0 - 1.0 * cos(ph), 0.0, 0.0
        )
        arm.pose.bones["spine_03"].rotation_quaternion = _q(-4.5, 0.0, 2.5 * sin(ph))
        _distribute_neck(arm, -16.0, 14.0 * sin(ph))
        arm.pose.bones["head"].rotation_quaternion = _q(10.0, 0.0, 8.0 * sin(ph))
        arm.pose.bones["jaw"].rotation_quaternion = _q(3.0, 0.0, 0.0)
        _distribute_tail(arm, 12.0, -8.0, ph, wave_delay=0.35)

    actions.append(_record_and_bake(arm, "Alert", 90, pose_alert, targets, loop=True))

    # 13. Call (2.5 s = 75f one-shot): deep inhale -> head lunges skyward & bellow jaw 24 deg open
    def pose_call(u, f, n):
        _pin_all_feet()
        inhale = common.smoothstep(0.0, 0.22, u) * (
            1.0 - common.smoothstep(0.22, 0.36, u)
        )
        roar = common.smoothstep(0.26, 0.42, u) * (
            1.0 - common.smoothstep(0.68, 0.96, u)
        )
        arm.pose.bones["pelvis"].location = Vector(
            (0.0, 0.0, -0.06 * L * inhale + 0.08 * L * roar)
        )
        arm.pose.bones["spine_02"].rotation_quaternion = _q(
            -4.0 * inhale - 6.0 * roar, 0.0, 0.0
        )
        arm.pose.bones["spine_03"].rotation_quaternion = _q(
            5.0 * inhale - 9.0 * roar, 0.0, 0.0
        )
        _distribute_neck(
            arm, 14.0 * inhale - 30.0 * roar, 4.0 * sin(u * 2.0 * pi * 3.0) * roar
        )
        arm.pose.bones["head"].rotation_quaternion = _q(-18.0 * roar, 0.0, 0.0)
        arm.pose.bones["jaw"].rotation_quaternion = _q(
            25.0 * roar + 3.0 * inhale, 0.0, 0.0
        )
        _distribute_tail(arm, 15.0, 10.0 * roar, u * 2.0 * pi)

    actions.append(_record_and_bake(arm, "Call", 75, pose_call, targets, loop=False))

    # 14. Stomp (1.5 s = 45f one-shot, contact at frame 17 = u 0.378): right forefoot defensive slam
    def pose_stomp(u, f, n):
        cu = family.STOMP_CONTACT_FRAME / float(n)
        wind = common.smoothstep(0.05, cu - 0.10, u) * (
            1.0 - common.smoothstep(cu - 0.08, cu, u)
        )
        slam = common.smoothstep(cu - 0.08, cu, u) * (
            1.0 - common.smoothstep(cu + 0.06, 0.96, u)
        )
        recoil = sin(max(0.0, min(1.0, (u - cu) / 0.35)) * pi) * (
            1.0 if cu <= u <= cu + 0.35 else 0.0
        )
        for key, (tgt, base_pos, _) in targets.items():
            if key == "fore_r":
                lift = 1.65 * L * wind + 0.25 * L * max(0.0, wind - 0.2)
                tgt.location = base_pos + Vector(
                    (0.0, -0.35 * L * (wind + 0.3 * slam), lift)
                )
            else:
                tgt.location = base_pos
        arm.pose.bones["pelvis"].location = Vector(
            (-0.22 * L * wind, 0.28 * L * wind, 0.14 * L * wind - 0.18 * L * recoil)
        )
        arm.pose.bones["spine_01"].rotation_quaternion = _q(
            -4.0 * wind + 5.0 * recoil, -3.5 * wind, 0.0
        )
        arm.pose.bones["spine_02"].rotation_quaternion = _q(
            -6.0 * wind + 7.0 * recoil, 0.0, 0.0
        )
        arm.pose.bones["spine_03"].rotation_quaternion = _q(
            -8.0 * wind + 10.0 * recoil, 0.0, 0.0
        )
        _distribute_neck(arm, -14.0 * wind + 22.0 * recoil, 0.0)
        arm.pose.bones["jaw"].rotation_quaternion = _q(14.0 * wind, 0.0, 0.0)
        _distribute_tail(arm, 20.0, 8.0 * wind - 10.0 * recoil, u * 2.0 * pi)

    actions.append(_record_and_bake(arm, "Stomp", 45, pose_stomp, targets, loop=False))

    # 15. TailSweep (1.667 s = 50f one-shot, contact at frame 16 = u 0.32): massive whip sweep
    def pose_tail_sweep(u, f, n):
        _pin_all_feet()
        cu = family.TAIL_SWEEP_CONTACT_FRAME / float(n)
        coil = common.smoothstep(0.0, cu - 0.14, u) * (
            1.0 - common.smoothstep(cu - 0.14, cu, u)
        )
        whip = common.smoothstep(cu - 0.12, cu + 0.04, u) * (
            1.0 - common.smoothstep(cu + 0.08, 0.96, u)
        )
        sweep_angle = -38.0 * coil + 78.0 * whip
        arm.pose.bones["pelvis"].location = Vector(
            (0.20 * L * (whip - coil * 0.5), 0.0, -0.08 * L * whip)
        )
        arm.pose.bones["pelvis"].rotation_quaternion = _q(0.0, 0.0, sweep_angle * 0.16)
        arm.pose.bones["spine_01"].rotation_quaternion = _q(
            0.0, 0.0, -sweep_angle * 0.12
        )
        _distribute_neck(arm, 4.0 * whip, -sweep_angle * 0.25)
        for i in range(1, 9):
            frac = (i - 1) / 7.0
            # Whip tip lags slightly behind base coil, creating crackling inertial curve
            lag_factor = 1.0 + 0.65 * frac
            arm.pose.bones[f"tail_0{i}"].rotation_quaternion = _q(
                2.0 * whip, 0.0, (sweep_angle / 8.0) * lag_factor
            )

    actions.append(
        _record_and_bake(arm, "TailSweep", 50, pose_tail_sweep, targets, loop=False)
    )

    # 16. HeavyStomp / Thunder Stomp (2.2 s = 66f one-shot, contact frame 26):
    # Clear colossal rear-up telegraph (`~2.8 m` forelimbs raised into sky!) -> twin foreleg slam!
    def pose_heavy_stomp(u, f, n):
        cu = family.HEAVY_STOMP_CONTACT_FRAME / float(n)  # 26 / 66 = 0.394
        rear = common.smoothstep(0.04, cu - 0.09, u) * (
            1.0 - common.smoothstep(cu - 0.08, cu, u)
        )
        # Hang briefly at dramatic rear peak before slamming violently at cu!
        if 0.22 <= u <= 0.31:
            rear = max(rear, 1.0)
        common.smoothstep(cu - 0.07, cu, u) * (
            1.0 - common.smoothstep(cu + 0.08, 0.96, u)
        )
        shock = (
            sin(max(0.0, min(1.0, (u - cu) / 0.32)) * pi)
            if cu <= u <= cu + 0.32
            else 0.0
        )

        # Pivot whole torso up smoothly around hindlimbs!
        for key, (tgt, base_pos, _) in targets.items():
            if "hind" in key:
                tgt.location = base_pos
            else:
                # Raise forefeet high & slightly pulled in on rear-up, crash hard to z=0 at contact
                tgt.location = base_pos + Vector(
                    (0.0, 0.75 * L * rear, 2.75 * L * rear)
                )

        arm.pose.bones["pelvis"].location = Vector(
            (0.0, 0.45 * L * rear, 0.45 * L * rear - 0.28 * L * shock)
        )
        arm.pose.bones["pelvis"].rotation_quaternion = _q(
            -19.0 * rear + 6.0 * shock, 0.0, 0.0
        )
        arm.pose.bones["spine_01"].rotation_quaternion = _q(
            -11.0 * rear + 6.0 * shock, 0.0, 0.0
        )
        arm.pose.bones["spine_02"].rotation_quaternion = _q(
            -9.0 * rear + 8.0 * shock, 0.0, 0.0
        )
        arm.pose.bones["spine_03"].rotation_quaternion = _q(
            -6.0 * rear + 10.0 * shock, 0.0, 0.0
        )
        _distribute_neck(arm, -12.0 * rear + 26.0 * shock, 0.0)
        arm.pose.bones["jaw"].rotation_quaternion = _q(
            22.0 * rear + 8.0 * shock, 0.0, 0.0
        )
        _distribute_tail(arm, 8.0, 24.0 * rear - 12.0 * shock, u * 2.0 * pi)

    actions.append(
        _record_and_bake(arm, "HeavyStomp", 66, pose_heavy_stomp, targets, loop=False)
    )

    # 17. Hit (0.8 s = 24f one-shot): heavy kinetic shudder keeping colossal footing
    def pose_hit(u, f, n):
        _pin_all_feet()
        imp = sin(pi * min(1.0, u / 0.45)) * (1.0 - common.smoothstep(0.45, 1.0, u))
        arm.pose.bones["pelvis"].location = Vector(
            (0.12 * L * imp, 0.14 * L * imp, -0.10 * L * imp)
        )
        arm.pose.bones["spine_02"].rotation_quaternion = _q(
            -5.0 * imp, 4.0 * imp, -8.0 * imp
        )
        arm.pose.bones["spine_03"].rotation_quaternion = _q(
            -6.0 * imp, 5.0 * imp, -10.0 * imp
        )
        _distribute_neck(arm, 16.0 * imp, -22.0 * imp, 8.0 * imp)
        arm.pose.bones["jaw"].rotation_quaternion = _q(18.0 * imp, 0.0, 0.0)
        _distribute_tail(arm, -18.0 * imp, 6.0 * imp, u * pi)

    actions.append(_record_and_bake(arm, "Hit", 24, pose_hit, targets, loop=False))

    # 18. Death (3.5 s = 105f one-shot): progressive buckling collapse of limbs, torso roll, and settled neck/tail
    def pose_death(u, f, n):
        buckle = common.smoothstep(0.0, 0.35, u)
        drop = common.smoothstep(0.22, 0.65, u)
        settle = common.smoothstep(0.55, 0.92, u)

        # Limbs give out under multi-ton weight, sliding out onto side
        for key, (tgt, base_pos, _) in targets.items():
            sgn = 1.0 if key.endswith("l") else -1.0
            if "fore" in key:
                tgt.location = base_pos + Vector(
                    (sgn * 1.15 * L * drop, -0.45 * L * buckle, 0.35 * L * settle)
                )
            else:
                tgt.location = base_pos + Vector(
                    (sgn * 1.35 * L * drop, 0.40 * L * drop, 0.25 * L * settle)
                )

        pelvis_drop_z = -2.75 * L * drop - 0.35 * L * settle
        arm.pose.bones["pelvis"].location = Vector(
            (0.45 * L * drop, 0.0, pelvis_drop_z)
        )
        arm.pose.bones["pelvis"].rotation_quaternion = _q(
            14.0 * drop, 78.0 * drop, 8.0 * settle
        )
        arm.pose.bones["spine_01"].rotation_quaternion = _q(
            6.0 * buckle, 4.0 * settle, -5.0 * drop
        )
        arm.pose.bones["spine_02"].rotation_quaternion = _q(
            8.0 * buckle, 6.0 * settle, -6.0 * drop
        )
        arm.pose.bones["spine_03"].rotation_quaternion = _q(
            10.0 * settle, 5.0 * settle, -8.0 * drop
        )
        # Neck swings down in heavy inert S-curve onto the earth
        for i in range(1, 7):
            frac = i / 6.0
            w = common.smoothstep(0.30 + 0.04 * i, 0.88, u)
            arm.pose.bones[f"neck_0{i}"].rotation_quaternion = _q(
                6.5 * w - 2.0 * settle * frac, 4.0 * w, -4.5 * w * (1.0 - 2.0 * frac)
            )
        arm.pose.bones["head"].rotation_quaternion = _q(
            12.0 * settle, 15.0 * settle, 0.0
        )
        arm.pose.bones["jaw"].rotation_quaternion = _q(16.0 * settle, 0.0, 0.0)
        for i in range(1, 9):
            w = common.smoothstep(0.28 + 0.04 * i, 0.95, u)
            arm.pose.bones[f"tail_0{i}"].rotation_quaternion = _q(
                -2.5 * w, 3.0 * w, 3.5 * w * sin(i * 0.8)
            )

    actions.append(_record_and_bake(arm, "Death", 105, pose_death, targets, loop=False))

    if mount_mode:
        actions.append(_record_and_bake(arm, "Attack", 36, pose_stomp, targets, loop=False))
        actions.append(_record_and_bake(arm, "AttackLow", 42, pose_tail_sweep, targets, loop=False))

    common.strip_constraints_and_helpers(constraints, helpers)
    # Attach Idle as default active action on armature
    if arm.animation_data and actions:
        arm.animation_data.action = actions[0]
    _reset_pose(arm)
    return actions
