"""Timed breaths and voiced syllables that excite creature voices with dedicated anatomy."""

from dataclasses import dataclass, replace

import numpy as np

from procedural import dsp

TAU = 2 * np.pi
KINDS = frozenset({"voice", "snort", "huff", "inhale"})


@dataclass(frozen=True)
class Note:
    """One breath or voiced syllable, placed in fractions of the cue length."""

    kind: str
    at: float
    span: float
    pitch: tuple[float, ...] = (1.0,)
    level: float = 1.0
    breath: float = 0.25
    rough: float = 0.0
    attack: float = 0.2
    decay: float = 0.8
    # Aspiration that sounds before the folds close, as a fraction of the note.
    lead: float = 0.0
    # Share of the excitation sent through the nose instead of the open mouth.
    nasal: float = 1.0


@dataclass(frozen=True)
class Source:
    """Family constants of the larynx and nostrils."""

    slope: float
    tremor_hz: float
    flutter_hz: float
    # Relative pitch spread between takes; small when a resonator holds the larynx in tune.
    spread: float = 0.05
    # Cycle-to-cycle pitch wander of relaxed phonation.
    jitter: float = 0.01


@dataclass(frozen=True)
class Excitation:
    """Air entering the nasal passage and the open mouth."""

    nasal: np.ndarray
    oral: np.ndarray


def choose(alternatives: tuple[tuple[Note, ...], ...], rng: np.random.Generator) -> tuple[Note, ...]:
    return alternatives[int(rng.integers(len(alternatives)))]


def _jitter(note: Note, spread: float, rng: np.random.Generator) -> Note:
    """Small seeded timing, pitch and effort changes between takes of one gesture."""
    at = float(np.clip(note.at + rng.normal(0.0, 0.01), 0.0, 0.95))
    span = min(note.span * rng.uniform(0.93, 1.05), 1.0 - at)
    bend = 0.6 * spread
    return replace(note, at=at, span=span, level=note.level * rng.uniform(0.88, 1.06),
                   pitch=tuple(value * rng.uniform(1.0 - bend, 1.0 + bend) for value in note.pitch))


def _envelope(local: np.ndarray, attack: float, decay: float) -> np.ndarray:
    rise = np.sin(0.5 * np.pi * np.minimum(local / max(attack, 1e-3), 1.0)) ** 2
    tail = np.cos(0.5 * np.pi * np.clip((local - 0.82) / 0.18, 0.0, 1.0)) ** 2
    return rise * np.exp(-decay * local) * tail


_PARTIALS = 48


def _glottal(cycles: np.ndarray, frequency: np.ndarray, tilt: np.ndarray, rate: int) -> np.ndarray:
    """Band-limited closure pulses without spectral nulls, so every tube mode can be driven.

    Schroeder phases spread each pulse across its period: strong low partials no longer
    stack into one spike, which leaves loudness headroom under the bank's true-peak limit.
    """
    wave = np.zeros_like(cycles)
    for harmonic in range(1, _PARTIALS + 1):
        audible = harmonic * frequency < 0.42 * rate
        if not audible.any():
            break
        offset = np.pi * harmonic * (harmonic - 1) / _PARTIALS
        wave += audible * np.power(float(harmonic), -tilt) * np.sin(TAU * harmonic * cycles + offset)
    return wave


