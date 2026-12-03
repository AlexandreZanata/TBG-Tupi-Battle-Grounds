#!/usr/bin/env python3
"""Check a real release pair, shared PostgreSQL authority fence and waiting TCP admissions.

Run under scripts/origins-db-fixture.sh with BLUE_BINARY BLUE_CONTENT GREEN_BINARY GREEN_CONTENT.
Only the disposable PostgreSQL fixture and ephemeral loopback listeners are used.
"""

import asyncio
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

import aiohttp
import psycopg
import websockets

PREFIX = b"TBGO\x01\x0c"
HERE = Path(__file__).resolve().parents[1]


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


async def until_health(client, url):
    for _ in range(100):
        try:
            async with client.get(url + "/health") as r:
                if r.status == 200 and (await r.text()).strip() == "ready":
                    return
        except aiohttp.ClientConnectionError:
            pass
        await asyncio.sleep(0.04)
    raise RuntimeError("authority did not become ready")


async def call(binary, env, *args, success=True):
    child = await asyncio.create_subprocess_exec(str(binary), *map(str, args), env=env,
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    result = await asyncio.wait_for(child.wait(), 12)
    assert (result == 0) == success, (args[0], result, success)
    return result


async def serve(binary, env):
    return await asyncio.create_subprocess_exec(str(binary), "serve", "--dev", env=env,
                                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


async def snapshot(ws):
    while True:
        packet = await asyncio.wait_for(ws.recv(), 3)
        if packet[6] == 0x85:
            await ws.send(PREFIX + b"\x04\x00" + packet[8:])
        elif packet[6] == 0x83:
            return
        elif packet[6] == 0x86:
            raise RuntimeError("gameplay rejected this wire session")


async def connect(endpoint, digest, token):
    ws = await websockets.connect(endpoint, open_timeout=5, max_size=9216, ping_interval=None)
    try:
        await ws.send(PREFIX + b"\x01\x00" + digest + token)
        await snapshot(ws)
        return ws
    except BaseException:
        await ws.close()
        raise


def stored(dsn):
    with psycopg.connect(dsn) as conn:
        return conn.execute("""SELECT encode(w.catalog_digest,'hex'), (SELECT count(*) FROM tbg_origins.regions),
          (SELECT count(*) FROM tbg_origins.characters) FROM tbg_origins.worlds w""").fetchone()


async def main():
    blue, blue_content, green, green_content = map(lambda a: Path(a).resolve(), sys.argv[1:])
    migrator = os.environ["TBG_ORIGINS_TEST_MIGRATOR_URL"]
    runtime = os.environ["TBG_ORIGINS_TEST_RUNTIME_URL"]
    if not migrator.endswith("/tbg_origins_test") or "127.0.0.1:" not in migrator:
        raise SystemExit("a disposable loopback fixture is required")
    game, ops, edge = port(), port(), port()
    assert len({game, ops, edge}) == 3
    peer_endpoint = f"ws://127.0.0.1:{edge}/ws"
    ops_url = f"http://127.0.0.1:{ops}"
    digest = lambda p: hashlib.sha256((p / "catalog.json").read_bytes()).digest()
    base = dict(os.environ, TBG_ORIGINS_DB_URL=runtime, TBG_ORIGINS_MIGRATOR_URL=migrator,
                TBG_ORIGINS_GAME_BIND=f"127.0.0.1:{game}", TBG_ORIGINS_OPS_BIND=f"127.0.0.1:{ops}")
    old_env = dict(base, TBG_ORIGINS_CONTENT_DIR=str(blue_content))
    new_env = dict(base, TBG_ORIGINS_CONTENT_DIR=str(green_content))
    processes = []
    async with aiohttp.ClientSession() as client:
        with tempfile.TemporaryDirectory(prefix="tbg-edge-rehearsal-") as tmp:
            root = Path(tmp)
            allow = root / "pass"
            allow.touch()
            try:
                await call(blue, old_env, "migrate")
                await call(blue, old_env, "issue", "--dev", root / "session")
                token = bytes.fromhex((root / "session").read_text().strip())
                old = await serve(blue, old_env)
                processes.append(old)
                await until_health(client, ops_url)
                bridge = await asyncio.create_subprocess_exec(sys.executable, str(HERE / "hold_connections.py"),
                        "--listen", str(edge), "--upstream", str(game), "--pass-file", str(allow))
                processes.append(bridge)
                for _ in range(50):
                    try:
                        _, writer = await asyncio.open_connection("127.0.0.1", edge)
                        writer.close()
                        await writer.wait_closed()
                        break
                    except ConnectionRefusedError:
                        await asyncio.sleep(0.02)
                observer = await connect(peer_endpoint, digest(blue_content), token)
                # A new binary with the old catalog would also be blocked on a different port.
                standby_env = dict(old_env, TBG_ORIGINS_GAME_BIND=f"127.0.0.1:{port()}",
                                   TBG_ORIGINS_OPS_BIND=f"127.0.0.1:{port()}")
                await call(green, standby_env, "serve", "--dev", success=False)
                await call(green, new_env, "rebind-catalog", digest(blue_content).hex(), success=False)
                before = stored(migrator)
                allow.unlink()
                await snapshot(observer)
                # An admission that races an existing player can immediately rearm blue.
                pending_blue = asyncio.create_task(client.get(f"http://127.0.0.1:{edge}/account/options"))
                await asyncio.sleep(0.1)
                assert not pending_blue.done()
                allow.touch()
                async with await pending_blue as response:
                    assert response.status == 200
                await snapshot(observer)
                await observer.close()

                allow.unlink()
                began = time.monotonic()
                queued = asyncio.create_task(connect(peer_endpoint, digest(green_content), token))
                # A separate client excludes every HTTP keep-alive established before sealing.
                async with aiohttp.ClientSession() as fresh:
                    account = asyncio.create_task(fresh.get(f"http://127.0.0.1:{edge}/account/options"))
                    await asyncio.sleep(0.1)
                    assert not queued.done() and not account.done()
                    old.terminate()
                    assert await asyncio.wait_for(old.wait(), 10) == 0
                    await call(green, old_env, "migrate")
                    # A stale expected catalog leaves rows unchanged; the predecessor can return.
                    await call(green, new_env, "rebind-catalog", "00"*32, success=False)
                    assert stored(migrator) == before
                    restored = await serve(blue, old_env)
                    processes.append(restored)
                    await until_health(client, ops_url)
                    assert not queued.done()
                    restored.terminate()
                    assert await asyncio.wait_for(restored.wait(), 10) == 0
                    await call(green, new_env, "rebind-catalog", digest(blue_content).hex())
                    await call(green, new_env, "migrate")
                    active = await serve(green, new_env)
                    processes.append(active)
                    await until_health(client, ops_url)
                    async with client.post(f"http://127.0.0.1:{game}/account/api",
                            json={"action":"check_session","session":token.hex()}) as probe:
                        assert probe.status == 204, probe.status
                    allow.touch()
                    peer = await queued
                    async with await account as response:
                        assert response.status == 200
                    await snapshot(peer)
                    await peer.close()
                after = stored(migrator)
                assert before[0] == digest(blue_content).hex() and after[0] == digest(green_content).hex()
                assert before[2] == after[2] and after[1] >= before[1]
                print(json.dumps({"blue":before, "green":after, "authority_fence":"passed",
                      "transactional_failure_rearmed_blue":True, "old_websocket_continued":True,
                      "same_credential_read_only_check":204, "queued_account_http":200,
                      "queued_websocket_snapshot":True,"hold_seconds_including_failed_migration_drill":
                      round(time.monotonic()-began,3)},indent=2))
            finally:
                for child in reversed(processes):
                    if child.returncode is None:
                        child.terminate()
                        try:
                            await asyncio.wait_for(child.wait(), 5)
                        except TimeoutError:
                            child.kill(); await child.wait()


if __name__ == "__main__":
    asyncio.run(main())
