"""Procedural ancestral gateway cues (ADR-0061): biome hums and the transit layers.

The four hums are periodic standing-energy drones: snapped partials, resonant band noise
and a faint high shimmer, colored per biome. The transit cues share the hums' key (A/E) and
layer without masking each other: the hums sit low-mid, dissolve and materialize mid-high
and the absorb thump in the sub band. Everything is seeded CPU synthesis; no recordings or
models are involved.
"""

import numpy as np

from scipy import signal

from procedural import dsp as voice_dsp
from . import loop_synth as ls

TAU = 2.0 * np.pi


# ----------------------------------------------------------------------------- hum layers

def _drone(time, rate, rng, f0, partials):
    """Partials as (ratio, amplitude, beating detune in Hz), all whole cycles in the loop."""
    out = np.zeros_like(time)
    for ratio, amp, detune in partials:
        phase = rng.uniform(0.0, TAU)
        out += amp * ls.tone(time, rate, f0 * ratio, phase)
        if detune:
            out += 0.7 * amp * ls.tone(time, rate, f0 * ratio + detune, phase + 1.3)
    return out


def _pulse(time, rate, hz, depth):
    """The slow breathing of standing energy, a whole number of cycles per loop."""
    return 1.0 - depth * (0.5 + 0.5 * ls.tone(time, rate, hz, -np.pi / 2))


def _sparkle(time, rate, rng, per_second, low, high, level):
    """Faint glints of light: short Hann sine grains scattered around the loop."""
    out = np.zeros_like(time)
    for start in ls.onsets(rng, len(time), rate, 1.0 / per_second, 0.45):
        length = int(rate * rng.uniform(0.008, 0.024))
        t = np.arange(length) / rate
        hz = np.exp(rng.uniform(np.log(low), np.log(high)))
        ls.place(out, level * rng.uniform(0.4, 1.0) * ls.hann(length)[:length]
                 * np.sin(TAU * hz * t), start)
    return out


def _body(size, rate, rng, peaks, low=60.0, high=3000.0):
    source = ls.noise(rng, size, rate, low, high)
    out = np.zeros(size)
    for hz, q, amp in peaks:
        out += amp * ls.peak(source, rate, hz, q)
    return out / max(float(np.sqrt(np.mean(out**2))), 1e-12)


def _drips(time, rate, rng, per_second, level):
    """Water drops: a short upward-chirping cavity ring."""
    out = np.zeros_like(time)
    for start in ls.onsets(rng, len(time), rate, 1.0 / per_second, 0.5):
        length = int(rate * 0.06)
        t = np.arange(length) / rate
        hz = rng.uniform(700.0, 1300.0) * (1.0 + 0.9 * (1.0 - np.exp(-t / 0.008)))
        ring = np.sin(TAU * np.cumsum(hz) / rate) * np.exp(-t / 0.012) * (-np.expm1(-t / 0.0008))
        ls.place(out, level * rng.uniform(0.35, 1.0) * ring, start)
    return out


def _rustle(time, rate, rng, per_second, level):
    """Breathy leaf and moss rustles: band-noise grains of a few tens of milliseconds."""
    out = np.zeros_like(time)
    for start in ls.onsets(rng, len(time), rate, 1.0 / per_second, 0.5):
        length = int(rate * rng.uniform(0.03, 0.09))
        grain = voice_dsp.band_noise(rng, length, rate, 900.0, 4200.0) * ls.hann(length)[:length]
        ls.place(out, level * rng.uniform(0.3, 1.0) * grain, start)
    return out


def hum_city(time, rate, rng):
    """Stone resonance and clean fifths: D drone with A and the octave, a carved-stone body."""
    size = len(time)
    drone = _drone(time, rate, rng, 73.4, ((1, 0.55, 0), (1.5, 0.5, 0), (2, 0.45, 0),
                                           (3, 0.34, 0), (4.5, 0.2, 0), (6, 0.12, 0)))
    stone = _body(size, rate, rng, ((310.0, 7.0, 1.0), (520.0, 9.0, 0.7), (870.0, 11.0, 0.45),
                                    (1240.0, 14.0, 0.25)))
    shimmer = (0.018 * ls.tone(time, rate, 73.4 * 30) * ls.drift(rng, size, 9, 0.2, 1.0)
               + 0.012 * ls.tone(time, rate, 73.4 * 45) * ls.drift(rng, size, 11, 0.2, 1.0))
    out = drone * _pulse(time, rate, 0.25, 0.18) + 0.32 * stone * ls.drift(rng, size, 5, 0.6, 1.0)
    return out + shimmer + _sparkle(time, rate, rng, 3.0, 2600.0, 5200.0, 0.03)


