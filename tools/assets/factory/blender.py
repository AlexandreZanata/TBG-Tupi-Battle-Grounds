"""Locating and running Blender headless under a time limit (ART-013)."""

import os
import re
import shutil
import subprocess

from .log import EXIT_ENVIRONMENT, EXIT_INTERNAL, EXIT_TIMEOUT, FactoryError
from .paths import CONFIG

_VERSION = re.compile(r"^Blender (\d+)\.(\d+)\.(\d+)", re.MULTILINE)
_INSTALL_HINT = "install Blender 4.5 LTS and set TBG_BLENDER to its executable"


def locate():
    """TBG_BLENDER wins; otherwise the first `blender` on PATH."""
    candidate = os.environ.get("TBG_BLENDER") or shutil.which("blender")
    if not candidate or not os.path.isfile(candidate) or not os.access(candidate, os.X_OK):
        raise FactoryError("blender.missing", "no Blender executable was found", _INSTALL_HINT, EXIT_ENVIRONMENT)
    return candidate


def version(executable):
    try:
        output = subprocess.run([executable, "--version"], capture_output=True, text=True, timeout=60).stdout
    except (OSError, subprocess.TimeoutExpired) as error:
        raise FactoryError("blender.missing", f"Blender did not report a version: {error}", _INSTALL_HINT,
                           EXIT_ENVIRONMENT) from error
    match = _VERSION.search(output)
    if match is None:
        raise FactoryError("blender.missing", "the executable is not Blender", _INSTALL_HINT, EXIT_ENVIRONMENT)
    found = ".".join(match.groups())
    if f"{match[1]}.{match[2]}" not in CONFIG["blender"]["supported_series"]:
        raise FactoryError("blender.unsupported", f"Blender {found} is outside the supported series "
                           f"{CONFIG['blender']['supported_series']}", _INSTALL_HINT, EXIT_ENVIRONMENT)
    return found


def run(script, arguments, log_path, timeout_seconds):
    """Run one background script with factory settings; the log keeps Blender's output."""
    executable = locate()
    command = [
        executable, "--background", "--factory-startup", "--offline-mode", "--disable-autoexec",
        "-noaudio", "--threads", str(CONFIG["blender"]["threads"]),
        "--python-exit-code", "1", "--python", str(script), "--", *map(str, arguments),
    ]
    environment = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
    with open(log_path, "wb") as log:
        try:
            completed = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, env=environment,
                                       timeout=timeout_seconds, check=False)
        except subprocess.TimeoutExpired as error:
            raise FactoryError("blender.timeout", f"Blender exceeded {timeout_seconds} s",
                               f"inspect {log_path}", EXIT_TIMEOUT) from error
    if completed.returncode != 0:
        raise FactoryError("blender.failed", f"Blender exited with status {completed.returncode}",
                           f"inspect {log_path}", EXIT_INTERNAL)
