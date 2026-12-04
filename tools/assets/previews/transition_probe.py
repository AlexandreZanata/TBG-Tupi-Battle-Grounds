"""Transition probe (pose polish): drive one Pose Lab timeline, trace every frame, and measure it.

Each case is one scripted transition (`--timeline`) run with `--trace-frames`; the report's `motion.trace`
holds one sample per frame. The probe measures what the owner's briefs ask of a transition:

  * arm depth into the body or the mount (the client's own capsule guard, per frame, mm);
  * palm and elbow speed (m/s) from consecutive frames;
  * hand-to-weapon miss (the primary grip's distance to the palm, mm);
  * convergence: the last frame against the same scenario's steady rest pose.

    python3 tools/assets/previews/transition_probe.py --client target/release/tbg-world-client \\
        --out ~/tbg-qa/transitions [--character human_base] [--weapon pistola_silex_dupla] [--mode standing]

Plain Python, no Blender. Runs under `xvfb-run` (correctness only, never timings).
"""

import argparse
import json
import math
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rest_poses import WEAPONS, primary_slot  # noqa: E402

# name -> (timeline, settle clip, end time, steady timeline). Times are seconds after the subject settled.
def cases(mode):
    idle = "idle" if mode == "standing" else "ride_idle"
    walk = "walk" if mode == "standing" else "ride_walk"
    run = "run" if mode == "standing" else "ride_run"
    rest = f"0:clip={idle}"
    return {
        "rest_to_aim": (f"{rest},0.9:aim:0..1.5,1.7:aim:1.5", 2.7, f"{rest},0:aim:1.5"),
        "aim_to_shot": (f"{rest},0.7:aim:1.5,1.3:release:0..1,1.8:rest", 2.9, rest),
        "shot_to_reload": (f"{rest},0.7:release:1,1.1:reload:0..1,1.9:rest", 3.3, rest),
        "reload_to_rest": (f"{rest},0.6:reload:0.9..1,1.1:rest", 2.5, rest),
        "rest_to_run": (f"{rest},0.9:gait=run,0.9:clip={run}", 2.7, f"0:clip={run},0:gait=run"),
        "run_to_rest": (f"0:clip={run},0:gait=run,1.1:gait=idle,1.1:clip={idle}", 2.9, rest),
        "aim_to_run_to_rest": (f"{rest},0.7:aim:2,1.3:rest,1.3:gait=run,1.3:clip={run},2.3:gait=idle,2.3:clip={idle}", 4.1, rest),
        "walk_to_aim_to_walk": (f"0:clip={walk},0:gait=walk,0.9:aim:1.5,1.7:rest", 3.1, f"0:clip={walk},0:gait=walk"),
    }


def run_lab(client, character, weapon, mode, timeline, end, out, display, mount="raptor_forest"):
    out.unlink(missing_ok=True)  # never read a stale run
    out.with_suffix(".png").unlink(missing_ok=True)
    held = [] if weapon is None else ["--attach", f"{primary_slot(weapon)}={weapon}"]
    base = ["--play"] if mode == "standing" else ["--mount", mount]
    cmd = [client, "--asset-lab", "--asset-root", "assets", "--asset", character, *base, *held,
           "--timeline", timeline, "--trace-frames", "--capture-after", f"{end:.2f}",
           "--capture", str(out.with_suffix(".png")), "--report", str(out), "--no-panel"]
    env = os.environ.copy()
    if display:
        env["DISPLAY"] = display
    else:
        cmd = ["xvfb-run", "-a", *cmd]
    subprocess.run(cmd, check=True, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd=Path(__file__).resolve().parents[3])
    return json.loads(out.read_text())["motion"]["trace"]


def dist(a, b):
    return math.dist(a, b)


def quat_angle_deg(a, b):
    dot = min(1.0, abs(sum(x * y for x, y in zip(a, b))))
    return math.degrees(2.0 * math.acos(dot))


def bend_dir(s, side):
    sh, el, ha = s.get(f"shoulder_{side}"), s.get(f"elbow_{side}"), s.get(f"hand_{side}")
    if not (sh and el and ha):
        return None
    ax = [ha[i] - sh[i] for i in range(3)]
    n = math.sqrt(sum(v * v for v in ax))
    if n < 1e-4:
        return None
    ax = [v / n for v in ax]
    off = [el[i] - sh[i] for i in range(3)]
    proj = sum(off[i] * ax[i] for i in range(3))
    bend = [off[i] - ax[i] * proj for i in range(3)]
    bn = math.sqrt(sum(v * v for v in bend))
    if bn < 0.03:
        return None
    return [v / bn for v in bend]


def elbow_flips(trace, start):
    out = []
    for side in ("l", "r"):
        prev = None
        for s in trace:
            if s["clock"] <= start:
                continue
            b = bend_dir(s, side)
            if b is not None and prev is not None:
                dot = max(-1.0, min(1.0, sum(x * y for x, y in zip(prev, b))))
                out.append(math.degrees(math.acos(dot)))
            prev = b
    return out


