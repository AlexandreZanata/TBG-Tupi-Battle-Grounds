# Procedural Audio Factory pilot evidence

The BIO00–BIO06 pilot starts at
`0e9c667d924e6bcfb65e95bccded6e20f6707c8f` on GitHub `main`.
The read-only baseline verified 962 shipped cues and 962 provenance records.
Of those, 842 records reference acoustic recordings and 118 name a model.
The audit found 35 named regional or shipped creature and fauna keys.
The pilot defines seven profiles.

## Listen

The following listening samples await human review. The [receipts](pilot-receipts.json)
record the configuration and SHA-256 for all 50 rendered candidates.
[Origins Audio Lab capture](audio-lab.jpg)

| Candidate | Native hybrid | Comparison |
| --- | --- | --- |
| Austroraptor | [Call](pilot/austroraptor-hybrid.ogg) | [Source–filter](pilot/austroraptor-source_filter.ogg) · [Nonlinear](pilot/austroraptor-nonlinear.ogg) · [Physical](pilot/austroraptor-physical.ogg) · [Soundgen](pilot/austroraptor-soundgen.ogg) |
| Carnotaurus | [Call](pilot/carnotaurus-hybrid.ogg) | [Soundgen](pilot/carnotaurus-soundgen.ogg) |
| Aucasaurus | [Call](pilot/aucasaurus-hybrid.ogg) | [Soundgen](pilot/aucasaurus-soundgen.ogg) |
| Gasparinisaura | [Call](pilot/gasparinisaura-hybrid.ogg) | [Soundgen](pilot/gasparinisaura-soundgen.ogg) |
| Confuciusornis | [Call](pilot/confuciusornis-hybrid.ogg) | [Soundgen](pilot/confuciusornis-soundgen.ogg) |
| Frog | [Croak](pilot/frog-hybrid.ogg) | [Soundgen](pilot/frog-soundgen.ogg) |
| Dragonfly | [Wingbeat](pilot/dragonfly-hybrid.ogg) | |
| Steps | [Dinosaur on dirt](pilot/dinosaur_dirt_step-hybrid.ogg) · [Human on wood](pilot/human_wood_step-hybrid.ogg) | |
| Crossbow | [Shot](pilot/crossbow_shot-hybrid.ogg) | [Physical](pilot/crossbow_shot-physical.ogg) |
| Weather | [Rain](pilot/rain-hybrid.ogg) · [Wind](pilot/wind-hybrid.ogg) | |
| Environment | [Campfire](pilot/campfire-hybrid.ogg) · [Flowing water](pilot/flowing_water-hybrid.ogg) | |
| Interface | [Confirm](pilot/interface_confirm-hybrid.ogg) | |

## Measured validation

Linux x86-64, Intel Core i7-13620H, Python 3.12.2, NumPy 2.4.6, SciPy 1.18.0
and FFmpeg 6.1.1. The optional branch used R 4.3.3 and Soundgen 3.0.0
from a temporary installation. Receipts include its exact dependency versions.

| Measure | Observed |
| --- | ---: |
| Native candidates built from scratch with 2 workers | 44 in 9.08 s |
| Additional Soundgen candidates with 2 workers | 6 in 4.26 s |
| Max process RSS during the native batch | 427,840 KiB |
| Max process RSS during the Soundgen batch | 201,040 KiB |
| Total Ogg / WAV bytes | 3,437,490 / 30,795,334 |
| Aligned master-to-decoded Ogg signal ratio | 18.10–38.28 dB |
| Highest decoded 4× estimated true peak | −1.938 dBTP |
| Largest decoded loop boundary step | 0.0029981 of full scale |
| Human approvals in the pilot workspace | 0 |

Vorbis quality 5 missed the technical signal-ratio gate on the initial
dragonfly probe. Quality 7 also missed the gate on the campfire candidates.
Quality 8 passed all 50 rendered candidates. The signal ratio is a technical
encoding comparison and listening remains the acceptance gate.

The Python tests exercised all 80 native vocal behavior/method combinations
at 48 kHz, all 16 pilot effects, file-level determinism for a mono vocal and a
stereo loop, simultaneous cache writes, integrity rejection and the
approval-only Lab export path. Nine independent Soundgen cases, including
three breaths, reproduced the same waveform on repeated runs.
The local Chromium smoke displayed all 50 candidates, decoded a candidate
and its comparison reference, rendered the three charts, and generated a
new seed in an isolated test workspace. Test decisions stayed outside the
pilot and shipped audio.

```sh
python tools/audio/cli.py registry
OPENBLAS_NUM_THREADS=1 python tools/audio/cli.py build --work-dir /tmp/origins-pilot --jobs 2
OPENBLAS_NUM_THREADS=1 python tools/audio/cli.py synthesize --species all --primary-only \
  --method soundgen --work-dir /tmp/origins-pilot --jobs 2
python tools/audio/cli.py validate --work-dir /tmp/origins-pilot
python tools/audio/cli.py build --changed --work-dir /tmp/origins-pilot --jobs 2
PYTHONPATH=tools/audio OPENBLAS_NUM_THREADS=1 python -m unittest discover -s tools/audio/tests -v
git diff --check
```

The listening gate, the expansion to the remaining catalogue, replacement
of the shipped bank, and native Linux and Windows playback measurements for
that replacement remain pending. [Migration roadmap](../ROADMAP.md)
