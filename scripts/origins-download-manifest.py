#!/usr/bin/env python3
"""Build the landing download manifest from the two official desktop archives and their checksums."""
import argparse
import hashlib
import json
import re
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "web/landing/downloads.json"


def archive_entry(directory, name, kind, base_url):
    archive = directory / name
    sidecar = directory / (name + ".sha256")
    with archive.open("rb") as data:
        digest = hashlib.file_digest(data, "sha256").hexdigest()
    line = sidecar.read_text(encoding="ascii").splitlines()
    if line != [f"{digest}  {name}"]:
        raise ValueError(f"{sidecar.name} does not match {archive.name}")
    size = archive.stat().st_size
    if not size:
        raise ValueError(f"empty archive: {name}")
    return [
        {"kind": kind, "name": name, "bytes": size, "sha256": digest, "url": f"{base_url}/{name}"},
        {"kind": "sha256", "name": sidecar.name, "bytes": sidecar.stat().st_size, "url": f"{base_url}/{sidecar.name}"},
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("release_assets", type=Path)
    parser.add_argument("--output", type=Path, default=MANIFEST)
    args = parser.parse_args()
    match = re.fullmatch(r"origins-v(\d+\.\d+\.\d+(?:\.\d+){0,2})", args.tag)
    if not match:
        parser.error("expected an origins-vMAJOR.MINOR.PATCH tag")
    manifest = json.loads(MANIFEST.read_text())
    repo = manifest["releaseUrl"].split("/releases/tag/")[0]
    codec = (ROOT / "crates/tbg-world-protocol/src/codec.rs").read_text()
    major, minor = (int(re.search(rf"VERSION_{part}: u8 = (\d+);", codec)[1])
                    for part in ("MAJOR", "MINOR"))
    manifest["server"] = {"contract": f"origins-v{major}.{minor}", "protocol": minor}
    manifest["tag"] = args.tag
    manifest["releaseUrl"] = f"{repo}/releases/tag/{args.tag}"
    version = match[1]
    base = f"{repo}/releases/download/{args.tag}"
    for os_name, kind, suffix in (("linux", "tarball", "tar.gz"), ("windows", "zip", "zip")):
        name = f"tbg-origins-{version}-{os_name}-x86_64.{suffix}"
        files = archive_entry(args.release_assets, name, kind, base)
        manifest[os_name].update(tag=args.tag, version=version, protocol=minor, assets=files)
    staged = None
    try:
        with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=args.output.parent, delete=False) as out:
            staged = Path(out.name)
            json.dump(manifest, out, ensure_ascii=False, indent=2)
            out.write("\n")
        staged.chmod(0o644)
        staged.replace(args.output)
    finally:
        if staged is not None:
            staged.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
