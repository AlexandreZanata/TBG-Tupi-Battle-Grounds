"""Rest poses capture (rest poses and arm clearance): every weapon carried at rest, walking and running,
standing and seated, with no stroke, then fading back to rest from an aim, from fixed cameras.

Every sample runs the built client's Pose Lab once and keeps `<character>-<weapon>-<mode>-<state>-<view>.{png,json,log}`:

  * standing (`--play`): the subject holds its weapon as play's on-foot rider does, the `idle`, `walk` and `run`
    clips giving the rest carry its gait;
  * seated (`--mount`): the rider on its mount, the `ride_idle`, `ride_walk` and `ride_run` clips (the mount walks
    and runs with it);
  * `fade<ms>`: an aim held for 0.6 s and let go (`--rest-after`), captured that many milliseconds later: the return
    to rest;
  * a capture ending in `-overlay` adds the bones, the sockets and the clearance capsules (`--volumes`).

    python3 tools/assets/previews/rest_poses.py --client target/release/tbg-world-client \\
        --out /tmp/rest-poses [--character human_base ...] [--weapon carabina_explorador ...] [--jobs 2]

Then measure the reports with `rest_clearance.py` (Blender). Each report also carries the client's own arm
clearance (`arm_clearance`, ART-015 V2) and the shoulder shrug. The client runs under `xvfb-run` unless
`--display` names a running X display. Plain Python: no Blender needed.
"""

import argparse
import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PROFILES = ROOT / "assets" / "presentation" / "weapons.json"
WEAPONS = ("carabina_explorador", "mosquete_cacador_alfa", "bacamarte_silex", "pistola_silex_dupla",
           "besta_tupi", "arco_explorador", "arco_longo_ipe")
# The subject faces +Z; a camera yaw of 0 looks at its front, pi/2 at its left side.
TARGETS = {"standing": "0.0,1.0,0.15", "seated": "0.0,1.7,0.15"}
VIEWS = {
    "front34": ("0.7", "0.2", "2.6"),
    "left": ("1.5708", "0.1", "2.6"),
    "right": ("-1.5708", "0.1", "2.6"),
    "front": ("0.0", "0.1", "2.6"),
    "back": ("3.1416", "0.15", "2.6"),
    "top": ("0.0", "1.35", "2.6"),
}
CLIPS = {"standing": ("idle", "walk", "run"), "seated": ("ride_idle", "ride_walk", "ride_run")}
OVERLAY = ["--skeleton", "--sockets", "--volumes"]
RELEASE_S = 0.6
FADES_MS = (100, 250, 500)
MIN_FRAMES = 20


def primary_slot(asset):
    doc = json.loads(PROFILES.read_text())
    entry = doc["weapons"][asset.replace("_", "-")]
    family = doc["families"][entry["family"]]
    hand = (entry.get("overrides") or {}).get("primary_hand", family.get("primary_hand"))
    return "weapon_left" if hand == "left" else "weapon_right"


def scenarios(weapon, mode, fades, mount="raptor_forest", all_views=False):
    """(name, arguments, views, overlay views) of every scenario with one weapon (or none) in one mode."""
    held = [] if weapon is None else ["--attach", f"{primary_slot(weapon)}={weapon}"]
    base = ["--play"] if mode == "standing" else ["--mount", mount]
    idle_views = ("front", "back", "left", "right", "top", "front34") if all_views else ("front34", "left", "right")
    out = []
    for clip in CLIPS[mode]:
        state = clip.removeprefix("ride_")
        views = idle_views if state == "idle" else ("front34",)
        overlay = ("front34",) if state == "idle" else ()
        out.append((state, base + held + ["--animation", clip], views, overlay))
    if weapon is not None and fades:
        for ms in FADES_MS:
            fade = base + held + ["--animation", CLIPS[mode][0], "--stroke", "aim:2", "--rest-after",
                                  str(RELEASE_S), "--capture-after", f"{RELEASE_S + ms / 1000:.3f}"]
            out.append((f"fade{ms}", fade, ("front34",), ()))
    return out


