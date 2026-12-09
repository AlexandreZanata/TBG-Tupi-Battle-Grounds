"""Creature Lab evidence driver (pure Python): render + downsize review PNGs.

For each built species this runs the Blender preview modes (sheet, animstrip,
scale, lods, lighting) into a scratch folder, then converts the review set to
JPEG under `docs/creature_lab/evidence/<species>/`. The PNG masters stay in
scratch; the committed JPGs are the inspectable evidence (§9).

Usage:
    python3 tools/assets/generators/creature_lab/evidence.py unenlagia
    python3 tools/assets/generators/creature_lab/evidence.py lot1
    python3 tools/assets/generators/creature_lab/evidence.py all
"""

import subprocess
import sys
from pathlib import Path

from PIL import Image

TOOLS_ROOT = Path(__file__).resolve().parents[2]
REPO = TOOLS_ROOT.parents[1]
sys.path.insert(0, str(TOOLS_ROOT))

from generators.creature_lab import family  # noqa: E402

SCRATCH = REPO / ".local" / "asset-factory" / "creature_lab" / "evidence"
DEST = REPO / "docs" / "creature_lab" / "evidence"
PREVIEW = TOOLS_ROOT / "previews" / "creature_lab.py"


def _blender(mode, source, out_dir):
    out_dir.mkdir(parents=True, exist_ok=True)
    command = ["blender", "--background", "--factory-startup", "-t", "2",
               "--python-exit-code", "1", "--python", str(PREVIEW),
               "--", mode, str(source), str(out_dir)]
    result = subprocess.run(command, capture_output=True, text=True, timeout=1200)
    if result.returncode != 0:
        print(f"  {mode} FAILED for {source}:\n{result.stdout[-1500:]}\n{result.stderr[-500:]}")
        return False
    return True


def _convert(png, dest_dir):
    if not png.is_file():
        return False
    image = Image.open(png).convert("RGB")
    image.save(dest_dir / (png.stem + ".jpg"), quality=85, optimize=True)
    return True


def evidence_one(key):
    creature = REPO / "assets" / "creature_lab" / "creatures" / key
    glb = creature / "lod0.glb"
    if not glb.is_file():
        print(f"{key}: not built, skipping")
        return False
    scratch = SCRATCH / key
    dest = DEST / key
    dest.mkdir(parents=True, exist_ok=True)
    ok = True
    for mode, source in (("sheet", glb), ("animstrip", glb), ("scale", glb),
                         ("lods", creature), ("lighting", glb)):
        ok = _blender(mode, source, scratch / mode) and ok
    wanted = ["front", "side", "back", "perspective", "head_closeup", "wireframe"]
    for name in wanted:
        _convert(scratch / "sheet" / f"{name}.png", dest)
    for name in ("scale_lineup_side", "scale_lineup_perspective"):
        _convert(scratch / "scale" / f"{name}.png", dest)
    _convert(scratch / "lods" / "lods_side_by_side.png", dest)
    for name in ("light_noon", "light_golden", "light_overcast"):
        _convert(scratch / "lighting" / f"{name}.png", dest)
    clips = ["Idle", "Walk", "Run", "Rest", "Feed", "Death", "Alert"]
    for clip in family.clips(key).values():
        if clip not in clips:
            clips.append(clip)
    for clip in clips:
        _convert(scratch / "animstrip" / f"anim_{clip}.png", dest)
    print(f"{key}: evidence {'ok' if ok else 'partial'} -> {dest}")
    return ok


def main(argv):
    selected = []
    for arg in argv:
        if arg == "all":
            selected.extend(family.ALL_KEYS)
        elif arg.startswith("lot"):
            selected.extend(family.LOTS[int(arg[3:])])
        else:
            selected.append(arg)
    results = [evidence_one(key) for key in selected]
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:] or ["unenlagia"]))
