"""Creature Lab driver (pure Python): build, validate and register lab species.

Builds each species in its own headless Blender process through the existing
paleo pipeline, validates the exported GLBs with the factory validator
(ART-012), then writes per-species provenance and the isolated experimental
registry at `assets/creature_lab/registry.json`. The production registry at
`assets/registry.json` is never read for writing or modified.

Usage:
    python3 tools/assets/generators/creature_lab/build.py unenlagia [--force]
    python3 tools/assets/generators/creature_lab/build.py lot1
    python3 tools/assets/generators/creature_lab/build.py all
    python3 tools/assets/generators/creature_lab/build.py --registry-only
"""

import hashlib
import json
import sys
from pathlib import Path

TOOLS_ROOT = Path(__file__).resolve().parents[2]
REPO_ROOT = TOOLS_ROOT.parents[1]
sys.path.insert(0, str(TOOLS_ROOT))

from factory import blender as factory_blender  # noqa: E402
from factory.paths import ASSETS, CONFIG, LIMITS  # noqa: E402
from generators.creature_lab import family  # noqa: E402
from validators import glb as glb_validator  # noqa: E402

LAB_ROOT = ASSETS / "creature_lab"
CREATURES = LAB_ROOT / "creatures"
WORK = REPO_ROOT / ".local" / "asset-factory" / "creature_lab"
LICENSE = "LicenseRef-TBG-Visible-Attribution-1.0"


def _sha256(data):
    return hashlib.sha256(data).hexdigest()


def _recipe_path(key):
    return REPO_ROOT / "asset_source" / "creature_lab" / f"{key}.json"


def write_recipes():
    for key in family.ALL_KEYS:
        recipe = family.recipe_for(key)
        lot = next(n for n, keys in family.LOTS.items() if key in keys)
        document = {
            "schema_version": 1,
            "id": key,
            "template": recipe["template"],
            "seed": recipe["seed"],
            "anatomy": {"length_m": recipe["sections"]["anatomy"]["length_m"]},
            "appearance": recipe["sections"]["appearance"],
            "lab": {"lot": lot, "status": "experimental", "catalog": "creature_lab",
                    "note": "Experimental recipe; not part of the production catalogue."},
        }
        path = _recipe_path(key)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="ascii")


def build_one(key, force=False):
    out_dir = CREATURES / key
    glbs = [out_dir / f"lod{i}.glb" for i in range(3)]
    if not force and all(p.is_file() and p.stat().st_size > 0 for p in glbs):
        print(f"{key}: cached, skipping (pass --force to rebuild)")
        return True
    WORK.mkdir(parents=True, exist_ok=True)
    log_path = WORK / f"{key}.log"
    try:
        factory_blender.run(
            Path(__file__).resolve().parent / "blender_build.py",
            [key, out_dir], log_path, CONFIG["blender"]["build_timeout_seconds"])
    except Exception as error:  # FactoryError with exit code; log carries the trace.
        print(f"{key}: BUILD FAILED ({error}); see {log_path}")
        return False
    ok = all(p.is_file() for p in glbs)
    print(f"{key}: built ({'ok' if ok else 'missing GLBs'}); log {log_path}")
    return ok


def validate(key):
    """Run the factory GLB validator on every LOD; return (findings, metrics)."""
    budget = CONFIG["budgets"]["creature"]
    expected = family.expectation(key)
    findings, metrics = [], {}
    for lod in range(3):
        path = CREATURES / key / f"lod{lod}.glb"
        if not path.is_file():
            findings.append({"code": "asset.file_missing", "lod": lod, "message": f"{path} missing"})
            continue
        data = path.read_bytes()
        result_metrics, result_findings, checks = glb_validator.inspect(
            data, expected, budget, LIMITS, lod)
        metrics[f"lod{lod}"] = {**result_metrics, "checks": checks}
        findings.extend({**f, "lod": lod} for f in result_findings)
    return findings, metrics


def write_provenance(key):
    recipe_path = _recipe_path(key)
    document = {
        "schema_version": 1,
        "asset_id": key,
        "author": "TBG Creature Lab (procedural, original project work)",
        "template": family.template_name(key),
        "seed": family.seed_for(key),
        "license": LICENSE,
        "blender_version": "4.5.17 LTS",
        "generator_version": CONFIG.get("generator_version", "0.1.0"),
        "recipe": {"path": f"asset_source/creature_lab/{key}.json",
                   "sha256": _sha256(recipe_path.read_bytes()) if recipe_path.is_file() else None},
        "lab": {"catalog": "creature_lab", "status": "experimental_not_in_production_registry"},
        "third_party_inputs": [],
    }
    path = CREATURES / key / "provenance.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="ascii")
    return document


def refresh_registry():
    """(Re)write the isolated lab registry from whichever species are built."""
    write_recipes()
    write_provenance_all = True
    assets = {}
    report = {}
    for key in family.ALL_KEYS:
        out_dir = CREATURES / key
        if not all((out_dir / f"lod{i}.glb").is_file() for i in range(3)):
            report[key] = {"status": "not_built"}
            continue
        if write_provenance_all:
            write_provenance(key)
        findings, metrics = validate(key)
        report[key] = {"status": "passed" if not findings else "failed",
                       "findings": findings, "metrics": metrics}
        lods = {}
        for lod in range(3):
            data = (out_dir / f"lod{lod}.glb").read_bytes()
            lods[f"lod{lod}"] = {
                "bytes": len(data),
                "media_type": "model/gltf-binary",
                "path": f"creatures/{key}/lod{lod}.glb",
                "sha256": _sha256(data),
                "triangles": int(metrics.get(f"lod{lod}", {}).get("triangles", 0)),
            }
        provenance = CREATURES / key / "provenance.json"
        assets[key] = {
            "animations": dict(family.clips(key)),
            "definitions": [],
            "license": LICENSE,
            "locomotion_mm_per_s": dict(family.SPECIES[key]["speeds"]),
            "lods": lods,
            "placeholder": False,
            "provenance": {"path": f"creatures/{key}/provenance.json",
                           "sha256": _sha256(provenance.read_bytes())},
            "rig": family.template_name(key),
            "type": "creature",
            "visual_review": "pending",
        }
    document = {"schema_version": 1, "revision": 1, "assets": assets, "retired": []}
    LAB_ROOT.mkdir(parents=True, exist_ok=True)
    (LAB_ROOT / "registry.json").write_text(
        json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="ascii")
    report_path = LAB_ROOT / "validation-report.json"
    report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="ascii")
    return report


def _select(args):
    selected = []
    for arg in args:
        if arg == "all":
            selected.extend(family.ALL_KEYS)
        elif arg.startswith("lot"):
            selected.extend(family.LOTS[int(arg[3:])])
        else:
            selected.append(arg)
    unknown = [k for k in selected if k not in family.ALL_KEYS]
    if unknown:
        raise SystemExit(f"unknown lab species: {unknown}; choose from {family.ALL_KEYS}")
    return selected


def main(argv):
    force = "--force" in argv
    registry_only = "--registry-only" in argv
    args = [a for a in argv if not a.startswith("--")]
    write_recipes()
    if not registry_only:
        for key in _select(args or ["unenlagia"]):
            build_one(key, force=force)
    report = refresh_registry()
    for key, entry in report.items():
        print(f"{key}: {entry['status']}" +
              (f" ({len(entry['findings'])} findings)" if entry.get("findings") else ""))
    failed = [k for k, v in report.items() if v["status"] == "failed"]
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
