"""Procedural work one-shots for the ECO07 productive establishments (ADR-0050).

Every cue is synthesized from struck-mode resonators and seeded band noise: a pit saw and an
axe at the Forest Sawmill, hammer and chisel at the Basalt Quarry, a pick and an ore cart at the
Highland Mine, hide scraping at the Frontier Tannery and a loom at the Fiber Workshop; the Grand
Frontier Ranch (ADR-0051) adds hay forking, a filled water bucket and a fence mallet. No
recordings or models are involved. The client plays them as positioned spot ambience near each
establishment; they never reflect authoritative production.
"""

from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

import numpy as np

from factory.paths import ASSETS, RATE, REGISTRY
from procedural import dsp as voice_dsp, quality, specs
from procedural.effects import _at, _modes, _noise, _rub
from processing import dsp, encode
from . import catalogue, rendering

VERSION = 1
PREFIX = "sfx/spots/"
MODE = f"factory:procedural-v3/work-sites@v{VERSION}"
TARGET_LUFS_M = -31.0
MAX_DISTANCE_M = 22
PRIORITY = 15


def _strikes(time, rate, rng, at, strike):
    out = np.zeros_like(time)
    for offset in at:
        hit, local = _at(time, offset + rng.uniform(-0.03, 0.03))
        out[hit] += strike(local, rate, rng)
    return out


def _grit(time, rate, rng, start, count, spread, low=1600.0, high=7000.0):
    """Loose chips and dust settling after a strike."""
    out = np.zeros_like(time)
    for offset in start + rng.gamma(2.2, spread, size=count):
        first = int(offset * rate)
        if first >= len(time):
            continue
        length = min(len(time) - first, int(rng.uniform(0.004, 0.018) * rate))
        out[first:first + length] += (_rub(time[:length], rate, rng, low, high, 0.0006, 0.003)
                                      * rng.uniform(0.02, 0.08))
    return out


def saw(time, rate, rng):
    """Two strokes of a two-man pit saw: tooth rasp riding the stroke speed, through timber."""
    out = np.zeros_like(time)
    for start, length in ((0.05, 1.1), (1.3, 1.1)):
        inside, local = _at(time, start)
        local = local[local < length]
        stroke = np.sin(np.pi * local / length)
        teeth = np.cumsum(55.0 + 30.0 * stroke) / rate
        rasp = (0.5 + 0.5 * np.sin(2 * np.pi * teeth)) ** 3
        noise = _noise(rng, len(local), rate, 900.0, 5200.0)
        body = (voice_dsp.resonance(noise, rate, 420.0, 6.0)
                + 0.6 * voice_dsp.resonance(noise, rate, 1100.0, 8.0))
        idx = np.flatnonzero(inside)[:len(local)]
        out[idx] += stroke**1.5 * (0.32 * rasp * noise + 0.10 * body)
    return out


def chop(time, rate, rng):
    """An axe biting into a log twice, with chips flying."""
    def strike(t, rate, rng):
        base = 190.0 * rng.uniform(0.94, 1.06)
        return (0.45 * _modes(t, base, (1.0, 2.3, 3.9, 6.1), 0.06, rate)
                + 0.30 * _modes(t, 75.0, (1.0, 1.6), 0.09, rate)
                + 0.32 * _rub(t, rate, rng, 800.0, 6000.0, 0.0006, 0.02))
    out = _strikes(time, rate, rng, (0.05, 0.85), strike)
    return out + _grit(time, rate, rng, 0.06, 10, 0.03, 900.0, 4800.0)


def chisel(time, rate, rng):
    """Hammer on chisel on basalt: a bright ring, a cracking face and falling grit."""
    def strike(t, rate, rng):
        ring = 2150.0 * rng.uniform(0.97, 1.03)
        return (0.16 * _modes(t, ring, (1.0, 1.52, 2.61, 3.3), 0.09, rate)
                + 0.38 * _rub(t, rate, rng, 1500.0, 7000.0, 0.0005, 0.012)
                + 0.20 * _modes(t, 140.0, (1.0, 2.2), 0.03, rate))
    out = _strikes(time, rate, rng, (0.05, 0.8, 1.55), strike)
    for start in (0.05, 0.8, 1.55):
        out += _grit(time, rate, rng, start + 0.01, 8, 0.02)
    return out


def pick(time, rate, rng):
    """A pick driven into the ore face, then the rattle of broken rock."""
    def strike(t, rate, rng):
        return (0.40 * _modes(t, 95.0 * rng.uniform(0.93, 1.07), (1.0, 1.7, 2.9), 0.05, rate)
                + 0.12 * _modes(t, 1350.0, (1.0, 2.7, 4.4), 0.05, rate)
                + 0.34 * _rub(t, rate, rng, 900.0, 6000.0, 0.0006, 0.016))
    out = _strikes(time, rate, rng, (0.05, 1.0), strike)
    for start in (0.07, 1.02):
        out += _grit(time, rate, rng, start, 18, 0.05, 1200.0, 5200.0)
    return out


