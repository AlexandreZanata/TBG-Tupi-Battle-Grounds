#!/usr/bin/env python3
"""Exercise NPC work, private stock and two-sided receipt replay through real game sessions."""

import argparse
import asyncio
import hashlib
import importlib.util
import json
import math
from pathlib import Path

import websockets

spec = importlib.util.spec_from_file_location(
    "wire", Path(__file__).with_name("origins-aoi-witness.py")
)
wire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wire)
PREFIX = b"TBGO\x01\x0c"


def position(row):
    return tuple((v >> 1) ^ -(v & 1) for v in row[3:5])


class Game:
    async def connect(self, key, args):
        self.ws = await websockets.connect(
            args.endpoint, max_size=9216, ping_interval=None
        )
        self.seq = 0
        self.notices = []
        self.receipts = {}
        self.work = set()
        self.spots = {19: set(), 20: set(), 21: set()}
        digest = hashlib.sha256((args.content / "catalog.json").read_bytes()).digest()
        await self.ws.send(
            PREFIX + b"\x01\x00" + digest + bytes.fromhex(key.read_text().strip())
        )
        await self.snapshot()

    async def snapshot(self):
        while True:
            msg = await asyncio.wait_for(self.ws.recv(), 6)
            if msg[:6] != PREFIX:
                raise RuntimeError("version mismatch")
            op, body = msg[6], msg[8:]
            at = [0]
            if op == 0x82:
                self.epoch, _, entity, generation, _ = [
                    wire.take(body, at) for _ in range(5)
                ]
                self.own = (entity, generation)
            elif op == 0x85:
                await self.ws.send(PREFIX + b"\x04\x00" + body)
            elif op == 0x84:
                seq, result = wire.take(body, at), wire.take(body, at)
                self.receipts[seq] = result
            elif op == 0x89:
                farmer, result, revision = [wire.take(body, at) for _ in range(3)]
                bag, stock = ([wire.take(body, at) for _ in range(3)] for _ in range(2))
                self.notices.append(
                    {
                        "farmer": farmer,
                        "result": result,
                        "revision": revision,
                        "bag": bag,
                        "stock": stock,
                    }
                )
            elif op == 0x83:
                self.tick, self.rows = wire.view(body, 12)
                for row in self.rows.values():
                    if row[2] in self.spots:
                        self.spots[row[2]].add(position(row))
                        if row[9] == 9:
                            self.work.add(row[2])
                return

    async def send(self, kind, body):
        self.seq += 1
        await self.ws.send(
            PREFIX
            + b"\x02\x00"
            + wire.varint(self.seq)
            + wire.varint(self.epoch)
            + bytes([kind])
            + body
        )
        return self.seq

    async def command(self, farmer, operation, revision, accepted=True):
        before = len(self.notices)
        seq = await self.send(11, bytes((farmer, operation)) + wire.varint(revision))
        async with asyncio.timeout(5):
            while seq not in self.receipts:
                await self.snapshot()
        if accepted and len(self.notices) == before:
            raise RuntimeError("private material response absent")
        return self.notices[-1] if len(self.notices) > before else None

    async def go(self, goals):
        for gx, gz in goals:
            async with asyncio.timeout(22):
                prev = None
                while True:
                    await self.snapshot()
                    x, z = position(self.rows[self.own])
                    dx, dz = gx - x, gz - z
                    if math.hypot(dx, dz) < 42:
                        await self.send(3, b"\x00\x00")
                        break
                    step = tuple(
                        0 if abs(v) < 19 else 1 if v > 0 else 255 for v in (dx, dz)
                    )
                    if step != prev:
                        await self.send(3, bytes(step))
                        prev = step


async def run(args):
    a, b = Game(), Game()
    await asyncio.gather(
        a.connect(args.keys / "0.key", args), b.connect(args.keys / "1.key", args)
    )
    evidence = {}

    async def keep_observing():
        while True:
            await b.snapshot()

    observer = asyncio.create_task(keep_observing())
    try:
        assert await a.command(1, 0, 0, False) is None
        evidence["distant_interaction_rejected"] = True
        await a.go([(-1930, 650), (-1930, 1330), (-2510, 1905)])
        quote = await a.command(1, 0, 0)
        assert quote["bag"] == [0, 0, 0]
        help1 = await a.command(1, 2, quote["revision"])
        assert (
            help1["result"] == 2
            and help1["bag"] == [2, 0, 0]
            and help1["stock"][0] == quote["stock"][0] - 2
        )
        assert await a.command(1, 2, quote["revision"]) == help1
        conflict = await a.command(1, 1, quote["revision"])
        assert conflict["result"] == 3 and conflict["bag"] == help1["bag"]
        cooldown = await a.command(1, 2, help1["revision"])
        assert cooldown["result"] == 5 and cooldown["bag"] == help1["bag"]
        evidence["harvest"] = help1
        await a.go([(-1920, 1340), (-1270, 1510)])
        store = await a.command(2, 0, 0)
        trade = await a.command(2, 1, store["revision"])
        assert trade["result"] == 1 and trade["bag"] == [0, 0, 1]
        assert [y - x for x, y in zip(store["stock"], trade["stock"])] == [2, 0, -1]
        assert await a.command(2, 1, store["revision"]) == trade
        rejected = await a.command(2, 1, trade["revision"])
        assert rejected["result"] == 4 and rejected["bag"] == trade["bag"]
        evidence["trade"] = trade
        await a.ws.close()
        await a.connect(args.keys / "0.key", args)
        # Reattach after the private lease closes. Query the persisted stock without another exchange.
        await a.go([(-1920, 1340), (-1270, 1510)])
        after = await a.command(2, 0, 0)
        assert after["bag"] == trade["bag"] and after["revision"] == trade["revision"]
        await a.ws.close()
        observer.cancel()
        await asyncio.gather(observer, return_exceptions=True)
        await b.go([(-1930, 650), (-1930, 1330), (-1270, 1510)])
        assert not b.notices
        assert (await b.command(2, 0, 0))["bag"] == [0, 0, 0]
        evidence["reconnected_bag"] = after["bag"]
        evidence["peer_private_bag"] = [0, 0, 0]
        # Stand at the entrance long enough for all three profession cycles to cross a waypoint.
        await b.go([(-1880, 1325)])
        start = b.tick
        while b.tick < start + 565:
            await b.snapshot()
        assert b.work == {19, 20, 21} and all(len(v) > 1 for v in b.spots.values())
        evidence["moving_and_working_ordinals"] = sorted(b.work)
        evidence["sampled_positions_per_worker"] = {
            k: len(v) for k, v in b.spots.items()
        }
    finally:
        observer.cancel()
        await asyncio.gather(observer, return_exceptions=True)
        await asyncio.gather(a.ws.close(), b.ws.close())
        args.output.write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("endpoint")
    parser.add_argument("content", type=Path)
    parser.add_argument("keys", type=Path)
    parser.add_argument("output", type=Path)
    asyncio.run(run(parser.parse_args()))
