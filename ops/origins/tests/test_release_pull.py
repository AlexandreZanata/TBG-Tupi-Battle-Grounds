"""Exercise announcement authority, bounded staging, active-player deferral and two-phase publication."""

import base64
import hashlib
import io
import json
import socket
import sys
import tarfile
import tempfile
import unittest
from contextlib import ExitStack
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import release_pull as pull
import release_pull_probe as probe
import release_pull_source as source

COMMIT = "a" * 40
TAG = "origins-v0.6.0"


def make_archive(content, extra=()):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:gz") as tar:
        for name, payload in content.items():
            info = tarfile.TarInfo(name)
            info.size = len(payload)
            info.mode = 0o755 if name.startswith("tbg-world-") else 0o644
            tar.addfile(info, io.BytesIO(payload))
        for entry in extra:
            tar.addfile(entry)
    return data.getvalue()


def package():
    manifest = {"schema": 1, "tag": TAG}
    assets = []
    for platform, suffix in [("linux", "tar.gz"), ("windows", "zip")]:
        entries = []
        for name in [
            f"tbg-origins-0.6.0-{platform}-x86_64.{suffix}",
            f"tbg-origins-0.6.0-{platform}-x86_64.{suffix}.sha256",
        ]:
            url = f"https://github.com/{source.REPO}/releases/download/{TAG}/{name}"
            assets.append(
                {
                    "name": name,
                    "state": "uploaded",
                    "size": 10,
                    "digest": "sha256:" + "1" * 64,
                    "browser_download_url": url,
                }
            )
            entries.append({"name": name, "bytes": 10, "url": url, "sha256": "1" * 64})
        manifest[platform] = {
            "tag": TAG,
            "state": "available",
            "version": "0.6.0",
            "assets": entries,
        }
    files = {
        "tbg-world-server": b"unused server",
        "tbg-world-edge": b"unused edge",
        "release-contract.json": b'{"wire":"1.11"}',
        "RELEASE-COMMIT": (COMMIT + "\n").encode(),
        "content/catalog.json": b"catalog",
        "ops/install-release.sh": b"stub",
        "site/downloads.json": json.dumps(manifest).encode(),
        "site/index.html": b"new landing",
    }
    files["SHA256SUMS"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  ./{name}\n"
        for name, data in files.items()
    ).encode()
    archive = make_archive(files)
    assets.append(
        {
            "name": "tbg-origins-0.6.0-dedicated-linux.tar.gz",
            "id": 42,
            "size": len(archive),
            "state": "uploaded",
            "digest": "sha256:" + hashlib.sha256(archive).hexdigest(),
        }
    )
    return {
        "tag_name": TAG,
        "draft": False,
        "prerelease": True,
        "assets": assets,
    }, archive


class ProbePeer:
    def __init__(self, code):
        self.code = code
        self.response = io.BytesIO()
        self.received = []

    def __enter__(self):
        return self

    def __exit__(self, *_):
        return False

    def makefile(self, *_):
        return self.response

    def sendall(self, frame):
        cursor = self.response.tell()
        if frame.startswith(b"GET "):
            headers = dict(
                item.split(b": ", 1) for item in frame.split(b"\r\n") if b": " in item
            )
            key = base64.b64encode(
                hashlib.sha1(
                    headers[b"Sec-WebSocket-Key"]
                    + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
                ).digest()
            )
            self.response.write(
                b"HTTP/1.1 101 Switching Protocols\r\nSec-WebSocket-Accept: "
                + key
                + b"\r\n\r\n"
            )
        else:
            payload = bytes(
                value ^ frame[2 + i % 4] for i, value in enumerate(frame[6:])
            )
            self.received.append((frame[0], frame[1], payload))
            self.response.write(b"\x82\x09TBGO\x01\x0b\x86\x00" + bytes([self.code]))
        self.response.seek(cursor)


