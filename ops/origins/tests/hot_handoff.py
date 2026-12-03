#!/usr/bin/env python3
"""Two real public WebSockets and an account request across a fenced authority process replacement.

Run under scripts/origins-db-fixture.sh with WORLD_BINARY EDGE_BINARY CONTENT. Outputs no tokens.
"""

import asyncio
import hashlib
import importlib.util
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import aiohttp
import psycopg
import websockets
from handoff_faults import FaultLink

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location(
    "wire", ROOT / "scripts/origins-aoi-witness.py"
)
wire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wire)
PREFIX = b"TBGO\x01\x0d"


def ports(count):
    sockets = [socket.socket() for _ in range(count)]
    try:
        for sock in sockets:
            sock.bind(("127.0.0.1", 0))
        return [sock.getsockname()[1] for sock in sockets]
    finally:
        for sock in sockets:
            sock.close()


async def command(path, value, *, refused=False):
    reader, writer = await asyncio.open_unix_connection(path)
    try:
        writer.write(value.encode() + b"\n")
        await writer.drain()
        answer = (await asyncio.wait_for(reader.readline(), 15)).decode().strip()
        if not answer.startswith("ERR " if refused else "OK "):
            raise RuntimeError(f"{value}: {answer}")
        return answer
    finally:
        writer.close()
        await writer.wait_closed()


def locations(migrator):
    with psycopg.connect(migrator) as db:
        return db.execute(
            """SELECT character_id, region_id, x_cm, z_cm, character_revision, experience
               FROM tbg_origins.character_locations ORDER BY character_id"""
        ).fetchall()


class Peer:
    def __init__(self):
        self.welcome = self.epochs = self.views = self.max_tick = self.seq = 0
        self.results = {}
        self.times = []
        self.changed = asyncio.Event()

    async def open(self, url, hello):
        self.ws = await websockets.connect(
            url, max_size=9216, ping_interval=None, origin="https://fixture.invalid:443"
        )
        await self.ws.send(PREFIX + b"\x01\x00" + hello)
        self.reader = asyncio.create_task(self.receive())
        await self.until(lambda: self.views >= 2 and self.welcome == self.epochs == 1)

    async def receive(self):
        async for packet in self.ws:
            op, body, pos = packet[6], packet[8:], [0]
            if op == 0x81:
                self.welcome += 1
            elif op == 0x82:
                self.epochs += 1
                self.epoch, _, entity, generation, _ = [
                    wire.take(body, pos) for _ in range(5)
                ]
                self.own = entity, generation
            elif op == 0x83:
                tick, _rows = wire.view(body, 12)
                if tick < self.max_tick:
                    raise ValueError("visible simulation time reversed")
                self.times.append(time.monotonic())
                self.max_tick = tick
                self.views += 1
            elif op == 0x84:
                seq = wire.take(body, pos)
                code = wire.take(body, pos)
                if seq in self.results:
                    raise ValueError("duplicate result for a public intent")
                self.results[seq] = code
            elif op == 0x85:
                await self.ws.send(PREFIX + b"\x04\x00" + body)
            elif op == 0x86:
                raise ValueError(f"public gameplay protocol failure {list(body)}")
            self.changed.set()

    async def steer(self, direction):
        self.seq += 1
        raw = wire.varint(self.seq) + wire.varint(self.epoch) + bytes([3, direction, 0])
        await self.ws.send(PREFIX + b"\x02\x00" + raw)

    async def until(self, predicate):
        async with asyncio.timeout(7):
            while not predicate():
                if self.reader.done():
                    self.reader.result()
                    raise RuntimeError("public WebSocket closed")
                self.changed.clear()
                await self.changed.wait()

    async def close(self):
        await self.ws.close()
        await self.reader


