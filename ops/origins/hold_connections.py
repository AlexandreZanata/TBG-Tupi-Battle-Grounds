#!/usr/bin/env python3
"""Hold loopback HTTP upgrades and account requests until one authoritative listener is ready."""

import argparse
import asyncio
from pathlib import Path

RETRY = b"HTTP/1.1 503 Service Unavailable\r\nRetry-After: 2\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"


async def pipe(reader, writer):
    while data := await reader.read(32768):
        writer.write(data)
        await writer.drain()
    if writer.can_write_eof():
        writer.write_eof()


class Bridge:
    def __init__(self, upstream, pass_file):
        self.upstream = upstream
        self.pass_file = pass_file
        self.pending = 0

    async def connect_when_ready(self, reader):
        while not self.pass_file.is_file():
            if reader.at_eof():
                return None, None
            await asyncio.sleep(0.025)
        return await asyncio.open_connection("127.0.0.1", self.upstream)

    async def handle(self, reader, writer):
        upstream = None
        tasks = []
        try:
            if self.pending >= 128:
                writer.write(RETRY)
                await writer.drain()
                return
            self.pending += 1
            try:
                peer, upstream = await asyncio.wait_for(self.connect_when_ready(reader), timeout=20)
                if upstream is None:
                    return
            finally:
                self.pending -= 1
            tasks = [asyncio.create_task(pipe(reader, upstream)), asyncio.create_task(pipe(peer, writer))]
            await asyncio.gather(*tasks)
        except (TimeoutError, OSError, asyncio.IncompleteReadError):
            if upstream is None and not writer.is_closing():
                writer.write(RETRY)
        finally:
            for task in tasks:
                task.cancel()
            if upstream:
                upstream.close()
            writer.close()


async def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--listen", type=int, required=True)
    args.add_argument("--upstream", type=int, required=True)
    args.add_argument("--pass-file", type=Path, required=True)
    opt = args.parse_args()
    bridge = Bridge(opt.upstream, opt.pass_file)
    listener = await asyncio.start_server(bridge.handle, "127.0.0.1", opt.listen, limit=32768, backlog=128)
    async with listener:
        await listener.serve_forever()


if __name__ == "__main__":
    asyncio.run(main())