def _voiced(note: Note, source: Source, reference: float, local: np.ndarray, time: np.ndarray,
            air: np.ndarray, rng: np.random.Generator, rate: int) -> np.ndarray:
    frequency = reference * dsp.contour(list(note.pitch), local)
    wander = (source.jitter + 0.025 * note.rough) * dsp.drift(rng, time, 31)
    frequency *= 1.0 + 0.006 * np.sin(TAU * 4.7 * time) + wander
    cycles = dsp.phase(frequency, rate)
    shape = _envelope(local, note.attack, note.decay)
    # Harder pushes close the folds faster, which flattens the spectral tilt.
    folds = _glottal(cycles, frequency, source.slope + 0.7 * (1.0 - shape), rate)
    # Rough phonation: alternating cycle strength (period doubling) that grows as the note tires.
    doubling = note.rough * (0.45 + 0.55 * local)
    folds *= 1.0 - 0.6 * doubling * (0.5 + 0.5 * np.sin(np.pi * cycles))
    folds *= 1.0 - 0.38 * note.rough * (0.5 + 0.5 * np.sin(TAU * source.tremor_hz * time))
    # Strained folds saturate; relaxed ones stay nearly linear.
    folds = np.tanh((0.4 + 2.6 * note.rough) * dsp.unit_rms(folds))
    folds *= 1.0 + 0.04 * dsp.drift(rng, time, 57)
    voiced_local = np.clip((local - note.lead) / max(1.0 - note.lead, 1e-3), 0.0, 1.0)
    closure = _envelope(voiced_local, note.attack, note.decay) * (local >= note.lead)
    # Air leaks loudest before the folds meet, then settles under the voice.
    onset = 1.0 - np.clip((local - note.lead) / 0.08, 0.0, 1.0)
    aspiration = shape * note.breath * (0.2 + 1.6 * onset) * air
    return closure * dsp.unit_rms(folds) * (1.0 - 0.35 * note.breath) + aspiration


def _breath(note: Note, source: Source, local: np.ndarray, time: np.ndarray, air: np.ndarray,
            rng: np.random.Generator, rate: int) -> np.ndarray:
    shape = _envelope(local, note.attack, note.decay)
    if note.kind != "snort":
        return shape * air * (0.7 if note.kind == "inhale" else 1.0)
    # Nostril tissue flapping in the jet gives a snort its rattle.
    flap = source.flutter_hz * rng.uniform(0.86, 1.14) * (1.0 + 0.12 * dsp.drift(rng, time, 9))
    flutter = 0.32 + 0.68 * (0.5 + 0.5 * np.sin(TAU * dsp.phase(flap, rate)))
    return shape * air * flutter**2


def excite(notes: tuple[Note, ...], source: Source, profile: dict, count: int,
           rng: np.random.Generator, rate: int) -> Excitation:
    """Sum every note into nasal and oral excitation for the family's fixed cavities."""
    time = np.arange(count) / rate
    reference = float(profile["pitch_hz"]) * rng.uniform(1.0 - source.spread, 1.0 + source.spread)
    top = 900.0 + 5600.0 * float(profile["brightness"])
    airs = {
        "voice": dsp.band_noise(rng, count, rate, 180.0, top),
        "huff": dsp.band_noise(rng, count, rate, 110.0, top * 0.8),
        "snort": dsp.band_noise(rng, count, rate, 90.0, top),
        "inhale": dsp.band_noise(rng, count, rate, 650.0, top * 1.2),
    }
    airs = {kind: dsp.unit_rms(noise) for kind, noise in airs.items()}
    nasal, oral = np.zeros(count), np.zeros(count)
    for note in notes:
        if note.kind not in KINDS:
            raise ValueError(f"unknown vocal gesture {note.kind!r}")
        note = _jitter(note, source.spread, rng)
        start = min(int(note.at * count), count - 1)
        length = min(int(note.span * count), count - start)
        if length < 32:
            continue
        span = slice(start, start + length)
        local = np.arange(length) / length
        if note.kind == "voice":
            wave = _voiced(note, source, reference, local, time[span], airs["voice"][span], rng, rate)
        else:
            wave = _breath(note, source, local, time[span], airs[note.kind][span], rng, rate)
        nasal[span] += note.nasal * note.level * wave
        oral[span] += (1.0 - note.nasal) * note.level * wave
    return Excitation(nasal, oral)


def matched(filtered: np.ndarray, excitation: np.ndarray) -> np.ndarray:
    """Keep a cavity's output at the level of the air that entered it."""
    level = float(np.sqrt(np.mean(excitation**2)))
    return dsp.unit_rms(filtered) * level if level > 0.0 else filtered


# Peak handed to the bank's soft clipper: effortful cues are driven harder so their
# pressure peaks round off and they reach the bank loudness under the true-peak limit.
_DRIVE = {"attack": 2.4, "hit": 2.0, "windup": 2.0, "call": 1.5, "alert": 1.5, "death": 1.5}


def driven(wave: np.ndarray, event: str) -> np.ndarray:
    return wave * (_DRIVE.get(event, 1.0) / max(float(np.max(np.abs(wave))), 1e-9))
