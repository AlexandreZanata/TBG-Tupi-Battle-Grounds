"""Structured diagnostics and exit codes shared by every factory command (ART-013)."""

import json
import sys
import time

EXIT_OK = 0
EXIT_REJECTED = 1  # the asset or registry failed validation
EXIT_USAGE = 2  # invalid command line, recipe or schema input
EXIT_ENVIRONMENT = 3  # Blender or a required directory is unavailable
EXIT_TIMEOUT = 4  # a bounded step exceeded its time limit
EXIT_INTERNAL = 5  # the generator failed unexpectedly
EXIT_DEFERRED = 75  # the factory lock is busy; retry later, never wait


class FactoryError(Exception):
    """A failure with a stable code and a correctable hint."""

    def __init__(self, code, message, hint="", exit_code=EXIT_REJECTED, **context):
        super().__init__(message)
        self.code = code
        self.message = message
        self.hint = hint
        self.exit_code = exit_code
        self.context = context

    def record(self):
        return {"code": self.code, "message": self.message, "hint": self.hint, **self.context}


def emit(level, event, **fields):
    """Write one JSON line to stderr so agents can parse progress and failures."""
    record = {"ts": round(time.time(), 3), "level": level, "event": event}
    record.update(fields)
    print(json.dumps(record, sort_keys=True), file=sys.stderr, flush=True)


def finding(code, message, hint="", severity="error", **context):
    return {"code": code, "severity": severity, "message": message, "hint": hint, **context}
