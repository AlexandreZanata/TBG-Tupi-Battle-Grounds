"""Pose Lab sweep for Contact Validator V2 (ART-015 V2): one report per weapon, stroke and sample.

For each weapon the sweep freezes the aim (`aim:0`, `aim:2`) and the fire and reload strokes at 0, 25, 50,
75 and 100 %, at every key, marker and component time of the weapon's merged presentation profile, and
just after every key and every key span's middle (+0.01), so a discontinuity or a too-fast swing shows as a
large step between two close samples. Each sample runs
the built client's Pose Lab once (`--asset-lab --profile-grip --stroke ... --capture --report`) and keeps
its capture and report as `<asset>-<stroke>_<t>.{png,json}`, the names `contact_validator.py` reads.

    python3 tools/assets/previews/contact_sweep.py --client target/release/tbg-world-client \\
        --out /tmp/contact [--weapon besta_tupi ...] [--character human_base] [--aim-pitch R] [--jobs 4]

`--quarters` keeps only the aim and the quarters (a quick pass, e.g. on other bodies). Without `--weapon`
every ranged weapon with a profile and a model is swept. The client runs under
`xvfb-run` unless `--display` names a running X display. Plain Python: no Blender needed.
"""

import argparse
import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PROFILES = ROOT / "assets" / "presentation" / "weapons.json"
QUARTERS = (0.0, 0.25, 0.5, 0.75, 1.0)
AFTER_KEY = 0.01
# The recoil builds over the first tenth of the shot (`timeline.rs` KICK_ATTACK): its fastest moment.
KICK_SAMPLES = (0.05, 0.06)
CAMERA = ["--camera-target", "0.0,1.25,0.25", "--camera-distance", "1.6", "--camera-pitch", "0.12",
          "--camera-yaw", "0.35"]


def merge(base, overrides):
    """The runtime's merge (`profile.rs`): objects merge key by key, anything else replaces."""
    if isinstance(base, dict) and isinstance(overrides, dict):
        out = dict(base)
        for key, value in overrides.items():
            out[key] = merge(out.get(key), value)
        return out
    return base if overrides is None else overrides


def profiles():
    doc = json.loads(PROFILES.read_text())
    return {key.replace("-", "_"): merge(doc["families"][entry["family"]], entry.get("overrides", {}))
            for key, entry in doc["weapons"].items()}


def stroke_times(stroke, quarters_only=False, extra=()):
    """The quarters, every key, marker and component time of one stroke, just after each key, and
    the middle of every key span with a sample just after it: the eased motion between two keys is
    fastest there, so the validator's speed check reads the peak and not only the slow ends."""
    times = set(QUARTERS)
    if quarters_only:
        return sorted(times)
    times.update(extra)
    for track in ("weapon", "support", "primary"):
        keys = stroke.get(track) or []
        for key in keys:
            times.add(key["t"])
            times.add(min(1.0, key["t"] + AFTER_KEY))
        for a, b in zip(keys, keys[1:]):
            if b["t"] - a["t"] >= 3 * AFTER_KEY:
                middle = (a["t"] + b["t"]) / 2
                times.update((middle, middle + AFTER_KEY))
    times.update(t for _, t in stroke.get("markers") or [])
    for curve in (stroke.get("components") or {}).values():
        times.update(t for t, _ in curve)
    return sorted({round(t, 3) for t in times if 0.0 <= t <= 1.0})


def samples(profile, quarters_only=False):
    # aim:0 is where a reload hands over (the bow not drawn yet), aim:2 the settled aim a shot leaves.
    out = ["aim:0", "aim:2"]
    for name, stroke in (("release", "fire"), ("reload", "reload")):
        extra = KICK_SAMPLES if name == "release" else ()
        out += [f"{name}:{t:g}" for t in stroke_times(profile.get(stroke) or {}, quarters_only, extra)]
    return out


def run(options, asset, slot, stroke):
    # Built by name, not `with_suffix`: a sample time such as 0.25 has a dot of its own.
    stem = f"{options.out}/{asset}-{stroke.replace(':', '_')}"
    report = Path(f"{stem}.json")
    if report.exists() and not options.force:
        return report
    command = [str(options.client), "--asset-lab", "--asset-root", str(ROOT / "assets"), "--asset",
               options.character, "--no-panel", "--attach", f"{slot}={asset}", "--profile-grip", "--stroke",
               stroke, "--capture", f"{stem}.png", "--report", str(report)] + CAMERA
    if options.aim_pitch is not None:
        command += ["--aim-pitch", str(options.aim_pitch)]
    # The client bundles the presentation files at build time: measure the working tree's.
    env = dict(os.environ, TBG_PRESENTATION_DIR=os.environ.get("TBG_PRESENTATION_DIR",
                                                              str(ROOT / "assets" / "presentation")))
    if options.display:
        env["DISPLAY"] = options.display
    else:
        command = ["xvfb-run", "-a", "-s", "-screen 0 1280x720x24"] + command
    for _ in range(3):
        with open(f"{stem}.log", "w") as log:
            subprocess.run(command, env=env, stdout=log, stderr=subprocess.STDOUT, check=False)
        if report.exists():
            return report
    print(f"FAILED {stem}: see {stem}.log")
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--weapon", action="append", default=[])
    parser.add_argument("--character", default="human_base")
    parser.add_argument("--aim-pitch", type=float)
    parser.add_argument("--display")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--force", action="store_true", help="run samples whose report already exists")
    parser.add_argument("--quarters", action="store_true", help="only the aim and 0/25/50/75/100 %% samples")
    options = parser.parse_args()
    options.out.mkdir(parents=True, exist_ok=True)
    table = profiles()
    weapons = options.weapon or sorted(a for a in table if (ROOT / "assets" / "equipment" / a / "lod0.glb").exists())
    jobs = []
    for asset in weapons:
        profile = table[asset]
        slot = "weapon_left" if profile.get("primary_hand") == "left" else "weapon_right"
        jobs += [(asset, slot, stroke) for stroke in samples(profile, options.quarters)]
    print(f"contact sweep: {len(jobs)} samples of {len(weapons)} weapons into {options.out}")
    with ThreadPoolExecutor(options.jobs) as pool:
        done = list(pool.map(lambda job: run(options, *job), jobs))
    print(f"contact sweep: {sum(r is not None for r in done)}/{len(jobs)} reports")


if __name__ == "__main__":
    main()
