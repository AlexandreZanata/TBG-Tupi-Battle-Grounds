"""Profiled offline vocal sources and cavities for existing creature cue roles."""

from dataclasses import dataclass

import numpy as np
from scipy import signal

from procedural import dsp, voice
from . import crest_voice, horned_voice

TAU = 2 * np.pi


@dataclass(frozen=True)
class Expression:
    pitch: tuple[float, ...]
    onset: float
    decay: float
    breath: float
    pulse_delta: int = 0


_EXPRESSIONS = {
    "call": Expression((0.87, 1.19, 1.02, 0.81), 0.10, 1.3, 0.37),
    "alert": Expression((0.94, 1.64, 1.20, 1.04), 0.05, 2.8, 0.29, 1),
    "attack": Expression((0.93, 1.42, 0.98, 0.62), 0.04, 2.5, 0.66),
    "hit": Expression((1.32, 1.66, 0.81, 0.58), 0.025, 4.1, 0.49, -1),
    "death": Expression((1.15, 0.99, 0.72, 0.40), 0.07, 2.2, 0.73, -1),
    "windup": Expression((0.58, 0.75, 0.98, 1.18), 0.31, 0.6, 0.64),
    "breath": Expression((0.71, 0.81, 0.67, 0.57), 0.26, 1.4, 0.97, -1),
    "idle": Expression((0.79, 0.92, 0.85, 0.68), 0.22, 1.5, 0.79),
}
VOICE_EVENTS = frozenset(_EXPRESSIONS)


@dataclass(frozen=True)
class Phrase:
    profile: dict
    phase: np.ndarray
    ceiling: int
    opening: np.ndarray
    position: np.ndarray
    syllable: np.ndarray
    rate: int
    air: np.ndarray

    def modal(self, source: np.ndarray, centers: tuple[float, ...], excursion: float) -> np.ndarray:
        body = self.profile["body_hz"]
        forms = [
            [body * ratio, max(47.0, body * ratio * 0.21), 0.75**index]
            for index, ratio in enumerate(centers)
        ]
        return dsp.formant_bank(source, self.rate, forms, self.opening, excursion)


def _harmonics(phrase: Phrase, count: int, slope: float, shape: float = 0.0) -> np.ndarray:
    return np.add.reduce([
        np.sin(k * phrase.phase + shape * k * phrase.opening) / k**slope
        for k in range(1, min(count, phrase.ceiling) + 1)
    ])


def _raptor(phrase: Phrase) -> np.ndarray:
    folds = _harmonics(phrase, 12, 0.91, 0.21)
    hiss = phrase.air * (0.7 + 0.52 * np.sin(phrase.syllable * np.pi))
    constricted = np.tanh(1.3 * folds + 0.42 * hiss)
    return 0.7 * dsp.unit_rms(phrase.modal(constricted, (1.7, 5.6, 12.0), 0.22)) + 0.47 * hiss


def _large_predator(phrase: Phrase) -> np.ndarray:
    foundation = np.sin(phrase.phase * 0.52)
    rough = np.sin(phrase.phase + (0.6 + phrase.opening) * foundation)
    closure = np.tanh(2.9 * (rough + 0.82 * foundation) + 0.37 * phrase.air)
    throat = phrase.modal(closure, (1.18, 3.8, 8.3), 0.17)
    chest = dsp.resonance(closure, phrase.rate, phrase.profile["body_hz"], 56)
    return 0.77 * dsp.unit_rms(throat) + 0.42 * dsp.unit_rms(chest)


def _sauropod(phrase: Phrase) -> np.ndarray:
    # Long body cavity: spacing follows an approximate closed, open bore.
    breath = phrase.air * 0.36
    column = _harmonics(phrase, 5, 1.8) + 0.78 * np.sin(phrase.phase * 0.50) + breath
    bore = phrase.modal(column, (1.0, 3.0, 5.0), 0.06)
    return 0.84 * dsp.unit_rms(bore) + 0.37 * np.sin(phrase.phase * 0.72) + breath


