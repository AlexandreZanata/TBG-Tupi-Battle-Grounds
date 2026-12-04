"""Deterministic physical and hybrid foley, weapon and environment pilot effects."""

from dataclasses import dataclass

import numpy as np
from scipy import signal

from . import effect_environment


@dataclass(frozen=True)
class EffectProfile:
    category: str
    seconds: float
    channels: int
    loop: bool
    description: str
    parameters: dict[str, float]


EFFECT_VERSION = 1
EFFECT_METHODS = ("physical", "hybrid")
EFFECTS = {
    "dinosaur_dirt_step": EffectProfile(
        "footsteps", 0.59, 1, False, "Heavy pad contact, soil compression and loose grit",
        {"contact_hz": 61.0, "load_seconds": 0.018, "grit_count": 22.0},
    ),
    "human_wood_step": EffectProfile(
        "footsteps", 0.49, 1, False, "Boot heel and toe excite a loose wooden plank",
        {"board_hz": 167.0, "toe_seconds": 0.098, "heel_decay": 0.044},
    ),
    "crossbow_shot": EffectProfile(
        "weapons", 0.57, 1, False, "Latch, released string, stock and the departing bolt",
        {"string_hz": 142.0, "string_loss": 0.971, "air_seconds": 0.016},
    ),
    "rain": EffectProfile(
        "weather", 14.0, 2, True, "A moving rain field with leaf, wood and water drops",
        {"drops_per_second": 96.0, "detail_hz": 4250.0},
    ),
    "wind": EffectProfile(
        "weather", 14.0, 2, True, "Uneven gusts, narrow whistles and dry leaf flutter",
        {"turbulence_hz": 230.0, "whistle_hz": 724.0},
    ),
    "campfire": EffectProfile(
        "fire", 14.0, 1, True, "Cracking wood, occasional brittle bursts and ember hiss",
        {"cracks_per_second": 10.0, "ember_hz": 3100.0},
    ),
    "flowing_water": EffectProfile(
        "water", 14.0, 1, True, "Riffles with droplet splashes and oscillating air pockets",
        {"bubbles_per_second": 43.0, "riffle_hz": 1820.0},
    ),
    "interface_confirm": EffectProfile(
        "interface", 0.23, 1, False, "A soft wooden confirmation with a small brass accent",
        {"wood_hz": 438.0, "metal_hz": 1240.0},
    ),
}


def _at(time: np.ndarray, offset: float) -> tuple[np.ndarray, np.ndarray]:
    present = time >= offset
    return present, time[present] - offset


def _modes(
    time: np.ndarray,
    base_hz: float,
    ratios: tuple[float, ...],
    decay: float,
    rate: int,
) -> np.ndarray:
    """A struck material impulse with shorter decay for each upper mode."""
    out = np.zeros_like(time)
    for index, ratio in enumerate(ratios):
        hz = base_hz * ratio
        if hz < rate * 0.45:
            damping = (1.0 + 0.48 * index) / decay
            out += np.sin(2.0 * np.pi * hz * time) * np.exp(-time * damping) / (1.0 + index)
    return out * (-np.expm1(-time / 0.0009))


def _noise(
    rng: np.random.Generator,
    size: int,
    rate: int,
    low: float,
    high: float,
) -> np.ndarray:
    band = signal.butter(2, [low, high], fs=rate, btype="bandpass", output="sos")
    return signal.sosfilt(band, rng.standard_normal(size))


def _rub(
    time: np.ndarray,
    rate: int,
    rng: np.random.Generator,
    low: float,
    high: float,
    attack: float,
    decay: float,
) -> np.ndarray:
    envelope = -np.expm1(-time / attack) * np.exp(-time / decay)
    return _noise(rng, len(time), rate, low, high) * envelope


def _earth_step(time, rate, rng, parameters, hybrid):
    attack = parameters["load_seconds"] * rng.uniform(0.87, 1.14)
    deformation = time / attack
    pressure = deformation * np.exp(1.0 - deformation)
    base = parameters["contact_hz"] * rng.uniform(0.92, 1.10)
    soil = _modes(time, base, (1.0, 1.78, 2.71, 4.56), 0.081, rate)
    # Pressure couples low-frequency displacement into the bed; the pad slips after loading.
    out = 0.20 * soil + 0.23 * pressure * _noise(rng, len(time), rate, 45.0, 370.0)
    slipped, slip_time = _at(time, attack * 0.82)
    out[slipped] += 0.34 * _rub(slip_time, rate, rng, 440.0, 3500.0, 0.011, 0.046)
    grains_count = int(parameters["grit_count"] * (1.5 if hybrid else 1.0))
    for offset in rng.gamma(2.6, attack * 1.2, size=grains_count):
        start = int(offset * rate)
        if start >= len(time):
            continue
        length = min(len(time) - start, int(rng.uniform(0.004, 0.020) * rate))
        grit = _rub(time[:length], rate, rng, 1200.0, 6500.0, 0.0007, 0.0032)
        out[start : start + length] += grit * rng.uniform(0.015, 0.083)
    if hybrid:
        rolling = _modes(time, base * 0.76, (1.0, 1.45, 2.61, 3.79), 0.115, rate)
        out = (0.77 * out + 0.14 * rolling) / np.sqrt(1.0 + 1.5 * out**2)
    return out


