#!/usr/bin/env python3
"""Fail the required `check` status unless every Origins CI lane succeeded.

A skipped or cancelled lane must never turn the required check green.
"""

import json
import os
import sys

REQUIRED = frozenset({"quality", "core", "server"})


def failures(needs):
    if not isinstance(needs, dict) or set(needs) != REQUIRED:
        return ["required CI lane set is missing or unexpected"]
    failed = []
    for name in sorted(REQUIRED):
        lane = needs[name]
        result = lane.get("result") if isinstance(lane, dict) else None
        if result != "success":
            failed.append(f"{name}: {result or 'missing result'}")
    return failed


def main():
    try:
        needs = json.loads(os.environ.get("NEEDS_JSON", ""))
    except ValueError:
        needs = None
    failed = failures(needs)
    for line in failed:
        print(f"::error::{line}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