def _armored(phrase: Phrase) -> np.ndarray:
    # Intermittent pressure releases produce short gular grunts.
    release = np.sin(np.pi * phrase.syllable) ** 2
    phase = phrase.phase + release * np.sin(phrase.phase * 1.38)
    rattle = np.sin(phase)
    puff = (rattle + 0.46 * np.sin(phase / 2)) * release + 0.72 * phrase.air
    chambers = phrase.modal(puff, (1.2, 2.35, 6.1), 0.12)
    return 0.9 * dsp.unit_rms(chambers) + 0.25 * phrase.air


def _grazer(phrase: Phrase) -> np.ndarray:
    nasal = _harmonics(phrase, 8, 1.52) * (0.68 + 0.32 * phrase.opening)
    cavities = phrase.modal(nasal + 0.24 * phrase.air, (1.26, 4.2, 8.9), 0.14)
    return 0.75 * dsp.unit_rms(cavities) + 0.34 * np.sin(phrase.phase)


def _crocodilian(phrase: Phrase) -> np.ndarray:
    exhale = (0.23 + 0.77 * np.sin(phrase.phase * 0.67) ** 6)
    glottis = np.tanh(2.0 * _harmonics(phrase, 11, 0.86) + 0.89 * phrase.air) * exhale
    belly = phrase.modal(glottis, (0.91, 3.15, 6.1), 0.31)
    return 0.82 * dsp.unit_rms(belly) + 0.29 * exhale * phrase.air


def _turtle(phrase: Phrase) -> np.ndarray:
    expelled = phrase.air * (0.9 + 0.47 * np.sin(phrase.phase * 0.32))
    hiss = phrase.modal(expelled, (2.1, 4.8, 9.8), 0.12)
    return 0.73 * dsp.unit_rms(hiss) + 0.41 * expelled


def _small_mammal(phrase: Phrase) -> np.ndarray:
    whistle = np.sin(phrase.phase) + 0.24 * np.sin(phrase.phase * 2.0)
    flutter = 0.75 + 0.25 * np.sin(TAU * phrase.position * 6.0)
    bark = phrase.modal(whistle * flutter + 0.33 * phrase.air, (1.24, 2.61, 4.8), 0.18)
    return 0.78 * dsp.unit_rms(bark) + 0.39 * whistle * flutter


def _large_mammal(phrase: Phrase) -> np.ndarray:
    larynx = _harmonics(phrase, 13, 1.09) + 0.47 * np.sin(phrase.phase * 0.59)
    grunt = np.tanh(larynx * (0.9 + 1.4 * phrase.opening) + 0.55 * phrase.air)
    return 0.90 * dsp.unit_rms(phrase.modal(grunt, (1.67, 4.1, 9.4), 0.24)) + 0.21 * phrase.air


def _ratite(phrase: Phrase) -> np.ndarray:
    second = phrase.phase * 1.38
    rasp = np.sin(phrase.phase + 1.2 * np.sin(second))
    rasp += 0.42 * np.sin(second) + 0.78 * phrase.air
    call = phrase.modal(np.tanh(2.3 * rasp), (0.97, 3.05, 5.9), 0.21)
    return 0.91 * dsp.unit_rms(call) + 0.27 * phrase.air


def _canid(phrase: Phrase) -> np.ndarray:
    # A long muzzle: an open jaw sings a near-pure howl, a closed one growls through the teeth.
    howl = _harmonics(phrase, 6, 1.7)
    growl = np.tanh(2.6 * np.sin(phrase.phase * 0.5 + 1.1 * phrase.air))
    jaw = phrase.opening**1.5
    mixed = jaw * howl + (1.0 - jaw) * growl + 0.28 * phrase.air
    muzzle = phrase.modal(mixed, (1.45, 3.4, 7.4), 0.2)
    return 0.8 * dsp.unit_rms(muzzle) + 0.32 * jaw * howl


