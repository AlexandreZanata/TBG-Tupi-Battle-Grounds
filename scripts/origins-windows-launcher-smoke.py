#!/usr/bin/env python3
"""Inspect account navigation and read-only update checks on a disposable Windows desktop installation."""
import argparse
import ctypes
from ctypes import wintypes as wt
import http.server
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
# Caption masks and click positions come from the same 1280 × 720 Linux client area.
REFERENCE = (1280, 720)
MIN_SIMILARITY = .81


def locate(bitmap, name, captions):
    """Read only the expected glyphs using a binary raster mask and Dice similarity."""
    data = bitmap.read_bytes()
    offset = struct.unpack_from("<I", data, 10)[0]
    width, height = struct.unpack_from("<ii", data, 18)
    channels = struct.unpack_from("<H", data, 28)[0] // 8
    if channels != 3 or width < 900 or height < 540:
        raise RuntimeError("Expected a positive-height 24-bit desktop bitmap of the launcher")
    stride = (width * channels + 3) & ~3
    model = captions[name]
    w, rows = model["width"], [int(row, 16) for row in model["rows"]]
    cx, cy = model["center"]
    cx += width // 2 - REFERENCE[0] // 2
    cy += height // 2 - REFERENCE[1] // 2
    left, right = cx - w // 2 - 22, cx - w // 2 + 22
    top, bottom = cy - len(rows) // 2 - 50, cy - len(rows) // 2 + 50
    mask, ink = (1 << w) - 1, sum(row.bit_count() for row in rows)
    strip = []
    for y in range(top, bottom + len(rows)):
        start = offset + (height - 1 - y) * stride + left * channels + 1
        line = data[start:start + (right - left + w) * channels:channels]
        strip.append(sum(1 << col for col, value in enumerate(line) if value > 112))
    best = (0., None)
    for y in range(bottom - top + 1):
        lines = strip[y:y + len(rows)]
        for x in range(right - left + 1):
            actual = [(line >> x) & mask for line in lines]
            common = sum((a & b).bit_count() for a, b in zip(rows, actual))
            score = 2 * common / (ink + sum(v.bit_count() for v in actual))
            if score > best[0]:
                best = score, (left + x + w // 2, top + y + len(rows) // 2)
    score, point = best
    if point and name in ("update", "up-to-date"):
        # Versions shift the centered text by a fraction of a pixel. Match ink on the same
        # scanline within one pixel as well as exact ink, preserving glyph height and spacing.
        x, y = point[0] - w // 2 - left, point[1] - len(rows) // 2 - top
        actual = [(line >> x) & mask for line in strip[y:y + len(rows)]]
        compatible = sum((a & (b | (b << 1) | (b >> 1))).bit_count()
                         + (b & (a | (a << 1) | (a >> 1))).bit_count() for a, b in zip(rows, actual))
        nearby = compatible / (ink + sum(v.bit_count() for v in actual))
        score = (score + nearby) / 2
    if name == "signup" and "signup-compact" in captions and score < MIN_SIMILARITY:
        # At 1024 × 576, the 13 px caption rasterizes to 10 physical pixels.
        # Use its independently captured Linux glyphs with the same acceptance score.
        return max(((score, point), locate(bitmap, "signup-compact", captions)), key=lambda result: result[0])
    return score, point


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


def capture(target, left, top, width, height, output_size):
    # Read exactly the game client rectangle; normalize DPI and the responsive UI scale to its reference size.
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
    """ % (width, height, left, top, *output_size)
    subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference='Stop';" + script],
                   env={**os.environ, "TBG_SMOKE_FRAME": str(target)}, check=True, timeout=12)


def arrange_window(user, window, cinematic):
    dpi = user.GetDpiForWindow(window) / 96.
    if not dpi:
        raise RuntimeError("Game window has no desktop DPI")
    screen_w, screen_h = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
    if cinematic:
        # The cinematic stage scales with the client area and uses a 16:9 reference.
        outer, inner = wt.RECT(), wt.RECT()
        user.GetWindowRect(window, ctypes.byref(outer))
        user.GetClientRect(window, ctypes.byref(inner))
        extra_w = outer.right - outer.left - inner.right
        extra_h = outer.bottom - outer.top - inner.bottom
        scale = min(dpi, (screen_w - extra_w) / REFERENCE[0], (screen_h - extra_h) / REFERENCE[1])
        width = round(REFERENCE[0] * scale) + extra_w
        height = round(REFERENCE[1] * scale) + extra_h
    else:
        # Shipped centered launchers use fixed logical glyph sizes and center offsets.
        width, height = min(1280, screen_w), min(740, screen_h)
    user.SetWindowPos(window, 0, 0, 0, width, height, 0x40)
    user.SetForegroundWindow(window)
    rect, origin = wt.RECT(), wt.POINT()
    user.GetClientRect(window, ctypes.byref(rect))
    user.ClientToScreen(window, ctypes.byref(origin))
    logical_w, logical_h = rect.right / dpi, rect.bottom / dpi
    if cinematic:
        if logical_w < 975 or logical_h < 548 or abs(logical_w / logical_h - REFERENCE[0] / REFERENCE[1]) > .005:
            raise RuntimeError("Desktop size or DPI does not fit the cinematic reference")
        output_size = REFERENCE
    else:
        if logical_w < 960 or logical_h < 600:
            raise RuntimeError("Desktop size or DPI does not fit the centered reference")
        output_size = round(logical_w), round(logical_h)
    return rect, origin, output_size


def inspect_pages(exe, evidence, cfg, env, pages, results, captions, cinematic):
    user = ctypes.windll.user32
    user.SetProcessDPIAware()
    user.FindWindowW.argtypes = [wt.LPCWSTR, wt.LPCWSTR]
    user.FindWindowW.restype = wt.HWND
    user.GetForegroundWindow.restype = wt.HWND
    user.SetForegroundWindow.argtypes = [wt.HWND]
    user.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.UINT]
    user.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
    user.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
    user.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
    user.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
    user.GetDpiForWindow.argtypes = [wt.HWND]
    user.GetWindowThreadProcessId.argtypes = [wt.HWND, ctypes.POINTER(wt.DWORD)]
    with subprocess.Popen([exe], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as app:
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
            rect, origin, output_size = arrange_window(user, window, cinematic)
            time.sleep(2)
            for name in pages:
                frame = Path(cfg) / "frame.bmp"
                for _ in range(10 if name=="up-to-date" else 4):
                    if user.GetForegroundWindow() != window:
                        raise RuntimeError("Game window is outside the interactive foreground")
                    capture(frame, origin.x, origin.y, rect.right, rect.bottom, output_size)
                    score, point = locate(frame, name, captions)
                    if score >= MIN_SIMILARITY:
                        break
                    time.sleep(.4)
                else:
                    if user.GetForegroundWindow() == window:
                        shutil.copyfile(frame, evidence / ("unverified-" + name + ".bmp"))
                    raise RuntimeError(f"Unverified caption '{name}', mask similarity {score:.3f}")
                if user.GetForegroundWindow() != window:
                    raise RuntimeError("Game window lost foreground during capture")
                shutil.copyfile(frame, evidence / (name + ".bmp"))
                print(f"Recognized {name} ({score:.3f})", flush=True)
                results.append({"caption": name, "similarity": round(score, 4), "process": app.pid})
                if name in ("account", "signup", "update"):
                    user.SetCursorPos(origin.x + round(point[0] * rect.right / output_size[0]), origin.y + round(point[1] * rect.bottom / output_size[1]))
                    time.sleep(.12)
                    user.mouse_event(2, 0, 0, 0, 0)
                    time.sleep(.09)
                    user.mouse_event(4, 0, 0, 0, 0)
                    time.sleep(.5)
        finally:
            if app.poll() is None:
                app.terminate()


def smoke(exe, evidence, cfg, service, published):
    if published:
        package = exe.parent.parent
        version = (package / "RELEASE").read_text(encoding="utf-8-sig").strip()
        if f"version {version}" not in (package / "VERSION").read_text(encoding="utf-8-sig").splitlines():
            raise RuntimeError("The published release markers disagree")
        asset_root = package / "assets"
    else:
        # The pre-release build has no adjacent package markers yet.
        package = Path(cfg) / "test-package"
        (package / "bin").mkdir(parents=True)
        staged = package / "bin" / "tbg-world-client.exe"
        try:
            os.link(exe, staged)
        except OSError:
            shutil.copyfile(exe, staged)
        exe = staged
        asset_root = ROOT / "assets"
        (package / "assets").mkdir()
        shutil.copyfile(asset_root / "registry.json", package / "assets/registry.json")
        version = "999.0.0"
        (package / "VERSION").write_text(f"version {version}\nsource " + "1" * 40 + "\n")
        (package / "RELEASE").write_text(version + "\n")
    env = {**os.environ, "TBG_ASSET_ROOT": str(asset_root), "APPDATA": cfg,
           "TBG_ORIGINS_SERVER": f"ws://127.0.0.1:{service.server_port}/ws", "TBG_LANG": "en_US"}
    cinematic = not published or (asset_root / "branding/logo_menu.png").is_file()
    reference = "cinematic" if cinematic else "centered"
    source = "origins-launcher-captions.json" if cinematic else "origins-launcher-centered-captions.json"
    captions = json.loads((ROOT / "scripts" / source).read_text())
    print(f"Checking {version} against the {reference} launcher reference", flush=True)
    results = []
    try:
        inspect_pages(exe, evidence, cfg, env, ("account", "signup", "signup-title"), results, captions, cinematic)
        # The update button is on Home. Start the same executable fresh to avoid relying on timed Back keystrokes.
        inspect_pages(exe, evidence, cfg, env, ("update", "up-to-date"), results, captions, cinematic)
    finally:
        (evidence / "recognition.json").write_text(json.dumps({"version": version, "reference": reference, "pages": results}, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--published", action="store_true", help="Use the extracted release and its real assets and version")
    args = parser.parse_args()
    args.evidence.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as cfg, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as service:
        threading.Thread(target=service.serve_forever, daemon=True).start()
        try:
            smoke(args.exe.resolve(), args.evidence.resolve(), cfg, service, args.published)
            print("Windows native account navigation and read-only GitHub release check visually verified")
        finally:
            service.shutdown()
