"""Promote a dedicated Origins package expressly announced on main; publish clients after GitHub Latest."""

import fcntl
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path

from release_pull_probe import ready
from release_pull_source import (
    REPO,
    SHA,
    VERSION,
    api,
    checked,
    first_parent_release,
    stage,
    tag_commit,
    version_at,
)

BASE = Path("/opt/tbg-origins")
SITE = Path("/srv/tbg/landing")
DOWNLOADS = Path("/srv/tbg/downloads/current.json")
STATE = Path("/var/lib/tbg-origins-release-pull")
PROMOTION_LOCK = Path("/run/lock/tbg-origins-promote.lock")
DRAIN_QUEUE = Path("/var/lib/tbg-origins-rollout/deferred")


class Deferred(Exception):
    """A competing operation or existing player will be rechecked on a later timer tick."""


@contextmanager
def lock(path):
    with path.open("a") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise Deferred("Another promotion is in progress") from exc
        yield


def atomic(path, data, mode=0o644):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        tmp = Path(stream.name)
        try:
            stream.write(data)
            stream.flush()
            os.fchmod(stream.fileno(), mode)
            os.fsync(stream.fileno())
            os.replace(tmp, path)
        finally:
            tmp.unlink(missing_ok=True)
    parent = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(parent)
    finally:
        os.close(parent)


def point(path, relative_target):
    with tempfile.TemporaryDirectory(dir=path.parent) as scratch:
        link = Path(scratch) / "next"
        link.symlink_to(relative_target)
        os.replace(link, path)


def load(path):
    return json.loads(path.read_text()) if path.is_file() else {}


def active_site():
    active = (SITE / "current").resolve(strict=True)
    checked(
        active.parent == (SITE / "releases").resolve(strict=True),
        "Unexpected active landing location",
    )
    return active


def validate_downloads(release, candidate, version, tag):
    manifest = load(candidate / "site/downloads.json")
    checked(
        manifest.get("schema") == 1 and manifest.get("tag") == tag,
        "Download manifest release mismatch",
    )
    assets = {a["name"]: a for a in release["assets"]}
    for platform, extension in [("linux", "tar.gz"), ("windows", "zip")]:
        item = manifest[platform]
        name = f"tbg-origins-{version}-{platform}-x86_64.{extension}"
        checked(
            item["state"] == "available"
            and item["version"] == version
            and item["tag"] == tag,
            f"Unavailable {platform} package",
        )
        entries = {a["name"]: a for a in item["assets"]}
        for expected in (name, name + ".sha256"):
            remote, entry = assets[expected], entries[expected]
            url = f"https://github.com/{REPO}/releases/download/{tag}/{expected}"
            checked(
                remote["state"] == "uploaded"
                and entry["bytes"] == remote["size"] > 0
                and entry["url"] == remote["browser_download_url"] == url,
                f"Invalid {platform} artifact",
            )
        checked(
            remote_digest(assets[name]) == entries[name]["sha256"],
            f"Incorrect {platform} checksum",
        )


def remote_digest(asset):
    value = asset.get("digest") or ""
    checked(
        re.fullmatch(r"sha256:[0-9a-f]{64}", value), "Missing GitHub artifact digest"
    )
    return value[7:]


def publish_site(candidate, receipt):
    target = SITE / "releases" / candidate.name
    if not target.is_dir():
        with tempfile.TemporaryDirectory(prefix=".site-", dir=target.parent) as tmp:
            prepared = Path(tmp) / "site"
            shutil.copytree(candidate / "site", prepared)
            atomic(prepared / "origins-rollout.json", receipt)
            prepared.rename(target)
    checked(
        (target / "origins-rollout.json").read_bytes() == receipt
        and (target / "downloads.json").read_bytes()
        == (candidate / "site/downloads.json").read_bytes(),
        "Conflicting versioned landing",
    )
    # Both Caddy roots now follow one generation pointer. Preparing the downloads
    # symlink first still points at the previous landing until the final rename.
    if (
        not DOWNLOADS.is_symlink()
        or os.readlink(DOWNLOADS) != "../landing/current/downloads.json"
    ):
        point(DOWNLOADS, "../landing/current/downloads.json")
    if active_site() != target:
        point(SITE / "current", f"releases/{target.name}")


def semver(value):
    parts = [int(x) for x in value.split(".")]
    return tuple(parts + [0] * (5 - len(parts)))


