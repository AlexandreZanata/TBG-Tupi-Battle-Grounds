"""A fixture-only private socket relay that selectively interrupts one deployment link."""

import asyncio


class FaultLink:
    def __init__(self, target):
        self.target = target
        self.reject_second_resume = False
        self.discard_activate_ack = False
        self.first_resume = asyncio.Event()
        self.accepted = 0
        self.drop_attached = False
        self.rejected_activation = False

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
                length = await dst.readexactly(4)
                body = await dst.readexactly(int.from_bytes(length, "big"))
                if body == bytes([0x92]):
                    self.discard_activate_ack = False
                else:
                    assert body[0] == 0x84
                    self.rejected_activation = True
                    write_src.write(length + body)
                    await write_src.drain()
                return
            if frame[0] == 2 and self.drop_attached:
                self.drop_attached = False
                length = await dst.readexactly(4)
                body = await dst.readexactly(int.from_bytes(length, "big"))
                assert body[0] == 0x81
                other.close()
                await other.wait_closed()
                await asyncio.sleep(0.05)
                write_src.write(length + body)
                await write_src.drain()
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
