"""Game audio manifest and provenance registry: read, merge, validate and write."""

import hashlib
import json

from factory.paths import ASSETS, MANIFEST, REGISTRY

SCHEMA_VERSION = 2


def load_manifest() -> dict:
    return json.loads(MANIFEST.read_text())


def load_registry() -> dict:
    return json.loads(REGISTRY.read_text()) if REGISTRY.exists() else {}


def save(manifest: dict, registry: dict) -> None:
    manifest["schema_version"] = SCHEMA_VERSION
    manifest["assets"] = sorted(manifest["assets"], key=lambda row: row["id"])
    MANIFEST.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    REGISTRY.parent.mkdir(parents=True, exist_ok=True)
    REGISTRY.write_text(json.dumps(dict(sorted(registry.items())), indent=2, ensure_ascii=False) + "\n")


def replace(manifest: dict, registry: dict, recipe_tag: str, rows: list[dict], provenance: dict,
            owns=lambda row: False) -> list[str]:
    """Install a recipe's rows. Drop its stale rows and the legacy cues it supersedes."""
    fresh = {row["id"] for row in rows}
    kept, removed = [], []
    for row in manifest["assets"]:
        mine = row.get("generator_mode", "").split("@")[0] == f"factory:{recipe_tag}"
        legacy = not row.get("generator_mode", "").startswith("factory:") and owns(row)
        if row["id"] in fresh:
            continue
        if mine or legacy:
            removed.append(row["id"])
            registry.pop(row["id"], None)
            if row["path"] not in {new["path"] for new in rows}:
                (ASSETS / row["path"]).unlink(missing_ok=True)
        else:
            kept.append(row)
    manifest["assets"] = kept + rows
    registry.update(provenance)
    return removed


def problems(manifest: dict, registry: dict, sources: dict) -> list[str]:
    """Check that every cue exists, matches its hash and has a traceable origin."""
    found = []
    seen = set()
    for row in manifest["assets"]:
        if row["id"] in seen:
            found.append(f"{row['id']}: duplicate id")
        seen.add(row["id"])
        path = ASSETS / row["path"]
        if not path.exists():
            found.append(f"{row['id']}: missing file {row['path']}")
            continue
        if hashlib.sha256(path.read_bytes()).hexdigest() != row.get("sha256"):
            found.append(f"{row['id']}: file differs from manifest hash")
        if row.get("generator_mode", "").startswith("factory:"):
            origin = registry.get(row["id"])
            if origin is None:
                found.append(f"{row['id']}: no provenance record")
                continue
            for used in origin.get("sources", []):
                if used["key"] not in sources:
                    found.append(f"{row['id']}: unknown source {used['key']}")
    listed = {row["path"] for row in manifest["assets"]}
    for file in sorted(ASSETS.rglob("*.ogg")):
        if str(file.relative_to(ASSETS)) not in listed:
            found.append(f"{file.relative_to(ASSETS)}: file is not in the manifest")
    return found
