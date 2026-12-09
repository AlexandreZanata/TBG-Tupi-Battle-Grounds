#!/usr/bin/env python3
"""Origins Procedural Audio Factory 3.0 and read-only shipped baseline tools."""

import argparse
import json
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from importlib.util import find_spec
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter

from factory import catalog, paths

PILOT_ROOT = paths.CACHE / "procedural-v3"


def doctor(_args) -> int:
    missing = [
        tool for tool in ("ffmpeg", "ffprobe") if not shutil.which(tool)
    ] + [package for package in ("numpy", "scipy") if find_spec(package) is None]
    if missing:
        print("Missing pilot tools: " + ", ".join(missing))
        return 1
    from procedural import specs, voice

    for dependency, version in specs.dependencies().items():
        print(f"{dependency}: {version}")
    print(f"Soundgen: {voice.soundgen_version() or 'optional backend unavailable'}")
    print("SoundFile: optional for recorded-session analysis")
    print(f"Pilot workspace: {PILOT_ROOT}")
    return 0


def audit(_args) -> int:
    from procedural import specs, voice

    manifest = catalog.load_manifest()
    origins = catalog.load_registry()
    sampled = sum(bool(row.get("sources")) for row in origins.values())
    modeled = sum(bool(row.get("model")) for row in origins.values())
    wildlife = specs.game_wildlife()
    uncatalogued = [name for name in wildlife if name.replace("-", "_") not in voice.SPECIES]
    print(f"Shipped baseline: {len(manifest['assets'])} cues and {len(origins)} provenance records")
    print(f"Recorded source references in {sampled} records")
    print(f"Model references in {modeled} records")
    print(f"Game catalogue: {len(wildlife)} creature keys; pilot profiles: {len(voice.SPECIES)}")
    print("Creature keys outside the pilot: " + ", ".join(uncatalogued))
    print("Active candidate synthesis: mathematical code; promotion requires human listening.")
    return 0


def registry(args) -> int:
    if args.pilot:
        from procedural import store

        records = store.records(args.work_dir)
        if args.json:
            print(json.dumps(records, indent=2, sort_keys=True, allow_nan=False))
        else:
            counts = Counter(record["category"] for record in records)
            print(f"{len(records)} procedural candidates")
            for category, count in sorted(counts.items()):
                print(f"  {category}: {count}")
        return 0
    manifest, records = catalog.load_manifest(), catalog.load_registry()
    sources = json.loads(paths.SOURCES.read_text(encoding="utf-8"))
    by_mode = Counter(row.get("generator_mode", "?").split("@")[0].split(":")[0]
                      for row in manifest["assets"])
    print(f"{len(manifest['assets'])} shipped cues, schema {manifest.get('schema_version')}")
    for mode, count in sorted(by_mode.items()):
        print(f"  {mode}: {count}")
    issues = catalog.problems(manifest, records, sources)
    for issue in issues:
        print(f"PROBLEM {issue}")
    print("Shipped registry is consistent" if not issues else f"{len(issues)} baseline problems")
    return int(bool(issues))


def _build(root, selected, jobs: int, *, report_cached: bool = True) -> None:
    from procedural import store

    def generate(spec):
        return store.build(root, spec)

    with ThreadPoolExecutor(max_workers=jobs) as workers:
        results = workers.map(generate, selected)
        fresh, reused = 0, 0
        for record, cached in results:
            if report_cached or not cached:
                print(f"{'cached' if cached else 'built ':6s} {record['id']}   "
                      f"{record['duration_seconds']:.2f}s")
            fresh += int(not cached)
            reused += int(cached)
    print(f"{fresh} generated, {reused} reused")


def _selection(args, *, seeds=None):
    from procedural import specs

    family, selection = ("species", args.species) if args.species else ("effect", args.category)
    return specs.plan(family, selection, behavior=args.behavior, method=args.method,
                      seeds=seeds or (args.seed,), primary_only=args.primary_only)


def synthesize(args) -> int:
    _build(args.work_dir, _selection(args), args.jobs)
    return 0


def variants(args) -> int:
    if args.seed + args.count > 2**32:
        raise ValueError("variant seeds would overflow 32 bits")
    seeds = tuple(range(args.seed, args.seed + args.count))
    _build(args.work_dir, _selection(args, seeds=seeds), args.jobs)
    return 0


def build(args) -> int:
    from procedural import specs

    _build(args.work_dir, specs.build_plan(), args.jobs, report_cached=not args.changed)
    return 0


def validate(args) -> int:
    from procedural import store

    records = store.records(args.work_dir)
    warnings = store.validate(args.work_dir, records)
    for message in warnings:
        print(f"WARNING {message}")
    print(f"{len(records)} candidates passed technical and provenance checks")
    return int(bool(warnings))


def preview(args) -> int:
    if args.shipped or args.recipes:
        from factory import audition

        target = audition.write(args.recipes, args.out or paths.PREVIEWS)
        print(target)
        return 0
    from procedural import lab, specs, store

    root = store.workspace(args.work_dir)

    def rerender(record: dict, seed: int, method: str) -> dict:
        spec = specs.Candidate(record["kind"], record["target"], record["behavior"], method, seed)
        candidate, _ = store.build(root, spec)
        return candidate

    return lab.serve(root, paths.ASSETS, lambda: store.records(root), rerender, args.port)


def benchmark(args) -> int:
    from procedural import specs, store

    selection = _selection(args) if args.species or args.category else specs.build_plan()
    elapsed = []
    with TemporaryDirectory(prefix="origins-audio-benchmark-") as temp:
        for spec in selection:
            start = perf_counter()
            record, _ = store.build(Path(temp), spec)
            duration = perf_counter() - start
            elapsed.append(duration)
            print(f"{record['id']}  {duration:.3f}s  {record['files']['ogg']['bytes']} bytes")
    print(f"{len(elapsed)} candidates in {sum(elapsed):.3f}s of serial render, master and encode time")
    return 0


