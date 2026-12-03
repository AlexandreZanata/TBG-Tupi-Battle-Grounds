#!/usr/bin/env python3
"""Sample where a child's named thread spends its time, without perf or root.

`sample()` must run in the process that started the client: Yama's default
ptrace scope only lets an ancestor attach. About 100 times a second it stops
the thread, records the instruction pointer and scans the top of the stack for
return addresses inside executable mappings. The stack scan is a heuristic:
it can include stale addresses, so read "mentions" as evidence of the calling
subsystem, not as an exact call chain.

    origins-thread-sampler.py SAMPLES.json CLIENT_BINARY     # print the summary
"""

import bisect
import collections
import ctypes
import json
import os
import subprocess
import sys
import time

SEIZE, INTERRUPT, GETREGS, CONT, DETACH, WALL = 0x4206, 0x4207, 12, 7, 17, 0x40000000
RIP, RSP = 16, 19
SUBSYSTEMS = ["surface_present", "Queue>::submit", "extract", "RenderGraph", "prepare", "queue_"]


def executable_maps(pid):
    """Executable ranges and the load bias of each mapped file."""
    ranges, bias = [], {}
    for line in open(f"/proc/{pid}/maps"):
        parts = line.split()
        if len(parts) < 6:
            continue
        low, high = (int(value, 16) for value in parts[0].split("-"))
        bias.setdefault(parts[5], low - int(parts[2], 16))
        if "x" in parts[1]:
            ranges.append((low, high, parts[5]))
    return sorted(ranges), bias


def sample(pid, thread_name, seconds, output):
    """Sample every thread called `thread_name` round-robin and write the raw frames."""
    libc = ctypes.CDLL("libc.so.6", use_errno=True)
    libc.ptrace.argtypes = [ctypes.c_long, ctypes.c_long, ctypes.c_void_p, ctypes.c_void_p]
    libc.ptrace.restype = ctypes.c_long
    named = [int(task) for task in os.listdir(f"/proc/{pid}/task")
             if open(f"/proc/{pid}/task/{task}/comm").read().strip() == thread_name]
    threads = [task for task in named if libc.ptrace(SEIZE, task, None, None) == 0]
    if not threads:
        raise OSError(ctypes.get_errno(), f"could not attach to a thread named {thread_name!r}")
    ranges, bias = executable_maps(pid)
    starts = [low for low, _, _ in ranges]

    def locate(address):
        index = bisect.bisect_right(starts, address) - 1
        if index >= 0 and address < ranges[index][1]:
            path = ranges[index][2]
            return path, address - bias[path]
        return None

    registers = (ctypes.c_ulong * 27)()
    samples, turn, end = [], 0, time.monotonic() + seconds
    try:
        with open(f"/proc/{pid}/mem", "rb", buffering=0) as memory:
            while time.monotonic() < end:
                task = threads[turn % len(threads)]
                turn += 1
                libc.ptrace(INTERRUPT, task, None, None)
                os.waitpid(task, WALL)
                libc.ptrace(GETREGS, task, None, ctypes.byref(registers))
                frames = [locate(registers[RIP]) or ("?", registers[RIP])]
                try:
                    memory.seek(registers[RSP])
                    for word in memoryview(memory.read(8 * 768)).cast("Q"):
                        hit = locate(word)
                        if hit:
                            frames.append(hit)
                        if len(frames) >= 48:
                            break
                except (OSError, ValueError):
                    pass
                samples.append(frames)
                libc.ptrace(CONT, task, None, None)
                time.sleep(0.009 / len(threads))
    finally:
        for task in threads:
            libc.ptrace(INTERRUPT, task, None, None)
            try:
                os.waitpid(task, WALL)
            except OSError:
                pass
            libc.ptrace(DETACH, task, None, None)
    with open(output, "w") as file:
        json.dump({"thread": thread_name, "threads": len(threads), "samples": samples}, file)


def symbolizer(binary):
    table = []
    listing = subprocess.check_output(["nm", "--defined-only", "-C", "-n", binary], text=True)
    for line in listing.splitlines():
        parts = line.split(" ", 2)
        if len(parts) == 3 and parts[1] in "tTwW":
            table.append((int(parts[0], 16), parts[2]))
    addresses = [address for address, _ in table]
    return lambda offset: table[max(bisect.bisect_right(addresses, offset) - 1, 0)][1]


def report(path, binary):
    data = json.load(open(path))
    samples, name = data["samples"], os.path.basename(binary)
    symbol = symbolizer(binary)
    total = len(samples)
    modules = collections.Counter(os.path.basename(str(frames[0][0])) for frames in samples)
    mentions = collections.Counter()
    for frames in samples:
        game = [symbol(offset) for module, offset in frames if os.path.basename(str(module)) == name]
        first = next((tag for tag in SUBSYSTEMS if any(tag in function for function in game)), "other")
        mentions[first] += 1
    print(f"{total} samples of {data['threads']} thread(s) named {data['thread']!r}")
    print("instruction pointer by module:")
    for module, count in modules.most_common(6):
        print(f"  {100 * count / total:5.1f}%  {module}")
    print("stack mentions (first match):")
    for tag, count in mentions.most_common():
        print(f"  {100 * count / total:5.1f}%  {tag}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: origins-thread-sampler.py SAMPLES.json CLIENT_BINARY")
    report(sys.argv[1], sys.argv[2])
