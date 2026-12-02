#!/usr/bin/env python3
"""Verify new-SYN redirection and established WebSocket survival inside a fresh Linux network namespace.

Use unshare --user --map-root-user --net python3 THIS_FILE. The only interface must be lo.
The bridge uses a separate upstream port because the one-UID namespace cannot create a Caddy UID.
"""

import asyncio
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile

import websockets


async def echo(ws, name):
    async for _ in ws:
        await ws.send(name)


async def new_socket():
    return await websockets.connect("ws://127.0.0.1:8787/ws", open_timeout=4)


async def identify(ws):
    await ws.send("where")
    return await asyncio.wait_for(ws.recv(), 1)


async def main():
    mapping = Path("/proc/self/uid_map").read_text().split()
    if os.geteuid() != 0 or len(mapping) != 3 or mapping[0] != "0" or int(mapping[1]) == 0 or mapping[2] != "1":
        raise SystemExit("a one-UID rootless namespace is required")
    if socket.if_nameindex() != [(1, "lo")]:
        raise SystemExit("a dedicated rootless network namespace is required")
    subprocess.run(["ip", "link", "set", "lo", "up"], check=True)
    def change_route(action, state_dir):
        script = Path(__file__).resolve().parents[1] / "edge-admissions.sh"
        # Only UID 0 exists in this namespace. Supply that UID for Caddy and exercise
        # the unmodified production chain creation, validation and switching functions.
        shell = ('set -eu -o pipefail; id() { if [[ "$*" == "-u caddy" ]]; then echo 0; '
                 'else command id "$@"; fi; }; source "$1"; gate_dir="$2"; "$3"')
        subprocess.run(["bash", "-c", shell, "namespace-gate", str(script), str(state_dir), action], check=True)

    with tempfile.TemporaryDirectory() as tmp:
        flag = Path(tmp) / "pass"
        change_route("gate_routes", tmp)
        bridge = await asyncio.create_subprocess_exec(sys.executable,
            str(Path(__file__).resolve().parents[1] / "hold_connections.py"), "--listen", "18787",
            "--upstream", "19878", "--pass-file", str(flag))
        try:
            async with websockets.serve(lambda ws: echo(ws, "blue"), "127.0.0.1", 8787), \
                       websockets.serve(lambda ws: echo(ws, "ready"), "127.0.0.1", 19878):
                established = await new_socket()
                try:
                    assert await identify(established) == "blue"
                    change_route("gate_close",tmp)
                    await asyncio.sleep(.1)
                    pending = asyncio.create_task(new_socket())
                    await asyncio.sleep(.12)
                    assert not pending.done()
                    assert await identify(established) == "blue"
                    flag.touch()
                    held = await pending
                    try:
                        assert await identify(held) == "ready"
                        for _ in range(3):
                            assert await identify(established) == "blue"
                            assert await identify(held) == "ready"
                            await asyncio.sleep(.03)
                        change_route("gate_open",tmp)
                        assert await identify(held) == "ready"
                        assert await identify(established) == "blue"
                        direct = await new_socket()
                        try:
                            assert await identify(direct) == "blue"
                        finally:
                            await direct.close()
                    finally:
                        await held.close()
                finally:
                    await established.close()
        finally:
            bridge.terminate()
            await bridge.wait()
    print(json.dumps({"isolated_namespace":True, "old_ws_survived_hold_and_release":True,
                      "new_handshake_held_until_ready":True, "bridged_ws_survived_direct_route_restoration":True,
                      "direct_routing_restored":True},indent=2))


if __name__ == "__main__":
    asyncio.run(main())
