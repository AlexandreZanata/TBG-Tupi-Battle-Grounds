#!/usr/bin/env python3
"""Drive the Origins client on a private X display and save native HUD screenshots.

usage: origins-hud-shots.py OUT_DIR CLIENT ASSET_ROOT COORD_DIR LANG KEY_INDEX [--park X,Z] STEP...

COORD_DIR is the control directory of `origins-frontier-fixture.sh ... tunnel` (game_port, N.key).
LANG is PtBr or EnUs. SHOT_SIZE selects 1920x1080 (default) or 1280x720.
STEP is one of  shot:NAME  key:CH[:HOLD]  special:KEYSYM_HEX  click:X,Y[:BUTTON]  move:X,Y  wait:SECONDS
"""
import asyncio, ctypes as C, hashlib, importlib.util, json, os, re, subprocess, sys, time
from pathlib import Path

import websockets

args = sys.argv[1:]
if len(args) < 6:
    sys.exit(__doc__)
out, client, assets, coord, lang, key_index = Path(args[0]), Path(args[1]), Path(args[2]), Path(args[3]), args[4], args[5]
repo = Path(__file__).resolve().parent.parent
steps = args[6:]
park_at = None
if steps and steps[0] == "--park":
    park_at = tuple(int(v) for v in steps[1].split(","))
    steps = steps[2:]
display = os.environ["DISPLAY"]
size = os.environ.get("SHOT_SIZE", "1920x1080")
if not re.fullmatch(r":(?:9\d|[1-9]\d{2,})", display):
    sys.exit("a private X display numbered 90 or above is required")
spec = importlib.util.spec_from_file_location("tour", repo / "scripts/origins-frontier-tour.py")
tour = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tour)


class Input:
    def __init__(self, window):
        self.x = C.CDLL("libX11.so.6")
        self.t = C.CDLL("libXtst.so.6")
        ptr, integer, ulong = C.c_void_p, C.c_int, C.c_ulong
        self.x.XOpenDisplay.argtypes = [C.c_char_p]
        self.x.XOpenDisplay.restype = ptr
        self.x.XKeysymToKeycode.argtypes = [ptr, ulong]
        self.x.XKeysymToKeycode.restype = C.c_uint
        self.x.XSetInputFocus.argtypes = [ptr, ulong, integer, ulong]
        self.x.XSync.argtypes = [ptr, integer]
        self.t.XTestFakeKeyEvent.argtypes = [ptr, C.c_uint, integer, ulong]
        self.t.XTestFakeMotionEvent.argtypes = [ptr, integer, integer, integer, ulong]
        self.t.XTestFakeButtonEvent.argtypes = [ptr, C.c_uint, integer, ulong]
        self.d = self.x.XOpenDisplay(display.encode())
        assert self.d
        self.x.XSetInputFocus(self.d, window, 1, 0)
        self.x.XSync(self.d, 0)

    async def keysym(self, sym, hold=0.12):
        code = self.x.XKeysymToKeycode(self.d, sym)
        self.t.XTestFakeKeyEvent(self.d, code, 1, 0)
        self.x.XSync(self.d, 0)
        await asyncio.sleep(hold)
        self.t.XTestFakeKeyEvent(self.d, code, 0, 0)
        self.x.XSync(self.d, 0)
        await asyncio.sleep(0.2)

    async def move(self, x, y):
        self.t.XTestFakeMotionEvent(self.d, -1, round(x), round(y), 0)
        self.x.XSync(self.d, 0)
        await asyncio.sleep(0.15)

    async def click(self, x, y, button=1):
        await self.move(x, y)
        self.t.XTestFakeButtonEvent(self.d, button, 1, 0)
        self.x.XSync(self.d, 0)
        await asyncio.sleep(0.11)
        self.t.XTestFakeButtonEvent(self.d, button, 0, 0)
        self.x.XSync(self.d, 0)
        await asyncio.sleep(0.2)


async def park(endpoint, key):
    catalog = hashlib.sha256((repo / "content/catalog.json").read_bytes()).digest()
    async with websockets.connect(endpoint, max_size=16384, ping_interval=None) as ws:
        w = tour.Session(ws, {"begins": [], "transfer_notices": []})
        await ws.send(tour.PREFIX + b"\x01\x00" + catalog + bytes.fromhex(key.read_text().strip()))
        await w.sample()
        await w.go((park_at[0], w.at[1]))
        await w.go(park_at)
        await w.steer(0, 0)
        await w.sample()
        print("parked", w.at, flush=True)


async def main():
    out.mkdir(parents=True, exist_ok=True)
    endpoint = "ws://127.0.0.1:" + (coord / "game_port").read_text().strip() + "/ws"
    key = coord / f"{key_index}.key"
    if park_at:
        await park(endpoint, key)
    env = {**os.environ, "XDG_CONFIG_HOME": str(out / "config"), "ALSOFT_DRIVERS": "null",
           "WGPU_BACKEND": "vulkan", "WGPU_ADAPTER_NAME": "NVIDIA", "RUST_LOG": "warn",
           "TBG_CAMERA_TRACE": str(out / "view.ndjson")}
    env.pop("WAYLAND_DISPLAY", None)
    settings = out / "config/tbg-origins/settings.json"
    settings.parent.mkdir(parents=True, exist_ok=True)
    settings.write_text(json.dumps({"language": lang, "muted": True, "master_volume": 0.0}))
    trace = out / "view.ndjson"
    trace.unlink(missing_ok=True)
    with (out / "client.log").open("w") as log:
        proc = await asyncio.create_subprocess_exec(
            str(client), "--connect", endpoint, "--token-file", str(key), "--asset-root", str(assets),
            env=env, stdout=log, stderr=log)
        try:
            geometry = await asyncio.to_thread(
                subprocess.check_output, [sys.executable, str(repo / "scripts/origins-profile-window.py"), size], env=env)
            pad = Input(int(re.search(rb"Window id: (0x[\da-f]+)", geometry)[1], 16))
            began = time.monotonic()
            while time.monotonic() - began < 45:
                if trace.exists():
                    rows = trace.read_text().splitlines()
                    if rows and json.loads(rows[-1]).get("region"):
                        break
                if proc.returncode is not None:
                    raise RuntimeError("client exited before the first snapshot")
                await asyncio.sleep(0.15)
            else:
                raise RuntimeError("the region never appeared")
            await asyncio.sleep(5)
            for step in steps:
                kind, _, value = step.partition(":")
                if kind == "shot":
                    await asyncio.sleep(0.5)
                    await asyncio.to_thread(subprocess.run, [
                        "ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "x11grab", "-draw_mouse", "0",
                        "-video_size", size, "-i", display, "-frames:v", "1", str(out / f"{value}.png")], check=True)
                elif kind == "key":
                    ch, _, hold = value.partition(":")
                    await pad.keysym(ord(ch), float(hold or 0.12))
                elif kind == "special":
                    await pad.keysym(int(value, 16))
                elif kind == "click":
                    point, _, button = value.partition(":")
                    x, y = (float(v) for v in point.split(","))
                    await pad.click(x, y, int(button or 1))
                elif kind == "move":
                    x, y = (float(v) for v in value.split(","))
                    await pad.move(x, y)
                elif kind == "wait":
                    await asyncio.sleep(float(value))
                else:
                    raise SystemExit(f"unknown step {step}")
        finally:
            if proc.returncode is None:
                proc.terminate()
                await proc.wait()


asyncio.run(main())
