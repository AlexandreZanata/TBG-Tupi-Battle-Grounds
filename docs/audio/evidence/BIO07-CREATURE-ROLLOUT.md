# BIO07 gameplay creature audio rollout

The procedural bank replaces all 506 cues in `assets/audio/sfx/creatures/`.
The 28 profiles cover 12 event types, including calls, breathing, combat,
bodyfalls and movement. Each cue keeps its path, routing metadata and
duration. The 48 kHz mono Vorbis files are rendered offline. Each cue has
a deterministic seed, input parameters, code hashes and codec measurements
in the provenance registry.

## Release comparison

The baseline is the published [Origins v0.8.3 release](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/origins-v0.8.3),
tagged at `0e9c667d924e6bcfb65e95bccded6e20f6707c8f`.
The comparison used the tagged source manifest and recomputed SHA-256 for
each of the 962 files in the installed bank.

| Audio directory | Replaced | SHA-256 matches release |
| --- | ---: | ---: |
| `sfx/creatures` | 506 | 0 |
| `ambient` | 0 | 4 |
| `sfx/fauna` (background wildlife and insects) | 0 | 87 |
| `sfx/spots` | 0 | 24 |
| `sfx/foley` | 0 | 38 |
| `sfx/weapons` | 0 | 169 |
| `sfx/ui` | 0 | 16 |
| `voices` | 0 | 118 |

## Validation

- `python3 tools/audio/cli.py creature-bank build --out /tmp/tbg-origins-creature-rollout --jobs 4`
  rendered and decoded 506 new files in 22.75 seconds on Linux. All used
  Vorbis quality 8. The minimum master-to-decode SNR was 16.88 dB and the
  highest decoded true peak was −1.669 dBTP. Total managed audio grew from
  11,278,934 to 14,035,212 bytes.
- `python3 tools/audio/cli.py creature-bank install --out /tmp/tbg-origins-creature-rollout`
  and `python3 tools/audio/cli.py creature-bank verify --out /tmp/tbg-origins-creature-rollout`
  both reported `506 procedural creature cues, 456 other cues verified unchanged`.
  `python3 tools/audio/cli.py registry` reported all 962 schema-2 cues consistent.
- The seven `test_pilot.py` tests and the `test_creature_rollout.py`
  regression passed with `PYTHONPATH=tools/audio`. The latter checks that
  changing the existing ambience prevents installation and leaves the old
  creature bank in place.
- A cached native Linux client connected to a disposable local world in
  Outer Forest with the updated audio tree. It loaded the 962-cue manifest
  and opened `ambient/outer_forest.ogg` together with four new Ancestral
  Brontosaurus cues for breaths, a call and a step. The 55-second stereo
  PulseAudio capture contained 2,640,000 frames and peaked at 13,611 out
  of 32,768. This smoke check sampled one location and one creature.

Native Windows playback and listening through all 28 profiles remain
pending. The change contains no Rust edits. No workspace or packaging
build was run for this asset rollout.
