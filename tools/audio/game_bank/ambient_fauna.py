"""Procedural voices of the far-biome ambient fauna: Gobi gecko, collared lemming, teratorn.

Each synth takes the cue's sample times, the sample rate and the cue's seeded generator and
returns mono samples; the bank framework in ``portal_bank`` masters, encodes and installs them
under ``sfx/fauna/``. The sounds are art-directed: the gecko clicks and patters over sand, the
lemming squeaks and crunches over snow, and Argentavis, like the New World vultures it
resembles, has no song and only hisses, grunts and beats the air with its wings.
"""

import numpy as np
from scipy import signal

EPS = 1e-9


def _band(wave: np.ndarray, rate: int, low: float, high: float, order: int = 2) -> np.ndarray:
    return signal.sosfilt(signal.butter(order, [low, high], "bandpass", fs=rate, output="sos"), wave)


def _unit(wave: np.ndarray) -> np.ndarray:
    return wave / (float(np.sqrt(np.mean(wave**2))) + EPS)


def _place(track: np.ndarray, wave: np.ndarray, start: int) -> None:
    start = max(0, start)
    end = min(len(track), start + len(wave))
    if end > start:
        track[start:end] += wave[:end - start]


def _tone(rate: int, rng, seconds: float, hz: float, glide: float, harmonics, vibrato=0.0):
    """A short voiced note whose pitch bends by ``glide`` at its middle."""
    t = np.arange(max(8, int(seconds * rate))) / rate
    contour = hz * (1.0 + glide * np.sin(np.pi * t / seconds))
    if vibrato:
        contour *= 1.0 + vibrato * np.sin(2 * np.pi * rng.uniform(24.0, 38.0) * t)
    phase = 2 * np.pi * np.cumsum(contour) / rate
    voiced = sum(level * np.sin(k * phase) for k, level in harmonics)
    return voiced * np.sin(np.pi * np.clip(t / seconds, 0.0, 1.0)) ** 1.5


def _steps(time, rate, rng, per_second, grains, low, high, length=(0.0015, 0.005)):
    """Footfalls of a small runner: a jittered patter of tiny noise clusters."""
    track = np.zeros_like(time)
    span = time[-1] - 0.05
    count = max(3, int(per_second * span))
    for index in range(count):
        at = 0.015 + span * (index + rng.uniform(-0.25, 0.25)) / count
        level = rng.uniform(0.45, 1.0)
        for _ in range(int(rng.integers(grains[0], grains[1] + 1))):
            size = max(16, int(rng.uniform(*length) * rate))
            burst = rng.standard_normal(size) * np.exp(-np.arange(size) / (size / 3.0))
            _place(track, level * burst, int((at + rng.uniform(0.0, 0.008)) * rate))
    return _band(track, rate, low, high) * np.sin(np.pi * time / time[-1]) ** 0.5


def _rustle(time, rate, rng, low, high, grains):
    """A body brushing through dry sand or crusted snow."""
    knots = rng.uniform(0.1, 1.0, 9)
    swell = np.interp(time, np.linspace(0.0, time[-1], 9), knots) ** 2
    bed = _band(rng.standard_normal(len(time)), rate, low, high) * swell
    patter = _steps(time, rate, rng, grains, (1, 2), low, high)
    return (_unit(bed) + 0.7 * _unit(patter)) * np.sin(np.pi * time / time[-1]) ** 0.8


def gecko_chirp(time, rate, rng):
    track = np.zeros_like(time)
    count = max(3, int((time[-1] - 0.04) / 0.07))
    gap = (time[-1] - 0.06) / count
    hz = rng.uniform(2600.0, 3400.0)
    for index in range(count):
        click = _tone(rate, rng, rng.uniform(0.012, 0.022), hz * rng.uniform(0.94, 1.06), -0.22,
                      ((1, 1.0), (2, 0.35), (3, 0.12)))
        _place(track, click * 0.84**index, int((0.015 + (index + rng.uniform(0, 0.15)) * gap) * rate))
    return _band(track, rate, 1200.0, 9000.0)


def gecko_scurry(time, rate, rng):
    return _steps(time, rate, rng, rng.uniform(13.0, 17.0), (2, 3), 2400.0, 9500.0)


def gecko_rustle(time, rate, rng):
    return _rustle(time, rate, rng, 1600.0, 7500.0, 6.0)


def lemming_squeak(time, rate, rng):
    track = np.zeros_like(time)
    count = 1 + int(time[-1] > 0.38) + int(time[-1] > 0.55)
    at = 0.02
    for _ in range(count):
        length = rng.uniform(0.07, 0.13)
        squeak = _tone(rate, rng, length, rng.uniform(3200.0, 4300.0), rng.uniform(0.08, 0.2),
                       ((1, 1.0), (2, 0.25), (3, 0.08)), vibrato=0.015)
        _place(track, squeak, int(at * rate))
        at += length + rng.uniform(0.05, 0.09)
    breath = _band(rng.standard_normal(len(time)), rate, 2500.0, 9000.0) * 0.3 * np.abs(track)
    return _band(track + breath, rate, 1500.0, 12000.0)


def lemming_scurry(time, rate, rng):
    # Snow crunches lower and grainier than sand.
    return _steps(time, rate, rng, rng.uniform(9.0, 12.0), (3, 5), 900.0, 6500.0, (0.002, 0.007))


def lemming_rustle(time, rate, rng):
    return _rustle(time, rate, rng, 700.0, 4800.0, 4.0)


