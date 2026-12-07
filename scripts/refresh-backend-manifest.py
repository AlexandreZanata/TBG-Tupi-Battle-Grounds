#!/usr/bin/env python3
"""Refresh content/backend/manifest.json: lists every JSON file under the bundle, recomputes
sizes and SHA-256 digests, and bumps the revision when anything changed (ADR-0067).

    scripts/refresh-backend-manifest.py          # rewrite sizes and digests, keep the revision
    scripts/refresh-backend-manifest.py --bump   # also raise the revision by one
    scripts/refresh-backend-manifest.py --check  # exit 1 when it is stale

The revision names a shipped content generation: bump it once per release, not per edit.
"""
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "content" / "backend"
MANIFEST = ROOT / "manifest.json"


def entries():
    old = json.loads(MANIFEST.read_text())
    order = [f["path"] for f in old["files"]]
    found = sorted(
        p.relative_to(ROOT).as_posix() for p in ROOT.rglob("*.json") if p != MANIFEST
    )
    ordered = [p for p in order if p in found] + [p for p in found if p not in order]
    files = []
    for path in ordered:
        data = (ROOT / path).read_bytes()
        files.append({"path": path, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()})
    return old, files


def main():
    old, files = entries()
    changed = files != old["files"]
    if "--check" in sys.argv:
        if changed:
            print("content/backend/manifest.json is stale; run scripts/refresh-backend-manifest.py")
            sys.exit(1)
        print("content/backend/manifest.json is current")
        return
    if changed:
        old["files"] = files
        if "--bump" in sys.argv:
            old["revision"] += 1
        MANIFEST.write_text(json.dumps(old, indent=2) + "\n")
        print(f"manifest refreshed, revision {old['revision']}, {len(files)} files")
    else:
        print("manifest already current")


main()