def hum_forest(time, rate, rng):
    """Mossy and breathing: an A drone with soft beating partials and rustling breath."""
    size = len(time)
    drone = _drone(time, rate, rng, 55.0, ((1, 0.5, 0), (2, 0.42, 0.375), (3, 0.34, 0),
                                           (5, 0.2, 0.25), (7, 0.08, 0)))
    breath = ls.sos(ls.noise(rng, size, rate, 220.0, 1700.0), rate, "lowpass", 1400.0)
    breath *= ls.drift(rng, size, 6, 0.25, 1.0) * ls.drift(rng, size, 31, 0.6, 1.0)
    rustle = ls.sos(_rustle(time, rate, rng, 5.0, 0.11), rate, "lowpass", 3200.0)
    shimmer = ls.sos(_sparkle(time, rate, rng, 2.5, 2000.0, 3800.0, 0.028), rate, "lowpass", 3600.0)
    return drone * _pulse(time, rate, 0.125, 0.22) + 0.34 * breath + rustle + shimmer


def hum_basin(time, rate, rng):
    """Watery: a low G drone beating slowly against itself, a gurgling bed and drips."""
    size = len(time)
    drone = _drone(time, rate, rng, 49.0, ((1, 0.45, 0.5), (2, 0.42, 0.25), (3, 0.34, 0),
                                           (4, 0.22, 0.5), (6, 0.1, 0)))
    water = ls.noise(rng, size, rate, 150.0, 900.0) * ls.drift(rng, size, 40, 0.35, 1.0)
    water = ls.peak(water, rate, 420.0, 3.0)
    shimmer = _sparkle(time, rate, rng, 2.0, 2400.0, 4600.0, 0.022)
    return (drone * _pulse(time, rate, 0.25, 0.12) + 0.3 * water / max(np.std(water), 1e-12)
            + _drips(time, rate, rng, 1.2, 0.12) + shimmer)


def hum_highlands(time, rate, rng):
    """Thin and wind-swept: a light E drone, high crystalline partials and gusting air."""
    size = len(time)
    drone = _drone(time, rate, rng, 82.4, ((1, 0.32, 0), (2, 0.4, 0), (3, 0.34, 0), (4, 0.24, 0), (6, 0.1, 0)))
    crystal = np.zeros(size)
    for hz, amp in ((1760.0, 0.05), (2637.0, 0.04), (3530.0, 0.03), (4186.0, 0.022)):
        crystal += amp * ls.tone(time, rate, hz, rng.uniform(0, TAU)) * ls.drift(rng, size, 7, 0.1, 1.0)
    gust = ls.drift(rng, size, 6, 0.15, 1.0) ** 1.6
    wind = ls.noise(rng, size, rate, 300.0, 2800.0) * gust
    whistle = ls.peak(ls.noise(rng, size, rate, 600.0, 2000.0), rate, 1180.0, 30.0)
    whistle *= gust**2 / max(float(np.std(whistle)), 1e-12)
    return (drone * _pulse(time, rate, 0.25, 0.15) + crystal + 0.16 * wind + 0.03 * whistle
            + _sparkle(time, rate, rng, 3.5, 3000.0, 6500.0, 0.03))


# ------------------------------------------------------------------------- transit layers

def _bands(rng, size, rate, centres, weights):
    """A moving band of air: fixed band-pass layers crossfaded by time-varying weights."""
    white = rng.standard_normal(size)
    out = np.zeros(size)
    for centre, weight in zip(centres, weights):
        band = signal.butter(2, (centre / 1.5, min(centre * 1.5, 0.45 * rate)), "bandpass",
                             fs=rate, output="sos")
        out += weight * signal.sosfilt(band, white)
    return out


def _sweep_weights(centres, path):
    """Gaussian weights in log-frequency around a moving centre `path(position)`."""
    centre = np.log(path)
    return [np.exp(-0.5 * ((np.log(c) - centre) / 0.35) ** 2) for c in centres]


