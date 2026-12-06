#!/usr/bin/env python3
"""Walk the local actor repeatedly beneath tree crowns on a private Xvfb display and record the view.

The client is driven only through keyboard input (the same path a player uses). The camera trace
(TBG_CAMERA_TRACE) reports the nearest crown, so the walker steers around it without knowing the
layout. Output: view.ndjson (camera trace), walk.mp4 (screen recording) and marks.json.

    scripts/origins-canopy-walk.py --client BIN --assets assets --control DIR --out OUT [--seconds 40]

CONTROL is the directory written by `origins-frontier-fixture.sh ... tunnel` (game_port and N.key).
"""

import argparse
import asyncio
import ctypes
import hashlib
import importlib.util
import json
import math
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import websockets

REPO = Path(__file__).resolve().parent.parent
# Outer Forest: the arrival pad beside the gate, with the obstacle stand of trees a few metres away.
START_CM = (-2900, 400)
KEYS = {"w": 0x77, "a": 0x61, "s": 0x73, "d": 0x64}


def load(name):
    spec = importlib.util.spec_from_file_location(name, REPO / "scripts" / f"origins-{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Keys:
    def __init__(self, display, window):
        self.x = ctypes.CDLL("libX11.so.6")
        self.t = ctypes.CDLL("libXtst.so.6")
        ptr, integer, ulong = ctypes.c_void_p, ctypes.c_int, ctypes.c_ulong
        self.x.XOpenDisplay.argtypes = [ctypes.c_char_p]
        self.x.XOpenDisplay.restype = ptr
        self.x.XKeysymToKeycode.argtypes = [ptr, ulong]
        self.x.XKeysymToKeycode.restype = ctypes.c_uint
        self.x.XSetInputFocus.argtypes = [ptr, ulong, integer, ulong]
        self.x.XSync.argtypes = [ptr, integer]
        self.x.XCloseDisplay.argtypes = [ptr]
        self.t.XTestFakeKeyEvent.argtypes = [ptr, ctypes.c_uint, integer, ulong]
        self.d = self.x.XOpenDisplay(display.encode())
        if not self.d:
            raise RuntimeError("could not open the private display")
        self.x.XSetInputFocus(self.d, window, 1, 0)
        self.x.XSync(self.d, 0)
        self.down = set()

    def hold(self, symbols):
        """Make exactly `symbols` pressed."""
        for symbol in self.down - set(symbols):
            self._set(symbol, 0)
        for symbol in set(symbols) - self.down:
            self._set(symbol, 1)
        self.down = set(symbols)
        self.x.XSync(self.d, 0)

    def _set(self, symbol, state):
        self.t.XTestFakeKeyEvent(self.d, self.x.XKeysymToKeycode(self.d, KEYS[symbol]), state, 0)

    def close(self):
        self.hold([])
        self.x.XCloseDisplay(self.d)


async def park(endpoint, key):
    tour = load("frontier-tour")
    catalog = hashlib.sha256((REPO / "content/catalog.json").read_bytes()).digest()
    async with websockets.connect(endpoint, max_size=16384, ping_interval=None) as ws:
        session = tour.Session(ws, {"begins": [], "transfer_notices": [], "passages": [], "hunts": []})
        await ws.send(tour.PREFIX + b"\x01\x00" + catalog + bytes.fromhex(key.read_text().strip()))
        await session.sample()
        regions = {
            r["online_id"]: r
            for p in (REPO / "content/regions").glob("*.json")
            if (r := json.loads(p.read_text())).get("online_id")
        }
        if session.region != 2:
            await session.passage(regions, 2)
        await session.go(START_CM)
        await session.steer(0, 0)
        await session.sample()
        return {"region": session.region, "position_cm": list(session.at)}


def last_row(trace):
    try:
        rows = trace.read_text().splitlines()
        return json.loads(rows[-1]) if rows else None
    except (OSError, ValueError):
        return None


async def walk(keys, trace, seconds, marks):
    """Orbit the nearest crown at a radius that keeps the actor under its edge, then cross its middle."""
    began = time.monotonic()
    phase = 0
    while time.monotonic() - began < seconds:
        row = last_row(trace)
        if not row or not row.get("actor") or not row.get("nearest_crown"):
            keys.hold(["d"])
            await asyncio.sleep(0.1)
            continue
        actor = (row["actor"][0] / 100.0, row["actor"][1] / 100.0)
        crown = (row["nearest_crown"][0], row["nearest_crown"][2])
        dx, dz = crown[0] - actor[0], crown[1] - actor[1]
        distance = math.hypot(dx, dz)
        # Alternate: close in to 0.6 m (under the trunk side), then retreat to 4 m and repeat.
        goal = 0.6 if (int(time.monotonic() - began) // 5) % 2 == 0 else 4.5
        if phase != goal:
            marks.append({"t": round(time.monotonic() - began, 2), "goal_m": goal, "distance_m": round(distance, 2)})
            phase = goal
        want = []
        toward = distance > goal
        sx = dx if toward else -dx
        sz = dz if toward else -dz
        if abs(sx) > 0.25:
            want.append("d" if sx > 0 else "a")
        if abs(sz) > 0.25:
            want.append("s" if sz > 0 else "w")
        keys.hold(want)
        await asyncio.sleep(0.08)
    keys.hold([])


def recorder(display, window, fps, seconds, output):
    return subprocess.Popen([
        "ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "x11grab", "-draw_mouse", "0",
        "-video_size", "1920x1080", "-framerate", str(fps), "-i", display, "-t", str(seconds), "-an",
        "-c:v", "libx264", "-preset", "veryfast", "-crf", "17", "-pix_fmt", "yuv420p", str(output),
    ])


async def run(args):
    display = os.environ["DISPLAY"]
    if not re.fullmatch(r":(?:9\d|[1-9]\d{2,})", display):
        sys.exit("a private Xvfb display numbered 90 or above is required")
    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    endpoint = "ws://127.0.0.1:" + (args.control / "game_port").read_text().strip() + "/ws"
    key = args.control / f"{args.key}.key"
    start = await park(endpoint, key)
    (out / "start.json").write_text(json.dumps(start) + "\n")
    trace = out / "view.ndjson"
    trace.unlink(missing_ok=True)
    settings = out / "config/tbg-origins/settings.json"
    settings.parent.mkdir(parents=True, exist_ok=True)
    settings.write_text('{"language":"PtBr","muted":true,"master_volume":0.0}')
    env = {**os.environ, "XDG_CONFIG_HOME": str(out / "config"), "ALSOFT_DRIVERS": "null",
           "WGPU_BACKEND": "vulkan", "WGPU_ADAPTER_NAME": "NVIDIA", "TBG_CAMERA_TRACE": str(trace),
           "RUST_LOG": "bevy_render::renderer=info,tbg_world_client=warn"}
    env.pop("WAYLAND_DISPLAY", None)
    marks = []
    video = keys = None
    with (out / "client.log").open("w") as log:
        client = await asyncio.create_subprocess_exec(
            str(args.client), "--connect", endpoint, "--token-file", str(key), "--asset-root", str(args.assets),
            env=env, stdout=log, stderr=log)
        try:
            began = time.monotonic()
            while time.monotonic() - began < 60:
                row = last_row(trace)
                if row and row.get("region") and row.get("crowns", 0) > 0:
                    break
                if client.returncode is not None:
                    raise RuntimeError("the client exited early")
                await asyncio.sleep(0.2)
            geometry = await asyncio.to_thread(
                subprocess.check_output,
                [sys.executable, str(REPO / "scripts/origins-profile-window.py"), "1920x1080"], env=env)
            window = int(re.search(rb"Window id: (0x[\da-f]+)", geometry)[1].decode(), 16)
            keys = Keys(display, window)
            await asyncio.sleep(3.0)
            video = recorder(display, window, args.fps, args.seconds + 2, out / "walk.mp4")
            await walk(keys, trace, args.seconds, marks)
            await asyncio.to_thread(video.wait, 30)
        finally:
            if keys:
                keys.close()
            if video is not None and video.poll() is None:
                video.terminate()
            client.terminate()
            await client.wait()
    (out / "marks.json").write_text(json.dumps(marks) + "\n")
    rows = [json.loads(r) for r in trace.read_text().splitlines()]
    fades = [r["faded"] for r in rows]
    print(f"{len(rows)} trace rows, max faded crowns {max(fades or [0])}, {len(marks)} phase changes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--client", type=Path, required=True)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--control", type=Path, required=True)
    parser.add_argument("--key", type=int, default=1)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--seconds", type=int, default=40)
    parser.add_argument("--fps", type=int, default=30)
    asyncio.run(run(parser.parse_args()))