def cart(time, rate, rng):
    """An ore cart rolling on wooden rails: rumble, rail-joint knocks and an axle squeak."""
    rumble = _noise(rng, len(time), rate, 60.0, 400.0) * (0.8 + 0.2 * np.sin(2 * np.pi * 6.0 * time))
    out = 0.30 * rumble
    out += _strikes(time, rate, rng, np.arange(0.2, time[-1] - 0.2, 0.45),
                    lambda t, rate, rng: 0.22 * _modes(t, 320.0, (1.0, 2.4), 0.02, rate))
    squeak_hz = 1950.0 + 180.0 * np.sin(2 * np.pi * 0.7 * time + rng.uniform(0, 6.3))
    gate = np.clip(np.sin(2 * np.pi * 0.55 * time + rng.uniform(0, 6.3)), 0.0, 1.0) ** 4
    out += 0.025 * gate * np.sin(2 * np.pi * np.cumsum(squeak_hz) / rate)
    swell = np.minimum(1.0, np.minimum(time / 0.4, (time[-1] - time) / 0.5))
    return out * np.clip(swell, 0.0, 1.0)


def scrape(time, rate, rng):
    """A fleshing knife drawn three times over a wet hide on the beam."""
    out = np.zeros_like(time)
    for start in (0.05, 0.75, 1.45):
        inside, local = _at(time, start + rng.uniform(-0.02, 0.02))
        local = local[local < 0.55]
        stroke = np.sin(np.pi * local / 0.55) ** 2
        stick = (0.6 + 0.4 * np.sin(2 * np.pi * np.cumsum(95.0 + 45.0 * stroke) / rate)) ** 2
        idx = np.flatnonzero(inside)[:len(local)]
        out[idx] += stroke * (0.30 * stick * _noise(rng, len(local), rate, 1200.0, 6500.0)
                              + 0.16 * _noise(rng, len(local), rate, 200.0, 900.0))
    return out


def loom(time, rate, rng):
    """A floor loom: shuttle swish, treadle thunk and the beater's wooden clack."""
    def clack(t, rate, rng):
        return (0.40 * _modes(t, 520.0 * rng.uniform(0.96, 1.04), (1.0, 2.1, 3.7, 5.4), 0.035, rate)
                + 0.14 * _rub(t, rate, rng, 600.0, 5000.0, 0.0008, 0.01))
    def swish(t, rate, rng):
        t = t[t < 0.3]
        return 0.12 * np.sin(np.pi * t / 0.3) ** 2 * _noise(rng, len(t), rate, 2000.0, 7000.0)
    def treadle(t, rate, rng):
        return 0.26 * _modes(t, 110.0, (1.0, 1.9), 0.05, rate)
    out = _strikes(time, rate, rng, (0.1, 1.25), clack)
    for start in (0.55, 1.7):
        hit, local = _at(time, start)
        part = swish(local, rate, rng)
        out[np.flatnonzero(hit)[:len(part)]] += part
    return out + _strikes(time, rate, rng, (0.9,), treadle)


def pitchfork(time, rate, rng):
    """Two forkfuls of hay: the tines' rustling lift, a straw swish and a soft landing."""
    out = np.zeros_like(time)
    for start in (0.05, 1.0):
        inside, local = _at(time, start + rng.uniform(-0.03, 0.03))
        local = local[local < 0.7]
        lift = np.sin(np.pi * local / 0.7) ** 2
        idx = np.flatnonzero(inside)[:len(local)]
        out[idx] += lift * (0.22 * _noise(rng, len(local), rate, 1800.0, 7500.0)
                            + 0.10 * _noise(rng, len(local), rate, 400.0, 1600.0))
        out += _grit(time, rate, rng, start + 0.45, 26, 0.04, 2000.0, 8000.0)
        out += _strikes(time, rate, rng, (start + 0.62,),
                        lambda t, rate, rng: 0.18 * _rub(t, rate, rng, 150.0, 900.0, 0.002, 0.06))
    return out


def bucket(time, rate, rng):
    """A wooden bucket set on the trough's rim and poured: knock, gurgle and settling slosh."""
    knock = _strikes(time, rate, rng, (0.08,),
                     lambda t, rate, rng: 0.34 * _modes(t, 240.0, (1.0, 2.3, 3.9), 0.04, rate))
    inside, local = _at(time, 0.35)
    local = local[local < 1.6]
    flow = np.sin(np.pi * local / 1.6) ** 0.6
    gurgle = 0.6 + 0.4 * np.sin(2 * np.pi * np.cumsum(7.0 + 5.0 * flow) / rate) ** 2
    pour = np.zeros_like(time)
    idx = np.flatnonzero(inside)[:len(local)]
    pour[idx] = flow * gurgle * (0.20 * _noise(rng, len(local), rate, 300.0, 2600.0)
                                 + 0.06 * _noise(rng, len(local), rate, 2600.0, 6000.0))
    return knock + pour


