"""Resolve the public release announcement and verify all bytes of a dedicated package."""

import base64
import hashlib
import json
import os
import re
import shutil
import tarfile
import tempfile
from pathlib import Path, PurePosixPath
from urllib.error import HTTPError
from urllib.request import Request, urlopen

REPO = "AlexandreZanata/TBG-Tupi-Battle-Grounds"
API = f"https://api.github.com/repos/{REPO}"
VERSION = re.compile(
    r"(?:0|[1-9][0-9]{0,5})(?:\.(?:0|[1-9][0-9]{0,5})){2}(?:\.[0-9]{1,6}){0,2}"
)
SHA = re.compile(r"[0-9a-f]{40}")
HASH = re.compile(r"[0-9a-f]{64}")
MAX_ARCHIVE = 512 * 1024 * 1024
ROOT_FILES = {
    "tbg-world-server",
    "tbg-world-edge",
    "release-contract.json",
    "RELEASE-COMMIT",
    "SHA256SUMS",
}
TREES = {"content", "ops", "site"}


def checked(condition, message):
    if not condition:
        raise ValueError(message)


def open_api(path, media="application/vnd.github+json"):
    return urlopen(
        Request(
            API + path,
            headers={
                "Accept": media,
                "User-Agent": "TBG-Origins-Release-Pull",
                "X-GitHub-Api-Version": "2022-11-28",
            },
        ),
        timeout=30,
    )


def api(path, optional=False):
    try:
        with open_api(path) as reply:
            data = reply.read(8 * 1024 * 1024 + 1)
        checked(len(data) <= 8 * 1024 * 1024, "Oversized GitHub response")
        return json.loads(data)
    except HTTPError as exc:
        if optional and exc.code == 404:
            return None
        raise


def version_at(ref):
    file = api(f"/contents/packaging/release-version?ref={ref}", optional=True)
    if file is None:
        return None
    checked(
        file["type"] == "file" and file["size"] <= 32, "Invalid version announcement"
    )
    version = base64.b64decode(file["content"]).decode("ascii").strip()
    checked(VERSION.fullmatch(version), "Invalid release version")
    return version


def tag_commit(tag):
    ref = api(f"/git/ref/tags/{tag}", optional=True)
    if ref is None:
        return None
    obj = ref["object"]
    for _ in range(4):
        checked(SHA.fullmatch(obj["sha"]), "Malformed Git object")
        if obj["type"] == "commit":
            return obj["sha"]
        checked(obj["type"] == "tag", "Release tag does not name a commit")
        obj = api(f"/git/tags/{obj['sha']}")["object"]
    raise ValueError("Too many annotated tag indirections")


def first_parent_release(main, commit, version):
    if main != commit:
        # The first-parent check excludes a tag on the PR head, even if its
        # changes were merged. A squash or merge commit on main is eligible.
        path = f"/compare/{commit}...{main}?per_page=100"
        comparison = api(path)
        checked(comparison["status"] == "ahead", "Tag is outside main history")
        total = comparison["total_commits"]
        checked(0 < total <= 1000, "Announcement is too far behind main")
        steps = list(comparison["commits"])
        for page in range(2, (total + 99) // 100 + 1):
            steps.extend(api(f"{path}&page={page}")["commits"])
        parents = {
            item["sha"]: item["parents"][0]["sha"] for item in steps if item["parents"]
        }
        tip = main
        while tip != commit:
            checked(tip in parents, "Tag must be the integration commit on main")
            tip = parents.pop(tip)
    item = api(f"/git/commits/{commit}")
    checked(
        item["sha"] == commit and version_at(commit) == version, "Tag version mismatch"
    )
    checked(
        not item["parents"] or version_at(item["parents"][0]["sha"]) != version,
        "Tag did not introduce this version on main",
    )


def path_name(raw):
    checked(
        raw
        and not raw.startswith("/")
        and "\\" not in raw
        and all(32 <= ord(char) < 127 for char in raw),
        "Invalid archive path",
    )
    path = PurePosixPath(raw)
    checked(".." not in path.parts, "Archive traversal")
    if path.parts:
        checked(
            (len(path.parts) == 1 and path.name in ROOT_FILES)
            or path.parts[0] in TREES,
            "Unexpected package root",
        )
    return path


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verify_tree(root, commit):
    files = {
        path.relative_to(root).as_posix(): path
        for path in root.rglob("*")
        if path.is_file()
    }
    checked(not any(p.is_symlink() for p in root.rglob("*")), "Linked package entry")
    checked(
        ROOT_FILES <= files.keys()
        and {
            "ops/install-release.sh",
            "content/catalog.json",
            "site/index.html",
            "site/downloads.json",
        }
        <= files.keys(),
        "Incomplete dedicated package",
    )
    checked(
        (root / "RELEASE-COMMIT").read_text().strip() == commit,
        "Embedded release SHA mismatch",
    )
    manifest = {}
    for line in (root / "SHA256SUMS").read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64}) [ *](.+)", line)
        checked(match, "Malformed checksum entry")
        name = path_name(match[2]).as_posix()
        checked(name not in manifest, "Duplicate checksum path")
        manifest[name] = match[1]
    checked(
        manifest.keys() == files.keys() - {"SHA256SUMS"},
        "Incomplete package checksum coverage",
    )
    checked(
        all(digest(files[name]) == sha for name, sha in manifest.items()),
        "Package checksum mismatch",
    )
    checked(
        all(
            os.access(root / name, os.X_OK)
            for name in ("tbg-world-server", "tbg-world-edge")
        ),
        "Dedicated binaries lack executable permissions",
    )


