"""Remove unchanged files recorded by a previous Linux package, leaving personal files in place."""

import errno
import hashlib
import re
import sys
from pathlib import Path


def file_digest(path):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def package_files(root, version):
    manifest = root / "SHA256SUMS"
    marker = root / "VERSION"
    if manifest.is_symlink() or marker.is_symlink():
        return {}
    if not manifest.is_file() or not marker.is_file():
        return {}
    files = {}
    for line in manifest.read_text(encoding="utf-8").splitlines():
        match = re.fullmatch(r"([a-f0-9]{64})  \./(.+)", line)
        if not match:
            return {}
        name = match[2]
        if any(part in ("", ".", "..") for part in name.split("/")) or name in files:
            return {}
        files[name] = match[1]
    if (
        files.get("VERSION") != file_digest(marker)
        or "bin/tbg-world-client" not in files
    ):
        return {}
    expected = re.fullmatch(
        r"version ([0-9a-f]+)\nsource ([0-9a-f]{40}|[0-9a-f]{64})\n?",
        marker.read_text(encoding="ascii"),
    )
    if not expected or version != expected[1] or not expected[2].startswith(version):
        return {}
    return files


def remove_empty(path):
    try:
        path.rmdir()
    except OSError as error:
        if error.errno not in (errno.ENOENT, errno.ENOTEMPTY, errno.EEXIST):
            raise


def retire(directory, version):
    if directory.is_symlink():
        return
    root = directory.resolve()
    files = package_files(root, version)
    if not files:
        return
    parents = set()
    for name, digest in files.items():
        path = root / name
        # A user may replace an asset directory with a link to personal files.
        if path.resolve() != path or not path.is_file() or file_digest(path) != digest:
            continue
        path.unlink()
        for parent in path.parents:
            if parent == root:
                break
            parents.add(parent)
    (root / "SHA256SUMS").unlink()
    for parent in sorted(parents, key=lambda p: len(p.parts), reverse=True):
        remove_empty(parent)
    remove_empty(root)


if __name__ == "__main__":
    try:
        retire(Path(sys.argv[1]), sys.argv[2])
    except (OSError, RuntimeError, ValueError) as error:
        print(f"Previous Origins files retained: {error}", file=sys.stderr)
