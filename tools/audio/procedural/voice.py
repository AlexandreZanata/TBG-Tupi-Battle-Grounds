"""Offline bioacoustic candidates: respiratory excitation, articulation and body resonance."""

from dataclasses import dataclass
import json
from pathlib import Path

import numpy as np
from scipy import signal

from . import dsp
from .soundgen import render as render_soundgen
from .soundgen import soundgen_version as soundgen_version


ALGORITHM_VERSION = 1
METHODS = ("source_filter", "nonlinear", "physical", "hybrid")
SOUNDGEN_METHOD = "soundgen"
PROFILE_PATH = Path(__file__).with_name("profiles") / "pilot_species.json"
_catalogue = json.loads(PROFILE_PATH.read_text(encoding="utf-8"))
if _catalogue["schema_version"] != 1:
    raise ValueError("Unsupported pilot species profile schema")
PROFILES = _catalogue["species"]
BEHAVIORS = _catalogue["behaviors"]
SPECIES = {name: tuple(profile["behaviors"]) for name, profile in PROFILES.items()}
SOUNDGEN_SPECIES = tuple(
    name for name, profile in PROFILES.items() if profile["family"] != "wing_insect"
)
_TAU = 2 * np.pi


@dataclass(frozen=True)
class Phrase:
    """Render-time controls for a single seeded respiratory phrase."""

    rate: int
    time: np.ndarray
    pressure: np.ndarray
    opening: np.ndarray
    cycles: np.ndarray
    profile: dict
    air: float
    rng: np.random.Generator


def _respiration(
    position: np.ndarray, count: int, width: float, rng: np.random.Generator
) -> np.ndarray:
    pressure = np.zeros_like(position)
    for pulse in range(count):
        start = (pulse + rng.uniform(0.025, 0.11)) / count
        length = width * rng.uniform(0.85, 1.0) / count
        local = np.clip((position - start) / length, 0.0, 1.0)
        attack = rng.uniform(0.65, 1.5)
        strength = rng.uniform(0.70, 1.0)
        release = 0.85 + 0.16 * pulse
        pressure += strength * np.sin(np.pi * local**attack) ** 1.1 * np.exp(-release * local)
    return pressure


def _phrase(profile: dict, behavior: dict, seed: int, rate: int) -> Phrase:
    rng = np.random.default_rng(seed)
    seconds = profile["duration_s"] * behavior["duration"] * rng.uniform(0.88, 1.12)
    time = np.arange(round(rate * seconds)) / rate
    position = time / seconds
    count = max(1, profile["pulses"] + behavior["pulses"])
    pressure = _respiration(position, count, profile["pulse_width"], rng)
    pressure *= 1 + 0.19 * dsp.drift(rng, time, 28)
    opening = np.clip(pressure * 1.4 + 0.14 * dsp.drift(rng, time, 9), 0.0, 1.0)
    notes = (position * count) % 1.0 if profile["family"] == "bird" else position
    frequency = dsp.contour(profile["pitch_hz"], notes) * behavior["pitch"]
    roughness = profile["roughness"]
    frequency *= rng.uniform(0.9, 1.1) * (
        1 + 0.17 * roughness * dsp.drift(rng, time, 58) + 0.14 * opening
    )
    air = min(profile["breathiness"] * behavior["breath"], 1.45)
    return Phrase(
        rate, time, pressure * behavior["pressure"], opening, dsp.phase(frequency, rate),
        profile, air, rng,
    )


def _harmonics(cycles: np.ndarray, opening: np.ndarray, count: int, slope: float) -> np.ndarray:
    """Band-limited finite glottal closure pulse whose duty changes with pressure."""
    wave = np.zeros_like(cycles)
    duty = 0.26 + 0.35 * opening
    for harmonic in range(1, count + 1):
        strength = np.sin(np.pi * harmonic * duty) / harmonic**slope
        wave += strength * np.sin(_TAU * harmonic * cycles - np.pi * harmonic * duty)
    return wave


