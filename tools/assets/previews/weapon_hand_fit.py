"""Search the palm frame that seats a posed hand on a draft weapon (authoring aid for ART-015-I02).

`hand_contact.py` measures a weapon's palm sockets and searches a small correction around them. While a
weapon's grip is still being designed its socket may be far off, so this script runs a wider descent over
all six degrees of freedom (shift along and turn about each palm axis, step sizes halving) from the GLB's
socket or from a frame given on the command line, with the same hand, pose, surface and cost as the
validator. It prints the best frame in the asset frame (glTF) and in Blender authoring axes; it never
writes asset or profile files. Re-measure the rebuilt weapon with `hand_contact.py`, which is the gate.

    blender -b --factory-startup -t 2 --python tools/assets/previews/weapon_hand_fit.py -- \
        --weapon arco_explorador --glb draft/lod0.glb --role primary [--init AT;NORMAL;FINGERS] [--json out.json] \
        [--strict 50]
"""

import argparse
import json
import math
import shutil
import sys
import tempfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))

import hand_contact as hc  # noqa: E402

STEPS = ((8.0, 16.0), (4.0, 8.0), (2.0, 4.0), (1.0, 2.0))  # (mm, degrees) per round


def _delta(params):
    tx, ty, tz, rx, ry, rz = params
    rotation = Euler((math.radians(rx), math.radians(ry), math.radians(rz)), "XYZ").to_matrix().to_4x4()
    return Matrix.Translation(Vector((tx, ty, tz)) / 1000.0) @ rotation


def _vector(text):
    return Vector(tuple(float(x) for x in text.split(",")))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--weapon", required=True)
    parser.add_argument("--glb", type=Path, required=True)
    parser.add_argument("--role", choices=hc.ROLES, required=True)
    parser.add_argument("--init", help="asset-frame palm frame 'x,y,z;nx,ny,nz;fx,fy,fz' (glTF axes)")
    parser.add_argument("--character", default="human_base")
    parser.add_argument("--json", type=Path)
    parser.add_argument("--strict", type=float, default=0.0,
                        help="extra cost per mm of depth past 1.9 mm, to trade coverage for an I02 pass")
    options = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scratch = tempfile.mkdtemp(prefix="hand-fit-")
    try:
        human = hc.load_human(options.character, scratch)
        weapon = hc.import_model(options.glb, scratch)
        surface = hc.Surface(*hc.triangles_of(weapon["objects"], weapon["root"].matrix_world))
        profile = hc.profile_table()[options.weapon.replace("_", "-")]
        primary = profile["primary_hand"][0]
        side = primary if options.role == "primary" else {"l": "r", "r": "l"}[primary]
        if options.init:
            at, normal, fingers = (_vector(part) for part in options.init.split(";"))
            frame0 = hc.palm_matrix(hc.to_blender(at), hc.to_blender(normal), hc.to_blender(fingers))
        else:
            frame0, _ = hc.weapon_palm_frame(weapon, profile, options.role)
        body, armature = human["body"], human["armature"]
        palm = hc.rigid(human["sockets"][f"socket_palm_{side}"].matrix_world)
        sample = hc.hand_sample(body, armature, side, palm)
        pose = hc.hand_poses.POSES[profile["grip"][options.role]]
        hc.pose_hand(armature, side, pose)
        local = hc.palm_local(hc.posed_points(body, sample["index"]), palm)

        def evaluate(params):
            frame = frame0 @ _delta(params)
            mm = surface.signed(hc.in_weapon(local, frame))[0] * 1000.0
            regular = 0.02 * sum(abs(p) for p in params[:3]) / 8.0 + 0.02 * sum(abs(p) for p in params[3:]) / 16.0
            excess = max(0.0, -float(mm.min()) - 1.9)
            return hc.search_cost(mm, sample["pad"], regular) + options.strict * excess, frame, mm

        best = [0.0] * 6
        best_cost = evaluate(best)[0]
        print(f"[hand_fit] start cost {best_cost:.3f}")
        for mm_step, deg_step in STEPS:
            improved = True
            while improved:
                improved = False
                for axis in range(6):
                    for sign in (-1.0, 1.0):
                        trial = list(best)
                        trial[axis] += sign * (mm_step if axis < 3 else deg_step)
                        cost = evaluate(trial)[0]
                        if cost < best_cost - 1e-4:
                            best, best_cost, improved = trial, cost, True
            print(f"[hand_fit] step {mm_step} mm / {deg_step} deg: cost {best_cost:.3f} params {best}")
        cost, frame, mm = evaluate(best)
        distance = mm / 1000.0
        metrics = hc.hand_metrics(sample, distance)
        result = {"weapon": options.weapon, "role": options.role, "side": side, "cost": round(cost, 3),
                  "delta_palm": {"translate_mm": best[:3], "rotate_xyz_deg": best[3:]},
                  "frame_asset": hc.frame_asset(frame),
                  "frame_blender": {"at": [round(c, 5) for c in frame.translation],
                                    "normal": [round(c, 4) for c in frame.col[2].xyz],
                                    "fingers": [round(c, 4) for c in -frame.col[1].xyz]},
                  "metrics": {k: metrics[k] for k in ("max_depth_mm", "deepest_joint", "deep_vertices", "coverage",
                                                      "palm_pad_coverage", "digit_min_mm", "pass")}}
        points = np.asarray(hc.in_weapon(local, frame))[:, :3]
        deep = mm < -hc.DEEP_MM
        result["deep_centroids_blender"] = {
            str(j): [round(float(c), 4) for c in points[deep & (sample["joint"] == j)].mean(0)]
            for j in np.unique(sample["joint"][deep])}
        text = json.dumps(result, indent=1)
        print(text)
        if options.json:
            options.json.write_text(text + "\n")
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


main()
