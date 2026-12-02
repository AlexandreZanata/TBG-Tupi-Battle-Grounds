"""A fixture-only private socket relay that selectively interrupts one deployment link."""

import asyncio


class FaultLink:
    def __init__(self, target):
        self.target = target
        self.reject_second_resume = False
        self.discard_activate_ack = False
        self.first_resume = asyncio.Event()
        self.accepted = 0

    async def handle(self, src, write_src):
        other = None
        jobs = []
        try:
            header = await src.readexactly(4)
            size = int.from_bytes(header, "big")
            if not 1 <= size <= 16384:
                return
            frame = await src.readexactly(size)
            if frame[0] == 2 and self.reject_second_resume:
                self.accepted += 1
                if self.accepted == 2:
                    await self.first_resume.wait()
                    write_src.write(b"\0\0\0\2\x84\3")
                    await write_src.drain()
                    return
            dst, other = await asyncio.open_unix_connection(self.target)
            other.write(header + frame)
            await other.drain()
            if frame[0] == 0x13 and self.discard_activate_ack:
                self.discard_activate_ack = False
                assert await dst.readexactly(5) == b"\0\0\0\1\x92"
                return
            if frame[0] == 2 and self.reject_second_resume:
                length = await dst.readexactly(4)
                body = await dst.readexactly(int.from_bytes(length, "big"))
                assert body[0] == 0x81
                write_src.write(length + body)
                await write_src.drain()
                self.first_resume.set()

            async def copy(reader, writer):
                while data := await reader.read(8192):
                    writer.write(data)
                    await writer.drain()

            jobs = [
                asyncio.create_task(copy(src, other)),
                asyncio.create_task(copy(dst, write_src)),
            ]
            await asyncio.wait(jobs, return_when=asyncio.FIRST_COMPLETED)
        except (OSError, asyncio.IncompleteReadError):
            pass
        finally:
            for job in jobs:
                job.cancel()
            await asyncio.gather(*jobs, return_exceptions=True)
            for writer in (write_src, other):
                if writer:
                    writer.close()
