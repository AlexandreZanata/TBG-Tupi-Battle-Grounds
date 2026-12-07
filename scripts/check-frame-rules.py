#!/usr/bin/env python3
"""Check the mechanical frame rules of docs/perf/RULES.md on the client sources.

A rule names a pattern that frame code must not contain and the files that may contain it,
each with its reason. A site outside that list fails the check, and so does a listed file
that no longer has the pattern, so the list stays true. Test code is not frame code: test
files are skipped, and so is a file's inline `#[cfg(test)]` module.

Usage: scripts/check-frame-rules.py [--list]
"""

from __future__ import annotations

import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCES = ROOT / "crates" / "tbg-world-client" / "src"


@dataclass(frozen=True)
class Rule:
    """One pattern frame code must not contain outside the listed files."""

    rule: str
    pattern: str
    advice: str
    scope: str = ""
    allowed: dict[str, str] = field(default_factory=dict)


DIAGNOSTIC = "diagnostic capture, off unless its environment variable or flag is set"

RULES = (
    Rule(
        rule="F1 in-order schedules",
        pattern=r"set_executor\(|set_executor_kind\(|ExecutorKind::",
        advice="schedules get their executor from perf/executor.rs (ADR-0059)",
        allowed={
            "perf/executor.rs": "the one place that chooses how schedules run",
        },
    ),
    Rule(
        rule="F4 one frame clock",
        pattern=r"\bInstant::now\b|\bSystemTime::now\b",
        advice="frame code reads `Time`, `Time<Fixed>` or `Session::frame_time`",
        allowed={
            "game/mod.rs": "starts the session clock that `Session::frame_time` reads",
            "game/transport/native.rs": "network deadlines on the transport thread",
            "game/transport/web.rs": "network deadlines and arrival stamps of the transport",
            "game/transport/browser_inbox.rs": "arrival stamps of the browser transport",
            "game/audio/native_playback.rs": "stamps a cue so a late decode stays silent",
            "game/customization.rs": "wall time inside a UUIDv7 operation identity (ADR-0055)",
            "game/chronicles/clock.rs": "one startup read anchors contract countdowns (ADR-0067)",
            "launcher/onboarding/creator/state.rs": "wall time seeds the creator's random look",
            "game/ik/mod.rs": "times the system for the F8 motion overlay",
            "game/riders/aim.rs": "times the system for the F8 motion overlay",
            "game/secondary_motion.rs": "times the system for the F8 motion overlay",
            "game/lab_motion.rs": "Asset Lab motion playback, not a play session",
            "game/sync/crowd_bench.rs": "ignored benchmark, compiled for tests only",
            "game/frame_timeline.rs": DIAGNOSTIC,
            "perf/system_trace.rs": DIAGNOSTIC,
            "profile.rs": DIAGNOSTIC,
        },
    ),
    Rule(
        rule="F5 nothing blocks the frame",
        pattern=r"\bthread::sleep\(|\bblock_on\(",
        advice="wait on a worker thread and hand the result back through a channel",
        allowed={
            "assets/surfaces/mod.rs": "registers one asset hook at startup",
            "game/audio/output_windows.rs": "the audio output thread paces itself",
            "game/transport/native.rs": "the transport thread runs its own runtime",
            "launcher/account.rs": "launcher credential file retry, outside a play session",
        },
    ),
    Rule(
        rule="F5 no file I/O in game systems",
        pattern=r"\bstd::fs::|\bfs::(read|write|read_to_string|create_dir_all|rename)\(|\bFile::(open|create)\(",
        advice="read through the asset server or `io_pool`, write from a worker thread",
        scope="game/",
        allowed={
            "game/audio/decode.rs": "manifest at startup, clips on the audio decode thread",
            "game/settings/storage.rs": "settings file: read at startup, written on a change",
            "game/settings/hardware/platform.rs": "hardware detection, once at startup",
            "game/presentation/mod.rs": "pose authoring override, only with TBG_PRESENTATION_DIR",
            "game/camera_mode/trace.rs": DIAGNOSTIC,
            "game/collision_capture.rs": DIAGNOSTIC,
            "game/frame_timeline.rs": DIAGNOSTIC,
            "game/lawless_capture.rs": DIAGNOSTIC,
            "game/motion_trace.rs": DIAGNOSTIC,
            "game/mp_capture.rs": DIAGNOSTIC,
            "game/tour.rs": DIAGNOSTIC,
            "game/transit/capture.rs": DIAGNOSTIC,
        },
    ),
)

TEST_FILE = re.compile(r"(^|/)(tests|[a-z0-9_]+_tests)\.rs$|(^|/)tests/")
TEST_ATTRIBUTE = re.compile(r"^\s*#\[cfg\(test\)\]")
INLINE_MODULE = re.compile(r"^\s*(pub(\([a-z:]+\))? )?mod [a-z0-9_]+ \{")


def frame_lines(path: Path):
    """Yield (number, text) for the lines of `path` that are not comments or test code."""
    lines = path.read_text(encoding="utf-8").splitlines()
    skip = False
    for number, line in enumerate(lines, start=1):
        if skip:
            # `#[cfg(test)] mod tests { ... }` ends the frame code; any other test-only item
            # is taken to be the one line after its attribute.
            if INLINE_MODULE.match(line):
                return
            skip = False
            continue
        if TEST_ATTRIBUTE.match(line):
            skip = True
            continue
        if line.lstrip().startswith("//"):
            continue
        yield number, line


def sites(rule: Rule) -> dict[str, list[tuple[int, str]]]:
    """Every file with a line that matches `rule`, by path relative to the client sources."""
    pattern = re.compile(rule.pattern)
    found: dict[str, list[tuple[int, str]]] = {}
    for path in sorted(SOURCES.rglob("*.rs")):
        relative = path.relative_to(SOURCES).as_posix()
        if TEST_FILE.search(relative) or not relative.startswith(rule.scope):
            continue
        hits = [(number, line.strip()) for number, line in frame_lines(path) if pattern.search(line)]
        if hits:
            found[relative] = hits
    return found


def main() -> int:
    listing = "--list" in sys.argv[1:]
    failures = 0
    for rule in RULES:
        found = sites(rule)
        if listing:
            for relative, hits in found.items():
                reason = rule.allowed.get(relative, "NOT LISTED")
                for number, line in hits:
                    print(f"{rule.rule}: {relative}:{number}: {line}  [{reason}]")
            continue
        for relative, hits in found.items():
            if relative in rule.allowed:
                continue
            for number, line in hits:
                failures += 1
                print(f"crates/tbg-world-client/src/{relative}:{number}: {rule.rule}: {line}")
                print(f"    {rule.advice}")
        for relative in rule.allowed:
            if relative not in found:
                failures += 1
                print(f"scripts/check-frame-rules.py: {rule.rule}: `{relative}` is listed but clean; remove it")
    if failures:
        print(f"{failures} frame rule failure(s); see docs/perf/RULES.md")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
