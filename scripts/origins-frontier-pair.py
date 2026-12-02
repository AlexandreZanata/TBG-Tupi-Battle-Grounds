#!/usr/bin/env python3
"""Capture a real remote rider through a stationary native player's Xvfb framebuffer."""

import asyncio
import hashlib
import importlib.util
import json
import math
import os
import re
import sys
from pathlib import Path

import websockets

spec = importlib.util.spec_from_file_location(
    "qa_wire", Path(__file__).with_name("origins-aoi-witness.py")
)
wire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wire)
prefix = b"TBGO\x01\x0a"


def position(row):
    return tuple((v >> 1) ^ -(v & 1) for v in row[3:5])


class Peer:
    async def connect(self, key):
        self.ws = await websockets.connect(endpoint, max_size=9216, ping_interval=None)
        self.seq = 0
        await self.ws.send(
            prefix + b"\x01\x00" + digest + bytes.fromhex(key.read_text().strip())
        )
        await self.read()

    async def read(self):
        while True:
            packet = await asyncio.wait_for(self.ws.recv(), 5)
            op, body = packet[6], packet[8:]
            if op == 0x82:
                at = [0]
                self.epoch, _, entity, generation, _ = [
                    wire.take(body, at) for _ in range(5)
                ]
                self.own = (entity, generation)
            elif op == 0x85:
                await self.ws.send(prefix + b"\x04\x00" + body)
            elif op == 0x83:
                self.tick, self.rows = wire.view(body, 10)
                return
            elif op == 0x86:
                raise RuntimeError("gameplay session rejected")

    async def command(self, op, *body):
        self.seq += 1
        await self.ws.send(
            prefix
            + b"\x02\x00"
            + wire.varint(self.seq)
            + wire.varint(self.epoch)
            + bytes([op])
            + (
                bytes(v & 255 for v in body)
                if op == 3
                else b"".join(wire.varint(v) for v in body)
            )
        )

    async def go(self, goals):
        for gx, gz in goals:
            async with asyncio.timeout(18):
                previous = None
                while True:
                    await self.read()
                    x, z = position(self.rows[self.own])
                    delta = gx - x, gz - z
                    self.last_motion = (self.own, x, z, gx, gz)
                    if math.hypot(*delta) < 56:
                        await self.command(3, 0, 0)
                        break
                    step = tuple(
                        0 if abs(d) < 25 else 1 if d > 0 else -1 for d in delta
                    )
                    if step != previous:
                        await self.command(3, *step)
                        previous = step

    async def shot(self):
        async with asyncio.timeout(4):
            while True:
                await self.read()
                pos = position(self.rows[self.own])
                candidates = [
                    (math.dist(pos, position(row)), key)
                    for key, row in self.rows.items()
                    if row[8] == 1
                    and row[7] == 12
                    and math.dist(pos, position(row)) < 1580
                ]
                if candidates:
                    _, key = min(candidates)
                    await self.command(6, *key)
                    return

    async def capture(self, action, label):
        async with asyncio.timeout(5):
            while True:
                await self.read()
                row = self.rows[self.own]
                if row[9] == action:
                    break
        tick = self.tick
        await asyncio.sleep(0.14)
        grab = await asyncio.create_subprocess_exec(
            "import", "-window", window, str(evidence / (label + ".png"))
        )
        if await grab.wait():
            raise RuntimeError("could not capture Xvfb window")
        samples.append(
            {
                "filename": label + ".png",
                "tick": tick,
                "remote_action": action,
                "remote_entity": self.own,
                "remote_position_cm": position(row),
                "viewer_entity": viewer_key,
                "viewer_position_cm": position(self.rows[viewer_key]),
            }
        )
        (evidence / "pair.json").write_text(json.dumps(samples, indent=2) + "\n")


async def run():
    global window, viewer_key
    viewer, remote = Peer(), Peer()
    await asyncio.gather(viewer.connect(keys / "6.key"), remote.connect(keys / "0.key"))
    renderer = None
    try:
        await asyncio.gather(
            viewer.go([(-1965, 670), (-1965, 1315), (-1905, 1570)]),
            remote.go([(-1900, 670), (-1900, 1350), (-2075, 1750)]),
        )
        viewer_key = viewer.own
        (evidence / "pair-start.json").write_text(
            json.dumps([viewer.last_motion, remote.last_motion])
        )
        await viewer.ws.close()
        await remote.command(7, 2)
        with (evidence / "pair-render.log").open("w") as log:
            renderer = await asyncio.create_subprocess_exec(
                client,
                "--connect",
                endpoint,
                "--asset-root",
                assets,
                "--token-file",
                str(keys / "6.key"),
                "--profile",
                "45",
                "--profile-report",
                str(evidence / "pair-profile.json"),
                stdout=log,
                stderr=log,
            )
            resize = await asyncio.create_subprocess_exec(
                sys.executable,
                str(Path(__file__).with_name("origins-profile-window.py")),
                stdout=asyncio.subprocess.PIPE,
            )
            geometry, _ = await resize.communicate()
            match = re.search(rb"Window id: (0x[0-9a-f]+)", geometry)
            if resize.returncode or not match:
                raise RuntimeError("renderer did not open its private window")
            (evidence / "pair-geometry.txt").write_bytes(geometry)
            window = match[1].decode()
            # Let initial scene streaming complete, while consuming the remote player's snapshots in real time.
            async with asyncio.timeout(15):
                start = asyncio.get_running_loop().time()
                while asyncio.get_running_loop().time() - start < 6:
                    await remote.read()
            await remote.command(4)
            await remote.capture(5, "01-remote-dismount")
            await asyncio.sleep(1.3)
            await remote.read()
            await remote.command(5)
            await remote.capture(4, "02-remote-mount")
            await asyncio.sleep(1.4)
            # Face the animals north of the firing line and remain close to the viewer.
            await remote.command(3, 0, 1)
            await asyncio.sleep(0.35)
            await remote.command(3, 0, 0)
            await remote.shot()
            await remote.capture(7, "03-remote-reload")
    finally:
        (evidence / "pair-position.json").write_text(
            json.dumps([getattr(p, "last_motion", None) for p in (viewer, remote)])
        )
        if renderer and renderer.returncode is None:
            renderer.terminate()
            await renderer.wait()
        await asyncio.gather(viewer.ws.close(), remote.ws.close())


if __name__ == "__main__":
    endpoint, content, key_dir, output, client, assets = sys.argv[1:]
    if not re.fullmatch(r"ws://127\.0\.0\.1:\d+/ws", endpoint) or not re.fullmatch(
        r":(?:9\d|[1-9]\d{2,})(?:\.\d+)?", os.environ.get("DISPLAY", "")
    ):
        sys.exit("a temporary local tunnel and a private Xvfb are required")
    keys, evidence = Path(key_dir), Path(output)
    os.environ["XDG_CONFIG_HOME"] = str(keys / "config")
    os.environ["WGPU_BACKEND"] = "vulkan"
    os.environ["WGPU_ADAPTER_NAME"] = "NVIDIA"
    digest = hashlib.sha256((Path(content) / "catalog.json").read_bytes()).digest()
    samples = []
    asyncio.run(run())