def session(args) -> int:
    from factory import session as recorded

    hunter = recorded.analyze(args.folder, "actor")
    print("actor", json.dumps(hunter, indent=1))
    if (args.folder / "observer.wav").exists():
        print("observer", json.dumps(
            recorded.analyze(args.folder, "observer", hunter.get("clock_offset_s")), indent=1,
        ))
    return 0


def creature_bank(args) -> int:
    from game_bank import rollout

    if args.action == "build":
        count, cached = rollout.build(args.out, args.jobs)
        print(f"{count} creature cues staged ({cached} cached)")
    else:
        operation = rollout.install if args.action == "install" else rollout.verify
        changed, preserved = operation(args.out)
        print(f"{changed} procedural creature cues, {preserved} other cues verified unchanged")
    return 0


def work_bank(args) -> int:
    from game_bank import work_sites

    print(f"{work_sites.install(args.out)} establishment work cues installed")
    return 0


def portal_bank(args) -> int:
    from game_bank import portal_bank as bank

    family = bank.FAMILIES[args.family]
    if args.action == "build":
        count, cached = bank.build(family, args.out, args.jobs)
        print(f"{count} {family.name} cues staged ({cached} cached)")
    else:
        operation = bank.install if args.action == "install" else bank.verify
        changed, preserved = operation(family, args.out)
        done = "installed" if args.action == "install" else "verified"
        print(f"{changed} {family.name} cues {done}, {preserved} other cues verified unchanged")
    return 0


def _seed(text: str) -> int:
    value = int(text)
    if not 0 <= value < 2**32:
        raise argparse.ArgumentTypeError("expected an unsigned 32-bit seed")
    return value


def _work_dir(parser) -> None:
    parser.add_argument("--work-dir", type=Path, default=PILOT_ROOT)


def _select(parser, *, required: bool) -> None:
    scope = parser.add_mutually_exclusive_group(required=required)
    scope.add_argument("--species")
    scope.add_argument("--category", help="effect category, effect id or all")
    parser.add_argument("--behavior")
    parser.add_argument("--method")
    parser.add_argument("--seed", type=_seed, default=481209)
    parser.add_argument("--primary-only", action="store_true")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("doctor").set_defaults(run=doctor)
    commands.add_parser("audit").set_defaults(run=audit)
    for name, handler in [("synthesize", synthesize), ("variants", variants), ("benchmark", benchmark)]:
        cmd = commands.add_parser(name)
        _select(cmd, required=name != "benchmark")
        if name != "benchmark":
            _work_dir(cmd)
            cmd.add_argument("--jobs", type=int, choices=range(1, 5), default=1)
        if name == "variants":
            cmd.add_argument("--count", type=int, choices=range(2, 17), default=3)
            cmd.set_defaults(method="hybrid")
        cmd.set_defaults(run=handler)
    cmd = commands.add_parser("build")
    _work_dir(cmd)
    cmd.add_argument("--changed", action="store_true", help="report only newly rendered candidates")
    cmd.add_argument("--jobs", type=int, choices=range(1, 5), default=1)
    cmd.set_defaults(run=build)
    cmd = commands.add_parser("preview")
    _work_dir(cmd)
    cmd.add_argument("recipes", nargs="*", help="shipped recipe ids for the read-only legacy audition")
    cmd.add_argument("--shipped", action="store_true")
    cmd.add_argument("--out", type=Path, help="destination for the shipped-only HTML preview")
    cmd.add_argument("--port", type=int, default=0)
    cmd.set_defaults(run=preview)
    cmd = commands.add_parser("validate")
    _work_dir(cmd)
    cmd.set_defaults(run=validate)
    cmd = commands.add_parser("registry")
    _work_dir(cmd)
    cmd.add_argument("--pilot", action="store_true")
    cmd.add_argument("--json", action="store_true")
    cmd.set_defaults(run=registry)
    cmd = commands.add_parser("session")
    cmd.add_argument("folder", type=Path)
    cmd.set_defaults(run=session)
    cmd = commands.add_parser("creature-bank")
    cmd.add_argument("action", choices=("build", "verify", "install"))
    cmd.add_argument("--out", type=Path, required=True, help="staging directory outside shipped assets")
    cmd.add_argument("--jobs", type=int, choices=range(1, 5), default=2)
    cmd.set_defaults(run=creature_bank)
    cmd = commands.add_parser("work-bank", help="render and install the ECO07 work-site cues")
    cmd.add_argument("action", choices=("install",))
    cmd.add_argument("--out", type=Path, required=True, help="staging directory outside shipped assets")
    cmd.set_defaults(run=work_bank)
    cmd = commands.add_parser("portal-bank",
                              help="render, verify and install the ADR-0061 ancestral gateway hums and transit cues")
    cmd.add_argument("action", choices=("build", "verify", "install"))
    cmd.add_argument("--out", type=Path, required=True, help="staging directory outside shipped assets")
    cmd.add_argument("--jobs", type=int, choices=range(1, 5), default=2)
    cmd.set_defaults(run=portal_bank, family="portal")
    cmd = commands.add_parser("fauna-bank",
                              help="render, verify and install the far-biome ambient fauna cues")
    cmd.add_argument("action", choices=("build", "verify", "install"))
    cmd.add_argument("--out", type=Path, required=True, help="staging directory outside shipped assets")
    cmd.add_argument("--jobs", type=int, choices=range(1, 5), default=2)
    cmd.set_defaults(run=portal_bank, family="fauna")
    args = parser.parse_args()
    try:
        return args.run(args)
    except (ImportError, KeyError, OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        print(f"audio factory: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
