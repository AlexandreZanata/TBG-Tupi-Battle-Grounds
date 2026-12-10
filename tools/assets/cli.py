#!/usr/bin/env python3
"""TBG Asset Factory command line: build, validate and inspect Origins assets (ART-013).

Results are printed as JSON on stdout; progress and failures are JSON lines on
stderr. Exit codes: 0 ok, 1 rejected, 2 invalid input, 3 environment,
4 time limit, 5 generator failure, 75 factory lock busy.
"""

import argparse
import json
import os
import sys

from factory import blender, build, recipes, registry
from factory.log import EXIT_ENVIRONMENT, EXIT_OK, EXIT_REJECTED, EXIT_USAGE, FactoryError, emit
from factory.paths import ASSET_SOURCE, ASSETS, CONFIG, REGISTRY, TOOLS_ROOT, WORK
from factory.templates import TEMPLATES

PREVIEW_VIEWS = ("front", "side", "back", "perspective", "wireframe")


def _print(result):
    print(json.dumps(result, indent=2, sort_keys=True))


def _registry_findings():
    document = registry.load()
    findings = registry.validate_files(document) + registry.validate_bindings(document)
    if REGISTRY.exists() and REGISTRY.read_bytes() != registry.render_canonical(document):
        findings.append({"code": "registry.not_canonical", "severity": "error",
                         "message": "assets/registry.json is not in canonical form",
                         "hint": "run: python3 tools/assets/cli.py registry --refresh"})
    return document, findings


def cmd_doctor(_args):
    checks = []

    def check(name, action):
        try:
            checks.append({"check": name, "ok": True, "detail": action()})
        except FactoryError as error:
            checks.append({"check": name, "ok": False, "detail": error.message, "hint": error.hint})
        except OSError as error:
            checks.append({"check": name, "ok": False, "detail": str(error), "hint": "fix the path or its permissions"})

    def python_version():
        if sys.version_info < (3, 11):
            raise FactoryError("python.unsupported", "Python 3.11 or newer is required", "use a newer python3")
        return ".".join(map(str, sys.version_info[:3]))

    def exporter():
        WORK.mkdir(parents=True, exist_ok=True)
        blender.run(TOOLS_ROOT / "exporters" / "doctor_check.py", [], WORK / "doctor.log", 120)
        return "bundled glTF exporter is callable in background mode"

    def directories():
        for path in (ASSET_SOURCE, ASSETS, WORK):
            path.mkdir(parents=True, exist_ok=True)
            if not os.access(path, os.W_OK):
                raise FactoryError("directory.read_only", f"{path} is not writable", "fix its permissions")
        return "asset_source/, assets/ and .local/asset-factory/ are writable"

    def registry_state():
        document, findings = _registry_findings()
        if findings:
            raise FactoryError(findings[0]["code"], findings[0]["message"], findings[0].get("hint", ""))
        return f"revision {document['revision']}, {len(document['assets'])} asset(s)"

    check("python", python_version)
    check("blender", lambda: f"{blender.version(blender.locate())} at {blender.locate()}")
    check("gltf_exporter", exporter)
    check("directories", directories)
    check("registry", registry_state)
    _print({"generator_version": CONFIG["generator_version"], "checks": checks})
    return EXIT_OK if all(item["ok"] for item in checks) else EXIT_ENVIRONMENT


def cmd_list(_args):
    published = registry.load()["assets"]
    rows = []
    for asset_id in sorted(set(recipes.all_ids()) | set(published)):
        entry = published.get(asset_id)
        report = build.report_path(asset_id)
        rows.append({
            "id": asset_id,
            "recipe": asset_id in recipes.all_ids(),
            "published": entry is not None,
            "type": entry["type"] if entry else None,
            "visual_review": entry["visual_review"] if entry else None,
            "report": json.loads(report.read_text(encoding="ascii"))["status"] if report.exists() else None,
        })
    _print({"assets": rows})
    return EXIT_OK


def _targets(args, parser_hint):
    if getattr(args, "changed", False) or getattr(args, "all", False):
        return recipes.all_ids()
    if not args.ids:
        raise FactoryError("usage", f"name at least one asset ID or pass {parser_hint}", exit_code=EXIT_USAGE)
    return args.ids


def cmd_build(args):
    results = {}
    targets = _targets(args, "--changed")
    # When both are requested, publish the canonical mount before reading it for a coat.
    targets = sorted(targets, key=lambda key: "coat_source" in TEMPLATES[recipes.load(key)["template"]])
    for asset_id in targets:
        status, report = build.build(asset_id, force=args.force)
        results[asset_id] = {"status": status, "metrics": report["metrics"] if report else None}
    _print({"built": results})
    return EXIT_OK


def cmd_validate(args):
    reports = {asset_id: build.validate_published(asset_id) for asset_id in _targets(args, "--all")}
    _print({asset_id: {"status": r["status"], "checks": r["checks"], "findings": r["findings"]}
            for asset_id, r in reports.items()})
    return EXIT_OK if all(r["status"] == "passed" for r in reports.values()) else EXIT_REJECTED


