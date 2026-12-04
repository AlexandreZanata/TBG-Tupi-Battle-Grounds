"""Read and verify the shipped comparison manifest and provenance registry."""

import hashlib
import json

from factory.paths import ASSETS, MANIFEST, REGISTRY


def load_manifest() -> dict:
    return json.loads(MANIFEST.read_text())


def load_registry() -> dict:
    return json.loads(REGISTRY.read_text()) if REGISTRY.exists() else {}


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