def run():
    version = version_at("main")
    if version is None:
        return
    tag = "origins-v" + version
    live = (BASE / "current").resolve(strict=True)
    found = re.fullmatch(
        r"origins-v([0-9]+\.[0-9]+\.[0-9]+(?:\.[0-9]+){0,2})(?:-[\w.-]+)?",
        live.name,
    )
    checked(
        found and live.parent == (BASE / "releases").resolve(strict=True),
        "Unknown installed release identity",
    )
    published = load(DOWNLOADS).get("tag", "")
    previous = load(STATE / "accepted.json")
    floor = [found[1]] + [
        t.removeprefix("origins-v")
        for t in (published, previous.get("tag", ""))
        if t.startswith("origins-v")
    ]
    checked(
        all(VERSION.fullmatch(v) for v in floor), "Malformed installed release version"
    )
    if any(semver(v) > semver(version) for v in floor):
        print("Older announcement ignored")
        return
    complete = (
        previous.get("tag") == tag
        and previous.get("published")
        and live.name == previous.get("directory")
    )
    if (
        complete
        and published == tag
        and load(active_site() / "origins-rollout.json").get("commit")
        == previous["commit"]
    ):
        return
    if DRAIN_QUEUE.is_file():
        queued = DRAIN_QUEUE.read_text().splitlines()
        if (
            len(queued) == 2
            and queued[0] == str(live)
            and Path(queued[1]).name.startswith(tag + "-")
        ):
            raise Deferred(
                "The local rollout controller is waiting for existing players"
            )
    release = api(f"/releases/tags/{tag}", optional=True)
    if not release or release["draft"]:
        return
    checked(release["tag_name"] == tag, "GitHub release tag mismatch")
    if (
        release["prerelease"]
        and previous.get("tag") == tag
        and previous.get("directory") == live.name
        and load(active_site() / "origins-rollout.json").get("commit")
        == previous.get("commit")
    ):
        return
    main = api("/git/ref/heads/main")["object"]["sha"]
    commit = tag_commit(tag)
    if commit is None:
        return
    checked(SHA.fullmatch(main) and SHA.fullmatch(commit), "Invalid tag/main SHA")
    first_parent_release(main, commit, version)
    if tag == previous.get("tag"):
        checked(commit == previous.get("commit"), "Refusing a retagged release")
    if found[1] == version:
        checked(
            (live / "RELEASE-COMMIT").is_file()
            and (live / "RELEASE-COMMIT").read_text().strip() == commit,
            "An existing installation already owns this version",
        )
    name = f"tbg-origins-{version}-dedicated-linux.tar.gz"
    records = [asset for asset in release["assets"] if asset["name"] == name]
    if not records:
        return
    checked(len(records) == 1, "Duplicate dedicated package")
    candidate = stage(BASE / "releases", records[0], commit, tag)
    validate_downloads(release, candidate, version, tag)
    checked(
        version_at("main") == version and tag_commit(tag) == commit,
        "Announcement changed during staging",
    )
    if live != candidate:
        code = subprocess.run(
            ["/bin/bash", str(candidate / "ops/install-release.sh"), str(candidate)],
            env={**os.environ, "TBG_EXPECT_CURRENT_RELEASE": str(live)},
            check=False,
        ).returncode
        if code == 75:
            raise Deferred(
                "Promotion deferred; existing traffic stays on its current authority"
            )
        checked(code == 0, f"Dedicated installer exited {code}")
    document = {"schema": 1, "status": "ready", "tag": tag, "commit": commit}
    receipt = (json.dumps(document, sort_keys=True) + "\n").encode()
    with lock(PROMOTION_LOCK), lock(SITE / ".publish.lock"):
        current = BASE / "current"
        checked(
            current.resolve(strict=True) == candidate, "Another authority is current"
        )
        active_receipt = active_site() / "origins-rollout.json"
        if load(active_receipt) != document or not release["prerelease"]:
            ready(current, candidate)
        if load(active_receipt) != document:
            atomic(active_receipt, receipt)
        stable = False
        if not release["prerelease"]:
            latest = api("/releases/latest", optional=True)
            stable = latest is not None and latest["tag_name"] == tag
        if stable:
            publish_site(candidate, receipt)
        status = dict(document, published=stable, directory=candidate.name)
        atomic(STATE / "accepted.json", (json.dumps(status) + "\n").encode(), 0o600)
    print(
        f"{tag} {commit} ready; {'clients published' if stable else 'waiting for GitHub Latest'}"
    )


def main():
    try:
        with lock(STATE / "watch.lock"):
            run()
    except Deferred as error:
        print(error, file=sys.stderr)
        return 75
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        subprocess.SubprocessError,
    ) as error:
        print(f"Release verification failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
