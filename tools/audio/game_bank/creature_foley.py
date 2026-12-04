"""Procedural footfalls, body impacts and feeding for creature SFX."""

from dataclasses import dataclass

import numpy as np

from procedural import dsp, effects

TAU = 2 * np.pi

# Soil and contact textures selected by the creature profile, rather than
# arbitrary audio pitch shifts of one step asset.
_CONTACTS = {
    "pad": (420, 3800, 10, 0.52),
    "shell": (570, 5600, 9, 0.77),
    "talon": (730, 6700, 8, 0.81),
    "heavy": (350, 3600, 15, 0.24),
    "armor": (570, 5100, 12, 0.61),
    "claw": (680, 6100, 12, 0.68),
    "wet": (280, 4050, 10, 0.48),
}


@dataclass
class Scene:
    profile: dict
    time: np.ndarray
    rate: int
    rng: np.random.Generator

    @property
    def size(self) -> int:
        return len(self.time)

    @property
    def seconds(self) -> float:
        return self.size / self.rate

    @property
    def weight(self) -> float:
        return self.profile["weight"]

    def noise(self, low: float, high: float) -> np.ndarray:
        return dsp.unit_rms(dsp.band_noise(self.rng, self.size, self.rate, low, high))


def _decay(time: np.ndarray, start: float, decay: float, onset: float = 0.003) -> np.ndarray:
    age = np.maximum(time - start, 0.0)
    return (1.0 - np.exp(-age / onset)) * np.exp(-age / decay)


def _impact(scene: Scene, offset: float, hz: float, decay: float) -> np.ndarray:
    age = np.maximum(scene.time - offset, 0.0)
    sweep = 0.022 + 0.029 * scene.weight
    cycles = hz * (0.64 * age - 0.51 * sweep * np.expm1(-age / sweep))
    ring = np.sin(TAU * cycles) + 0.34 * np.sin(TAU * 1.83 * cycles)
    return ring * _decay(scene.time, offset, decay, 0.0019)


def _debris(scene: Scene, start: float, span: float, scatter: float) -> np.ndarray:
    lo, hi, count, hard = _CONTACTS[scene.profile["contact"]]
    out = np.zeros(scene.size)
    for i in range(count):
        delay = start + span * scene.rng.beta(0.8, 2.6)
        age = np.maximum(scene.time - delay, 0.0)
        loss = scene.rng.uniform(0.005, 0.024)
        mode = scene.rng.uniform(lo * 1.8, hi * 0.86)
        out += scene.rng.uniform(0.07, 0.19) * np.sin(TAU * mode * age) * _decay(
            scene.time, delay, loss, 0.00045 + hard * 0.0007,
        )
        if i % 3 == 0:
            out += 0.08 * np.sin(TAU * mode * 1.19 * age) * _decay(scene.time, delay, loss * 0.66)
    dust = scene.noise(lo, hi) * _decay(scene.time, start, 0.04 + span * 0.54, 0.0023)
    return scatter * (0.51 * dust + (0.22 + 0.66 * hard) * out)


def _step(scene: Scene, running: bool) -> np.ndarray:
    weight = scene.weight
    onset = scene.rng.uniform(0.003, 0.010)
    hz = (55 + 61 / (weight + 0.42)) * scene.rng.uniform(0.83, 1.17)
    decay = (0.036 + 0.083 * weight) * (0.72 if running else 1.0)
    contact = _impact(scene, onset, hz, decay) * (0.22 + weight * 0.58)
    span = min(scene.seconds * 0.55, 0.08 + 0.07 * weight)
    grit = _debris(scene, onset + 0.003, span, 0.44 + 0.22 * running)
    if scene.profile["contact"] in {"talon", "claw", "shell", "armor"}:
        nail = _impact(scene, onset * 0.55, 360 + 310 / (weight + 0.5), 0.019)
        contact += 0.22 * nail
    if weight >= 0.75 and scene.profile["contact"] in {"heavy", "armor"}:
        # Blend in the pilot soil compression layer for the largest footfalls.
        prototype = effects.render_effect(
            "dinosaur_dirt_step", int(scene.rng.integers(2**32)), "physical", scene.rate,
        )
        count = min(scene.size, len(prototype))
        contact[:count] += 0.31 * prototype[:count]
    if running:
        step_tail = min(scene.seconds * 0.35, 0.045 + weight * 0.036)
        contact += 0.28 * _impact(scene, onset + step_tail, hz * 1.22, decay * 0.61)
    return contact + grit


def _bodyfall(scene: Scene) -> np.ndarray:
    weight = scene.weight
    first = scene.rng.uniform(0.017, 0.047)
    frequency = 41 + 69 / (weight + 0.44)
    ground = _impact(scene, first, frequency, 0.071 + 0.19 * weight)
    second = min(scene.seconds * 0.55, 0.098 + 0.073 * weight)
    ground += 0.54 * _impact(scene, second, frequency * 1.37, 0.047 + 0.066 * weight)
    friction = scene.noise(180, 3700) * _decay(scene.time, first, 0.071 + 0.16 * weight, 0.013)
    return (0.6 + 0.39 * weight) * ground + 0.35 * friction + _debris(scene, first, second, 0.44)


def _graze(scene: Scene) -> np.ndarray:
    time = scene.time
    foliage = scene.noise(530, 6350)
    hum = scene.noise(165, 980)
    chew = np.zeros(scene.size)
    bites = int(scene.rng.integers(3, 6))
    for position in np.linspace(0.065, 0.82, bites):
        offset = position * scene.seconds * scene.rng.uniform(0.87, 1.13)
        fresh = foliage * _decay(time, offset, scene.rng.uniform(0.03, 0.077), 0.004)
        teeth = _impact(scene, offset, scene.rng.uniform(250, 530), 0.021)
        chew += 0.38 * fresh + 0.18 * teeth
    return chew + 0.13 * hum * _decay(time, 0.11, 0.23, 0.065)


_FOLEY = {
    "step": lambda scene: _step(scene, False),
    "run_step": lambda scene: _step(scene, True),
    "bodyfall": _bodyfall,
    "graze": _graze,
}
FOLEY_EVENTS = frozenset(_FOLEY)


def render(profile: dict, event: str, count: int, seed: int, rate: int) -> np.ndarray:
    scene = Scene(profile, np.arange(count) / rate, rate, np.random.default_rng(seed))
    return _FOLEY[event](scene)