def mallet(time, rate, rng):
    """A wooden mallet driving a palisade stake: three dull blows and splinters settling."""
    def blow(t, rate, rng):
        return (0.45 * _modes(t, 165.0 * rng.uniform(0.95, 1.05), (1.0, 2.6, 4.1), 0.05, rate)
                + 0.10 * _rub(t, rate, rng, 300.0, 3000.0, 0.001, 0.02))
    out = _strikes(time, rate, rng, (0.1, 0.72, 1.34), blow)
    return out + _grit(time, rate, rng, 0.12, 14, 0.12, 900.0, 4200.0)


# Entity key, event, synthesis, seconds and variant count, in shipped order.
CUES = (
    ("work-sawmill", "saw", saw, 2.6, 2),
    ("work-sawmill", "chop", chop, 1.7, 3),
    ("work-quarry", "chisel", chisel, 2.4, 3),
    ("work-mine", "pick", pick, 2.1, 3),
    ("work-mine", "cart", cart, 2.8, 2),
    ("work-tannery", "scrape", scrape, 2.2, 2),
    ("work-fibers", "loom", loom, 2.4, 3),
    ("work-ranch", "pitchfork", pitchfork, 2.0, 3),
    ("work-ranch", "bucket", bucket, 2.2, 2),
    ("work-ranch", "mallet", mallet, 2.0, 2),
)


def rows() -> list[tuple[dict, callable]]:
    out = []
    for key, event, synth, seconds, count in CUES:
        stem = key.replace("-", "_")
        for variant in range(1, count + 1):
            name = f"{stem}_{event}_{variant:02d}"
            out.append(({
                "id": f"sfx_{name}", "path": f"{PREFIX}{name}.ogg", "category": "sfx",
                "class": "creature", "entity_key": key, "event": event, "locale": "",
                "character_id": "", "region_key": "", "duration_s": seconds,
                "sample_rate": RATE, "channels": 1, "rms_db": 0.0, "peak_db": 0.0,
                "lufs_m": TARGET_LUFS_M, "size_bytes": 0, "sha256": "", "generator_mode": MODE,
                "max_distance_m": MAX_DISTANCE_M, "priority": PRIORITY,
            }, synth))
    return out


def render(row: dict, synth, out: Path) -> dict:
    seed = catalogue.seed_for(row["id"])
    rng = np.random.default_rng(seed)
    time = np.arange(round(row["duration_s"] * RATE)) / RATE
    mastered = quality.master(synth(time, RATE, rng), 1, "weather", False)
    gain = min(TARGET_LUFS_M - dsp.loudness(mastered),
               quality.PEAK_LIMIT - dsp.db(quality.true_peak(mastered)))
    mastered = dsp.gain(mastered, gain)
    metrics = quality.metrics(mastered, False)
    quality.enforce(metrics, row["id"], False)
    path = out / "audio" / row["path"]
    path.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix=".cue-", dir=out) as temporary:
        wav = Path(temporary) / "master.wav"
        encode.write_master(wav, mastered)
        compression, decoded, ratio = rendering._encode(mastered, path)
        master_sha = rendering.digest(wav)
    return {
        "id": row["id"], "origin": catalogue.ORIGIN, "generator": "work-sites",
        "recipe_version": VERSION,
        "source_hashes": {"tools/audio/game_bank/work_sites.py": rendering.digest(Path(__file__))},
        "dependencies": specs.dependencies(), "seed": seed, "sources": [],
        "external_samples": [], "ai_models": [], "sha256": rendering.digest(path),
        "master_sha256": master_sha, "ogg_bytes": path.stat().st_size,
        "duration_s": len(mastered) / RATE,
        "processing": {"vorbis_quality": compression, "codec_snr_db": ratio, "channels": 1,
                       "sample_rate": RATE, "metrics": metrics, "decode": decoded},
    }


def install(out: Path) -> int:
    """Render every work cue into `out`, then install the files, manifest rows and receipts."""
    manifest, registry = catalogue.read(ASSETS / "manifest.json"), catalogue.read(REGISTRY)
    out.mkdir(parents=True, exist_ok=True)
    cues = rows()
    # Re-installing replaces every earlier work cue, including variants no longer shipped.
    stale = [row for row in manifest["assets"] if row.get("generator_mode") == MODE]
    manifest["assets"] = [row for row in manifest["assets"] if row.get("generator_mode") != MODE]
    for row in stale:
        registry.pop(row["id"], None)
        (ASSETS / row["path"]).unlink(missing_ok=True)
    for row, synth in cues:
        receipt = render(row, synth, out)
        wave = receipt["processing"]["metrics"]
        row.update(duration_s=round(receipt["duration_s"], 3), size_bytes=receipt["ogg_bytes"],
                   sha256=receipt["sha256"], peak_db=wave["peak_dbfs"], lufs_m=wave["lufs_m_max"],
                   rms_db=wave["rms_dbfs"])
        manifest["assets"].append(row)
        registry[row["id"]] = receipt
    for row, _ in cues:
        shutil.copyfile(out / "audio" / row["path"], ASSETS / row["path"])
    catalogue.write(ASSETS / "manifest.json", manifest)
    catalogue.write(REGISTRY, registry)
    return len(cues)