def _wood_step(time, rate, rng, parameters, hybrid):
    base = parameters["board_hz"] * rng.uniform(0.92, 1.12)
    decay = parameters["heel_decay"]
    # Separate flexing-board and end-supported plank responses for the audition.
    modes = (0.82, 1.36, 2.71, 4.62, 7.15) if hybrid else (1.0, 2.08, 3.40, 5.97, 8.32)
    out = 0.28 * _modes(time, base, modes, decay, rate)
    out += 0.18 * _rub(time, rate, rng, 660.0, 4800.0, 0.001, 0.013)
    tipped, toe = _at(time, parameters["toe_seconds"] * rng.uniform(0.83, 1.19))
    out[tipped] += 0.14 * _modes(toe, base * 1.08, (1.0, 2.38, 4.77), decay * 0.60, rate)
    out[tipped] += 0.12 * _rub(toe, rate, rng, 740.0, 3800.0, 0.006, 0.021)
    if hybrid:
        creaked, bent = _at(time, rng.uniform(0.024, 0.052))
        flexion = 1.0 + 0.38 * np.sin(2.0 * np.pi * 35.0 * bent)
        out[creaked] += flexion * 0.11 * _rub(bent, rate, rng, 310.0, 1250.0, 0.008, 0.071)
    return out


def _short_string(
    size: int,
    rate: int,
    rng: np.random.Generator,
    hz: float,
    loss: float,
) -> np.ndarray:
    """Karplus–Strong recurrence with damping and a nonuniform bowstring displacement."""
    delay = int(round(rate / hz - 0.5))
    points = np.linspace(0.0, 1.0, delay)
    triangular = np.interp(points, [0.0, 0.22, 1.0], [0.0, 1.0, 0.0])
    excitation = triangular - triangular.mean() + rng.uniform(-0.12, 0.12, delay)
    out = np.zeros(size)
    out[:delay] = excitation
    previous = excitation[-1]
    for sample in range(delay, size):
        current = out[sample - delay]
        out[sample] = 0.5 * loss * (current + previous)
        previous = current
    return out


def _crossbow(time, rate, rng, parameters, hybrid):
    hz = parameters["string_hz"] * rng.uniform(0.94, 1.07)
    if hybrid:
        # The alternate path excites inharmonic string modes directly, including a second strand.
        string = _modes(time, hz, (1.0, 2.008, 3.041, 4.097, 5.191), 0.098, rate)
        string += 0.31 * _modes(time, 1.025 * hz, (1.0, 2.01, 3.055), 0.064, rate)
    else:
        string = _short_string(len(time), rate, rng, hz, parameters["string_loss"])
    latch = _modes(time, 975.0, (1.0, 2.12, 3.81, 5.17), 0.009, rate)
    stock = _modes(time, 194.0, (1.0, 1.73, 3.13, 5.60), 0.023, rate)
    out = 0.26 * string + 0.18 * latch + 0.27 * stock
    out += 0.31 * _rub(time, rate, rng, 1050.0, 7200.0, 0.0008, 0.014)
    airborne, air = _at(time, parameters["air_seconds"])
    out[airborne] += 0.15 * _rub(air, rate, rng, 620.0, 4800.0, 0.021, 0.065)
    if hybrid:
        delayed, reflected = _at(time, 0.033)
        out[delayed] += 0.052 * _modes(reflected, 278.0, (1.0, 2.18, 3.64), 0.026, rate)
    return out


def _confirm(time, rate, rng, parameters, hybrid):
    base = parameters["wood_hz"] * rng.uniform(0.968, 1.033)
    wood = (0.81, 1.63, 3.39, 5.27) if hybrid else (1.0, 2.18, 3.92, 5.79)
    tap = _modes(time, base, wood, 0.031, rate)
    out = 0.18 * tap + 0.12 * _rub(time, rate, rng, 380.0, 4250.0, 0.0018, 0.012)
    delayed, close = _at(time, 0.038)
    brass = parameters["metal_hz"] * rng.uniform(0.97, 1.03)
    ratios = (1.0, 2.49, 4.13) if hybrid else (1.0, 1.70, 2.83)
    out[delayed] += 0.046 * _modes(close, brass, ratios, 0.047, rate)
    return out


EVENTS = {
    "dinosaur_dirt_step": _earth_step,
    "human_wood_step": _wood_step,
    "crossbow_shot": _crossbow,
    "interface_confirm": _confirm,
}


def render_effect(effect_id: str, seed: int, method: str, sample_rate: int) -> np.ndarray:
    """Render frames or stereo frames at the requested rate without reading audio."""
    if method not in EFFECT_METHODS:
        raise ValueError(f"unknown pilot effect method: {method}")
    if not 16_000 <= sample_rate <= 96_000:
        raise ValueError("pilot effect sample rate must be in the 16000–96000 Hz range")
    profile = EFFECTS[effect_id]
    rng = np.random.default_rng(seed)
    time = np.arange(round(profile.seconds * sample_rate)) / sample_rate
    hybrid = method == "hybrid"
    if profile.loop:
        return effect_environment.render(effect_id, time, sample_rate, rng, profile.parameters, hybrid)
    samples = EVENTS[effect_id](time, sample_rate, rng, profile.parameters, hybrid)
    fade_in = np.sin(np.pi * 0.5 * np.minimum(time / 0.0014, 1.0)) ** 2
    fade_out = np.sin(np.pi * 0.5 * np.minimum((time[-1] - time) / 0.025, 1.0)) ** 2
    return samples * fade_in * fade_out
