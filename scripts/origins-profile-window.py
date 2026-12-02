#!/usr/bin/env python3
"""Resize the game window on a private Xvfb display and log actual capture geometry."""

import ctypes
import os
import re
import subprocess
import sys
import time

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
        x11.XResizeWindow(connection, int(window[1], 16), 1920, 1080)
        x11.XSync(connection, 0)
        geometry = subprocess.check_output(["xwininfo", "-id", window[1]], text=True)
        print(geometry)
        if re.search(r"Width:\s+1920\b", geometry) and re.search(
            r"Height:\s+1080\b", geometry
        ):
            sys.exit(0)
    time.sleep(0.15)
sys.exit("could not verify a 1920x1080 game window")