def _hiss(time, rate, rng, low, high, attack, release):
    hiss = _unit(_band(rng.standard_normal(len(time)), rate, low, high))
    shape = np.clip(time / attack, 0.0, 1.0) * np.exp(-release * time / time[-1])
    return hiss * shape


def teratorn_call(time, rate, rng):
    # A hoarse exhaled hiss over two or three low grunts from the chest.
    span = time[-1]
    hiss = _hiss(time, rate, rng, 420.0, 3300.0, 0.09, 1.6)
    f0 = rng.uniform(68.0, 92.0) * (1.0 - 0.18 * time / span)
    pulses = np.maximum(np.sin(2 * np.pi * np.cumsum(f0) / rate), 0.0) ** 6
    grunt = _unit(_band(pulses, rate, 55.0, 900.0))
    syllables = int(rng.integers(2, 4))
    voiced = np.sin(np.pi * ((time / (0.7 * span)) * syllables % 1.0)) ** 2 * (time < 0.7 * span)
    return 0.75 * hiss + 0.55 * grunt * voiced * np.exp(-1.2 * time / span)


def teratorn_alarm(time, rate, rng):
    # A sharp warning hiss opened by bill clacks.
    track = 0.9 * _hiss(time, rate, rng, 800.0, 5200.0, 0.03, 2.4)
    for index in range(int(rng.integers(1, 3))):
        clack = rng.standard_normal(int(0.006 * rate)) * np.exp(-np.arange(int(0.006 * rate)) / 60.0)
        _place(track, 4.0 * _band(clack, rate, 900.0, 3500.0), int((0.005 + 0.07 * index) * rate))
    return track


def _wingbeat(rate, rng, seconds, power):
    """One downstroke of a 6 m wing: a low push of air with a fluttering feather edge."""
    t = np.arange(int(seconds * rate)) / rate
    stroke = np.sin(np.pi * np.clip(t / (0.75 * seconds), 0.0, 1.0)) ** 2
    push = _unit(_band(rng.standard_normal(len(t)), rate, 45.0, 650.0)) * stroke
    flutter = 0.6 + 0.4 * np.sin(2 * np.pi * rng.uniform(26.0, 38.0) * t)
    feathers = _unit(_band(rng.standard_normal(len(t)), rate, 900.0, 4200.0)) * flutter * stroke**1.5
    return power * (push + 0.22 * feathers)


def teratorn_flap(time, rate, rng):
    track = np.zeros_like(time)
    _place(track, _wingbeat(rate, rng, 0.82 * time[-1], 1.0), int(0.04 * rate))
    return track


def teratorn_takeoff(time, rate, rng):
    # Claws scrape off the ground, then three heavy wingbeats carry it up.
    track = 0.25 * _steps(time, rate, rng, 6.0, (2, 4), 700.0, 5000.0) * (time < 0.3)
    gap = (time[-1] - 0.25) / 3.2
    for index, power in enumerate((0.8, 1.0, 0.75)):
        beat = _wingbeat(rate, rng, gap * rng.uniform(1.0, 1.15), power)
        _place(track, beat, int((0.12 + index * gap) * rate))
    return track


# (file stem, entity key, event, synth, seconds, target max-momentary LUFS, distance m, priority)
CUES = (
    *(("ambient_gobekko_chirp_%02d" % (n + 1), "ambient-gobekko", "chirp", gecko_chirp, s, -31.0, 12, 16)
      for n, s in enumerate((0.32, 0.38, 0.27, 0.45))),
    *(("ambient_gobekko_scurry_%02d" % (n + 1), "ambient-gobekko", "scurry", gecko_scurry, s, -35.4, 6, 15)
      for n, s in enumerate((0.55, 0.72, 0.42))),
    *(("ambient_gobekko_rustle_%02d" % (n + 1), "ambient-gobekko", "rustle", gecko_rustle, s, -36.4, 6, 15)
      for n, s in enumerate((0.8, 0.95, 0.7))),
    *(("ambient_dicrostonyx_squeak_%02d" % (n + 1), "ambient-dicrostonyx", "squeak", lemming_squeak, s,
       -34.3, 7, 16) for n, s in enumerate((0.42, 0.6, 0.35))),
    *(("ambient_dicrostonyx_scurry_%02d" % (n + 1), "ambient-dicrostonyx", "scurry", lemming_scurry, s,
       -35.4, 6, 15) for n, s in enumerate((0.5, 0.68, 0.45))),
    *(("ambient_dicrostonyx_rustle_%02d" % (n + 1), "ambient-dicrostonyx", "rustle", lemming_rustle, s,
       -36.4, 6, 15) for n, s in enumerate((0.7, 0.9, 0.62))),
    *(("ambient_argentavis_call_%02d" % (n + 1), "ambient-argentavis", "call", teratorn_call, s,
       -28.6, 48, 20) for n, s in enumerate((1.1, 1.4, 0.9))),
    *(("ambient_argentavis_alarm_%02d" % (n + 1), "ambient-argentavis", "alarm", teratorn_alarm, s,
       -27.4, 48, 22) for n, s in enumerate((0.8, 1.0))),
    *(("ambient_argentavis_takeoff_%02d" % (n + 1), "ambient-argentavis", "takeoff", teratorn_takeoff, s,
       -29.5, 26, 20) for n, s in enumerate((1.9, 2.2))),
    *(("ambient_argentavis_flap_%02d" % (n + 1), "ambient-argentavis", "flap", teratorn_flap, s,
       -32.5, 18, 14) for n, s in enumerate((0.7, 0.85, 0.75))),
)
