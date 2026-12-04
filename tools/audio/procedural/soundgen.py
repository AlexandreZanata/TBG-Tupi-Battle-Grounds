"""Optional offline R bridge for Soundgen's mathematical source-filter synthesis."""

from functools import lru_cache
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

import numpy as np


# API and licensing: https://cran.r-project.org/web/packages/soundgen/refman/soundgen.html
_VERSION = '''
if (!requireNamespace("soundgen", quietly = TRUE)) quit(status = 2)
keys <- c("Soundgen", "R signal", "R tuneR", "R phonTools", "R MASS")
packages <- c("soundgen", "signal", "tuneR", "phonTools", "MASS")
versions <- vapply(packages, function(pkg) as.character(utils::packageVersion(pkg)), character(1))
writeLines(paste(c("R", keys), c(as.character(getRversion()), versions), sep = "\t"))
'''
_RENDER = '''
args <- commandArgs(trailingOnly = TRUE)
if (!requireNamespace("soundgen", quietly = TRUE)) quit(status = 2)
set.seed(as.integer(args[2]))
pitch <- as.numeric(strsplit(args[5], ",", fixed = TRUE)[[1]])
formants <- as.numeric(strsplit(args[6], ",", fixed = TRUE)[[1]])
# Soundgen 3.0 interpolates across NA anchors, then mutes those spans. A
# contour of only NAs cannot be interpolated. The pressure envelope in
# Python fades out the two short voiced boundary anchors.
if (args[8] == "unvoiced") pitch <- c(pitch[1], rep(NA_real_, 63L), tail(pitch, 1))
wave <- soundgen::soundgen(
    sylLen = as.numeric(args[3]), samplingRate = as.integer(args[4]),
    pitch = pitch, formants = formants, noise = as.numeric(args[7]),
    temperature = 0.03, addSilence = 0, play = FALSE, plot = FALSE
)
writeBin(as.numeric(wave), args[1], size = 8L, endian = "little")
'''


@lru_cache(maxsize=1)
def soundgen_dependencies() -> dict[str, str] | None:
    """Report the optional offline backend and its R dependencies."""
    executable = shutil.which("Rscript")
    if executable is None:
        return None
    try:
        result = subprocess.run(
            [executable, "--vanilla", "-e", _VERSION],
            capture_output=True, text=True, timeout=10, check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    if result.returncode:
        return None
    versions = dict(line.split("\t", 1) for line in result.stdout.splitlines() if "\t" in line)
    return versions if "Soundgen" in versions else None


def soundgen_version() -> str | None:
    versions = soundgen_dependencies()
    return versions["Soundgen"] if versions is not None else None


def render(
    seed: int,
    seconds: float,
    rate: int,
    pitch: np.ndarray,
    formants: list[list[float]],
    breathiness: float,
    unvoiced: bool,
) -> np.ndarray:
    executable = shutil.which("Rscript")
    if executable is None or soundgen_version() is None:
        raise RuntimeError("Soundgen requires an existing Rscript and soundgen installation")

    pitch_values = ",".join(f"{value:.6f}" for value in pitch)
    formant_values = ",".join(str(centre) for centre, _, _ in formants)
    noise_db = -46 + 26 * breathiness
    if unvoiced:
        noise_db = max(noise_db, -12.0)
    with TemporaryDirectory(prefix="origins-soundgen-") as temporary:
        output = Path(temporary) / "mono.f64"
        try:
            result = subprocess.run(
                [
                    executable, "--vanilla", "-e", _RENDER, str(output),
                    str(1 + seed % 2147483646), f"{seconds * 1000:.6f}", str(rate),
                    pitch_values, formant_values, f"{noise_db:.4f}",
                    "unvoiced" if unvoiced else "voiced",
                ],
                capture_output=True, text=True, timeout=45, check=False,
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            raise RuntimeError(f"Soundgen could not render this cue: {exc}") from exc
        if result.returncode or not output.is_file():
            detail = result.stderr.strip()
            raise RuntimeError(f"Soundgen could not render this cue: {detail or result.returncode}")
        wave = np.fromfile(output, dtype="<f8")

    if not wave.size or not np.isfinite(wave).all() or not np.any(wave):
        raise RuntimeError("Soundgen returned empty, silent or non-finite audio")
    return wave
