#!/usr/bin/env python3
"""Place a real player at each farmer and capture the ordinary Linux trade panel."""

import asyncio
import ctypes
import importlib.util
import os
import re
import sys
from pathlib import Path
from types import SimpleNamespace

here = Path(__file__).parent
spec = importlib.util.spec_from_file_location(
    "farm_wire", here / "origins-farmer-contract.py"
)
wire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wire)


def open_panel(window):
    x = ctypes.CDLL("libX11.so.6")
    xt = ctypes.CDLL("libXtst.so.6")
    x.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x.XOpenDisplay.restype = ctypes.c_void_p
    x.XSetInputFocus.argtypes = [
        ctypes.c_void_p,
        ctypes.c_ulong,
        ctypes.c_int,
        ctypes.c_ulong,
    ]
    x.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
    x.XKeysymToKeycode.restype = ctypes.c_uint
    x.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    x.XCloseDisplay.argtypes = [ctypes.c_void_p]
    xt.XTestFakeKeyEvent.argtypes = [
        ctypes.c_void_p,
        ctypes.c_uint,
        ctypes.c_int,
        ctypes.c_ulong,
    ]
    d = x.XOpenDisplay(os.environ["DISPLAY"].encode())
    if not d:
        raise RuntimeError("private display failed")
    x.XSetInputFocus(d, int(window, 16), 1, 0)
    key = x.XKeysymToKeycode(d, ord("e"))
    xt.XTestFakeKeyEvent(d, key, 1, 0)
    xt.XTestFakeKeyEvent(d, key, 0, 200)
    x.XSync(d, 0)
    x.XCloseDisplay(d)


async def capture(label, args):
    with (args.output / (label + "-render.log")).open("w") as log:
        p = await asyncio.create_subprocess_exec(
            args.client,
            "--connect",
            args.endpoint,
            "--token-file",
            str(args.key),
            "--asset-root",
            args.assets,
            "--profile",
            "40",
            "--profile-report",
            str(args.output / (label + "-frames.json")),
            stdout=log,
            stderr=log,
        )
        try:
            resize = await asyncio.create_subprocess_exec(
                sys.executable,
                str(here / "origins-profile-window.py"),
                stdout=asyncio.subprocess.PIPE,
            )
            data, _ = await resize.communicate()
            w = re.search(rb"Window id: (0x[0-9a-f]+)", data)
            if resize.returncode or not w:
                raise RuntimeError("no game window")
            window = w[1].decode()
            (args.output / (label + "-geometry.txt")).write_bytes(data)
            await asyncio.sleep(7)
            await asyncio.to_thread(open_panel, window)
            await asyncio.sleep(1.3)
            shot = await asyncio.create_subprocess_exec(
                "import", "-window", window, str(args.output / (label + ".png"))
            )
            if await shot.wait():
                raise RuntimeError("framebuffer read failed")
        finally:
            if p.returncode is None:
                p.terminate()
                await p.wait()


async def run(args):
    routes = [
        ("01-iara", [(-1930, 650), (-1930, 1330), (-2510, 1905)]),
        ("02-bento", [(-1920, 1340), (-1270, 1510)]),
        ("03-rosa", [(-1910, 1340), (-1920, 885), (-1710, 825)]),
    ]
    os.environ["XDG_CONFIG_HOME"] = str(args.key.parent / "capture-config")
    os.environ.setdefault("TBG_LANG", "pt_br")
    for label, goals in routes:
        player = wire.Game()
        await player.connect(args.key, args)
        try:
            await player.go(goals)
            if label == "01-iara":
                quote = await player.command(1, 0, 0)
                await player.command(1, 2, quote["revision"])
        finally:
            await player.ws.close()
        await capture(label, args)


if __name__ == "__main__":
    endpoint, content, key, output, client, assets = sys.argv[1:]
    if not os.environ.get("DISPLAY") or not re.fullmatch(
        r"ws://127\.0\.0\.1:\d+/ws", endpoint
    ):
        sys.exit("a private display and disposable loopback fixture are required")
    asyncio.run(
        run(
            SimpleNamespace(
                endpoint=endpoint,
                content=Path(content),
                key=Path(key),
                output=Path(output),
                client=client,
                assets=assets,
            )
        )
    )
