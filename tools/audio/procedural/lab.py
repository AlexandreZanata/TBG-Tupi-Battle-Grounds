"""Serve the Origins Audio Lab for a local synthesis workspace."""

from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import re
from threading import Lock
from urllib.parse import parse_qs, urlsplit

from .lab_ui import analysis, library


UI = Path(__file__).with_name("lab_ui")
STATIC = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/lab.css": ("lab.css", "text/css; charset=utf-8"),
    "/lab.js": ("lab.js", "text/javascript; charset=utf-8"),
    "/plots.js": ("plots.js", "text/javascript; charset=utf-8"),
}
MAX_FORM_BYTES = 24 * 1024
MAX_SEED = 2**32 - 1
SINGLE_RANGE = re.compile(r"bytes=(\d*)-(\d*)")
CANDIDATE_FIELDS = (
    "id", "kind", "target", "category", "behavior", "method", "methods",
    "seed", "duration_seconds", "sample_rate", "channels", "loop", "metrics",
)


class Lab:
    """Keep synthesis, review and export operations on a single local workspace."""

    def __init__(self, workspace, assets, records, render):
        self.workspace = Path(workspace).resolve()
        self.assets = Path(assets).resolve()
        self.records = records
        self.render = render
        self.lock = Lock()

    def candidate(self, identifier):
        if not isinstance(identifier, str) or not 1 <= len(identifier) <= 220:
            raise ValueError("A candidate ID is required")
        for record in self.records():
            if record["id"] == identifier:
                return record
        raise FileNotFoundError("Candidate not found")

    def catalog(self):
        reviews = library.load_reviews(self.workspace)
        candidates = []
        for record in self.records():
            public = {key: record[key] for key in CANDIDATE_FIELDS if key in record}
            public["baseline"] = bool(record.get("baseline_path"))
            public["review"] = library.review_for(record, reviews)
            candidates.append(public)
        return {"candidates": candidates, "criteria": library.CRITERIA}

    def variant(self, record, form):
        seed = form.get("seed")
        method = form.get("method")
        if type(seed) is not int or not 0 <= seed <= MAX_SEED:
            raise ValueError("Seed must be an integer between 0 and 4,294,967,295")
        if method not in record["methods"]:
            raise ValueError("Select an available synthesis method")
        generated = self.render(record, seed, method)
        return {"id": generated["id"]}