def _source_filter(phrase: Phrase) -> np.ndarray:
    family = phrase.profile["family"]
    cycles = phrase.cycles
    if family == "bird":
        # Two asymmetric sides of an illustrative syrinx can sing simultaneously.
        primary = _TAU * cycles
        second = primary * phrase.profile["secondary_ratio"]
        return np.sin(primary + 0.3 * np.sin(second)) + 0.27 * np.sin(second)
    if family == "amphibian":
        pulse = 0.48 + 0.52 * np.sin(np.pi * phrase.time * 28) ** 4
        return _harmonics(cycles, phrase.opening, 9, 0.68) * pulse
    if family == "small_herbivore":
        return _harmonics(cycles, phrase.opening, 7, 1.45)
    if family == "breathy_theropod":
        return _harmonics(cycles, phrase.opening, 15, 0.9)
    sub = np.sin(np.pi * cycles) * (0.35 + 0.6 * phrase.opening)
    return _harmonics(cycles, phrase.opening, 23, 0.74) + sub


def _nonlinear_source(phrase: Phrase) -> np.ndarray:
    """Use a pressure-dependent asymmetric closure and interacting oscillators."""
    primary = _TAU * phrase.cycles
    second = primary * phrase.profile["secondary_ratio"]
    rough = phrase.profile["roughness"]
    drive = 1.3 + 3.6 * rough * phrase.opening
    flutter = 0.68 + 0.32 * np.sin(second * 0.5)
    interaction = np.sin(primary + (0.35 + rough) * np.sin(second))
    interaction += rough * np.sin(second + 0.47 * np.sin(primary)) * flutter
    closure = np.tanh(drive * (interaction - 0.22 * phrase.opening))
    if phrase.profile["family"] == "amphibian":
        closure *= 0.28 + 0.72 * np.sin(np.pi * phrase.time * 34) ** 6
    return closure


def _impulses(cycles: np.ndarray) -> np.ndarray:
    """Translate successive tissue or wing cycles into force impulses."""
    return np.diff(np.floor(cycles), prepend=0.0)


def _physical_source(phrase: Phrase) -> np.ndarray:
    """Excite damped tissue and air modes from finite respiratory force pulses."""
    profile = phrase.profile
    strikes = _impulses(phrase.cycles)
    strikes *= 0.7 + phrase.opening * 0.6 + 0.18 * dsp.drift(phrase.rng, phrase.time, 45)
    branch = _impulses(phrase.cycles * profile["secondary_ratio"] + 0.42)
    # The first cycle begins before the cue for the phase-shifted branch.
    branch[0] = 0.0
    body = profile["body_hz"]
    if profile["family"] == "bird":
        # Narrow air jets and two coupled modes instead of a glottal closure.
        mode = dsp.resonance(strikes, phrase.rate, body * 1.65, 118)
        return mode + 0.62 * dsp.resonance(branch, phrase.rate, body * 2.25, 178)
    if profile["family"] == "amphibian":
        sac = dsp.resonance(strikes, phrase.rate, body, 48)
        pulse = 0.35 + 0.65 * np.sin(np.pi * phrase.time * 22) ** 6
        return (sac + 0.5 * dsp.resonance(branch, phrase.rate, body * 2.1, 102)) * pulse
    low = dsp.resonance(strikes, phrase.rate, body, max(43, body * 0.23))
    bright = dsp.resonance(strikes + 0.32 * branch, phrase.rate, body * 3.25, body)
    return low + 0.48 * bright


def _wing_source(phrase: Phrase, method: str) -> np.ndarray:
    """Papery aerodynamic wing passes with paired, slightly asynchronous beats."""
    time, rate, rng = phrase.time, phrase.rate, phrase.rng
    wings = phrase.cycles
    other = wings * phrase.profile["secondary_ratio"] + 0.42
    air = dsp.band_noise(rng, len(time), rate, 230, 7900)
    pressure = np.sin(_TAU * wings) ** 8 + 0.60 * np.sin(_TAU * other) ** 8
    drag = air * (0.12 + pressure)
    if method == "source_filter":
        return drag
    if method == "nonlinear":
        return np.tanh(drag * 1.8 + 0.34 * np.sin(_TAU * (wings + 0.22 * np.sin(_TAU * other))))
    force = _impulses(wings) + 0.58 * _impulses(other)
    force[0] = 0.0
    paper = dsp.resonance(force, rate, 530, 189) + 0.52 * dsp.resonance(force, rate, 1640, 520)
    if method == "physical":
        return dsp.unit_rms(paper) + 0.27 * dsp.unit_rms(drag)
    return 0.7 * dsp.unit_rms(drag) + 0.53 * dsp.unit_rms(paper)


