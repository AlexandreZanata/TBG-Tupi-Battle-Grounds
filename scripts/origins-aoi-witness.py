#!/usr/bin/env python3
"""Observe six mutually visible game clients during a separate native graphics benchmark."""

import argparse
import asyncio
import hashlib
import json
import time
from pathlib import Path

import websockets


def varint(value):
    data = bytearray()
    while value >= 128:
        data.append(128 | (value & 127))
        value >>= 7
    data.append(value)
    return data


def take(data, cursor):
    value = 0
    for shift in range(0, 70, 7):
        part = data[cursor[0]]
        cursor[0] += 1
        value |= (part & 127) << shift
        if part < 128:
            return value
    raise ValueError("oversized varint")


def view(body, minor):
    cursor = [0]
    header = [take(body, cursor) for _ in range(8)]
    rows = {}
    for _ in range(header[-1]):
        fields = [take(body, cursor) for _ in range(12)]
        if minor >= 8:
            if take(body, cursor):
                for _ in range(3):
                    cursor[0] += 1
                if take(body, cursor):
                    take(body, cursor)
                    take(body, cursor)
            fields.extend(body[cursor[0] : cursor[0] + 2])
            cursor[0] += 2
        rows[tuple(fields[:2])] = fields
    if cursor[0] != len(body):
        raise ValueError("snapshot length mismatch")
    return header[2], rows


async def actor(index, args, shared):
    digest = hashlib.sha256((args.content / "catalog.json").read_bytes()).digest()
    token = bytes.fromhex(args.credentials[index].read_text().strip())
    prefix = b"TBGO" + bytes((1, args.minor))
    async with websockets.connect(
        args.endpoint, max_size=9216, ping_interval=None
    ) as ws:
        await ws.send(prefix + b"\x01\x00" + digest + token)
        own = None
        epoch = seq = 0
        direction = None
        while time.monotonic() < shared["end"]:
            raw = await asyncio.wait_for(ws.recv(), 4)
            if raw[:6] != prefix:
                raise ValueError("unexpected protocol version")
            opcode, body = raw[6], raw[8:]
            if opcode == 0x85:
                await ws.send(prefix + b"\x04\x00" + body)
            elif opcode == 0x82:
                at = [0]
                epoch, _, entity, generation, _ = (take(body, at) for _ in range(5))
                own = (entity, generation)
                shared["ids"][index] = own
            elif opcode == 0x83:
                tick, rows = view(body, args.minor)
                if own not in rows:
                    raise ValueError("recipient missing from snapshot")
                known = set(shared["ids"].values())
                visible = len(known.intersection(rows))
                player_content = rows[own][2]
                seventh = any(
                    key not in known and row[2] == player_content and row[8] == 1
                    for key, row in rows.items()
                )
                if visible == 6:
                    shared["ticks"][index] += 1
                    if seventh:
                        shared["gpu"][index] += 1
                shooting = [
                    (key, row[11]) for key, row in rows.items() if row[9] in (6, 8)
                ]
                shared["shots"].update(shooting)
                shared["latest"][index] = tick
                if all(n > 0 for n in shared["ticks"]) and not args.ready.exists():
                    args.ready.touch()
                # Short synchronized steps keep the six actors in one AOI throughout both captures.
                phase = (tick // 12) % 4
                x, z = [(0, 1), (1, 0), (0, -1), (-1, 0)][(phase + index) % 4]
                if direction != (x, z):
                    direction = x, z
                    seq += 1
                    await ws.send(
                        prefix
                        + b"\x02\x00"
                        + varint(seq)
                        + varint(epoch)
                        + b"\x03"
                        + bytes(
                            (
                                2 * x if x >= 0 else -2 * x - 1,
                                2 * z if z >= 0 else -2 * z - 1,
                            )
                        )
                    )
            elif opcode == 0x86:
                raise RuntimeError("server rejected a witness session")
            if args.stop.exists():
                return


async def main(args):
    shared = {
        "end": time.monotonic() + args.seconds,
        "ids": {},
        "ticks": [0] * 6,
        "gpu": [0] * 6,
        "latest": [0] * 6,
        "shots": set(),
    }
    try:
        await asyncio.gather(*(actor(i, args, shared) for i in range(6)))
    finally:
        report = {
            "independent_sessions": len(shared["ids"]),
            "six_mutually_visible_snapshots": shared["ticks"],
            "same_view_with_additional_mounted_player": shared["gpu"],
            "last_ticks": shared["latest"],
            "unique_shoot_or_dual_actions_observed": len(shared["shots"]),
        }
        args.output.write_text(json.dumps(report, indent=2) + "\n")
    if min(shared["gpu"]) == 0:
        raise SystemExit(
            "the observer did not verify a seventh mounted player on all six streams"
        )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--endpoint", required=True)
    cli.add_argument("--content", required=True, type=Path)
    cli.add_argument("--minor", choices=[7, 8, 9], required=True, type=int)
    cli.add_argument("--seconds", type=int, default=150)
    for key in ["output", "ready", "stop"]:
        cli.add_argument("--" + key, type=Path, required=True)
    cli.add_argument("credentials", nargs=6, type=Path)
    asyncio.run(main(cli.parse_args()))