def cmd_inspect(args):
    recipe = recipes.load(args.id)
    entry = registry.load()["assets"].get(args.id)
    key = f"lod{args.lod}"
    if entry is None or key not in entry["lods"]:
        raise FactoryError("asset.file_missing", f"{args.id} has no published {key}",
                           f"run: python3 tools/assets/cli.py build {args.id}")
    metrics, findings, checks = build.inspect_lod(recipe, (ASSETS / entry["lods"][key]["path"]).read_bytes(), args.lod)
    _print({"asset_id": args.id, "lod": key, "metrics": metrics, "checks": checks, "findings": findings})
    return EXIT_OK


def cmd_registry(args):
    if args.refresh:
        registry.write_atomic(registry.load())
    document, findings = _registry_findings()
    _print({"revision": document["revision"], "assets": sorted(document["assets"]),
            "retired": document["retired"], "findings": findings})
    return EXIT_REJECTED if findings else EXIT_OK


def cmd_report(args):
    path = build.report_path(args.id)
    if not path.exists():
        raise FactoryError("report.missing", f"no report for {args.id}",
                           f"run: python3 tools/assets/cli.py validate {args.id}", EXIT_USAGE)
    report = json.loads(path.read_text(encoding="ascii"))
    _print(report)
    return EXIT_OK if report["status"] == "passed" else EXIT_REJECTED


def cmd_preview(args):
    entry = registry.load()["assets"].get(args.id)
    if entry is None:
        raise FactoryError("asset.file_missing", f"{args.id} is not published",
                           f"run: python3 tools/assets/cli.py build {args.id}")
    out_dir = WORK / "previews" / args.id
    out_dir.mkdir(parents=True, exist_ok=True)
    argv = [ASSETS / entry["lods"]["lod0"]["path"], out_dir]
    views = PREVIEW_VIEWS
    if args.view:
        argv.append(args.view)
        views = (args.view,)
    blender.run(TOOLS_ROOT / "previews" / "render.py", argv, out_dir / "blender.log",
                CONFIG["blender"]["preview_timeout_seconds"])
    _print({"asset_id": args.id, "source": entry["lods"]["lod0"]["path"],
            "images": [str(out_dir / f"{name}.png") for name in views]})
    return EXIT_OK


def cmd_roster(args):
    """Create matching portraits and turntables from the registered appearance."""
    from previews.roster_atlas import render
    recipe = recipes.load(args.id)
    if recipe["type"] != "character":
        raise FactoryError("usage", "a character recipe is required", exit_code=EXIT_USAGE)
    render(args.id)
    return EXIT_OK


def cmd_terrain(args):
    """Seamless terrain layers: bake, process and publish, or render review images."""
    from terrain import build as terrain_build
    proposals = terrain_build.PROPOSALS if args.proposal == "all" else (args.proposal.lower(),)
    if args.action == "build":
        manifest, entries = terrain_build.build(proposals)
        _print({"manifest": str(manifest.relative_to(terrain_build.REPO)),
                "proposals": {name: {kind: {"path": record["path"], "sha256": record["sha256"],
                                            "bytes": record["bytes"]}
                                     for kind, record in entry["files"].items()}
                              for name, entry in entries.items()}})
        return EXIT_OK
    from terrain import preview
    images = []
    for proposal in proposals:
        images.append(str(preview.tile_sheet(proposal)))
        images.append(str(preview.render(proposal)))
    _print({"images": images})
    return EXIT_OK


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("doctor", help="check Python, Blender, the exporter, directories and the registry")
    commands.add_parser("list", help="list recipes and published assets")
    build_parser = commands.add_parser("build", help="generate, validate and publish assets")
    build_parser.add_argument("ids", nargs="*")
    build_parser.add_argument("--changed", action="store_true", help="every recipe whose inputs changed")
    build_parser.add_argument("--force", action="store_true", help="rebuild even when the cache matches")
    validate_parser = commands.add_parser("validate", help="re-check published files without Blender")
    validate_parser.add_argument("ids", nargs="*")
    validate_parser.add_argument("--all", action="store_true")
    inspect_parser = commands.add_parser("inspect", help="print metrics read from a published GLB")
    inspect_parser.add_argument("id")
    inspect_parser.add_argument("--lod", type=int, default=0, choices=range(4))
    registry_parser = commands.add_parser("registry", help="verify the registry, its files and bindings")
    registry_parser.add_argument("--check", action="store_true", help="fail on any finding (the default)")
    registry_parser.add_argument("--refresh", action="store_true", help="rewrite the canonical encoding")
    commands.add_parser("report", help="print the latest validation report").add_argument("id")
    preview_parser = commands.add_parser("preview", help="render the published GLB from fixed views")
    preview_parser.add_argument("id")
    preview_parser.add_argument("--view", choices=PREVIEW_VIEWS)
    commands.add_parser("roster", help="render a character portrait and turntables").add_argument("id")
    terrain_parser = commands.add_parser("terrain", help="seamless terrain layers (docs/assets/TERRAIN-TEXTURES.md)")
    terrain_parser.add_argument("action", choices=("build", "preview"))
    terrain_parser.add_argument("--proposal", choices=("A", "B", "C", "a", "b", "c", "all"), default="all")
    args = parser.parse_args()
    try:
        return globals()[f"cmd_{args.command}"](args)
    except FactoryError as error:
        emit("error", "factory.error", **error.record())
        return error.exit_code


if __name__ == "__main__":
    sys.exit(main())