def unpack(archive, root):
    seen, total = set(), 0
    with tarfile.open(archive, "r|gz") as source:
        for entry in source:
            name = path_name(entry.name)
            checked(
                entry.isdir() or entry.type in (tarfile.REGTYPE, tarfile.AREGTYPE),
                "Unsupported tar entry type",
            )
            if not name.parts:
                checked(entry.isdir(), "Invalid root entry")
                continue
            checked(
                name not in seen and len(seen) < 16384,
                "Duplicate or excessive package entries",
            )
            seen.add(name)
            total += entry.size
            checked(
                entry.size >= 0 and total <= 2 * 1024**3,
                "Unpacked resource limit exceeded",
            )
            dest = root / name
            for directory in reversed(
                [d for d in dest.parents if d.is_relative_to(root) and d != root]
            ):
                directory.mkdir(exist_ok=True)
                directory.chmod(0o755)
            if entry.isdir():
                dest.mkdir(exist_ok=True)
                dest.chmod(0o755)
                continue
            with source.extractfile(entry) as incoming, dest.open("xb") as output:
                shutil.copyfileobj(incoming, output, 128 * 1024)
            dest.chmod(0o755 if entry.mode & 0o111 else 0o644)


def stage(root, asset, commit, tag):
    checked(
        asset.get("state") == "uploaded"
        and re.fullmatch(r"sha256:[0-9a-f]{64}", asset.get("digest") or "")
        and 0 < asset["size"] <= MAX_ARCHIVE
        and type(asset["id"]) is int,
        "Unverifiable GitHub asset",
    )
    target = root / f"{tag}-{commit[:12]}"
    # Keep the authenticated manifest stamp separate from the package checksums.
    stamp = root / f".pull-{commit}.sha256"
    if (
        target.is_dir()
        and stamp.is_file()
        and stamp.read_text().split()
        == [asset["digest"], digest(target / "SHA256SUMS")]
    ):
        verify_tree(target, commit)
        return target
    with tempfile.TemporaryDirectory(prefix=".pull-", dir=root) as tmp:
        scratch = Path(tmp)
        archive = scratch / "bundle.gz"
        count = 0
        hasher = hashlib.sha256()
        with (
            open_api(
                f"/releases/assets/{asset['id']}", "application/octet-stream"
            ) as response,
            archive.open("xb") as out,
        ):
            for chunk in iter(lambda: response.read(128 * 1024), b""):
                count += len(chunk)
                checked(count <= asset["size"], "Oversized GitHub asset")
                hasher.update(chunk)
                out.write(chunk)
        checked(
            count == asset["size"]
            and f"sha256:{hasher.hexdigest()}" == asset["digest"],
            "GitHub asset digest or length mismatch",
        )
        candidate = scratch / "release"
        candidate.mkdir()
        unpack(archive, candidate)
        verify_tree(candidate, commit)
        checksum = digest(candidate / "SHA256SUMS")
        if target.exists():
            verify_tree(target, commit)
            checked(
                digest(target / "SHA256SUMS") == checksum, "Conflicting local release"
            )
        else:
            candidate.chmod(0o755)
            candidate.rename(target)
        stamp_tmp = scratch / "stamp"
        stamp_tmp.write_text(f"{asset['digest']} {checksum}\n")
        os.replace(stamp_tmp, stamp)
    return target
