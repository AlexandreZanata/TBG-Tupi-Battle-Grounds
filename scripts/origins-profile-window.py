#!/usr/bin/env python3
"""Resize the game window on a private Xvfb display and log actual capture geometry."""

import ctypes
import os
import re
import subprocess
import sys
import time

size = sys.argv[1] if len(sys.argv) == 2 else "1920x1080"
if size not in {"1920x1080", "1280x720"}:
    sys.exit("supported capture sizes are 1920x1080 and 1280x720")
width, height = map(int, size.split("x"))
display = os.environ["DISPLAY"]
private_sway = display == os.environ.get("TBG_PRIVATE_SWAY_DISPLAY")
if not private_sway and not re.fullmatch(r":(?:9\d|[1-9]\d{2,})(?:\.\d+)?", display):
    sys.exit("a private local Xvfb display numbered 90 or above is required")

x11 = ctypes.CDLL("libX11.so.6")
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XOpenDisplay.restype = ctypes.c_void_p
connection = x11.XOpenDisplay(display.encode())
if not connection:
    sys.exit("could not connect to Xvfb")
x11.XResizeWindow.argtypes = [
    ctypes.c_void_p,
    ctypes.c_ulong,
    ctypes.c_uint,
    ctypes.c_uint,
]
x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
for _ in range(150):
    tree = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
    window = re.search(r'(0x[\da-f]+) "TBG Origins[^"]*"', tree, re.IGNORECASE)
    if window:
        x11.XResizeWindow(connection, int(window[1], 16), width, height)
        x11.XSync(connection, 0)
        geometry = subprocess.check_output(["xwininfo", "-id", window[1]], text=True)
        print(geometry)
        if re.search(rf"Width:\s+{width}\b", geometry) and re.search(
            rf"Height:\s+{height}\b", geometry
        ):
            sys.exit(0)
    time.sleep(0.15)
sys.exit(f"could not verify a {size} game window")