def _grains(time, rate, rng, density, pitch, level, length_s=(0.006, 0.02)):
    """Glitter: sine grains whose rate and pitch follow per-sample curves; clipped at the end."""
    out = np.zeros_like(time)
    expected = np.cumsum(density) / rate
    marks = np.flatnonzero(np.diff(np.floor(expected + rng.uniform(0, 1)))) if expected[-1] else []
    for start in marks:
        length = int(rate * rng.uniform(*length_s))
        stop = min(len(time), start + length)
        t = np.arange(stop - start) / rate
        hz = pitch[start] * rng.uniform(0.85, 1.18)
        grain = np.sin(TAU * hz * t + rng.uniform(0, TAU)) * ls.hann(length)[: stop - start]
        out[start:stop] += level[start] * rng.uniform(0.35, 1.0) * grain
    return out


CENTRES = (600.0, 900.0, 1350.0, 2000.0, 3000.0, 4500.0, 6700.0)


def _dissolve(time, rate, rng, peak_at, top_hz, glitter_rate):
    seconds = time[-1] + 1.0 / rate
    u = time / seconds
    rise = np.clip(u / peak_at, 0.0, 1.0)
    fall = np.clip((1.0 - u) / (1.0 - peak_at), 0.0, 1.0)
    envelope = np.sin(0.5 * np.pi * rise) ** 2 * np.sin(0.5 * np.pi * fall) ** 1.2
    path = 800.0 * (top_hz / 800.0) ** (u**0.8)
    whoosh = _bands(rng, len(time), rate, CENTRES, _sweep_weights(CENTRES, path))
    whoosh *= envelope / max(float(np.std(whoosh)), 1e-12)
    glints = np.sin(0.5 * np.pi * np.clip(u / (peak_at + 0.1), 0, 1)) ** 2 * np.clip(
        (1.0 - u) / 0.12, 0.0, 1.0)
    glitter = _grains(time, rate, rng, glitter_rate * (0.15 + u**1.3), 1900.0 * 4.0 ** u, glints)
    lift = sum(a * np.sin(TAU * np.cumsum(880.0 * r * 2.0 ** (u * 1.0)) / rate)
               for r, a in ((1.0, 0.05), (1.5, 0.035), (2.0, 0.02)))
    out = 0.22 * whoosh + 0.30 * glitter + lift * envelope
    return voice_dsp.smooth_edge(_highpass(out, rate, 420.0), rate, 4.0, 30.0)


def _highpass(wave, rate, hz):
    return signal.sosfiltfilt(signal.butter(2, hz, "highpass", fs=rate, output="sos"), wave)


def _lowpass(wave, rate, hz):
    return signal.sosfiltfilt(signal.butter(4, hz, "lowpass", fs=rate, output="sos"), wave)


def dissolve_a(time, rate, rng):
    """A body turning to light: an airy whoosh rising to its peak, glitter climbing two octaves."""
    return _dissolve(time, rate, rng, 0.62, 5200.0, 95.0)


def dissolve_b(time, rate, rng):
    """The second dissolve: an earlier crest, a higher sweep and denser glitter."""
    return _dissolve(time, rate, rng, 0.52, 6400.0, 130.0)


def abort(time, rate, rng):
    """The dissolve run backwards: glitter falling back into the body, a reversing sweep."""
    forward = _dissolve(time, rate, rng, 0.45, 5200.0, 110.0)
    return voice_dsp.smooth_edge(forward[::-1].copy(), rate, 6.0, 40.0)


def charge(time, rate, rng):
    """The veil gathering: a fifth gliding up an octave over a rising band of air."""
    seconds = time[-1] + 1.0 / rate
    u = time / seconds
    swell = u**2.2 * np.clip((1.0 - u) / 0.12, 0.0, 1.0) ** 0.7
    glide = 2.0 ** u
    tone = (np.sin(TAU * np.cumsum(330.0 * glide) / rate)
            + 0.6 * np.sin(TAU * np.cumsum(495.0 * glide) / rate)
            + 0.25 * np.sin(TAU * np.cumsum(990.0 * glide) / rate))
    air = _bands(rng, len(time), rate, CENTRES, _sweep_weights(CENTRES, 1000.0 * 3.5**u))
    air /= max(float(np.std(air)), 1e-12)
    out = swell * (0.22 * tone + 0.16 * air)
    return voice_dsp.smooth_edge(_highpass(out, rate, 260.0), rate, 3.0, 25.0)