def samples(characters, weapons, modes, fades, mounts=("raptor_forest",), all_views=False):
    out = []
    for body in characters:
        for weapon in [None, *weapons]:
            for mode in modes:
                mode_mounts = [None] if mode == "standing" else mounts
                for mount in mode_mounts:
                    for name, args, clean, overlay in scenarios(
                        weapon, mode, fades, mount or "raptor_forest", all_views
                    ):
                        tag = "" if mount is None or mount == "raptor_forest" else f"-{mount}"
                        stem = f"{body}{tag}-{weapon or 'none'}-{mode}-{name}"
                        out += [(f"{stem}-{view}", body, mode, args, view) for view in clean]
                        out += [(f"{stem}-{view}-overlay", body, mode, args + OVERLAY, view) for view in overlay]
    return out


def frames(report):
    """How many frames the client drew before the capture fired."""
    return json.loads(report.read_text()).get("observed", {}).get("frame_samples", 0)


def run(options, stem, body, mode, args, view):
    base = Path(options.out) / stem
    report = base.with_name(base.name + ".json")
    if report.exists() and not options.force and frames(report) >= MIN_FRAMES:
        return report
    yaw, pitch, distance = VIEWS[view]
    command = [str(options.client), "--asset-lab", "--asset-root", str(ROOT / "assets"), "--asset", body,
               "--no-panel", "--camera-target", TARGETS[mode], "--camera-yaw", yaw, "--camera-pitch", pitch,
               "--camera-distance", distance, "--capture", f"{base}.png", "--report", str(report)] + args
    if "--capture-after" not in args:
        command += ["--capture-after", "1.5"]
    env = dict(os.environ, TBG_PRESENTATION_DIR=os.environ.get("TBG_PRESENTATION_DIR",
                                                              str(ROOT / "assets" / "presentation")))
    if options.display:
        env["DISPLAY"] = options.display
    else:
        command = ["xvfb-run", "-a", "-s", "-screen 0 1280x720x24"] + command
    image = Path(f"{base}.png")
    for _ in range(3):
        # Both the report and the image must come from this run: an older image left in place
        # would pass for this capture if the lab ended before saving it.
        image.unlink(missing_ok=True)
        with open(f"{base}.log", "w") as log:
            subprocess.run(command, env=env, stdout=log, stderr=subprocess.STDOUT, check=False)
        if report.exists() and frames(report) >= MIN_FRAMES and image.exists():
            return report
        report.unlink(missing_ok=True)
    print(f"FAILED {stem}: see {base}.log")
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--character", action="append", default=[])
    parser.add_argument("--weapon", action="append", default=[])
    parser.add_argument("--mode", action="append", choices=("standing", "seated"), default=[])
    parser.add_argument("--mount", action="append", default=[])
    parser.add_argument("--all-views", action="store_true", help="include front, back, left, right, top and front34 for idle")
    parser.add_argument("--no-fades", action="store_true", help="skip the returns to rest from an aim")
    parser.add_argument("--only", help="keep the samples whose name contains this text")
    parser.add_argument("--display")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--force", action="store_true", help="run samples whose report already exists")
    options = parser.parse_args()
    options.out.mkdir(parents=True, exist_ok=True)
    jobs = samples(options.character or ["human_base"], options.weapon or list(WEAPONS),
                   options.mode or ["standing", "seated"], not options.no_fades,
                   options.mount or ["raptor_forest"], options.all_views)
    if options.only:
        jobs = [job for job in jobs if options.only in job[0]]
    print(f"rest poses: {len(jobs)} samples into {options.out}")
    with ThreadPoolExecutor(options.jobs) as pool:
        done = list(pool.map(lambda job: run(options, *job), jobs))
    print(f"rest poses: {sum(r is not None for r in done)}/{len(jobs)} reports")


if __name__ == "__main__":
    main()