class ReleaseTests(unittest.TestCase):
    def test_absent_announcement_is_inert_and_lock_excludes_second_watcher(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(pull, "STATE", Path(tmp)),
            patch.object(pull, "version_at", return_value=None),
            patch.object(pull, "api") as github,
        ):
            self.assertEqual(pull.main(), 0)
            with pull.lock(Path(tmp) / "watch.lock"):
                self.assertEqual(pull.main(), 75)
            github.assert_not_called()

    def test_tag_must_be_main_integration_commit_and_change_version(self):
        head, merge, pr = "1" * 40, "2" * 40, "3" * 40
        comparison = {
            "status": "ahead",
            "total_commits": 1,
            "commits": [{"sha": head, "parents": [{"sha": merge}, {"sha": pr}]}],
        }
        with (
            patch.object(source, "api", side_effect=[comparison]),
            self.assertRaisesRegex(ValueError, "integration commit"),
        ):
            source.first_parent_release(head, pr, "0.6.0")
        with (
            patch.object(
                source, "api", return_value={"sha": head, "parents": [{"sha": merge}]}
            ),
            patch.object(source, "version_at", return_value="0.6.0"),
            self.assertRaisesRegex(ValueError, "did not introduce"),
        ):
            source.first_parent_release(head, head, "0.6.0")

    def test_archive_integrity_links_and_traversal(self):
        release, archive = package()
        asset = release["assets"][-1]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with (
                patch.object(source, "open_api", return_value=io.BytesIO(archive)),
                self.assertRaisesRegex(ValueError, "digest"),
            ):
                source.stage(
                    root, dict(asset, digest="sha256:" + "0" * 64), COMMIT, TAG
                )
            self.assertEqual(list(root.iterdir()), [])
            for entry in [tarfile.TarInfo("../escape"), tarfile.TarInfo("ops/linked")]:
                if entry.name.endswith("linked"):
                    entry.type, entry.linkname = tarfile.SYMTYPE, "/etc/passwd"
                packet = root / "input.tar.gz"
                packet.write_bytes(make_archive({}, [entry]))
                with self.assertRaises(ValueError):
                    source.unpack(packet, root)
            self.assertFalse((root / "ops/linked").exists())

    def test_defer_then_health_then_prerelease_receipt_then_stable_downloads(self):
        with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
            root = Path(tmp)
            base, site, state = root / "opt", root / "landing", root / "state"
            old = base / "releases" / "origins-v0.5.0-old"
            old_site = site / "releases" / "site-old"
            downloads = root / "downloads/current.json"
            for directory in (old, old_site, downloads.parent, state):
                directory.mkdir(parents=True)
            (base / "current").symlink_to(old)
            (site / "current").symlink_to("releases/site-old")
            prior = b'{"tag":"origins-v0.5.0"}'
            (old_site / "downloads.json").write_bytes(prior)
            (old_site / "index.html").write_bytes(b"old")
            downloads.write_bytes(prior)
            for key, value in {
                "BASE": base,
                "SITE": site,
                "DOWNLOADS": downloads,
                "STATE": state,
                "PROMOTION_LOCK": root / "promote",
                "DRAIN_QUEUE": root / "defer",
            }.items():
                stack.enter_context(patch.object(pull, key, value))
            release, archive = package()

            def api(path, optional=False):
                if path == "/git/ref/heads/main":
                    return {"object": {"sha": COMMIT}}
                if path in ("/releases/tags/" + TAG, "/releases/latest"):
                    return release
                self.fail(path)

            stack.enter_context(patch.object(pull, "version_at", return_value="0.6.0"))
            stack.enter_context(patch.object(pull, "api", side_effect=api))
            stack.enter_context(patch.object(pull, "tag_commit", return_value=COMMIT))
            stack.enter_context(patch.object(pull, "first_parent_release"))
            fetch = stack.enter_context(
                patch.object(
                    source, "open_api", side_effect=lambda *_: io.BytesIO(archive)
                )
            )
            installer = stack.enter_context(
                patch.object(
                    pull.subprocess, "run", return_value=SimpleNamespace(returncode=75)
                )
            )
            health = stack.enter_context(patch.object(pull, "ready"))
            self.assertEqual(pull.main(), 75)
            self.assertEqual((base / "current").resolve(), old)
            self.assertFalse((old_site / "origins-rollout.json").exists())

            def promote(argv, env, check):
                self.assertEqual(env["TBG_EXPECT_CURRENT_RELEASE"], str(old))
                candidate = Path(argv[-1])
                self.assertEqual(Path(argv[1]), candidate / "ops/install-release.sh")
                pull.point(base / "current", str(candidate))
                return SimpleNamespace(returncode=0)

            installer.side_effect = promote
            health.side_effect = ValueError("unready edge")
            self.assertEqual(pull.main(), 1)
            self.assertFalse((old_site / "origins-rollout.json").exists())
            health.side_effect = None
            self.assertEqual(pull.main(), 0)
            receipt = pull.load(old_site / "origins-rollout.json")
            self.assertEqual(
                receipt, {"tag": TAG, "commit": COMMIT, "schema": 1, "status": "ready"}
            )
            self.assertEqual(downloads.read_bytes(), prior)
            self.assertEqual((site / "current/index.html").read_bytes(), b"old")
            self.assertEqual(pull.main(), 0)
            release["prerelease"] = False
            self.assertEqual(pull.main(), 0)
            self.assertEqual((site / "current/index.html").read_bytes(), b"new landing")
            self.assertTrue(downloads.is_symlink())
            self.assertEqual(pull.load(downloads)["tag"], TAG)
            self.assertEqual(pull.load(site / "current/origins-rollout.json"), receipt)
            self.assertEqual(pull.main(), 0)
            self.assertEqual(installer.call_count, 2)
            self.assertEqual(fetch.call_count, 1)
            with patch.object(pull, "version_at", return_value="0.5.1"):
                self.assertEqual(pull.main(), 0)
            self.assertEqual(installer.call_count, 2)
            self.assertEqual(pull.load(downloads)["tag"], TAG)

    def test_hello_probe_distinguishes_authentication_from_catalog_or_wire_rejection(
        self,
    ):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "content").mkdir()
            (root / "content/catalog.json").write_bytes(b"catalog")
            (root / "release-contract.json").write_text('{"wire":"1.11"}')
            for code in [4, 3]:
                peer = ProbePeer(code)

                with patch.object(socket, "create_connection", return_value=peer):
                    if code == 4:
                        probe.denied_hello(root)
                    else:
                        with self.assertRaisesRegex(ValueError, "AdmissionDenied"):
                            probe.denied_hello(root)
                self.assertEqual(
                    peer.received,
                    [
                        (
                            0x82,
                            0x80 + 72,
                            b"TBGO\x01\x0b\x01\x00"
                            + hashlib.sha256(b"catalog").digest()
                            + bytes(32),
                        )
                    ],
                )


    def test_semver_supports_three_to_five_part_hotfix_versions(self):
        for ver in ("0.9.3", "0.9.3.1", "0.9.3.1.01", "0.9.3.2"):
            self.assertIsNotNone(source.VERSION.fullmatch(ver), ver)
        self.assertLess(pull.semver("0.9.3.1"), pull.semver("0.9.3.1.01"))
        self.assertLess(pull.semver("0.9.3.1.01"), pull.semver("0.9.3.2"))


if __name__ == "__main__":
    unittest.main()
