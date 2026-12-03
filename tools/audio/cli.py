#!/usr/bin/env python3
"""TBG Audio Factory command line.

    python tools/audio/cli.py doctor
    python tools/audio/cli.py survey "musket shot" [--license by]
    python tools/audio/cli.py pin 34708 "black powder revolver, six takes"
    python tools/audio/cli.py generate weapon/mosquete-cacador-alfa
    python tools/audio/cli.py generate voice/explorer_default
    python tools/audio/cli.py build [--changed]
    python tools/audio/cli.py preview weapon/mosquete-cacador-alfa [--out DIR]
    python tools/audio/cli.py registry
    python tools/audio/cli.py session EVIDENCE_DIR   # after scripts/origins-audio-session.sh
"""

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from factory import build, catalog, paths  # noqa: E402
from providers import library  # noqa: E402


def doctor(_args) -> int:
    ffmpeg = shutil.which("ffmpeg")
    print(f"ffmpeg           {'ok' if ffmpeg else 'MISSING'}")
    if ffmpeg:
        filters = subprocess.run([ffmpeg, "-hide_banner", "-filters"], capture_output=True, text=True).stdout
        encoders = subprocess.run([ffmpeg, "-hide_banner", "-encoders"], capture_output=True, text=True).stdout
        print(f"  rubberband     {'ok' if 'rubberband' in filters else 'missing (pitch/tempo edits unavailable)'}")
        print(f"  libvorbis      {'ok' if 'libvorbis' in encoders else 'MISSING'}")
    print(f"cache            {paths.CACHE}")
    print(f"pinned sources   {len(library.sources())}")
    print(f"recipes          {len(build.recipe_files())}")
    from providers import models

    for line in models.report():
        print(line)
    return 0


def survey(args) -> int:
    from providers import freesound

    for hit in freesound.search(args.query, args.license, pages=args.pages, sort="Downloads (most first)"):
        print(f"{hit['id']:>8}  {hit['duration_s']:>7.2f}s  {hit['downloads']:>6} dl  {hit['author'][:18]:18}  {hit['title']}")
    return 0


def pin(args) -> int:
    from providers import freesound

    hits = [hit for hit in freesound.search(str(args.sound_id), args.license) if hit["id"] == args.sound_id]
    if not hits:
        print(f"sound {args.sound_id} was not found under licence filter {args.license!r}")
        return 1
    key = library.add_freesound(hits[0], args.note)
    entry = library.sources()[key]
    print(f"{key}  {entry['license']}  {entry['author']}  {entry['title']}")
    return 0


def _run(recipe_ids: list[str]) -> int:
    from factory import voices

    manifest, registry = catalog.load_manifest(), catalog.load_registry()
    skipped = 0
    for recipe_id in recipe_ids:
        if recipe_id.startswith("voice/") and not voices.scored(recipe_id):
            print(f"{recipe_id}: skipped, no scored takes (run voice_design/render_takes.py and score_takes.py)")
            skipped += 1
            continue
        maker = voices.build if recipe_id.startswith("voice/") else build.build
        rows = maker(recipe_id, manifest, registry)
        # Save after every recipe: files on disk and the manifest never drift apart.
        catalog.save(manifest, registry)
        print(f"{recipe_id}: {len(rows)} cues")
        for row in rows:
            print(f"  {row['id']:44} {row['duration_s']:5.2f}s  peak {row['peak_db']:5.1f}  LUFS-M {row['lufs_m']:6.1f}")
    return 1 if skipped and skipped == len(recipe_ids) else 0


def generate(args) -> int:
    from factory import voices

    known = list(build.recipe_files()) + voices.profiles()
    if args.recipe not in known:
        print(f"unknown recipe {args.recipe!r}; known: {', '.join(known)}")
        return 1
    return _run([args.recipe])


def build_all(args) -> int:
    from factory import voices

    records = catalog.load_registry()
    if args.changed:
        targets = build.changed(records) + voices.changed(records)
    else:
        targets = list(build.recipe_files()) + voices.profiles()
    if not targets:
        print("every recipe is up to date")
        return 0
    return _run(targets)


def preview(args) -> int:
    from factory import audition

    target = audition.write(args.recipes, Path(args.out) if args.out else paths.PREVIEWS)
    print(target)
    return 0


def session(args) -> int:
    import json

    from factory import session as recorded

    folder = Path(args.folder)
    hunter = recorded.analyze(folder, "actor")
    print("actor", json.dumps(hunter, indent=1))
    if (folder / "observer.wav").exists():
        print("observer", json.dumps(recorded.analyze(folder, "observer", hunter.get("clock_offset_s")), indent=1))
    return 0


def registry(_args) -> int:
    manifest, records = catalog.load_manifest(), catalog.load_registry()
    by_mode: dict[str, int] = {}
    size = 0
    for row in manifest["assets"]:
        mode = row.get("generator_mode", "?").split("@")[0].split(":")[0]
        by_mode[mode] = by_mode.get(mode, 0) + 1
        size += row.get("size_bytes", 0)
    print(f"{len(manifest['assets'])} cues, {size / 1e6:.2f} MB, schema {manifest.get('schema_version')}")
    for mode, count in sorted(by_mode.items()):
        print(f"  {mode:12} {count}")
    licences: dict[str, set] = {}
    for record in records.values():
        for used in record.get("sources", []):
            licences.setdefault(used["license"], set()).add(used["key"])
    for licence, keys in sorted(licences.items()):
        print(f"  sources under {licence}: {len(keys)}")
    issues = catalog.problems(manifest, records, library.sources())
    for issue in issues:
        print(f"PROBLEM {issue}")
    print("registry is consistent" if not issues else f"{len(issues)} problems")
    return 1 if issues else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("doctor").set_defaults(run=doctor)
    cmd = commands.add_parser("survey")
    cmd.add_argument("query")
    cmd.add_argument("--license", default="cc0", choices=["cc0", "by"])
    cmd.add_argument("--pages", type=int, default=1)
    cmd.set_defaults(run=survey)
    cmd = commands.add_parser("pin")
    cmd.add_argument("sound_id", type=int)
    cmd.add_argument("note", nargs="?", default="")
    cmd.add_argument("--license", default="cc0", choices=["cc0", "by"])
    cmd.set_defaults(run=pin)
    cmd = commands.add_parser("generate")
    cmd.add_argument("recipe")
    cmd.set_defaults(run=generate)
    cmd = commands.add_parser("build")
    cmd.add_argument("--changed", action="store_true")
    cmd.set_defaults(run=build_all)
    cmd = commands.add_parser("preview")
    cmd.add_argument("recipes", nargs="*")
    cmd.add_argument("--out")
    cmd.set_defaults(run=preview)
    cmd = commands.add_parser("session")
    cmd.add_argument("folder")
    cmd.set_defaults(run=session)
    commands.add_parser("registry").set_defaults(run=registry)
    args = parser.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
