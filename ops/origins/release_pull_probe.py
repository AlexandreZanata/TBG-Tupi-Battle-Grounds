"""Check the serving edge, account adapter and candidate wire before issuing a rollout receipt."""

import argparse
import base64
import hashlib
import json
import os
import re
import socket
import subprocess
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from release_pull_source import checked


def denied_hello(release, port=8787):
    wire = json.loads((release / "release-contract.json").read_text())["wire"]
    checked(
        re.fullmatch(r"[0-9]{1,3}\.[0-9]{1,3}", wire),
        "Malformed candidate wire version",
    )
    prefix = b"TBGO" + bytes(int(x) for x in wire.split("."))
    catalog = hashlib.sha256((release / "content/catalog.json").read_bytes()).digest()
    hello = prefix + b"\x01\x00" + catalog + bytes(32)
    key = base64.b64encode(os.urandom(16))
    expected = base64.b64encode(
        hashlib.sha1(key + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest()
    )
    with (
        socket.create_connection(("127.0.0.1", port), timeout=5) as connection,
        connection.makefile("rb") as receive,
    ):
        connection.sendall(
            f"GET /ws HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\n".encode(
                "ascii"
            )
            + b"Connection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: "
            + key
            + b"\r\n\r\n"
        )
        checked(
            receive.readline(1024).split()[:2] == [b"HTTP/1.1", b"101"],
            "Edge rejected WebSocket upgrade",
        )
        headers = {}
        for _ in range(32):
            line = receive.readline(2048)
            if line == b"\r\n":
                break
            name, value = line.split(b":", 1)
            headers[name.lower()] = value.strip()
        checked(
            headers.get(b"sec-websocket-accept") == expected,
            "Invalid WebSocket handshake",
        )
        mask = os.urandom(4)
        connection.sendall(
            bytes((0x82, 0x80 | len(hello)))
            + mask
            + bytes(byte ^ mask[i % 4] for i, byte in enumerate(hello))
        )
        # An all-zero reserved credential needs no account and creates no actor.
        denial = prefix + b"\x86\x00\x04"
        checked(
            receive.read(2) == bytes((0x82, len(denial)))
            and receive.read(len(denial)) == denial,
            "Active gateway did not return AdmissionDenied on the candidate wire/catalog",
        )


def ready(current, release):
    checked(
        current.resolve(strict=True) == release,
        "The running release changed before verification",
    )
    subprocess.run(
        ["systemctl", "is-active", "--quiet", "tbg-origins-edge.service"], check=True
    )
    with socket.socket(socket.AF_UNIX) as admin:
        admin.settimeout(5)
        admin.connect("/run/tbg-origins-live/admin.sock")
        admin.sendall(b"STATUS\n")
        with admin.makefile("rb") as response:
            status = response.readline(512).decode("ascii")
    checked(re.match(r"^OK serving [ab] peers=\d+ ", status), "Gateway is not serving")
    with urlopen("http://127.0.0.1:8788/health", timeout=4) as reply:
        checked(reply.read(64).strip() == b"ready", "World health check failed")
    with urlopen("http://127.0.0.1:8787/account/options", timeout=4) as reply:
        account = json.loads(reply.read(64 * 1024))
    checked(
        account.get("mail_available") and len(account.get("appearances", [])) == 3,
        "Account options are not ready",
    )
    attempt = Request(
        "http://127.0.0.1:8787/account/api",
        method="POST",
        data=json.dumps({"action": "check_session", "session": "0" * 64}).encode(),
        headers={"Content-Type": "application/json"},
    )
    try:
        with urlopen(attempt, timeout=4):
            raise ValueError("Reserved account session unexpectedly succeeded")
    except HTTPError as error:
        checked(error.code == 401, "Account authentication adapter is not ready")
    denied_hello(release)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(
        description="Probe the Origins public protocol on a local edge"
    )
    parser.add_argument("release", type=Path)
    parser.add_argument("--port", type=int, default=8787)
    args = parser.parse_args()
    denied_hello(args.release, args.port)
    print(
        "The serving edge returned AdmissionDenied on the candidate wire and catalog."
    )
