"""Compare a recorded play session with the client's projectile log.

The capture and the log have no common clock, so one constant offset is fitted
and only relative timing is judged: how tightly sound onsets follow the visible
launches, and whether the impact sound sits one flight time after its shot.
"""

import re
from datetime import datetime, timezone
from pathlib import Path

import numpy as np
import soundfile

from processing import dsp

ANSI = re.compile(r"\x1b\[[0-9;]*m")
STAMP = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+)Z")


def _seconds(line: str) -> float | None:
    found = STAMP.match(line)
    # Bevy logs in UTC.
    return datetime.fromisoformat(found[1]).replace(tzinfo=timezone.utc).timestamp() if found else None


def launches(log: Path) -> list[dict]:
    """Confirmed projectile launches with wall time, weapon and flight time."""
    out = []
    for raw in log.read_text(errors="replace").splitlines():
        line = ANSI.sub("", raw)
        if "Confirmed projectile launched" not in line:
            continue
        weapon = re.search(r"weapon=(\d+)", line)
        flight = re.search(r"flight_s=([0-9.]+)", line)
        sequence = re.search(r"sequence=(\d+)", line)
        at = _seconds(line)
        if at is not None and weapon and flight:
            out.append({"at": at, "weapon": int(weapon[1]), "flight_s": float(flight[1]),
                        "sequence": int(sequence[1]) if sequence else -1})
    return out


def strength(audio: np.ndarray, rate: int, floor_db: float = -30.0) -> np.ndarray:
    """Onset strength per millisecond: how far the level jumps above the preceding 20 ms."""
    step = rate // 1000
    frames = np.abs(audio[: len(audio) // step * step]).reshape(-1, step).max(axis=1)
    level = 20.0 * np.log10(frames + 1e-9)
    kernel = np.ones(5) / 5.0
    after = np.convolve(level, kernel, mode="full")[4:]          # mean of level[i : i + 5]
    before = np.convolve(level, np.ones(18) / 18.0, mode="full")[: len(level)]
    before = np.concatenate((np.full(2, before[0]), before[:-2]))  # mean of level[i - 20 : i - 2]
    rise = np.clip(after[: len(level)] - before, 0.0, None)
    rise[after[: len(level)] < floor_db] = 0.0
    return rise


def _peak_near(rise: np.ndarray, at_s: float, window_ms: int) -> tuple[float, float]:
    """Offset in seconds and strength of the sharpest rise within the window around `at_s`."""
    centre = int(round(at_s * 1000))
    low, high = max(0, centre - window_ms), min(len(rise), centre + window_ms + 1)
    if low >= high:
        return 0.0, 0.0
    best = int(np.argmax(rise[low:high])) + low
    return (best - centre) / 1000.0, float(rise[best])


def analyze(folder: Path, name: str = "actor", offset: float | None = None) -> dict:
    """Measure one capture. Pass the hunter's fitted `offset` to judge a second capture
    recorded alongside it: distant shots are too soft there to fit a clock on their own."""
    audio, rate = soundfile.read(folder / f"{name}.wav")
    mono = audio.mean(axis=1) if audio.ndim > 1 else audio
    shots = launches(folder / "actor.log")
    report = {
        "seconds": round(len(mono) / rate, 1),
        "peak_db": round(dsp.db(float(np.abs(audio).max())), 1),
        "rms_db": round(dsp.db(float(np.sqrt(np.mean(mono**2)))), 1),
        "samples_at_full_scale": int((np.abs(audio) >= 0.999).sum()),
        "launches_in_log": len(shots),
    }
    if not shots:
        return report
    rise = strength(mono, rate)
    start = float((folder / "actor-start.txt").read_text())
    events = np.array([shot["at"] - start for shot in shots])
    # One clock offset for the whole session: the shift at which the launches sit on the
    # strongest onsets. The recorder and the client start within a second or two of each other.
    if offset is None:
        offsets = np.arange(-2.5, 2.5, 0.001)
        scores = [sum(rise[int(round((at + shift) * 1000))] if 0 <= (at + shift) * 1000 < len(rise) else 0.0 for at in events)
                  for shift in offsets]
        offset = float(offsets[int(np.argmax(scores))])
    step = rate // 1000
    level = 20.0 * np.log10(np.abs(mono[: len(mono) // step * step]).reshape(-1, step).max(axis=1) + 1e-9)
    loudest = [float(level[max(0, int(at * 1000) - 10) : int(at * 1000) + 120].max()) for at in events + offset
               if 0 <= at * 1000 < len(level)]
    residual, impact = [], []
    for shot, at in zip(shots, events + offset):
        delta, power = _peak_near(rise, at, 45)
        if power < 9.0:
            continue
        residual.append(delta)
        # An impact is only separable from its own report after a longer flight.
        if shot["flight_s"] >= 0.12:
            late, landed = _peak_near(rise, at + delta + shot["flight_s"], 45)
            if landed >= 6.0:
                impact.append(late)
    def spread(values: list[float]) -> dict:
        if not values:
            return {"count": 0}
        centred = np.array(values) - np.median(values)
        return {"count": len(values), "median_abs_ms": round(float(np.median(np.abs(centred))) * 1000, 1),
                "max_abs_ms": round(float(np.max(np.abs(centred))) * 1000, 1)}
    report.update({
        "clock_offset_s": round(offset, 3),
        "median_peak_db_at_launches": round(float(np.median(loudest)), 1) if loudest else None,
        "shots_heard_at_launch": spread(residual),
        "impacts_heard_one_flight_later": {**spread(impact), "mean_late_ms": round(float(np.mean(impact)) * 1000, 1) if impact else None},
        "weapons": sorted({shot["weapon"] for shot in shots}),
    })
    return report
