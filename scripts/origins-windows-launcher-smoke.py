#!/usr/bin/env python3
"""Inspect account navigation and read-only update checks on a disposable Windows desktop installation."""
import ctypes
from ctypes import wintypes as wt
import http.server
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
CAPTIONS = json.loads((ROOT / "scripts/origins-launcher-captions.json").read_text())
# Logical centers relative to the middle of a desktop window in the Linux reference.
CENTERS = {"account": (132, -26), "signup": (-101, 119), "signup-title": (-50, -231), "update": (131, 50), "up-to-date": (131, 50)}


def locate(bitmap, name):
    """Read only the expected glyphs using a binary raster mask and Dice similarity."""
    data = bitmap.read_bytes()
    offset = struct.unpack_from("<I", data, 10)[0]
    width, height = struct.unpack_from("<ii", data, 18)
    channels = struct.unpack_from("<H", data, 28)[0] // 8
    if channels != 3 or width < 900 or height <= 0:
        raise RuntimeError("Expected a positive-height 24-bit desktop bitmap")
    stride = (width * channels + 3) & ~3
    model = CAPTIONS[name]
    w, rows = model["width"], [int(row, 16) for row in model["rows"]]
    dx, dy = CENTERS[name]
    cx, cy = width // 2 + dx, height // 2 + dy
    left, right = cx - w // 2 - 22, cx - w // 2 + 22
    top, bottom = cy - len(rows) // 2 - 50, cy - len(rows) // 2 + 50
    mask, ink = (1 << w) - 1, sum(row.bit_count() for row in rows)
    strip = []
    for y in range(top, bottom + len(rows)):
        start = offset + (height - 1 - y) * stride + left * channels + 1
        line = data[start:start + (right - left + w) * channels:channels]
        strip.append(sum(1 << col for col, value in enumerate(line) if value > 112))
    best = (0., None)
    for y in range(bottom - top):
        lines = strip[y:y + len(rows)]
        for x in range(right - left):
            actual = [(line >> x) & mask for line in lines]
            common = sum((a & b).bit_count() for a, b in zip(rows, actual))
            score = 2 * common / (ink + sum(v.bit_count() for v in actual))
            if score > best[0]:
                best = score, (left + x + w // 2, top + y + len(rows) // 2)
    return best


class Fixture(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path != "/account/options":
            return self.send_error(404)
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(b'{"mail_available":true}')

    def log_message(self, *args):
        pass


def capture(target, left, top, width, height, dpi):
    # Read exactly the game client rectangle; normalize OS scaling to the reference's logical pixels.
    script = """
    Add-Type -AssemblyName System.Drawing
    $im=[Drawing.Bitmap]::new(%d,%d,[Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g=[Drawing.Graphics]::FromImage($im)
    $g.CopyFromScreen(%d,%d,0,0,$im.Size)
    $out=[Drawing.Bitmap]::new(%d,%d,[Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $d=[Drawing.Graphics]::FromImage($out)
    $d.DrawImage($im,0,0,$out.Width,$out.Height)
    $out.Save($env:TBG_SMOKE_FRAME,[Drawing.Imaging.ImageFormat]::Bmp)
    $d.Dispose();$out.Dispose();$g.Dispose();$im.Dispose()
    """ % (width, height, left, top, round(width / dpi), round(height / dpi))
    subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference='Stop';" + script],
                   env={**os.environ, "TBG_SMOKE_FRAME": str(target)}, check=True, timeout=12)


def smoke(exe, evidence, cfg, httpd):
    user = ctypes.windll.user32
    user.SetProcessDPIAware()
    user.FindWindowW.argtypes = [wt.LPCWSTR, wt.LPCWSTR]
    user.FindWindowW.restype = wt.HWND
    user.GetForegroundWindow.restype = wt.HWND
    user.SetForegroundWindow.argtypes = [wt.HWND]
    user.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.UINT]
    user.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
    user.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
    user.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
    user.GetDpiForWindow.argtypes = [wt.HWND]
    user.GetWindowThreadProcessId.argtypes = [wt.HWND, ctypes.POINTER(wt.DWORD)]
    env = {**os.environ, "TBG_ASSET_ROOT": str(ROOT / "assets"), "APPDATA": cfg,
           "TBG_ORIGINS_SERVER": f"ws://127.0.0.1:{httpd.server_port}/ws", "TBG_LANG": "en_US"}
    # Use the portable package layout without copying the artwork or touching the runner profile.
    package=Path(cfg) / "test-package"
    bin_dir=package / "bin"
    bin_dir.mkdir(parents=True)
    real_exe=bin_dir / "tbg-world-client.exe"
    try:
        os.link(exe,real_exe)
    except OSError:
        shutil.copyfile(exe,real_exe)
    (package/"assets").mkdir()
    shutil.copyfile(ROOT/"assets/registry.json",package/"assets/registry.json")
    (package/"VERSION").write_text("version 999.0.0\nsource "+"1"*40+"\n")
    (package/"RELEASE").write_text("999.0.0\n")
    with subprocess.Popen([real_exe], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as app:
        try:
            window = None
            for _ in range(80):
                window = user.FindWindowW(None, "TBG Origins")
                owner = wt.DWORD()
                if window:
                    user.GetWindowThreadProcessId(window, ctypes.byref(owner))
                if owner.value == app.pid:
                    break
                if app.poll() is not None:
                    break
                time.sleep(.2)
            if not window or owner.value != app.pid:
                raise RuntimeError("No rendered game window in the runner's desktop session")
            user.ShowWindow(window, 9)
            user.SetWindowPos(window, 0, 0, 0, min(1280, user.GetSystemMetrics(0)), min(740, user.GetSystemMetrics(1)), 0x40)
            user.SetForegroundWindow(window)
            origin, rect = wt.POINT(), wt.RECT()
            user.GetClientRect(window, ctypes.byref(rect))
            user.ClientToScreen(window, ctypes.byref(origin))
            dpi = user.GetDpiForWindow(window) / 96.
            if not dpi or rect.right / dpi < 960 or rect.bottom / dpi < 600:
                raise RuntimeError("Desktop size or DPI does not fit the reference")
            time.sleep(2)
            for name in ("account", "signup", "signup-title", "update", "up-to-date"):
                frame = Path(cfg) / "frame.bmp"
                for _ in range(10 if name=="up-to-date" else 4):
                    if user.GetForegroundWindow() != window:
                        raise RuntimeError("Game window is outside the interactive foreground")
                    capture(frame, origin.x, origin.y, rect.right, rect.bottom, dpi)
                    score, point = locate(frame, name)
                    if score >= .81:
                        break
                    time.sleep(.4)
                else:
                    raise RuntimeError(f"Unverified caption '{name}', mask similarity {score:.3f}")
                if user.GetForegroundWindow() != window:
                    raise RuntimeError("Game window lost foreground during capture")
                shutil.copyfile(frame, evidence / (name + ".bmp"))
                print(f"Recognized {name} ({score:.3f})", flush=True)
                if name == "signup-title":
                    for _ in range(2):
                        user.keybd_event(0x1B,0,0,0)
                        time.sleep(.08)
                        user.keybd_event(0x1B,0,2,0)
                        time.sleep(.23)
                if name in ("account", "signup", "update"):
                    user.SetCursorPos(origin.x + round(point[0] * dpi), origin.y + round(point[1] * dpi))
                    time.sleep(.12)
                    user.mouse_event(2, 0, 0, 0, 0)
                    time.sleep(.09)
                    user.mouse_event(4, 0, 0, 0, 0)
                    time.sleep(.5)
        finally:
            if app.poll() is None:
                app.terminate()


if __name__ == "__main__":
    evidence = Path(sys.argv[2]).resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as cfg, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as service:
        threading.Thread(target=service.serve_forever, daemon=True).start()
        try:
            smoke(str(Path(sys.argv[1]).resolve()), evidence, cfg, service)
            print("Windows native account navigation and read-only GitHub release check visually verified")
        finally:
            service.shutdown()
