"""Circular synthesis of gust fields, rain impacts, fire crackle and turbulent water."""

import numpy as np
from scipy import signal


def _periodic_noise(size: int, rate: int, rng: np.random.Generator, low: float, high: float) -> np.ndarray:
    """Filter periodic white noise with a real-valued smooth spectral response."""
    bins = np.fft.rfftfreq(size, 1.0 / rate)
    high_pass = (bins / np.hypot(bins, low)) ** 2
    low_pass = 1.0 / np.sqrt(1.0 + (bins / high) ** 8)
    spectrum = np.fft.rfft(rng.standard_normal(size))
    return np.fft.irfft(spectrum * high_pass * low_pass, n=size)


def _cycle(size: int, rng: np.random.Generator, knots: int) -> np.ndarray:
    """Cosine interpolation makes each end of the modulation curve meet at zero slope."""
    controls = rng.uniform(0.0, 1.0, knots)
    position = np.arange(size) * (knots / size)
    index = position.astype(np.intp)
    weight = 0.5 - 0.5 * np.cos(np.pi * (position - index))
    return controls[index] * (1.0 - weight) + controls[(index + 1) % knots] * weight


def _particle_track(
    time: np.ndarray,
    rate: int,
    rng: np.random.Generator,
    envelope: np.ndarray,
    density: float,
    register: tuple[float, float],
    decay: tuple[float, float],
    airy: float,
    stereo: bool = False,
) -> np.ndarray:
    """Scatter damped cavities driven by colored micro-impulses, wrapped across the loop."""
    size = len(time)
    track = np.zeros((size, 2) if stereo else size)
    ticks = rng.integers(0, size, rng.poisson(density * size / rate))
    log_register = np.log(register)
    for tick in ticks:
        if rng.random() > envelope[tick]:
            continue
        tau = rng.uniform(*decay)
        length = max(6, int(rate * tau * 4.0))
        t = time[:length]
        hz = np.exp(rng.uniform(*log_register))
        modal = np.sin(2.0 * np.pi * hz * t) + 0.34 * np.sin(2.0 * np.pi * hz * 1.45 * t)
        excitation = signal.lfilter([0.5, 0.2, -0.5, -0.2], [1.0], rng.standard_normal(length))
        burst = (-np.expm1(-t / 0.0006)) * np.exp(-t / tau)
        wave = rng.uniform(0.12, 1.0) * burst * ((1.0 - airy) * modal + airy * excitation)
        locations = (tick + np.arange(length)) % size
        if stereo:
            pan = rng.uniform(0.13, 1.44)
            track[locations] += np.outer(wave, [np.cos(pan), np.sin(pan)])
        else:
            track[locations] += wave
    return track


def _stereo(mid: np.ndarray, side: np.ndarray) -> np.ndarray:
    return np.column_stack((mid + side, mid - side))


def _rain(time, rate, rng, params, hybrid):
    size = len(time)
    change = 0.45 + 0.52 * _cycle(size, rng, 11)
    airy = _periodic_noise(size, rate, rng, 460.0, params["detail_hz"])
    splash = _periodic_noise(size, rate, rng, 130.0, 1390.0)
    side = _periodic_noise(size, rate, rng, 1100.0, 6700.0)
    bed = _stereo((0.056 * airy + 0.044 * splash) * change, 0.020 * side * change)
    drops = _particle_track(
        time, rate, rng, change, params["drops_per_second"], (390.0, 3640.0),
        (0.0028, 0.016), 0.54, stereo=True,
    )
    if hybrid:
        leaves = _particle_track(
            time, rate, rng, change**2, 36.0, (1200.0, 5100.0),
            (0.005, 0.019), 0.80, stereo=True,
        )
        bed += 0.086 * leaves
    return bed + 0.091 * drops


def _wind(time, rate, rng, params, hybrid):
    size = len(time)
    broad = _cycle(size, rng, 8)
    flutter = _cycle(size, rng, 40)
    gust = 0.16 + 0.76 * broad**1.7
    detail = _periodic_noise(size, rate, rng, 390.0, 3730.0)
    core = _periodic_noise(size, rate, rng, 29.0, params["turbulence_hz"])
    side = _periodic_noise(size, rate, rng, 100.0, 920.0)
    mid = (0.18 * core + detail * (0.018 + 0.038 * flutter)) * gust
    if hybrid:
        # Integral phase excursion with equal values at the loop seam.
        base_hz = round(params["whistle_hz"] * size / rate) * rate / size
        phase = 2.0 * np.pi * base_hz * time + 32.0 * np.sin(4.0 * np.pi * rate * time / size)
        mid += 0.032 * gust**2 * (0.9 + 0.1 * flutter) * np.sin(phase)
        leaves = _particle_track(
            time, rate, rng, gust * flutter, 23.0, (850.0, 3700.0),
            (0.013, 0.041), 0.83,
        )
        mid += 0.031 * leaves
    return _stereo(mid, 0.041 * side * gust)


def _fire(time, rate, rng, params, hybrid):
    size = len(time)
    oxygen = 0.25 + 0.67 * _cycle(size, rng, 18) ** 2
    air = _periodic_noise(size, rate, rng, 150.0, 1030.0)
    hiss = _periodic_noise(size, rate, rng, 1050.0, params["ember_hz"])
    out = (0.055 * air + 0.024 * hiss) * oxygen
    # Dry and damp wood have different cracking patterns and ringing cavities.
    register = (200.0, 1960.0) if hybrid else (380.0, 2920.0)
    cracks = _particle_track(
        time, rate, rng, oxygen, params["cracks_per_second"], register,
        (0.004, 0.027), 0.69,
    )
    out += 0.23 * cracks
    if hybrid:
        sparks = _particle_track(
            time, rate, rng, oxygen**2, 32.0, (1500.0, 5400.0),
            (0.0018, 0.006), 0.85,
        )
        out += 0.071 * sparks
    return out


def _water(time, rate, rng, params, hybrid):
    size = len(time)
    turbulence = _cycle(size, rng, 27)
    stream = 0.51 + 0.37 * turbulence
    bank = _periodic_noise(size, rate, rng, 103.0, 930.0)
    riffs = _periodic_noise(size, rate, rng, 620.0, params["riffle_hz"])
    hiss = _periodic_noise(size, rate, rng, 1410.0, 6230.0)
    out = stream * (0.11 * bank + 0.074 * riffs + 0.025 * hiss * turbulence)
    bubbles = _particle_track(
        time, rate, rng, stream, params["bubbles_per_second"], (190.0, 1380.0),
        (0.004, 0.014), 0.14,
    )
    out += 0.095 * bubbles
    if hybrid:
        splashes = _particle_track(
            time, rate, rng, stream * turbulence, 22.0, (590.0, 3240.0),
            (0.008, 0.031), 0.73,
        )
        out += 0.064 * splashes
    return out


_BEDS = {"rain": _rain, "wind": _wind, "campfire": _fire, "flowing_water": _water}


def render(effect_id, time, rate, rng, parameters, hybrid):
    return _BEDS[effect_id](time, rate, rng, parameters, hybrid)
