#!/usr/bin/env python3
"""Compare humanoid art profiles with the same renderer, animation and gameplay hand IK."""

import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import time

COUNTS = (1, 10, 25, 50, 100)


def override_model(assets, model, root):
    """Keep the catalog, shared textures and weapon identical for both geometry profiles."""
    human = Path("characters/human_base")
    for directory in (Path("."), human.parent, human):
        (root / directory).mkdir(parents=True, exist_ok=True)
        for source in (assets / directory).iterdir():
            target = root / directory / source.name
            if target in (root / human, root / human.parent):
                continue
            replacement = model / source.name
            resolved = replacement if directory == human and replacement.is_file() else source
            target.symlink_to(resolved)


def model_info(path):
    with path.open("rb") as handle:
        magic, version, size, length, kind = struct.unpack("<4sIIII", handle.read(20))
        if (magic, version, kind) != (b"glTF", 2, 0x4E4F534A) or size != path.stat().st_size:
            raise ValueError(f"Invalid GLB: {path}")
        gltf = json.loads(handle.read(length))
    primitives = [prim for mesh in gltf["meshes"] for prim in mesh["primitives"]]
    accessors = gltf["accessors"]
    return {
        "glb_bytes": size,
        "vertices": sum(accessors[p["attributes"]["POSITION"]]["count"] for p in primitives),
        "triangles": sum(accessors[p["indices"]]["count"] // 3 for p in primitives),
        "materials": len({p.get("material") for p in primitives}),
        "primitives": len(primitives),
    }


def memory_kib(pid):
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmHWM:"):
                return int(line.split()[1])
    except (FileNotFoundError, ProcessLookupError):
        pass
    return 0


def profile(client, root, count, output):
    stem = f"aim-{count:03d}"
    report = output / (stem + ".json")
    capture = output / (stem + ".png")
    args = [str(client), "--asset-lab", "--asset-root", str(root), "--asset", "human_base",
            "--animation", "aim", "--instances", str(count), "--profile-grip", "--no-panel",
            "--attach", "weapon_right=besta_tupi", "--spacing", "1.4", "--camera-distance", "3.1",
            "--capture-after", "7", "--report", str(report), "--capture", str(capture)]
    if count > 50:
        args.append("--allow-large-scenario")
    with (output / (stem + ".log")).open("w") as log:
        with subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT) as game:
            deadline = time.monotonic() + 70
            peak_kib = 0
            while game.poll() is None:
                peak_kib = max(peak_kib, memory_kib(game.pid))
                if time.monotonic() >= deadline:
                    game.kill()
                    raise TimeoutError(stem)
                time.sleep(0.1)
            if game.returncode:
                raise RuntimeError(f"{stem}: renderer exited {game.returncode}")
    data = json.loads(report.read_text())
    observed = data["observed"]
    if (data["state"] != "Ready" or observed["instances"] != count
            or data["motion"]["active_offhand_chains"] != count
            or not data["motion"]["samples_all_grips_active"]
            or not capture.is_file()):
        raise RuntimeError(f"{stem}: incomplete runtime observation; see {report}")
    return {"instances": count, "peak_process_rss_kib": peak_kib,
            "render": observed, "motion": data["motion"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("client", "assets", "model", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--compare", action="append", default=[], metavar="NAME=DIRECTORY",
                        help="interleave an additional geometry profile for the same camera and instance count")
    args = parser.parse_args()
    if not os.environ.get("TBG_PRIVATE_SWAY_DISPLAY") or os.environ["TBG_PRIVATE_SWAY_DISPLAY"] != os.environ.get("DISPLAY"):
        parser.error("launch with scripts/origins-private-display.py on its private output")
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    models = {"reference": args.model.resolve()}
    for option in args.compare:
        name, separator, directory = option.partition("=")
        if not separator or not name.isascii() or not name.isalnum() or name in models:
            parser.error("--compare needs a unique alphanumeric NAME=DIRECTORY")
        models[name] = Path(directory).resolve()
    with ExitStack() as context:
        profiles = []
        for name, model in models.items():
            root = Path(context.enter_context(tempfile.TemporaryDirectory(prefix="tbg-humanoid-profile-")))
            override_model(args.assets.resolve(), model, root)
            target = output / name if args.compare else output
            target.mkdir(parents=True, exist_ok=True)
            profiles.append((root, target, {"asset": model_info(model / "lod0.glb"), "runs": []}))
        for index, count in enumerate(COUNTS):
            # Rotate which model starts each size so time-dependent host load does not
            # systematically favor the last geometry variant in a long series.
            turn = index % len(profiles)
            for root, target, summary in profiles[turn:] + profiles[:turn]:
                summary["runs"].append(profile(args.client.resolve(), root, count, target))
                (target / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
                print(f"{target.name}: {count} active grip chains", flush=True)


if __name__ == "__main__":
    main()