class RequestHandler(BaseHTTPRequestHandler):
    """Expose only the Lab's own static files and bounded localhost operations."""

    def log_message(self, *_args):
        return

    @property
    def lab(self):
        return self.server.lab

    @property
    def origin(self):
        return f"http://127.0.0.1:{self.server.server_port}"

    def _bytes(self, raw, media_type, status=HTTPStatus.OK, headers=()):
        self.send_response(status)
        self.send_header("Content-Type", media_type)
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Cache-Control", "no-store")
        self.send_header(
            "Content-Security-Policy",
            "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; "
            "media-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        )
        for key, value in headers:
            self.send_header(key, value)
        self.end_headers()
        try:
            self.wfile.write(raw)
        except (BrokenPipeError, ConnectionResetError):
            # Players end range requests early when users switch candidates.
            pass

    def _json(self, data, status=HTTPStatus.OK):
        self._bytes(json.dumps(data, ensure_ascii=False, allow_nan=False).encode(), "application/json", status)

    def _error(self, message, status):
        self._json({"error": message}, status)

    def _form(self):
        if self.headers.get_content_type() != "application/json" or "Transfer-Encoding" in self.headers:
            raise ValueError("Send a JSON request body")
        try:
            size = int(self.headers.get("Content-Length", "0"))
        except ValueError as exc:
            raise ValueError("Invalid request size") from exc
        if not 0 < size <= MAX_FORM_BYTES:
            raise ValueError("Review or render request is too large or empty")
        data = json.loads(self.rfile.read(size))
        if not isinstance(data, dict):
            raise ValueError("Send a JSON object")
        return data

    def _local(self):
        return self.headers.get("Host") == self.origin.removeprefix("http://")

    def _dispatch(self, execute):
        try:
            execute()
        except FileNotFoundError as exc:
            self._error(str(exc), HTTPStatus.NOT_FOUND)
        except (ValueError, RuntimeError) as exc:
            self._error(str(exc), HTTPStatus.BAD_REQUEST)
        except (OSError, KeyError, TypeError) as exc:
            self._error(f"Could not read the local audio records: {exc}", HTTPStatus.INTERNAL_SERVER_ERROR)

    def _media(self, raw, media_type):
        requested = self.headers.get("Range")
        headers = [("Accept-Ranges", "bytes")]
        if not requested:
            self._bytes(raw, media_type, headers=headers)
            return
        full_length = len(raw)
        bounds = SINGLE_RANGE.fullmatch(requested)
        if bounds and (bounds[1] or bounds[2]):
            start = int(bounds[1]) if bounds[1] else max(0, full_length - int(bounds[2]))
            end = min(int(bounds[2]), full_length - 1) if bounds[1] and bounds[2] else full_length - 1
            if start <= end:
                headers.append(("Content-Range", f"bytes {start}-{end}/{full_length}"))
                self._bytes(raw[start:end + 1], media_type, HTTPStatus.PARTIAL_CONTENT, headers)
                return
        headers.append(("Content-Range", f"bytes */{full_length}"))
        self._bytes(b"", media_type, HTTPStatus.REQUESTED_RANGE_NOT_SATISFIABLE, headers)

    def _read(self):
        request = urlsplit(self.path)
        if request.netloc:
            raise ValueError("Invalid request target")
        if request.path in STATIC:
            filename, media_type = STATIC[request.path]
            self._bytes((UI / filename).read_bytes(), media_type)
            return
        if request.path == "/api/catalog":
            self._json(self.lab.catalog())
            return
        if request.path not in ("/api/audio", "/api/baseline", "/api/analysis"):
            self._error("Unknown Lab endpoint", HTTPStatus.NOT_FOUND)
            return
        identifiers = parse_qs(request.query, max_num_fields=2).get("id", [])
        if len(identifiers) != 1:
            raise ValueError("Supply exactly one candidate ID")
        record = self.lab.candidate(identifiers[0])
        if request.path == "/api/audio":
            self._media(library.artifact(self.lab.workspace, record, "ogg"), "audio/ogg")
        elif request.path == "/api/baseline":
            self._media(library.baseline(self.lab.assets, record), "audio/ogg")
        else:
            self._json(analysis.plots(library.artifact(self.lab.workspace, record, "wav")))

    def _write(self):
        if self.path not in ("/api/review", "/api/variant", "/api/export"):
            self._error("Unknown Lab endpoint", HTTPStatus.NOT_FOUND)
            return
        form = self._form()
        if self.path == "/api/export":
            with self.lab.lock:
                raw = library.approved_archive(self.lab.workspace, self.lab.records())
            self._bytes(raw, "application/zip", headers=(
                ("Content-Disposition", 'attachment; filename="origins-approved.zip"'),
            ))
            return
        record = self.lab.candidate(form.get("id"))
        with self.lab.lock:
            result = (
                library.save_review(self.lab.workspace, record, form)
                if self.path == "/api/review"
                else self.lab.variant(record, form)
            )
        self._json(result)

    def do_GET(self):
        if self._local():
            self._dispatch(self._read)
        else:
            self._error("Open the Lab from its displayed localhost address", HTTPStatus.FORBIDDEN)

    def do_POST(self):
        if self._local() and self.headers.get("Origin") == self.origin:
            self._dispatch(self._write)
        else:
            self._error("Only the local Audio Lab can change the review workspace", HTTPStatus.FORBIDDEN)


def make_server(workspace, assets, records, render, port=0):
    server = ThreadingHTTPServer(("127.0.0.1", port), RequestHandler)
    server.lab = Lab(workspace, assets, records, render)
    return server


def serve(workspace, assets, records, render, port=0):
    with make_server(workspace, assets, records, render, port) as server:
        print(f"Origins Audio Lab: http://127.0.0.1:{server.server_port}/", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
    return 0