async def main():
    world, edge, content = (Path(arg).resolve() for arg in sys.argv[1:])
    runtime, migrator = (
        os.environ[name]
        for name in ("TBG_ORIGINS_TEST_RUNTIME_URL", "TBG_ORIGINS_TEST_MIGRATOR_URL")
    )
    if "127.0.0.1:" not in runtime or not runtime.endswith("/tbg_origins_test"):
        raise SystemExit("an isolated PostgreSQL fixture is required")
    public, operations, game_a, health_a, game_b, health_b = ports(6)
    addr = lambda port: f"127.0.0.1:{port}"
    digest = hashlib.sha256((content / "catalog.json").read_bytes()).digest()
    children = []
    trace = {}
    with tempfile.TemporaryDirectory(prefix="tbg-hot-edge-") as tmp:
        root = Path(tmp)
        base = dict(
            os.environ,
            TBG_ORIGINS_CONTENT_DIR=str(content),
            TBG_ORIGINS_BROWSER_ORIGIN="https://fixture.invalid:443",
            TBG_ORIGINS_DB_URL=runtime,
            TBG_ORIGINS_MIGRATOR_URL=migrator,
            TBG_HANDOFF_IMAGE=str(root / "world.handoff"),
        )
        conf_a = dict(
            base,
            TBG_ORIGINS_GAME_BIND=addr(game_a),
            TBG_ORIGINS_OPS_BIND=addr(health_a),
            TBG_EDGE_RUNTIME_SOCKET=str(root / "a.sock"),
        )
        conf_b = dict(
            base,
            TBG_ORIGINS_GAME_BIND=addr(game_b),
            TBG_ORIGINS_OPS_BIND=addr(health_b),
            TBG_EDGE_RUNTIME_SOCKET=str(root / "b-worker.sock"),
            TBG_HANDOFF_RESTORE="1",
        )
        conf_edge = dict(
            base,
            TBG_EDGE_BIND=addr(public),
            TBG_EDGE_OPS_BIND=addr(operations),
            TBG_EDGE_ADMIN_SOCKET=str(root / "admin.sock"),
        )
        for n, g, h in [("A", game_a, health_a), ("B", game_b, health_b)]:
            conf_edge.update(
                {
                    f"TBG_EDGE_{n}_SOCKET": str(root / (n.lower() + ".sock")),
                    f"TBG_EDGE_{n}_ACCOUNTS": addr(g),
                    f"TBG_EDGE_{n}_HEALTH": addr(h),
                }
            )

        async def spawn(bin, conf, *args):
            proc = await asyncio.create_subprocess_exec(
                str(bin), *map(str, args), env=conf, stdout=subprocess.DEVNULL
            )
            children.append(proc)
            return proc

        async def finite(bin, conf, *args):
            proc = await spawn(bin, conf, *args)
            assert await asyncio.wait_for(proc.wait(), 8) == 0, args[0]

        async def sock(path, proc):
            for _ in range(150):
                if proc.returncode is not None:
                    raise RuntimeError("process ended before readiness")
                if path.exists():
                    return
                await asyncio.sleep(0.025)
            raise TimeoutError("private socket not ready")

        link = FaultLink(root / "b-worker.sock")
        server_link = await asyncio.start_unix_server(link.handle, path=root / "b.sock")
        async with server_link, aiohttp.ClientSession() as client:
            try:
                await finite(world, conf_a, "migrate")
                tokens = []
                for n in range(3):
                    token = root / f"{n}.key"
                    await finite(world, conf_a, "issue", "--dev", token)
                    tokens.append(bytes.fromhex(token.read_text().strip()))
                a = await spawn(world, conf_a, "serve", "--preview")
                await sock(root / "a.sock", a)
                proxy = await spawn(edge, conf_edge)
                await sock(root / "admin.sock", proxy)
                url = f"ws://{addr(public)}/ws"
                peers = [Peer(), Peer()]
                await asyncio.gather(
                    *(p.open(url, digest + t) for p, t in zip(peers, tokens))
                )
                for p in peers:
                    await p.steer(100)
                await asyncio.gather(
                    *(p.until(lambda p=p: 1 in p.results) for p in peers)
                )
                # Let the first actual B resume succeed. Reject its independent second
                # attachment, discard B and recover A from the identical sealed bytes.
                admin = root / "admin.sock"
                trace["partial_seal"] = await command(admin, "HOLD")
                sealed_rows = locations(migrator)
                a.terminate()
                assert await asyncio.wait_for(a.wait(), 8) == 0
                b = await spawn(world, conf_b, "serve", "--preview")
                await sock(root / "b-worker.sock", b)
                link.reject_second_resume = True
                trace["partial_refusal"] = await command(
                    admin, "SWITCH b", refused=True
                )
                trace["partial_status"] = await command(admin, "STATUS")
                for _ in range(20):
                    if "peers=2 frozen=2 attached=1" in trace["partial_status"]:
                        break
                    await asyncio.sleep(0.01)
                    trace["partial_status"] = await command(admin, "STATUS")
                assert "peers=2 frozen=2 attached=1" in trace["partial_status"], trace
                assert locations(migrator) == sealed_rows
                trace["partial_candidate_changed_checkpoint_rows"] = False
                assert (root / "world.handoff").is_file() and not (
                    root / "world.handoff.activated"
                ).exists()
                b.terminate()
                assert await asyncio.wait_for(b.wait(), 8) == 0
                a = await spawn(
                    world, dict(conf_a, TBG_HANDOFF_RESTORE="1"), "serve", "--preview"
                )
                await sock(root / "a.sock", a)
                trace["partial_rollback"] = await command(admin, "ABORT")
                link.reject_second_resume = False
                assert "serving a" in trace["partial_rollback"]
                for p in peers:
                    await p.steer(85)
                await asyncio.gather(
                    *(p.until(lambda p=p: 2 in p.results) for p in peers)
                )
                before = [(p.epoch, p.own, p.max_tick, p.views) for p in peers]
                trace["before"] = await command(root / "admin.sock", "STATUS")
                trace["sealed"] = await command(root / "admin.sock", "HOLD")
                assert "peers=2 frozen=2" in trace["sealed"]
                start = time.monotonic()
                for p in peers:
                    await p.steer(0)
                third = Peer()
                new_join = asyncio.create_task(third.open(url, digest + tokens[2]))
                account = asyncio.create_task(
                    client.post(
                        f"http://{addr(public)}/account/api",
                        json={"action": "check_session", "session": tokens[0].hex()},
                    )
                )
                await asyncio.sleep(0.12)
                assert (
                    all(3 not in p.results for p in peers)
                    and not account.done()
                    and not new_join.done()
                )
                a.terminate()
                assert await asyncio.wait_for(a.wait(), 8) == 0
                b = await spawn(world, conf_b, "serve", "--preview")
                await sock(root / "b-worker.sock", b)
                # B consumes and durably acknowledges the image, but the relay drops
                # that first reply. The gateway can only finish this exact B decision.
                link.drop_attached = True
                link.discard_activate_ack = True
                trace["lost_ack"] = await command(admin, "SWITCH b", refused=True)
                assert link.rejected_activation and not link.discard_activate_ack
                trace["broken_attachment_replaced_before_activation"] = True
                trace["uncertain_status"] = await command(admin, "STATUS")
                assert (
                    "activating b" in trace["uncertain_status"]
                    and (root / "admin.active").read_text() == "b"
                )
                trace["stale_rollback_rejected"] = await command(
                    admin, "ABORT", refused=True
                )
                trace["activated"] = await command(admin, "SWITCH b")
                async with await account as r:
                    assert r.status == 204, r.status
                await new_join
                await asyncio.gather(
                    *(p.until(lambda p=p: 3 in p.results) for p in peers)
                )
                for p in peers:
                    await p.steer(80)
                await asyncio.gather(
                    *(p.until(lambda p=p: 4 in p.results) for p in peers)
                )
                for p, old in zip(peers, before):
                    assert (
                        p.epochs == p.welcome == 1
                        and (p.epoch, p.own) == old[:2]
                        and p.views > old[3]
                    )
                    assert p.results == {1: 0, 2: 0, 3: 0, 4: 0}, p.results
                trace["hold_to_resumed_s"] = round(time.monotonic() - start, 3)
                trace["stable_actors"] = [
                    {
                        "epoch": p.epoch,
                        "entity": p.own,
                        "welcome": p.welcome,
                        "region_begin": p.epochs,
                        "receipts": p.results,
                        "snapshots": p.views,
                        "max_snapshot_gap_ms": round(
                            max(b - a for a, b in zip(p.times, p.times[1:])) * 1000, 1
                        ),
                        "ticks": [old[2], p.max_tick],
                    }
                    for p, old in zip(peers, before)
                ]
                trace["queued_new_login_received_snapshot"] = third.views >= 2
                trace["queued_auth_http"] = 204
                durable = locations(migrator)
                assert [r[:2] for r in durable] == [r[:2] for r in sealed_rows]
                assert all(
                    final[4] >= old[4] and final[5] == old[5]
                    for old, final in zip(sealed_rows, durable)
                )
                trace["location_checks"] = {
                    "sealed": sealed_rows,
                    "post_handoff": durable,
                    "columns": [
                        "character",
                        "region",
                        "x_cm",
                        "z_cm",
                        "revision",
                        "xp",
                    ],
                }
                with psycopg.connect(migrator) as db:
                    trace["durable_characters"] = db.execute(
                        "SELECT count(*) FROM tbg_origins.characters"
                    ).fetchone()[0]
                await asyncio.gather(*(p.close() for p in [*peers, third]))
                print(json.dumps(trace, indent=2), flush=True)
            finally:
                for child in reversed(children):
                    if child.returncode is None:
                        child.terminate()
                        try:
                            await asyncio.wait_for(child.wait(), 5)
                        except TimeoutError:
                            child.kill()
                            await child.wait()


if __name__ == "__main__":
    asyncio.run(main())
