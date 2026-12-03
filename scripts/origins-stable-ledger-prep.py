#!/usr/bin/env python3
"""Earn experience on two mounts through a headless wire session, then park at the Mount Stable.

usage: origins-stable-ledger-prep.py COORD_DIR KEY_INDEX

COORD_DIR is the control directory of `origins-frontier-fixture.sh ... tunnel`.
The character defeats the Outpost pen capybara on the starter Raptor, swaps to the
Forest Carnotaurus at Casa da Montaria, defeats the next capybara and returns.
"""
import asyncio, hashlib, importlib.util, math, sys
from pathlib import Path

import websockets

if len(sys.argv) != 3:
    sys.exit(__doc__)
coord, key_index = Path(sys.argv[1]), sys.argv[2]
repo = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("tour", repo / "scripts/origins-frontier-tour.py")
tour = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tour)
PEN, STABLE, SELECT_MOUNT, CARNOTAURUS = (-2020, 2275), (1390, -1060), 0x08, 11
# The pen is fenced; its gate opens east between z 1960 and 2540 cm.
GATE, STAND, WEST_OF_PLAZA = (-300, 2250), (-1300, 2250), (-300, 0)


async def walk(w, point):
    await w.go((point[0], w.at[1]))
    await w.go(point)


async def to_pen(w):
    await walk(w, WEST_OF_PLAZA)
    await walk(w, GATE)
    await walk(w, STAND)


async def to_stable(w):
    await walk(w, GATE)
    await walk(w, WEST_OF_PLAZA)
    await walk(w, STABLE)


async def defeat_capybara(w):
    start, target, last = w.xp, None, -100
    async with asyncio.timeout(90):
        while True:
            await w.sample()
            if target is None:
                near = [(math.dist(w.at, tour.position(r)), k) for k, r in w.rows.items()
                        if r[7] == 12 and r[8] == 1 and math.dist(tour.position(r), PEN) <= 2200]
                if not near:
                    continue
                target = min(near)[1]
            row = w.rows.get(target)
            if row is None or (row[8] == 3 and row[6] == 0):
                if w.xp > start:
                    return w.xp
                continue
            if w.tick >= max(w.ready, last + 8):
                await w.send(tour.SHOOT, tour.witness.varint(target[0]) + tour.witness.varint(target[1]))
                last = w.tick


async def main():
    endpoint = "ws://127.0.0.1:" + (coord / "game_port").read_text().strip() + "/ws"
    catalog = hashlib.sha256((repo / "content/catalog.json").read_bytes()).digest()
    key = bytes.fromhex((coord / f"{key_index}.key").read_text().strip())
    async with websockets.connect(endpoint, max_size=16384, ping_interval=None) as ws:
        w = tour.Session(ws, {"begins": [], "transfer_notices": []})
        await ws.send(tour.PREFIX + b"\x01\x00" + catalog + key)
        await w.sample()
        await to_pen(w)
        print("starter experience", await defeat_capybara(w), flush=True)
        await to_stable(w)
        seq = await w.send(SELECT_MOUNT, tour.witness.varint(CARNOTAURUS))
        while seq not in w.receipts:
            await w.sample()
        print("select mount result", w.receipts[seq], "experience now", w.xp, flush=True)
        await to_pen(w)
        print("carnotaurus experience", await defeat_capybara(w), flush=True)
        await to_stable(w)
        print("parked", w.at, "ordinal", w.rows[w.own][2], "experience", w.xp, flush=True)


asyncio.run(main())
