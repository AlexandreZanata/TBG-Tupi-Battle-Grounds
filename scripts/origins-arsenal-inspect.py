#!/usr/bin/env python3
"""Keep a fresh fixture account visible while its observer opens the real follow plate."""

import asyncio
import importlib.util
import re
import sys
from itertools import cycle
from pathlib import Path
from types import SimpleNamespace

spec = importlib.util.spec_from_file_location(
    "game", Path(__file__).with_name("origins-farmer-contract.py")
)
game = importlib.util.module_from_spec(spec)
spec.loader.exec_module(game)


async def main(endpoint, key, content):
    if not re.fullmatch(r"ws://127\.0\.0\.1:\d+/ws", endpoint):
        raise ValueError("the inspector fixture requires a disposable loopback session")
    peer = game.Game()
    await peer.connect(
        Path(key), SimpleNamespace(endpoint=endpoint, content=Path(content))
    )
    try:
        await peer.go([(320, 300)])
        for slot in cycle((3, 4, 5)):
            seq = await peer.send(7, bytes([slot]))
            async with asyncio.timeout(5):
                while seq not in peer.receipts:
                    await peer.snapshot()
            if peer.receipts.pop(seq) != 0:
                raise RuntimeError(f"slot {slot} was rejected")
            stop = peer.tick + 31
            while peer.tick < stop:
                await peer.snapshot()
    finally:
        await peer.ws.close()


if __name__ == "__main__":
    asyncio.run(main(*sys.argv[1:]))
