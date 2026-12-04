#!/usr/bin/env python3
"""Send keys and clicks to the game window on a private display (ECO02 demo capture).

usage: origins-market-input.py key g|Tab|Escape ...
       origins-market-input.py click X Y
       origins-market-input.py rclick [X Y]
       origins-market-input.py move DX DY [STEPS]   (relative, for first-person look)
       origins-market-input.py hold SECONDS         (hold the left button where it is)
"""

import ctypes
import os
import re
import sys
import time

KEYSYMS = {"Tab": 0xFF09, "Escape": 0xFF1B, "Return": 0xFF0D}


def display():
    name = os.environ.get("DISPLAY", "")
    if name != os.environ.get("TBG_PRIVATE_SWAY_DISPLAY") or not re.fullmatch(r":\d+", name):
        sys.exit("run on the private display only (TBG_PRIVATE_SWAY_DISPLAY)")
    x = ctypes.CDLL("libX11.so.6")
    x.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x.XOpenDisplay.restype = ctypes.c_void_p
    x.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
    x.XKeysymToKeycode.restype = ctypes.c_uint
    x.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    x.XCloseDisplay.argtypes = [ctypes.c_void_p]
    t = ctypes.CDLL("libXtst.so.6")
    for name_ in ("XTestFakeKeyEvent", "XTestFakeButtonEvent"):
        getattr(t, name_).argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
    t.XTestFakeMotionEvent.argtypes = [
        ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong,
    ]
    t.XTestFakeRelativeMotionEvent.argtypes = [
        ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_ulong,
    ]
    d = x.XOpenDisplay(name.encode())
    if not d:
        sys.exit("private display unavailable")
    return x, t, d


def main(args):
    x, t, d = display()
    if args[0] == "key":
        for key in args[1:]:
            code = x.XKeysymToKeycode(d, KEYSYMS.get(key, ord(key[0])))
            t.XTestFakeKeyEvent(d, code, 1, 0)
            t.XTestFakeKeyEvent(d, code, 0, 80)
            x.XSync(d, 0)
            time.sleep(0.35)
    elif args[0] in ("click", "rclick"):
        button = 1 if args[0] == "click" else 3
        # Without coordinates the click lands where the pointer is (a captured first-person view).
        if len(args) > 2:
            t.XTestFakeMotionEvent(d, -1, int(args[1]), int(args[2]), 0)
            x.XSync(d, 0)
            time.sleep(0.25)
        t.XTestFakeButtonEvent(d, button, 1, 0)
        t.XTestFakeButtonEvent(d, button, 0, 90)
        x.XSync(d, 0)
    elif args[0] == "move":
        steps = int(args[3]) if len(args) > 3 else 10
        for _ in range(steps):
            t.XTestFakeRelativeMotionEvent(d, int(args[1]) // steps, int(args[2]) // steps, 0)
            x.XSync(d, 0)
            time.sleep(0.016)
    elif args[0] == "hold":
        t.XTestFakeButtonEvent(d, 1, 1, 0)
        x.XSync(d, 0)
        time.sleep(float(args[1]))
        t.XTestFakeButtonEvent(d, 1, 0, 0)
        x.XSync(d, 0)
    else:
        sys.exit(__doc__)
    x.XCloseDisplay(d)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
