"""Mounted rest baseline (rider rest diagnosis): the seated rider at rest, and fading to rest from a stroke,
captured from fixed cameras with its bones, sockets and clearance volumes drawn through the model.

Every sample runs the built client's Pose Lab once, seated on a mount with its fitted saddle
(`--asset-lab --mount ... --capture --report`), and keeps `<character>-<weapon>-<scenario>-<view>.{png,json,log}`;
a capture ending in `-overlay` adds the bones, the sockets and the clearance capsules drawn through the model
(`--skeleton --sockets --volumes`):

  * `rest`     the rest pose as play shows it: the riding idle clip, the weapon in its carrying hand, the
               support hand on the saddle horn (`OffhandTarget::SaddleHorn`, weight 0.85);
  * `bare`     the same clip with the support hand left to the clip (no saddle-horn IK): what the
               animation alone does;
  * `unarmed`  the rest pose with nothing in hand;
  * `fade-<stroke><ms>ms`  a frozen stroke let go after 0.6 s (`--rest-after`), captured that many
               milliseconds later (-50: still in the stroke): the weapon-led arms fading to the clip and the
               support hand switching
               from the forend to the horn, as play does when a shot or reload ends.

    python3 tools/assets/previews/rest_baseline.py --client target/release/tbg-world-client \\
        --out /tmp/rest [--character human_base ...] [--weapon carabina_explorador ...] [--jobs 3]

Then measure the reports with `rest_clearance.py` (Blender). The client runs under `xvfb-run` unless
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
# One weapon per family: long gun, sidearm, crossbow, bow.
WEAPONS = ("carabina_explorador", "pistola_silex_dupla", "besta_tupi", "arco_explorador")
# The subject faces +Z; a camera yaw of 0 looks at its front, pi/2 at its left side.
TARGET = "0.0,1.7,0.1"
VIEWS = {
    "front": ("0.0", "0.12", "2.0"),
    "left": ("1.5708", "0.12", "2.0"),
    "right": ("-1.5708", "0.12", "2.0"),
    "front34": ("0.7", "0.25", "1.8"),
    "top": ("0.0", "1.35", "1.9"),
    # The third-person camera: behind the rider, above the shoulder.
    "chase": ("3.1416", "0.42", "3.4"),
}
OVERLAY = ["--skeleton", "--sockets", "--volumes"]
RELEASE_S = 0.6
FADES_MS = (-50, 17, 50, 100, 200, 400, 1000)
# A capture whose client drew fewer frames than this before it fired was starved by a loaded machine: the
# scene may not be on screen yet, and a fade frame may land a frame of 100 ms or more off its time.
MIN_FRAMES = 20
FADE_STROKES = ("aim:2", "reload:1")


def primary_slot(asset):
    doc = json.loads(PROFILES.read_text())
    entry = doc["weapons"][asset.replace("_", "-")]
    family = doc["families"][entry["family"]]
    hand = (entry.get("overrides") or {}).get("primary_hand", family.get("primary_hand"))
    return "weapon_left" if hand == "left" else "weapon_right"


def scenarios(weapon):
    """(name, arguments, clean views, overlay views) of every scenario with one weapon (or none)."""
    if weapon is None:
        return [("unarmed", [], ("front", "left", "chase"), ("left",))]
    held = ["--attach", f"{primary_slot(weapon)}={weapon}"]
    out = [("rest", held, tuple(VIEWS), ("left", "front34", "top")),
           ("bare", held + ["--offhand", "none"], ("left", "front34", "chase"), ("left",))]
    for stroke in FADE_STROKES:
        for ms in FADES_MS:
            fade = held + ["--stroke", stroke, "--rest-after", str(RELEASE_S),
                           "--capture-after", f"{RELEASE_S + ms / 1000:.3f}"]
            out.append((f"fade-{stroke.split(':')[0]}{ms:+d}ms", fade, ("front34",), ()))
    return out


def samples(characters, weapons):
    """(stem, body, arguments, view) of every capture; overlay captures end in `-overlay`."""
    out = []
    for body in characters:
        for weapon in [None, *weapons]:
            for name, args, clean, overlay in scenarios(weapon):
                stem = f"{body}-{weapon or 'none'}-{name}"
                out += [(f"{stem}-{view}", body, args, view) for view in clean]
                out += [(f"{stem}-{view}-overlay", body, args + OVERLAY, view) for view in overlay]
    return out


def run(options, stem, body, args, view):
    base = Path(options.out) / stem
    report = base.with_name(base.name + ".json")
    if report.exists() and not options.force and frames(report) >= MIN_FRAMES:
        return report
    yaw, pitch, distance = VIEWS[view]
    command = [str(options.client), "--asset-lab", "--asset-root", str(ROOT / "assets"), "--asset", body,
               "--animation", "ride_idle", "--mount", options.mount, "--no-panel", "--camera-target", TARGET,
               "--camera-yaw", yaw, "--camera-pitch", pitch, "--camera-distance", distance,
               "--capture", f"{base}.png", "--report", str(report)] + args
    if "--capture-after" not in args:
        command += ["--capture-after", "1.5"]
    env = dict(os.environ, TBG_PRESENTATION_DIR=os.environ.get("TBG_PRESENTATION_DIR",
                                                              str(ROOT / "assets" / "presentation")))
    if options.display:
        env["DISPLAY"] = options.display
    else:
        command = ["xvfb-run", "-a", "-s", "-screen 0 1280x720x24"] + command
    for _ in range(3):
        with open(f"{base}.log", "w") as log:
            subprocess.run(command, env=env, stdout=log, stderr=subprocess.STDOUT, check=False)
        if report.exists() and frames(report) >= MIN_FRAMES:
            return report
        report.unlink(missing_ok=True)
    print(f"FAILED {stem}: see {base}.log")
    return None


def frames(report):
    """How many frames the client drew before the capture fired."""
    return json.loads(report.read_text()).get("observed", {}).get("frame_samples", 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--client", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--character", action="append", default=[])
    parser.add_argument("--weapon", action="append", default=[])
    parser.add_argument("--mount", default="raptor_forest")
    parser.add_argument("--only", help="keep the samples whose name contains this text")
    parser.add_argument("--display")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--force", action="store_true", help="run samples whose report already exists")
    options = parser.parse_args()
    options.out.mkdir(parents=True, exist_ok=True)
    jobs = samples(options.character or ["human_base"], options.weapon or list(WEAPONS))
    if options.only:
        jobs = [job for job in jobs if options.only in job[0]]
    print(f"rest baseline: {len(jobs)} samples into {options.out}")
    with ThreadPoolExecutor(options.jobs) as pool:
        done = list(pool.map(lambda job: run(options, *job), jobs))
    print(f"rest baseline: {sum(r is not None for r in done)}/{len(jobs)} reports")


if __name__ == "__main__":
    main()
