#!/usr/bin/env python3
"""Submit one bounded rollout operation to the local service-owned control socket."""

import argparse
import socket
import sys


def invoke(path, command):
    with socket.socket(socket.AF_UNIX) as control:
        control.settimeout(15)
        control.connect(path)
        control.sendall((command + "\n").encode())
        with control.makefile("rb") as reader:
            reply = reader.readline(512).decode("ascii").strip()
    print(reply, flush=True)
    return reply.startswith("OK ")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--socket", default="/run/tbg-origins-live/admin.sock")
    parser.add_argument(
        "operation", choices=["STATUS", "HOLD", "ABORT", "SWITCH", "COLD"]
    )
    parser.add_argument("slot", choices=["a", "b"], nargs="?")
    args = parser.parse_args()
    if (args.operation in ("SWITCH", "COLD")) != bool(args.slot):
        parser.error("SWITCH and COLD require a slot")
    try:
        sys.exit(
            0
            if invoke(args.socket, " ".join(filter(None, (args.operation, args.slot))))
            else 1
        )
    except (OSError, ValueError) as exc:
        sys.exit(str(exc))
