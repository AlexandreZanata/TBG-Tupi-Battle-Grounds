#!/usr/bin/env python3
"""Drive, profile and optionally record the Mount Stable reference route at 1920 x 1080.

The route is fixed: idle, mounted run east, reverse west, stop, dismount, walk
east, walk west, stop, mount again. A headless session first parks the rider
on the same cell, so every run frames the stable, the raptor and the rider
identically. Run it on a private display only:

    Xvfb :197 -screen 0 1920x1080x24 -nolisten tcp &          # software presentation
    DISPLAY=:197 scripts/origins-stable-route.py ...

    scripts/origins-private-display.py \\                      # GPU presentation
        scripts/origins-stable-route.py ...

CONTROL is the directory written by `origins-frontier-fixture.sh ... tunnel`
(game_port and N.key). The output directory receives the client profile
(frames.json), per-thread CPU and GPU samples (usage.json), the camera trace,
the input marks and, unless --no-record is given, route.mp4.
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
import threading
import time
from pathlib import Path

import websockets

REPO = Path(__file__).resolve().parent.parent
START_CM = (1390, -1060)
ROUTE_SECONDS = 8.6
RECORD_SECONDS = 11.0
SHIFT_L = 0xFFE1


def load(name):
    spec = importlib.util.spec_from_file_location(name, REPO / "scripts" / f"origins-{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Keys:
    """XTest key presses delivered to the focused game window."""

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

    async def key(self, symbol, hold=0.12):
        keysym = symbol if isinstance(symbol, int) else ord(symbol)
        code = self.x.XKeysymToKeycode(self.d, keysym)
        self.t.XTestFakeKeyEvent(self.d, code, 1, 0)
        self.x.XSync(self.d, 0)
        await asyncio.sleep(hold)
        self.t.XTestFakeKeyEvent(self.d, code, 0, 0)
        self.x.XSync(self.d, 0)
        await asyncio.sleep(0.15)

    def close(self):
        self.x.XCloseDisplay(self.d)


class Usage(threading.Thread):
    """CPU seconds per client thread and helper process, plus GPU load, over the route."""

    def __init__(self, processes, seconds, output):
        super().__init__(daemon=True)
        self.processes, self.seconds, self.output = processes, seconds, output
        self.tick = os.sysconf("SC_CLK_TCK")

    def cpu(self, path):
        try:
            fields = Path(path).read_text().rsplit(")", 1)[1].split()
            return (int(fields[11]) + int(fields[12])) / self.tick
        except OSError:
            return None

    def threads(self, pid):
        used = {}
        try:
            for task in os.listdir(f"/proc/{pid}/task"):
                name = Path(f"/proc/{pid}/task/{task}/comm").read_text().strip()
                seconds = self.cpu(f"/proc/{pid}/task/{task}/stat")
                if seconds is not None:
                    used[task] = (name, seconds)
        except OSError:
            pass
        return used

    @staticmethod
    def gpu():
        query = "utilization.gpu,power.draw,clocks.gr,memory.used,pstate"
        try:
            row = subprocess.check_output(
                ["nvidia-smi", f"--query-gpu={query}", "--format=csv,noheader,nounits"],
                text=True, timeout=3,
            ).strip().split(", ")
            return {"util_pct": float(row[0]), "power_w": float(row[1]), "clock_mhz": float(row[2]),
                    "total_vram_mib": float(row[3]), "pstate": row[4]}
        except (OSError, subprocess.SubprocessError, ValueError, IndexError):
            return None

    def run(self):
        began = time.monotonic()
        first = {label: (self.cpu(f"/proc/{pid}/stat"), self.threads(pid)) for label, pid in self.processes.items()}
        gpu = []
        while time.monotonic() - began < self.seconds:
            gpu.append(self.gpu())
            time.sleep(1.0)
        elapsed = time.monotonic() - began
        report = {"seconds": round(elapsed, 2), "gpu_samples": [g for g in gpu if g], "processes": {}}
        for label, pid in self.processes.items():
            before, before_threads = first[label]
            after = self.cpu(f"/proc/{pid}/stat")
            cores = None if None in (before, after) else round((after - before) / elapsed, 3)
            by_name = {}
            for task, (name, seconds) in self.threads(pid).items():
                by_name[name] = by_name.get(name, 0.0) + seconds - before_threads.get(task, (name, 0.0))[1]
            busiest = sorted(by_name.items(), key=lambda item: -item[1])[:8]
            report["processes"][label] = {
                "cpu_cores": cores,
                "threads_cpu_cores": {name: round(v / elapsed, 3) for name, v in busiest if v / elapsed >= 0.005},
            }
        self.output.write_text(json.dumps(report, indent=1) + "\n")


async def park(endpoint, key):
    """Walk a headless session to the start cell so the client opens on the reference framing."""
    tour = load("frontier-tour")
    catalog = hashlib.sha256((REPO / "content/catalog.json").read_bytes()).digest()
    async with websockets.connect(endpoint, max_size=16384, ping_interval=None) as ws:
        session = tour.Session(ws, {"begins": [], "transfer_notices": []})
        await ws.send(tour.PREFIX + b"\x01\x00" + catalog + bytes.fromhex(key.read_text().strip()))
        await session.sample()
        await session.go((START_CM[0], 0))
        await session.go(START_CM)
        for _ in range(12):
            delta = [target - at for target, at in zip(START_CM, session.at)]
            if math.hypot(*delta) < 12:
                break
            axis = max(range(2), key=lambda i: abs(delta[i]))
            step = [0, 0]
            step[axis] = 1 if delta[axis] > 0 else -1
            await session.steer(*step)
            await session.sample()
        await session.steer(0, 0)
        await session.sample()
        return {"position_cm": list(session.at), "mount": session.rows[session.own][2]}


async def visible(trace, client):
    """Wait until the camera trace reports the region and its tree crowns."""
    began = time.monotonic()
    while time.monotonic() - began < 45:
        rows = trace.read_text().splitlines() if trace.exists() else []
        if rows:
            last = json.loads(rows[-1])
            if last.get("region") and last.get("crowns", 0) > 0:
                return
        if client.returncode is not None:
            raise RuntimeError("the client exited before its first snapshot")
        await asyncio.sleep(0.12)
    raise RuntimeError("the stable did not become visible")


def recorder(display, compositor, window, fps, output):
    # A rootless Xwayland root holds no pixels, so the compositor path grabs the window itself.
    source = ["-window_id", window] if compositor else ["-video_size", "1920x1080"]
    return subprocess.Popen([
        "ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "x11grab", "-draw_mouse", "0", *source,
        "-framerate", str(fps), "-i", display, "-t", str(RECORD_SECONDS), "-an",
        "-c:v", "libx264", "-preset", "ultrafast", "-threads", "2", "-crf", "13", "-pix_fmt", "yuv420p",
        str(output),
    ])


async def ride(keys, marks):
    began = marks["record"] = time.monotonic()
    steps = [(1.45, "run_east", "d", 1.05), (0.23, "run_west", "a", 1.05), (0.45, "dismount", "f", 0.12),
             (0.92, "walk_east", "d", 0.87), (0.25, "walk_west", "a", 0.87)]
    for pause, name, symbol, hold in steps:
        await asyncio.sleep(pause)
        marks[name] = time.monotonic()
        await keys.key(symbol, hold)
    marks["stop"] = time.monotonic()
    # Mount again after the measured span so the same credential starts the next run mounted.
    await asyncio.sleep(0.9)
    marks["remount"] = time.monotonic()
    await keys.key("f")
    return {name: round(at - began, 3) for name, at in marks.items()}


async def run(args):
    display = os.environ["DISPLAY"]
    compositor = display == os.environ.get("TBG_PRIVATE_SWAY_DISPLAY")
    if not compositor and not re.fullmatch(r":(?:9\d|[1-9]\d{2,})", display):
        sys.exit("a private display is required: Xvfb numbered 90 or above, or origins-private-display.py")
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
           "RUST_LOG": "bevy_render::renderer=info,tbg_world_client=warn,"
                       "tbg_world_client::game::scene::antialias=info"}
    env.pop("WAYLAND_DISPLAY", None)
    with (out / "client.log").open("w") as log:
        client = await asyncio.create_subprocess_exec(
            str(args.client), "--connect", endpoint, "--token-file", str(key), "--asset-root", str(args.assets),
            "--profile", "15", "--profile-report", str(out / "frames.json"), env=env, stdout=log, stderr=log)
        video = keys = None
        try:
            geometry = await asyncio.to_thread(
                subprocess.check_output, [sys.executable, str(REPO / "scripts/origins-profile-window.py"), "1920x1080"],
                env=env)
            (out / "geometry.txt").write_bytes(geometry)
            window = re.search(rb"Window id: (0x[\da-f]+)", geometry)[1].decode()
            keys = Keys(display, int(window, 16))
            await visible(trace, client)
            # The compositor path drops the first synthetic key after focus; spend it on Shift.
            await asyncio.sleep(1.0)
            await keys.key(SHIFT_L)
            await asyncio.sleep(2.73)
            watched = {"client": client.pid}
            if not args.no_record:
                video = recorder(display, compositor, window, args.record_fps, out / "route.mp4")
                watched["recorder"] = video.pid
            usage = Usage(watched, ROUTE_SECONDS, out / "usage.json")
            usage.start()
            stacks = None
            if args.sample_thread:
                sampler = load("thread-sampler")
                stacks = asyncio.create_task(asyncio.to_thread(
                    sampler.sample, client.pid, args.sample_thread, ROUTE_SECONDS - 0.2, out / "stack-samples.json"))
            marks = await ride(keys, {})
            east = max((json.loads(row).get("actor") or [0])[0] for row in trace.read_text().splitlines())
            if east < start["position_cm"][0] + 200:
                raise RuntimeError(f"the mounted run east was not observed (largest x {east} cm)")
            (out / "marks.json").write_text(json.dumps(marks) + "\n")
            await asyncio.to_thread(usage.join, 15)
            if stacks is not None:
                await stacks
            if video is not None and await asyncio.to_thread(video.wait, 20):
                raise RuntimeError("the screen recording failed")
            await asyncio.wait_for(client.wait(), 25)
            if client.returncode or not (out / "frames.json").is_file():
                raise RuntimeError(f"the profile failed with status {client.returncode}")
        finally:
            if keys:
                keys.close()
            if video is not None and video.poll() is None:
                video.terminate()
                video.wait()
            if client.returncode is None:
                client.terminate()
                await client.wait()
    summarize(out)


def summarize(out):
    report = json.loads((out / "frames.json").read_text())
    frames, update = report["frames"], report["main_world_update"]
    gpu = {k.split("/")[1]: v for k, v in report["render_passes"].items() if k.endswith("elapsed_gpu")}
    images = report["gpu_image_assets"]
    print(f"{out.name}: {frames['mean_fps']:.2f} FPS, frame p50 {frames['frame_ms_p50']:.2f} "
          f"p95 {frames['frame_ms_p95']:.2f} p99 {frames['frame_ms_p99']:.2f} ms over {frames['frames']} frames")
    print(f"  main-world update p50 {update['frame_ms_p50']:.2f} p95 {update['frame_ms_p95']:.2f} ms; "
          f"GPU passes {sum(gpu.values()):.2f} ms; resident images {images['descriptor_bytes'] / 2**20:.2f} MiB "
          f"in {images['unique_textures']} textures")
    usage = json.loads((out / "usage.json").read_text())
    samples = usage["gpu_samples"]
    if samples:
        mean = lambda field: sum(s[field] for s in samples) / len(samples)
        print(f"  GPU {mean('util_pct'):.0f}% busy at {mean('clock_mhz'):.0f} MHz, {mean('power_w'):.0f} W")
    for label, process in usage["processes"].items():
        print(f"  {label}: {process['cpu_cores']} cores {process['threads_cpu_cores']}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--client", type=Path, required=True, help="release tbg-world-client")
    parser.add_argument("--assets", type=Path, required=True, help="asset root holding registry.json")
    parser.add_argument("--control", type=Path, required=True, help="fixture control directory")
    parser.add_argument("--key", type=int, default=0, help="credential index in the control directory")
    parser.add_argument("--out", type=Path, required=True, help="evidence directory for this run")
    parser.add_argument("--no-record", action="store_true", help="same inputs and timing without a recorder")
    parser.add_argument("--record-fps", type=int, default=60, choices=(30, 60))
    parser.add_argument("--sample-thread", default="", help="client thread name to sample, e.g. 'Render thread'")
    asyncio.run(run(parser.parse_args()))