def _voiced_source(phrase: Phrase, method: str) -> np.ndarray:
    if method == "source_filter":
        return _source_filter(phrase)
    if method == "nonlinear":
        return _nonlinear_source(phrase)
    if method == "physical":
        return _physical_source(phrase)
    modal = dsp.unit_rms(_physical_source(phrase))
    nonlinear = dsp.unit_rms(_nonlinear_source(phrase))
    return nonlinear * (0.42 + 0.48 * phrase.opening) + 0.45 * modal


def _articulate(phrase: Phrase, method: str, unvoiced: bool) -> np.ndarray:
    rate, pressure, opening = phrase.rate, phrase.pressure, phrase.opening
    profile = phrase.profile
    if profile["family"] == "wing_insect":
        source = _wing_source(phrase, method)
        wings = dsp.formant_bank(source, rate, profile["formants"], opening, profile["opening"])
        return (0.61 * dsp.unit_rms(wings) + 0.26 * dsp.unit_rms(source)) * pressure

    air = dsp.band_noise(phrase.rng, len(pressure), rate, 240, 7200)
    air = dsp.unit_rms(air) * phrase.air * (0.8 + 0.22 * opening)
    voiced = 0.17 if unvoiced else 1.0
    source = dsp.unit_rms(_voiced_source(phrase, method))
    excited = voiced * source + 0.6 * air
    tract = dsp.formant_bank(excited, rate, profile["formants"], opening, profile["opening"])
    chest = dsp.resonance(excited, rate, profile["body_hz"], max(48, profile["body_hz"] * 0.36))
    softness = 0.25 + 0.12 * float(profile["family"] == "heavy_theropod")
    mix = 0.76 * dsp.unit_rms(tract) + softness * dsp.unit_rms(chest) + 0.26 * air
    if profile["family"] == "breathy_theropod":
        snap = dsp.band_noise(phrase.rng, len(pressure), rate, 1000, 7200)
        edge = np.maximum(np.diff(pressure, prepend=0.0), 0.0)
        mix += np.minimum(edge * rate * 0.1, 1.0) * snap * 0.48
    return mix * pressure


def render_species(
    species: str, behavior: str, seed: int, method: str, sample_rate: int
) -> np.ndarray:
    """Render a seeded mono candidate at the requested rate, before mastering."""
    if species not in SPECIES or behavior not in SPECIES[species]:
        raise ValueError(f"Unknown pilot species or behavior: {species} / {behavior}")
    if type(seed) is not int or not 0 <= seed < 2**64:
        raise ValueError("Voice seed must be an unsigned 64-bit integer")
    if type(sample_rate) is not int or not 16000 <= sample_rate <= 96000:
        raise ValueError("Voice sample rate must be an integer between 16000 and 96000 Hz")

    profile, expression = PROFILES[species], BEHAVIORS[behavior]
    if method == SOUNDGEN_METHOD:
        if species not in SOUNDGEN_SPECIES:
            raise ValueError("Soundgen requires a vocal source and cannot model an insect wing pass")
        phrase = _phrase(profile, expression, seed, sample_rate)
        pitch = np.asarray(profile["pitch_hz"]) * expression["pitch"]
        wave = render_soundgen(
            seed, len(phrase.time) / sample_rate, sample_rate, pitch, profile["formants"],
            phrase.air, behavior == "breath",
        )
        pressure = np.interp(
            np.linspace(0, 1, len(wave)),
            np.linspace(0, 1, len(phrase.pressure)),
            phrase.pressure,
        )
        return dsp.smooth_edge(0.34 * np.tanh(dsp.unit_rms(wave)) * pressure, sample_rate, 8, 24)
    if method not in METHODS:
        raise ValueError(f"Unknown procedural voice method: {method}")

    # Nonlinear closure and force impulses create higher partials. Oversampling
    # leaves the final polyphase filter room to reject folded energy.
    rate = sample_rate * 2
    phrase = _phrase(profile, expression, seed, rate)
    mixed = _articulate(phrase, method, behavior == "breath")
    wave = signal.resample_poly(0.54 * np.tanh(mixed), 1, 2)
    return dsp.smooth_edge(wave, sample_rate, 8, 24)
