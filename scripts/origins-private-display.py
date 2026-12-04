#!/usr/bin/env python3
"""Run one command on a 144 Hz headless Sway output and its own Xwayland server."""

import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

CONFIG = """xwayland force
output HEADLESS-1 mode --custom 2048x1200@144Hz
seat seat0 fallback true
default_border none
for_window [shell="xwayland"] floating enable, border none
exec /bin/sh -c 'echo "$DISPLAY" > "$XDG_RUNTIME_DIR/private-display"'
"""


def private_endpoint(runtime, compositor):
    for _ in range(200):
        ipc = next(runtime.glob("sway-ipc*.sock"), None)
        endpoint = runtime / "private-display"
        if ipc and endpoint.is_file():
            display = endpoint.read_text().strip()
            if re.fullmatch(r":\d+", display) and display != os.environ.get("DISPLAY"):
                return ipc, display
        if compositor.poll() is not None:
            break
        time.sleep(0.05)
    raise RuntimeError("private compositor failed to provide an Xwayland display")


def run(command, runtime):
    env = os.environ.copy()
    for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "SWAYSOCK", "I3SOCK", "XAUTHORITY"):
        env.pop(name, None)
    env.update(XDG_RUNTIME_DIR=str(runtime), WLR_BACKENDS="headless", WLR_HEADLESS_OUTPUTS="1")
    config = runtime / "sway.conf"
    config.write_text(CONFIG)
    command_line = ["sway", "--unsupported-gpu", "-c", str(config)]
    if env.pop("TBG_PRIVATE_SWAY_DEBUG", "") == "1":
        command_line.append("-d")
    compositor = subprocess.Popen(command_line, env=env)
    try:
        ipc, display = private_endpoint(runtime, compositor)
        outputs = json.loads(subprocess.check_output(
            ["swaymsg", "-s", str(ipc), "-t", "get_outputs", "-r"], env=env
        ))
        if (len(outputs) != 1 or outputs[0]["name"] != "HEADLESS-1"
                or outputs[0]["current_mode"]["refresh"] != 144000):
            raise RuntimeError("a private 144 Hz output is required")
        env.update(DISPLAY=display, TBG_PRIVATE_SWAY_DISPLAY=display)
        modes = subprocess.check_output(["xrandr", "--current"], env=env, text=True)
        if "HEADLESS-1 connected" not in modes:
            raise RuntimeError("the game display does not belong to the headless compositor")
        print("Private Xwayland output:", outputs[0]["current_mode"], flush=True)
        return subprocess.run(command, env=env, check=False).returncode
    finally:
        compositor.terminate()
        try:
            compositor.wait(timeout=5)
        except subprocess.TimeoutExpired:
            compositor.kill()
            compositor.wait()


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: origins-private-display.py COMMAND [ARG...]")
    with tempfile.TemporaryDirectory(prefix="tbg-sway-") as directory:
        sys.exit(run(sys.argv[1:], Path(directory)))
