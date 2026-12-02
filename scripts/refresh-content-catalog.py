#!/usr/bin/env python3
"""Refresh the deterministic Origins gameplay catalog from the listed definitions."""

import argparse
import hashlib
import json
import stat
import tempfile
from pathlib import Path, PurePosixPath

MAX_MANIFEST_BYTES = 256 * 1024


def render_catalog(content_dir, revision=None):
    manifest = content_dir / "catalog.json"
    with manifest.open("rb") as source:
        raw_catalog = source.read(MAX_MANIFEST_BYTES + 1)
    if len(raw_catalog) > MAX_MANIFEST_BYTES:
        raise ValueError("catalog exceeds its authored size limit")

    catalog = json.loads(raw_catalog)
    entries = []
    for entry in sorted(catalog["entries"], key=lambda item: (item["kind"], item["id"])):
        filename = entry["path"]
        relative = PurePosixPath(filename)
        if (
            relative.is_absolute()
            or relative.as_posix() != filename
            or ".." in relative.parts
            or "\\" in filename
            or ":" in filename
            or relative.suffix != ".json"
        ):
            raise ValueError(f"invalid catalog definition path: {filename!r}")
        definition = (content_dir / relative).resolve(strict=True)
        if not definition.is_relative_to(content_dir):
            raise ValueError(f"definition resolves outside the catalog: {filename!r}")
        with definition.open("rb") as source:
            digest = hashlib.file_digest(source, "sha256").hexdigest()
        entries.append(
            {"path": filename, "kind": entry["kind"], "id": entry["id"], "sha256": digest}
        )

    canonical = {
        "schema_version": catalog["schema_version"],
        "revision": catalog["revision"] if revision is None else revision,
        "entries": entries,
    }
    return (json.dumps(canonical, indent=2, ensure_ascii=True) + "\n").encode("ascii")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify without writing")
    parser.add_argument("--revision", type=int, help="set the authored content revision when refreshing")
    args = parser.parse_args()
    if args.revision is not None and not 1 <= args.revision <= 0xFFFF_FFFF:
        parser.error("--revision must be a positive u32")
    content_dir = Path(__file__).resolve().parents[1] / "content"
    manifest = content_dir / "catalog.json"
    try:
        expected = render_catalog(content_dir, args.revision)
        with manifest.open("rb") as source:
            original = source.read(MAX_MANIFEST_BYTES + 1)
        if original == expected:
            return
        if args.check:
            parser.error("content/catalog.json needs a refresh")
        with tempfile.NamedTemporaryFile(dir=content_dir, delete=False) as temporary:
            staged = Path(temporary.name)
            try:
                temporary.write(expected)
                temporary.close()
                staged.chmod(stat.S_IMODE(manifest.stat().st_mode))
                staged.replace(manifest)
            finally:
                staged.unlink(missing_ok=True)
    except (OSError, ValueError, TypeError, KeyError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