def speeds(trace, key, start, calm=False):
    """Speeds between consecutive frames; `calm` keeps pairs outside any stroke (the combat clip
    itself moves fast, a return to rest must not)."""
    out = []
    for p, q in zip(trace, trace[1:]):
        dt = q["t"] - p["t"]
        if calm and (p["stroke"] != "None" or q["stroke"] != "None"):
            continue
        if p["clock"] > start and dt > 1e-4 and p[key] and q[key]:
            out.append(dist(p[key], q[key]) / dt)
    return out


def deepest(sample, mount_only=None):
    depths = [
        c["depth_mm"]
        for c in (sample["arm_clearance"] or [])
        if c and (mount_only is None or (c.get("region") == "Mount") == mount_only)
    ]
    return max(depths) if depths else None


def metrics(trace, steady, settle):
    live = [s for s in trace if s["clock"] > settle]
    calm = [s for s in live if s["stroke"] == "None" and s["pose_weight"] < 0.999]
    miss = [s["report"]["primary_miss_m"] * 1000 for s in live if s["report"]["primary_contact"]]
    palm_gaps = [s["weapon_palm_gap_mm"] for s in live if s.get("weapon_palm_gap_mm") is not None]
    last = trace[-1]
    # The steady rest is a loop (breath, sway, the clip): the last frame must sit on it somewhere.
    hands = ("hand_l", "hand_r")
    best_rest = min(steady, key=lambda r: max(dist(last[k], r[k]) for k in hands))
    palm_mm = max(dist(last[k], best_rest[k]) for k in hands) * 1000
    elbow_mm = max(dist(last[k], best_rest[k]) for k in ("elbow_l", "elbow_r")) * 1000
    rots = ("hand_l_rot", "hand_r_rot")
    palm_deg = (
        max(quat_angle_deg(last[k], best_rest[k]) for k in rots)
        if all(last.get(k) and best_rest.get(k) for k in rots)
        else None
    )
    both = lambda key: speeds(trace, key + "_l", settle) + speeds(trace, key + "_r", settle)
    calm_both = lambda key: speeds(trace, key + "_l", settle, True) + speeds(trace, key + "_r", settle, True)
    all_depths = [d for d in (deepest(s) for s in live) if d is not None]
    calm_depths = [d for d in (deepest(s) for s in calm) if d is not None]
    body_depths = [d for d in (deepest(s, mount_only=False) for s in live) if d is not None]
    mount_depths = [d for d in (deepest(s, mount_only=True) for s in live) if d is not None]
    return {
        "frames": len(live),
        "arm_depth_mm_max": round(max(all_depths, default=0.0), 1),
        "body_depth_mm_max": round(max(body_depths, default=0.0), 1),
        "mount_depth_mm_max": round(max(mount_depths, default=0.0), 1),
        "arm_depth_mm_max_out_of_stroke": round(max(calm_depths, default=0.0), 1),
        "palm_speed_ms_max": round(max(both("hand"), default=0.0), 2),
        "palm_speed_ms_max_out_of_stroke": round(max(calm_both("hand"), default=0.0), 2),
        "elbow_speed_ms_max_out_of_stroke": round(max(calm_both("elbow"), default=0.0), 2),
        "elbow_flip_deg_max": round(max(elbow_flips(trace, settle), default=0.0), 1),
        "weapon_to_palm_mm_max": round(max(miss, default=0.0), 1),
        "weapon_palm_gap_mm_max": round(max(palm_gaps, default=0.0), 2),
        "final_palm_vs_rest_mm": round(palm_mm, 1),
        "final_palm_angle_vs_rest_deg": round(palm_deg, 1) if palm_deg is not None else None,
        "final_elbow_vs_rest_mm": round(elbow_mm, 1),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--character", action="append")
    ap.add_argument("--weapon", action="append")
    ap.add_argument("--mode", action="append", choices=("standing", "seated"))
    ap.add_argument("--mount", default="raptor_forest")
    ap.add_argument("--case", action="append")
    ap.add_argument("--display")
    args = ap.parse_args()
    out = Path(args.out).expanduser()
    out.mkdir(parents=True, exist_ok=True)
    table = {}
    for character in args.character or ["human_base"]:
        for weapon in args.weapon or list(WEAPONS):
            for mode in args.mode or ["standing"]:
                for name, (timeline, end, steady) in cases(mode).items():
                    if args.case and name not in args.case:
                        continue
                    stem = f"{character}-{weapon}-{mode}-{name}"
                    trace = run_lab(args.client, character, weapon, mode, timeline, end, out / (stem + ".json"), args.display, args.mount)
                    ref = run_lab(args.client, character, weapon, mode, steady, 1.6, out / (stem + "-steady.json"), args.display, args.mount)
                    trace = [s for s in trace if s["clock"] > 0 and s["hand_l"]]
                    ref = [s for s in ref if s["clock"] > 0 and s["hand_l"]]
                    if len(trace) < 20 or len(ref) < 5:
                        table[stem] = {"error": f"starved capture: {len(trace)} / {len(ref)} frames"}
                        continue
                    table[stem] = metrics(trace, ref, 0.50)
                    print(stem, json.dumps(table[stem]), flush=True)
    (out / "summary.json").write_text(json.dumps(table, indent=1))


if __name__ == "__main__":
    main()