def absorb(time, rate, rng):
    """The light drawn into the veil: a soft sub pull gliding down into a low thump."""
    hz = 36.0 + 60.0 * np.exp(-time / 0.07)
    attack = 1.0 - np.exp(-time / 0.022)
    body = attack * np.exp(-np.maximum(time - 0.05, 0.0) / 0.075)
    sub = np.sin(TAU * np.cumsum(hz) / rate) + 0.25 * np.sin(TAU * np.cumsum(2.0 * hz) / rate)
    breath = voice_dsp.band_noise(rng, len(time), rate, 60.0, 220.0) * body * 0.12
    out = _lowpass(sub * body + breath, rate, 210.0)
    return voice_dsp.smooth_edge(out, rate, 6.0, 60.0)


def _materialize(time, rate, rng, land_at, chime_hz, exhale_s):
    seconds = time[-1] + 1.0 / rate
    u = time / seconds
    landing = int(land_at * rate)
    toward = np.clip(time / land_at, 0.0, 1.0)
    swell = toward**3.2 * np.where(time < land_at, 1.0, np.exp(-(time - land_at) / 0.05))
    path = 5600.0 * (1100.0 / 5600.0) ** toward
    whoosh = _bands(rng, len(time), rate, CENTRES, _sweep_weights(CENTRES, path))
    whoosh *= swell / max(float(np.std(whoosh)), 1e-12)
    density = 20.0 + 160.0 * toward**2 * (time < land_at)
    glitter = _grains(time, rate, rng, density, 7600.0 * (chime_hz * 2.0 / 7600.0) ** toward,
                      toward**1.5 * (time < land_at))
    chime = np.zeros_like(time)
    t = time[landing:] - time[landing]
    soft = -np.expm1(-t / 0.007)
    for ratio, amp, decay in ((0.5, 0.35, 0.32), (1.0, 1.0, 0.34), (2.0, 0.32, 0.22),
                              (2.99, 0.18, 0.15), (4.1, 0.07, 0.09)):
        chime[landing:] += amp * np.sin(TAU * chime_hz * ratio * t) * np.exp(-t / decay)
    chime[landing:] *= soft
    exhale = np.zeros_like(time)
    exhale[landing:] = (voice_dsp.band_noise(rng, len(t), rate, 250.0, 1800.0)
                        * (-np.expm1(-t / 0.04)) * np.exp(-t / exhale_s))
    out = (0.20 * whoosh + 0.30 * glitter + 0.16 * chime
           + 0.10 * exhale / max(float(np.std(exhale[landing:])), 1e-12))
    return voice_dsp.smooth_edge(_highpass(out, rate, 300.0), rate, 4.0, 60.0)


def materialize_a(time, rate, rng):
    """Light condensing: converging glitter and a reverse swell landing on a warm A chime."""
    return _materialize(time, rate, rng, 0.9, 880.0, 0.16)


def materialize_b(time, rate, rng):
    """The second landing: later, on an E chime, with a longer exhale."""
    return _materialize(time, rate, rng, 0.96, 659.25, 0.2)


# Cue id, event, region, synthesis, seconds, loop, max-momentary target (LUFS), distance, priority.
CUES = (
    ("portal_hum_city_loop", "hum_city", "capital", hum_city, 8.0, True, -31.0, 14, 15),
    ("portal_hum_forest_loop", "hum_forest", "outer-forest", hum_forest, 8.0, True, -31.0, 14, 15),
    ("portal_hum_basin_loop", "hum_basin", "river-basin", hum_basin, 8.0, True, -31.0, 14, 15),
    ("portal_hum_highlands_loop", "hum_highlands", "ancient-highlands", hum_highlands, 8.0, True,
     -31.0, 14, 15),
    ("portal_charge_01", "charge", "", charge, 0.3, False, -27.0, 18, 50),
    ("portal_dissolve_01", "dissolve", "", dissolve_a, 1.2, False, -24.0, 26, 55),
    ("portal_dissolve_02", "dissolve", "", dissolve_b, 1.2, False, -24.0, 26, 55),
    ("portal_absorb_01", "absorb", "", absorb, 0.35, False, -26.0, 20, 55),
    ("portal_materialize_01", "materialize", "", materialize_a, 1.3, False, -24.0, 26, 55),
    ("portal_materialize_02", "materialize", "", materialize_b, 1.3, False, -24.0, 26, 55),
    ("portal_abort_01", "abort", "", abort, 0.6, False, -26.0, 18, 50),
)
