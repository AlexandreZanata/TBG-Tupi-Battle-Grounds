#!/usr/bin/env python3
"""Loopback TCP relay that delays each direction: origins-net-delay.py LISTEN_PORT TARGET_PORT DELAY_MS JITTER_MS [SEED].

Order is preserved per direction (TCP semantics): a chunk never overtakes an earlier one, so
jitter shows as bunching, like a real path. Loopback only.
"""
import asyncio, random, sys

async def pump(reader, writer, delay, jitter, rng):
    loop = asyncio.get_running_loop(); queue = asyncio.Queue(); last = 0.0
    async def drain():
        while True:
            due, data = await queue.get()
            if data is None:
                writer.close(); return
            wait = due - loop.time()
            if wait > 0: await asyncio.sleep(wait)
            writer.write(data); await writer.drain()
    task = asyncio.create_task(drain())
    try:
        while data := await reader.read(65536):
            due = max(loop.time() + (delay + rng.uniform(0, jitter)) / 1000, last); last = due
            queue.put_nowait((due, data))
    finally:
        queue.put_nowait((0, None)); await task

async def main():
    listen, target, delay, jitter = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])
    rng = random.Random(int(sys.argv[5]) if len(sys.argv) > 5 else 7)
    async def serve(reader, writer):
        try:
            up_r, up_w = await asyncio.open_connection("127.0.0.1", target)
        except OSError:
            writer.close(); return
        await asyncio.gather(pump(reader, up_w, delay, jitter, rng), pump(up_r, writer, delay, jitter, rng), return_exceptions=True)
    server = await asyncio.start_server(serve, "127.0.0.1", listen)
    async with server: await server.serve_forever()

asyncio.run(main())
