"""Exercise the local review, media and approved-export boundaries."""

from hashlib import sha256
from http.client import HTTPConnection
from io import BytesIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
import unittest
from zipfile import ZipFile

import numpy as np
from scipy.io import wavfile

from procedural.lab import make_server
from procedural.lab_ui import library


class AudioLabTest(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.workspace = Path(temporary.name)
        buffer = BytesIO()
        t = np.arange(4800) / 48000
        wavfile.write(buffer, 48000, (.4 * np.sin(2 * np.pi * 440 * t)).astype(np.float32))
        files = {}
        for kind, raw in {"ogg": b"opaque candidate Ogg test bytes", "wav": buffer.getvalue()}.items():
            relative = Path("candidates", "pilot-call", f"candidate.{kind}")
            path = self.workspace / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(raw)
            files[kind] = {"path": relative.as_posix(), "bytes": len(raw), "sha256": sha256(raw).hexdigest()}
        self.record = {
            "id": "pilot-call",
            "kind": "species",
            "target": "austroraptor",
            "category": "creature",
            "behavior": "call",
            "method": "source_filter",
            "methods": ["source_filter", "hybrid"],
            "seed": 42,
            "duration_seconds": .1,
            "sample_rate": 48000,
            "channels": 1,
            "loop": False,
            "source": "procedural_synthesis",
            "external_samples": [],
            "ai_models": [],
            "files": files,
        }
        self.review = {
            "id": "pilot-call", "status": "approved", "favorite": True,
            "notes": "Preserve the dry breath", "ratings": {"Naturalness": 4},
        }

    def test_approved_export_requires_current_artifact_hashes(self):
        with self.assertRaisesRegex(ValueError, "Approve a candidate"):
            library.approved_archive(self.workspace, [self.record])
        library.save_review(self.workspace, self.record, self.review)
        with ZipFile(BytesIO(library.approved_archive(self.workspace, [self.record]))) as archive:
            row, = json.loads(archive.read("manifest.json"))["assets"]
            self.assertEqual(row["review"]["ratings"], {"Naturalness": 4})
            self.assertEqual(sha256(archive.read(row["files"]["wav"]["path"])).hexdigest(),
                             self.record["files"]["wav"]["sha256"])
        self.assertTrue((self.workspace / "approved.zip").is_file())
        changed = self.record | {"files": self.record["files"] | {
            "wav": self.record["files"]["wav"] | {"sha256": "0" * 64},
        }}
        self.assertEqual(library.review_for(changed, library.load_reviews(self.workspace))["status"], "pending")
        opaque = self.record | {"external_samples": ["sample.ogg"]}
        with self.assertRaisesRegex(ValueError, "procedural-only provenance"):
            library.save_review(self.workspace, opaque, self.review)
        ogg = self.record["files"]["ogg"]
        (self.workspace / ogg["path"]).write_bytes(b"X" * ogg["bytes"])
        with self.assertRaisesRegex(ValueError, "differs from its SHA-256"):
            library.approved_archive(self.workspace, [self.record])

    def test_local_http_media_and_review(self):
        renders = []

        def render(record, seed, method):
            renders.append((seed, method))
            return record | {"id": "new-candidate"}

        server = make_server(self.workspace, self.workspace, lambda: [self.record], render)
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        self.addCleanup(server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(server.shutdown)
        origin = f"http://127.0.0.1:{server.server_port}"

        def request(path, method="GET", body=None, headers=None):
            connection = HTTPConnection("127.0.0.1", server.server_port, timeout=5)
            try:
                connection.request(method, path, body, headers or {})
                response = connection.getresponse()
                return response.status, response.read()
            finally:
                connection.close()

        self.assertEqual(request("/api/catalog", headers={"Host": "example.invalid"})[0], 403)
        payload = json.dumps(self.review)
        headers = {"Content-Type": "application/json"}
        self.assertEqual(request("/api/review", "POST", payload, headers)[0], 403)
        headers["Origin"] = origin
        status, raw = request("/api/analysis?id=pilot-call")
        plots = json.loads(raw)
        self.assertEqual(status, 200)
        self.assertEqual(plots["duration"], .1)
        self.assertEqual(len(plots["spectrogram"]), len(plots["spectrum"]))
        status, audio = request("/api/audio?id=pilot-call", headers={"Range": "bytes=0-5"})
        self.assertEqual((status, audio), (206, b"opaque"))
        self.assertEqual(request("/api/review", "POST", payload, headers)[0], 200)
        status, raw = request("/api/variant", "POST", json.dumps({
            "id": "pilot-call", "seed": 7, "method": "hybrid",
        }), headers)
        self.assertEqual((status, json.loads(raw)["id"]), (200, "new-candidate"))
        self.assertEqual(renders, [(7, "hybrid")])
        status, raw = request("/api/export", "POST", "{}", headers)
        self.assertEqual(status, 200)
        with ZipFile(BytesIO(raw)) as export:
            self.assertIn("manifest.json", export.namelist())


if __name__ == "__main__":
    unittest.main()
