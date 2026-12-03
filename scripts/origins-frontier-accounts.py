#!/usr/bin/env python3
"""Exercise real account HTTP and gameplay admission on one disposable tunneled Origins world."""

import asyncio
import hashlib
import importlib.util
import json
import re
import secrets
import subprocess
import sys
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import websockets


def check(value, label):
    if not value:
        raise RuntimeError(label)
    evidence.append(label)
    output.write_text(json.dumps({"passed_steps": evidence}, indent=2) + "\n")


def post(action, status, **fields):
    request = Request(
        endpoint + "/account/api",
        data=json.dumps({"action": action, **fields}).encode(),
        headers={"Origin": endpoint, "Content-Type": "application/json"},
    )
    try:
        with urlopen(request, timeout=10) as response:
            code, body = response.status, response.read()
    except HTTPError as e:
        code, body = e.code, e.read()
    check(code == status, f"HTTP {action} {status}")
    return json.loads(body) if body else {}


async def proof(kind):
    for _ in range(20):
        result = await asyncio.to_thread(
            subprocess.run,
            ["ssh", "-o", "BatchMode=yes", host, "cat", mailbox + "/test-mail"],
            capture_output=True,
            timeout=10,
            check=False,
        )
        found = re.search(rb"#" + kind.encode() + rb"=([a-f0-9]{64})", result.stdout)
        if found:
            return found[1].decode()
        await asyncio.sleep(0.15)
    raise RuntimeError("private test mailbox did not receive requested proof")


async def admit(session):
    socket = await websockets.connect(
        endpoint.replace("http:", "ws:") + "/ws", open_timeout=6
    )
    await socket.send(prefix + b"\x01\x00" + digest + bytes.fromhex(session))
    message = await asyncio.wait_for(socket.recv(), 5)
    check(message[:7] == prefix + b"\x81", "WS 1.12 authenticated Welcome")
    begin = await asyncio.wait_for(socket.recv(), 5)
    check(begin[:7] == prefix + b"\x82", "WS 1.12 region baseline")
    cursor = [8]
    epoch, _, entity, generation, _ = [wire.take(begin, cursor) for _ in range(5)]
    return socket, (entity, generation), epoch


async def observed(socket, key, appearance):
    async with asyncio.timeout(6):
        while True:
            packet = await socket.recv()
            if packet[6] == 0x85:
                await socket.send(prefix + b"\x04\x00" + packet[8:])
            if packet[6] == 0x83:
                _, rows = wire.view(packet[8:], 10)
                if key in rows and rows[key][13] & 127 == appearance:
                    return True


def check_portal():
    with urlopen(endpoint + "/account/", timeout=6) as response:
        check(
            response.status == 200 and b"portal.js" in response.read(),
            "portal HTML served",
        )


async def run():
    await asyncio.to_thread(check_portal)
    email = secrets.token_hex(10) + "@example.invalid"
    password, new_password, key, new_key = (secrets.token_hex(32) for _ in range(4))
    post("register", 202, email=email, password=password, appearance="frontier_soldier")
    post("verify", 204, token=await proof("verify"), password=password)
    first = post("login", 200, email=email, password=password)
    online, email_owner, _ = await admit(first["session"])
    check(await observed(online, email_owner, 1), "email enrollment entered as the Soldier")
    await online.close()
    post("forgot", 202, email=email)
    post("reset", 204, token=await proof("reset"), password=new_password)
    second = post("login", 200, email=email, password=new_password)
    check(
        first["character"] == second["character"], "recovered email retained character"
    )
    post("logout", 204, session=second["session"])
    first = post("key_register", 200, key=key, appearance="relic_scout")
    online, owned, _ = await admit(first["session"])
    second = post("key_register", 200, key=secrets.token_hex(32), appearance="human_base")
    peer, observer, _ = await admit(second["session"])
    check(await observed(peer, observer, 0), "key enrollment entered as the Explorer")
    check(await observed(online, owned, 2), "self saw selected scout skin")
    check(await observed(peer, owned, 2), "independent peer saw same scout skin")
    await peer.close()
    post("key_rotate", 204, session=first["session"], key=new_key)
    async with asyncio.timeout(6):
        await online.wait_closed()
    check(
        online.close_code is not None, "key rotation disconnected active game session"
    )
    rotated = post("key_login", 200, key=new_key)
    check(
        rotated["character"] == first["character"]
        and rotated["appearance"] == "relic_scout",
        "rotated key retained character and chosen appearance",
    )
    post("key_revoke", 204, session=rotated["session"])
    post("key_login", 401, key=new_key)


if __name__ == "__main__":
    endpoint, content, host, mailbox, report = sys.argv[1:]
    if (
        not re.fullmatch(r"http://127\.0\.0\.1:\d{2,5}", endpoint)
        or not re.fullmatch(r"/tmp/tbg-staging\.[a-zA-Z0-9]+/control", mailbox)
        or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._@-]*", host)
    ):
        sys.exit(
            "a temporary local tunnel and an isolated staging mailbox are required"
        )
    spec = importlib.util.spec_from_file_location(
        "origins_wire_observer", Path(__file__).with_name("origins-aoi-witness.py")
    )
    wire = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(wire)
    output = Path(report)
    evidence = []
    digest = hashlib.sha256((Path(content) / "catalog.json").read_bytes()).digest()
    prefix = b"TBGO\x01\x0c"
    asyncio.run(run())