def _monitor(phrase: Phrase) -> np.ndarray:
    # A giant monitor hisses through an open glottis over a gular rumble.
    exhale = phrase.air * (0.85 + 0.4 * phrase.opening)
    hiss = phrase.modal(exhale, (1.9, 4.4, 9.1), 0.14)
    rumble = np.tanh(1.7 * np.sin(phrase.phase * 0.5)) * (1.0 - 0.6 * phrase.opening)
    return 0.74 * dsp.unit_rms(hiss) + 0.3 * rumble + 0.3 * exhale


_FAMILIES = {
    "raptor": _raptor,
    "large_predator": _large_predator,
    "sauropod": _sauropod,
    "armored": _armored,
    "grazer": _grazer,
    "crocodilian": _crocodilian,
    "turtle": _turtle,
    "small_mammal": _small_mammal,
    "large_mammal": _large_mammal,
    "ratite": _ratite,
    "canid": _canid,
    "monitor": _monitor,
}


def _fit_pilot(clip: np.ndarray, count: int) -> np.ndarray:
    """Match the cue window without extreme pitch changes to short takes."""
    shortest = max(1, round(len(clip) * 0.78))
    longest = round(len(clip) * 1.25)
    fit = signal.resample(clip, min(longest, max(shortest, count)))
    if len(fit) > count:
        start = min(max(0, int(np.argmax(np.abs(fit))) - count // 4), len(fit) - count)
        return fit[start:start + count]
    return np.pad(fit, (0, count - len(fit)))


def _extended(profile: dict, event: str, count: int, seed: int, rate: int) -> np.ndarray:
    expression = _EXPRESSIONS[event]
    rng = np.random.default_rng(seed)
    time = np.arange(count) / rate
    position = time / (count / rate)
    weight = float(profile["weight"])
    depth = float(profile["brightness"])
    pulses = max(1, int(profile["pulses"]) + expression.pulse_delta)
    syllable = (position * pulses + 0.10 * dsp.drift(rng, time, 14)) % 1.0
    pulse = np.sin(np.pi * syllable) ** 0.83
    ramp = np.sin(0.5 * np.pi * np.minimum(position / expression.onset, 1.0)) ** 2
    pressure = ramp * np.exp(-expression.decay * position) * (0.18 + 0.82 * pulse)
    pressure *= 1.0 + 0.14 * dsp.drift(rng, time, 24)
    opening = np.clip(0.18 + pulse * 0.64 + 0.13 * dsp.drift(rng, time, 17), 0.0, 1.0)
    pitch = float(profile["pitch_hz"]) * rng.uniform(0.92, 1.08)
    pitch = pitch * dsp.contour(expression.pitch, position) * (1 + 0.08 * dsp.drift(rng, time, 51))
    ceiling = max(1, int(rate * 0.38 / pitch.max()))
    air = dsp.band_noise(rng, count, rate, 145 + 190 * depth, 1900 + 6600 * depth)
    air = dsp.unit_rms(air)
    phrase = Phrase(profile, TAU * dsp.phase(pitch, rate), ceiling, opening, position, syllable, rate, air)
    voiced = _FAMILIES[profile["family"]](phrase)
    breath = expression.breath
    if event in {"breath", "idle"}:
        voiced *= 0.36 if weight > 0.7 else 0.21
    return pressure * float(profile["pressure"]) * (0.60 * voiced + 0.39 * breath * air)


# Families whose anatomy needs its own cavity model rather than the shared phrase.
_DEDICATED = {
    "crested_hadrosaur": crest_voice.render,
    "ceratopsian": horned_voice.render,
}


def render(profile: dict, event: str, count: int, seed: int, rate: int) -> np.ndarray:
    dedicated = _DEDICATED.get(profile["family"])
    if dedicated is not None:
        return dedicated(profile, event, count, seed, rate)
    pilot = profile.get("pilot")
    if pilot is not None and event in voice.SPECIES[pilot]:
        # The footprint-compatible take is calculated anew for each variant.
        method = "hybrid" if event == "call" else "source_filter"
        return _fit_pilot(voice.render_species(pilot, event, seed, method, rate), count)
    return _extended(profile, event, count, seed, rate)
