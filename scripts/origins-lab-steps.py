#!/usr/bin/env python3
"""Timed keys, clicks and window shots on the fluidity lab's private display.

Meant as the lab's `--beside` command, to open panels with real input while a capture runs:

    origins-fluidity-lab.py run ... --beside "python3 scripts/origins-lab-steps.py \\
        wait:12 key:Escape key:o wait:1.5 shot:settings key:o key:m wait:1.5 shot:map"

steps:
  wait:S        sleep S seconds
  key:K         press a key (o, m, Escape, Tab, Return, ...); the first press focuses the window
  click:X,Y     left click at window coordinates
  shot:NAME     save the game window as $TBG_LAB_OUT/NAME.png
  keep:NAME     copy the client's settings file to $TBG_LAB_OUT/NAME.json
"""

import os
import re
import subprocess
import sys
import time
from pathlib import Path

INPUT = [sys.executable, str(Path(__file__).with_name("origins-market-input.py"))]
# Sway centres the 1920x1080 window on its 2048x1200 output although X reports it at (0, 0).
OFFSET = (64, 60)


def window():
    tree = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
    found = re.search(r'(0x[\da-f]+) "TBG Origins[^"]*"', tree, re.IGNORECASE)
    if not found:
        sys.exit("no game window on the private display")
    return found[1]


def main(steps):
    out = Path(os.environ["TBG_LAB_OUT"])
    for step in steps:
        kind, _, value = step.partition(":")
        print(time.strftime("%H:%M:%S"), step, flush=True)
        if kind == "wait":
            time.sleep(float(value))
        elif kind == "key":
            subprocess.run(INPUT + ["key", value], check=True)
        elif kind == "click":
            x, y = map(int, value.split(","))
            at = [str(x + OFFSET[0]), str(y + OFFSET[1])]
            subprocess.run(INPUT + ["click"] + at, check=True)
        elif kind == "shot":
            subprocess.run(["import", "-window", window(), str(out / f"{value}.png")], check=True)
        elif kind == "keep":
            stored = Path(os.environ["XDG_CONFIG_HOME"]) / "tbg-origins" / "settings.json"
            (out / f"{value}.json").write_text(stored.read_text())
        else:
            sys.exit(__doc__)


if __name__ == "__main__":
    if len(sys.argv) < 2 or "TBG_LAB_OUT" not in os.environ:
        sys.exit(__doc__)
    main(sys.argv[1:])
